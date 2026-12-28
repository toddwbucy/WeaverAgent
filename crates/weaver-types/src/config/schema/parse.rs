//! **The schema file's parse and `[state-schema]`'s judgment**, per
//! `weaver-types-Spec` section 2.1. Both walk the TOML table rather than
//! deserialize it, so every refusal names its place, by index inside a list
//! (`table.<n>.column.<m>.type`), which a deserializer's message does not
//! carry.

use std::collections::HashSet;

use toml::{Table, Value};

use super::rule::trace_rule;
use super::{
    AppendBinding, AppendInput, ColumnType, DeclaredColumn, DeclaredTable, NamedAppend, NamedQuery,
    NamedWrite, ParameterType, QueryParameter, SCHEMA_APPEND_BOUND, SCHEMA_COLUMN_BOUND,
    SCHEMA_ELECTION_BOUND, SCHEMA_FILE_BOUND, SCHEMA_QUERY_BOUND, SCHEMA_RULE_BOUND,
    SCHEMA_TABLE_BOUND, SCHEMA_WRITE_BOUND, SEARCH_RESERVED_NAMES, SEARCH_SHADOW_SUFFIXES,
    SchemaFile, SearchTokenizer, TableAccess, TableKey, TableSearch, WRITE_FILLED_COLUMNS,
    WriteAction, WriteFault, fixed_table, is_identifier, name_reserved, origin_admitted,
    schema_version_admitted, sha256_admitted, statement_admitted, table_name_admitted,
    vocabulary_tables,
};
use crate::config::{ConfigError, ConfigErrorKind, ElectedKindConfig, FieldName, StateElection};

pub(super) fn refused(field: impl Into<String>, kind: ConfigErrorKind) -> ConfigError {
    ConfigError {
        field: Some(FieldName(field.into())),
        kind,
    }
}

pub(super) fn bad(field: impl Into<String>) -> ConfigError {
    refused(field, ConfigErrorKind::BadValue)
}

fn missing(field: impl Into<String>) -> ConfigError {
    refused(field, ConfigErrorKind::MissingField)
}

fn malformed() -> ConfigError {
    ConfigError {
        field: None,
        kind: ConfigErrorKind::Malformed,
    }
}

/// The member's place: `at` alone at the top, `at.member` below it.
pub(super) fn place(at: &str, member: &str) -> String {
    if at.is_empty() {
        member.to_string()
    } else {
        format!("{at}.{member}")
    }
}

/// **A key no member names refuses `UnknownField` naming it**, at every level
/// alike, judged before the members are.
pub(super) fn only(table: &Table, at: &str, members: &[&str]) -> Result<(), ConfigError> {
    match table.keys().find(|key| !members.contains(&key.as_str())) {
        Some(key) => Err(refused(place(at, key), ConfigErrorKind::UnknownField)),
        None => Ok(()),
    }
}

pub(super) fn required<'a>(
    table: &'a Table,
    at: &str,
    member: &str,
) -> Result<&'a Value, ConfigError> {
    table.get(member).ok_or_else(|| missing(place(at, member)))
}

pub(super) fn string<'a>(table: &'a Table, at: &str, member: &str) -> Result<&'a str, ConfigError> {
    required(table, at, member)?
        .as_str()
        .ok_or_else(|| bad(place(at, member)))
}

/// An `about`: absent, or a string and nothing more.
pub(super) fn about(table: &Table, at: &str) -> Result<Option<String>, ConfigError> {
    match table.get("about") {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(bad(place(at, "about"))),
    }
}

/// A list of tables, absent meaning the empty list where `absent` allows it,
/// bounded by `most` and by `least`.
pub(super) fn tables<'a>(
    table: &'a Table,
    at: &str,
    member: &str,
    absent: bool,
    least: usize,
    most: usize,
) -> Result<Vec<&'a Table>, ConfigError> {
    let here = place(at, member);
    let list = match table.get(member) {
        None if absent => return Ok(Vec::new()),
        None => return Err(missing(here)),
        Some(Value::Array(list)) => list,
        Some(_) => return Err(bad(here)),
    };
    if list.len() < least || list.len() > most {
        return Err(bad(here));
    }
    list.iter()
        .enumerate()
        .map(|(n, value)| value.as_table().ok_or_else(|| bad(format!("{here}.{n}"))))
        .collect()
}

/// **The schema file's parse**, per `weaver-types-Spec` section 2.1: the whole
/// file or a typed refusal. A file past 65536 bytes, or whose bytes are not
/// UTF-8 or not TOML, refuses `Malformed` naming no field. What needs an
/// engine, a query's proof, is the state member's.
///
/// ```
/// let _: fn(&[u8]) -> Result<weaver_types::SchemaFile, weaver_types::ConfigError> =
///     weaver_types::parse_schema;
/// ```
pub fn parse_schema(source: &[u8]) -> Result<SchemaFile, ConfigError> {
    if source.len() > SCHEMA_FILE_BOUND {
        return Err(malformed());
    }
    let text = std::str::from_utf8(source).map_err(|_| malformed())?;
    let top: Table = text.parse().map_err(|_| malformed())?;
    only(
        &top,
        "",
        &[
            "about", "table", "election", "query", "append", "write", "rule",
        ],
    )?;
    let about = about(&top, "")?;

    let mut names = HashSet::new();
    let mut table = Vec::new();
    for (n, entry) in tables(&top, "", "table", true, 0, SCHEMA_TABLE_BOUND)?
        .into_iter()
        .enumerate()
    {
        table.push(declared_table(&format!("table.{n}"), entry, &mut names)?);
    }
    // **The engine holds five names beside each search index**, which no
    // table and no index takes, judged once every name is read.
    if let Some(n) = search_shadow_taken(&table) {
        return Err(bad(format!("table.{n}.search.name")));
    }
    // **The eight vocabulary tables stand together or not at all.**
    let declared = |name: &str| table.iter().any(|each| each.name == name);
    let vocabulary = vocabulary_tables()
        .filter(|fixed| declared(fixed.name))
        .count();
    if vocabulary != 0 && vocabulary_tables().any(|fixed| !declared(fixed.name)) {
        return Err(bad("table"));
    }

    let election = match top.get("election") {
        None => None,
        Some(Value::Table(entry)) => Some(election(entry)?),
        Some(_) => return Err(bad("election")),
    };

    // Query, append, write and rule names are unique in the file together, since a
    // behaviour row's `action` names a query or an append.
    let mut names = HashSet::new();
    let mut query = Vec::new();
    for (n, entry) in tables(&top, "", "query", true, 0, SCHEMA_QUERY_BOUND)?
        .into_iter()
        .enumerate()
    {
        query.push(named_query(&format!("query.{n}"), entry, &mut names)?);
    }
    let mut append = Vec::new();
    for (n, entry) in tables(&top, "", "append", true, 0, SCHEMA_APPEND_BOUND)?
        .into_iter()
        .enumerate()
    {
        append.push(named_append(
            &format!("append.{n}"),
            entry,
            &mut names,
            &table,
        )?);
    }

    let mut write = Vec::new();
    for (n, entry) in tables(&top, "", "write", true, 0, SCHEMA_WRITE_BOUND)?
        .into_iter()
        .enumerate()
    {
        write.push(named_write(
            &format!("write.{n}"),
            entry,
            &mut names,
            &table,
        )?);
    }

    let mut rule = Vec::new();
    for (n, entry) in tables(&top, "", "rule", true, 0, SCHEMA_RULE_BOUND)?
        .into_iter()
        .enumerate()
    {
        rule.push(trace_rule(
            &format!("rule.{n}"),
            entry,
            &mut names,
            &table,
            &append,
        )?);
    }

    let file = SchemaFile {
        about,
        table,
        election,
        query,
        append,
        write,
        rule,
    };
    access_holds(&file)?;
    // **The election with `carried` stays within the election's bound**
    // (section 2.1, `state-management-spec-16` TF-CARRY): what the enter
    // carries is the operator's election with every rule's kind and paths
    // beside it, so the rules' part is judged at the lay as the election's is.
    // It is judged where the file lays a rule and nowhere else, so the empty
    // `carried` an enter writes refuses no file that laid before the rules.
    if !file.rule.is_empty() {
        let carried = StateElection {
            carried: file.carried(),
            ..file.election.clone().unwrap_or_default()
        };
        let rendered = serde_json::to_vec(&carried).map_err(|_| bad("rule"))?;
        if rendered.len() > SCHEMA_ELECTION_BOUND {
            return Err(bad("rule"));
        }
    }
    Ok(file)
}

/// A name under the identifier rule, unique among `seen`, a second use
/// refusing naming the second.
pub(super) fn unique_name(
    entry: &Table,
    at: &str,
    seen: &mut HashSet<String>,
    admitted: fn(&str) -> bool,
) -> Result<String, ConfigError> {
    let name = string(entry, at, "name")?;
    if !admitted(name) || !seen.insert(name.to_string()) {
        return Err(bad(place(at, "name")));
    }
    Ok(name.to_string())
}

fn declared_table(
    at: &str,
    entry: &Table,
    seen: &mut HashSet<String>,
) -> Result<DeclaredTable, ConfigError> {
    only(
        entry,
        at,
        &["name", "about", "key", "column", "search", "access"],
    )?;
    let name = unique_name(entry, at, seen, table_name_admitted)?;
    let about = about(entry, at)?;
    let key = match required(entry, at, "key")? {
        Value::String(column) => TableKey::One(column.clone()),
        Value::Array(list) => match list.as_slice() {
            [Value::String(a), Value::String(b)] => TableKey::Two([a.clone(), b.clone()]),
            _ => return Err(bad(place(at, "key"))),
        },
        _ => return Err(bad(place(at, "key"))),
    };
    let mut columns = HashSet::new();
    let mut column = Vec::new();
    for (m, each) in tables(entry, at, "column", false, 1, SCHEMA_COLUMN_BOUND)?
        .into_iter()
        .enumerate()
    {
        column.push(declared_column(
            &format!("{at}.column.{m}"),
            each,
            &mut columns,
        )?);
    }
    // Each key column is one of the table's columns, a required one, and
    // named once.
    let keyed = key.columns();
    if keyed.len() == 2 && keyed[0] == keyed[1]
        || !keyed
            .iter()
            .all(|k| column.iter().any(|c| &c.name == k && c.required))
    {
        return Err(bad(place(at, "key")));
    }
    let search = match entry.get("search") {
        None => None,
        Some(Value::Table(search)) => Some(table_search(
            &place(at, "search"),
            search,
            seen,
            &key,
            &column,
        )?),
        Some(_) => return Err(bad(place(at, "search"))),
    };
    let access = match entry.get("access") {
        None => None,
        Some(Value::String(word)) => Some(match word.as_str() {
            "open" => TableAccess::Open,
            "adds" => TableAccess::Adds,
            "read" => TableAccess::Read,
            "hidden" => TableAccess::Hidden,
            _ => return Err(bad(place(at, "access"))),
        }),
        Some(_) => return Err(bad(place(at, "access"))),
    };
    let table = DeclaredTable {
        name,
        about,
        key,
        column,
        search,
        access,
    };
    fixed_shape(at, &table)?;
    Ok(table)
}

/// **A table's search index**, per `weaver-types-Spec` section 2.1: a name
/// under a table's own rule, unique among the file's table and index names and
/// none the engine keeps for itself, 1 to 32 of the table's `text` columns,
/// each once and none such a name, the one tokenizer, and a table keyed by one
/// `integer` column, by which the index holds each row.
fn table_search(
    at: &str,
    entry: &Table,
    seen: &mut HashSet<String>,
    key: &TableKey,
    column: &[DeclaredColumn],
) -> Result<TableSearch, ConfigError> {
    only(entry, at, &["name", "columns", "tokenizer"])?;
    let name = unique_name(entry, at, seen, |name| {
        table_name_admitted(name) && !SEARCH_RESERVED_NAMES.contains(&name)
    })?;
    let here = place(at, "columns");
    let Value::Array(list) = required(entry, at, "columns")? else {
        return Err(bad(here));
    };
    if list.is_empty() || list.len() > SCHEMA_COLUMN_BOUND {
        return Err(bad(here));
    }
    let mut columns: Vec<String> = Vec::with_capacity(list.len());
    for (m, each) in list.iter().enumerate() {
        let text_column = |named: &str| {
            column
                .iter()
                .any(|c| c.name == named && c.column_type == ColumnType::Text)
        };
        match each.as_str() {
            Some(named)
                if text_column(named)
                    && named != name
                    && !SEARCH_RESERVED_NAMES.contains(&named)
                    && !columns.iter().any(|held| held == named) =>
            {
                columns.push(named.to_string());
            }
            _ => return Err(bad(format!("{here}.{m}"))),
        }
    }
    let tokenizer = match entry.get("tokenizer") {
        None => SearchTokenizer::Unicode61,
        Some(Value::String(named)) if named == "unicode61" => SearchTokenizer::Unicode61,
        Some(_) => return Err(bad(place(at, "tokenizer"))),
    };
    // The key is one integer column, the rowid the index holds each row by.
    let keyed = matches!(key, TableKey::One(key) if column
        .iter()
        .any(|c| &c.name == key && c.column_type == ColumnType::Integer));
    if !keyed {
        return Err(bad(at));
    }
    Ok(TableSearch {
        name,
        columns,
        tokenizer,
    })
}

/// **The first table whose search index's shadow name is taken**, by its
/// place in `tables`: one of `<index><suffix>` ([`SEARCH_SHADOW_SUFFIXES`])
/// that a table or an index of the file is named, or that the store holds
/// for itself (`weaver-types-Spec` section 2.1).
fn search_shadow_taken(tables: &[DeclaredTable]) -> Option<usize> {
    let taken = |name: &str| {
        name_reserved(name)
            || tables.iter().any(|table| {
                table.name == name || table.search.as_ref().is_some_and(|s| s.name == name)
            })
    };
    tables.iter().position(|table| {
        table.search.as_ref().is_some_and(|search| {
            SEARCH_SHADOW_SUFFIXES
                .iter()
                .any(|suffix| taken(&format!("{}{suffix}", search.name)))
        })
    })
}

/// **The nine tables' shape, judged again on a parsed file**, per
/// `weaver-state-Spec` section 3: the state member's backstop to admin's
/// `lay-schema`, run on the `SchemaFile` it stands before it stands a table.
/// Answers the first table out of its one shape, in the file's order, or
/// `vocabulary` where some of the eight vocabulary tables are declared and not
/// all, or nothing where the nine are in shape. The parse holds the same rule,
/// so a file [`parse_schema`] passed answers nothing here.
///
/// ```
/// let schema = weaver_types::parse_schema(b"").unwrap();
/// assert_eq!(weaver_types::fixed_tables_refusal(&schema), None);
/// ```
pub fn fixed_tables_refusal(schema: &SchemaFile) -> Option<String> {
    if let Some(table) = schema
        .table
        .iter()
        .find(|table| fixed_shape("", table).is_err())
    {
        return Some(table.name.clone());
    }
    let declared = |name: &str| schema.table.iter().any(|each| each.name == name);
    let vocabulary = vocabulary_tables()
        .filter(|fixed| declared(fixed.name))
        .count();
    (vocabulary != 0 && vocabulary_tables().any(|fixed| !declared(fixed.name)))
        .then(|| "vocabulary".to_string())
}

/// **One of the nine tables is held to its one shape**: the same columns in any
/// order, the same types, flags and key, the key's columns in the order the
/// table names them. Any other refuses `BadValue` naming the member that
/// differs: a column's `name`, `type` or `required`, a column missing as
/// `column`, and the key as `key`.
fn fixed_shape(at: &str, table: &DeclaredTable) -> Result<(), ConfigError> {
    let Some(fixed) = fixed_table(&table.name) else {
        return Ok(());
    };
    // None of the nine carries a search index.
    if table.search.is_some() {
        return Err(bad(place(at, "search")));
    }
    for (m, column) in table.column.iter().enumerate() {
        let here = format!("{at}.column.{m}");
        let Some(shape) = fixed.column.iter().find(|shape| shape.name == column.name) else {
            return Err(bad(place(&here, "name")));
        };
        if shape.column_type != column.column_type {
            return Err(bad(place(&here, "type")));
        }
        if shape.required != column.required {
            return Err(bad(place(&here, "required")));
        }
    }
    if fixed.column.len() != table.column.len() {
        return Err(bad(place(at, "column")));
    }
    if !table
        .key
        .columns()
        .iter()
        .map(String::as_str)
        .eq(fixed.key.iter().copied())
    {
        return Err(bad(place(at, "key")));
    }
    Ok(())
}

fn declared_column(
    at: &str,
    entry: &Table,
    seen: &mut HashSet<String>,
) -> Result<DeclaredColumn, ConfigError> {
    only(entry, at, &["name", "type", "required", "about"])?;
    let name = unique_name(entry, at, seen, is_identifier)?;
    let column_type = match string(entry, at, "type")? {
        "text" => ColumnType::Text,
        "integer" => ColumnType::Integer,
        "boolean" => ColumnType::Boolean,
        "json" => ColumnType::Json,
        _ => return Err(bad(place(at, "type"))),
    };
    // `required` is itself required: the flag defaults to neither.
    let required = required(entry, at, "required")?
        .as_bool()
        .ok_or_else(|| bad(place(at, "required")))?;
    let about = about(entry, at)?;
    Ok(DeclaredColumn {
        name,
        column_type,
        required,
        about,
    })
}

/// **`[election]` is `[state-election]`'s grammar unchanged**, both members
/// required where the table stands.
fn election(entry: &Table) -> Result<StateElection, ConfigError> {
    let at = "election";
    only(entry, at, &["all-kinds", "keys"])?;
    let all_kinds = required(entry, at, "all-kinds")?
        .as_bool()
        .ok_or_else(|| bad(place(at, "all-kinds")))?;
    let mut keys = Vec::new();
    for (n, each) in tables(entry, at, "keys", false, 0, usize::MAX)?
        .into_iter()
        .enumerate()
    {
        let at = format!("{at}.keys.{n}");
        only(each, &at, &["kind", "paths"])?;
        let kind = string(each, &at, "kind")?.to_string();
        let paths = match required(each, &at, "paths")? {
            Value::Array(list) => list
                .iter()
                .map(|path| path.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| bad(place(&at, "paths")))?,
            _ => return Err(bad(place(&at, "paths"))),
        };
        keys.push(ElectedKindConfig { kind, paths });
    }
    // `carried` is never the file's to name (`only`, above): it is resolved
    // from the rules, by [`SchemaFile::carried`].
    let election = StateElection {
        all_kinds,
        keys,
        carried: Vec::new(),
    };
    // **The rendering the enter carries is bounded** (section 2.1), so a
    // laid election always fits the envelope with room. The table is measured
    // as its own two members, as it was before the election held `carried`:
    // the empty `carried` the enter writes beside them counts against no file,
    // so one that laid before the rules lays still.
    #[derive(serde::Serialize)]
    #[serde(rename_all = "kebab-case")]
    struct Elected<'a> {
        all_kinds: bool,
        keys: &'a [ElectedKindConfig],
    }
    let rendered = serde_json::to_vec(&Elected {
        all_kinds: election.all_kinds,
        keys: &election.keys,
    })
    .map_err(|_| bad(at))?;
    if rendered.len() > SCHEMA_ELECTION_BOUND {
        return Err(bad(at));
    }
    Ok(election)
}

fn named_query(
    at: &str,
    entry: &Table,
    seen: &mut HashSet<String>,
) -> Result<NamedQuery, ConfigError> {
    only(
        entry,
        at,
        &["name", "about", "sql", "parameters", "translate-returns"],
    )?;
    let name = unique_name(entry, at, seen, is_identifier)?;
    let about = about(entry, at)?;
    let sql = string(entry, at, "sql")?;
    if !statement_admitted(sql) {
        return Err(bad(place(at, "sql")));
    }
    let mut names = HashSet::new();
    let mut parameters = Vec::new();
    for (m, each) in tables(entry, at, "parameters", true, 0, usize::MAX)?
        .into_iter()
        .enumerate()
    {
        let at = format!("{at}.parameters.{m}");
        only(each, &at, &["name", "type"])?;
        let name = unique_name(each, &at, &mut names, is_identifier)?;
        let parameter_type = match string(each, &at, "type")? {
            "text" => ParameterType::Text,
            "integer" => ParameterType::Integer,
            "boolean" => ParameterType::Boolean,
            _ => return Err(bad(place(&at, "type"))),
        };
        parameters.push(QueryParameter {
            name,
            parameter_type,
        });
    }
    let translate_returns = match entry.get("translate-returns") {
        None => false,
        Some(Value::Boolean(flag)) => *flag,
        Some(_) => return Err(bad(place(at, "translate-returns"))),
    };
    Ok(NamedQuery {
        name,
        about,
        sql: sql.to_string(),
        parameters,
        translate_returns,
    })
}

/// **A named append**, per `weaver-types-Spec` section 2.1: one declared table,
/// never one of the nine and never a searched one, whose key is one `integer`
/// column the store assigns, and the inputs its `text` columns bind, `origin` bound to the input
/// `origin` and every other required column but the key bound.
fn named_append(
    at: &str,
    entry: &Table,
    seen: &mut HashSet<String>,
    declared: &[DeclaredTable],
) -> Result<NamedAppend, ConfigError> {
    only(entry, at, &["name", "about", "table", "binding"])?;
    let name = unique_name(entry, at, seen, is_identifier)?;
    let about = about(entry, at)?;
    let table_name = string(entry, at, "table")?;
    // No append names a searched table: its `INSERT` writes the index too,
    // which the member's proof of an append does not admit.
    let Some(table) = declared.iter().find(|table| {
        table.name == table_name && fixed_table(&table.name).is_none() && table.search.is_none()
    }) else {
        return Err(bad(place(at, "table")));
    };
    // The key is one integer column, which the store assigns.
    let key = match &table.key {
        TableKey::One(key)
            if table
                .column
                .iter()
                .any(|c| &c.name == key && c.column_type == ColumnType::Integer) =>
        {
            key
        }
        _ => return Err(bad(place(at, "table"))),
    };
    let mut bound = HashSet::new();
    let mut binding = Vec::new();
    for (m, each) in tables(entry, at, "binding", false, 0, usize::MAX)?
        .into_iter()
        .enumerate()
    {
        let at = format!("{at}.binding.{m}");
        only(each, &at, &["column", "input"])?;
        let column = string(each, &at, "column")?;
        let text_column = table
            .column
            .iter()
            .any(|c| c.name == column && c.column_type == ColumnType::Text);
        if !text_column || !bound.insert(column.to_string()) {
            return Err(bad(place(&at, "column")));
        }
        let input = match string(each, &at, "input")? {
            "received" => AppendInput::Received,
            "noun" => AppendInput::Noun,
            "turn" => AppendInput::Turn,
            "time" => AppendInput::Time,
            "origin" => AppendInput::Origin,
            _ => return Err(bad(place(&at, "input"))),
        };
        binding.push(AppendBinding {
            column: column.to_string(),
            input,
        });
    }
    // The table carries a required `text` column `origin`, bound to the input
    // `origin`, and every other required column but the key is bound.
    let origin = table
        .column
        .iter()
        .any(|c| c.name == "origin" && c.required && c.column_type == ColumnType::Text)
        && binding
            .iter()
            .any(|b| b.column == "origin" && b.input == AppendInput::Origin);
    let covered = table
        .column
        .iter()
        .filter(|c| c.required && &c.name != key)
        .all(|c| bound.contains(&c.name));
    if !origin || !covered {
        return Err(bad(place(at, "binding")));
    }
    Ok(NamedAppend {
        name,
        about,
        table: table_name.to_string(),
        binding,
    })
}

/// **A prepared write's parse** (`weaver-types-Spec` section 2.1): a declared
/// table of the file, none of the fixed ones and none with a search index,
/// carrying the three columns the harness fills ([`WRITE_FILLED_COLUMNS`]),
/// and the columns the write takes, each a `text` or `integer` column, once,
/// and none of the three. What each action must take of the key and of the
/// required columns is judged here, and what the table's `access` allows
/// after it ([`access_holds`]).
fn named_write(
    at: &str,
    entry: &Table,
    seen: &mut HashSet<String>,
    declared: &[DeclaredTable],
) -> Result<NamedWrite, ConfigError> {
    only(entry, at, &["name", "about", "does", "table", "takes"])?;
    let name = unique_name(entry, at, seen, is_identifier)?;
    let about = about(entry, at)?;
    let does = match string(entry, at, "does")? {
        "add" => WriteAction::Add,
        "change" => WriteAction::Change,
        "remove" => WriteAction::Remove,
        _ => return Err(bad(place(at, "does"))),
    };
    let table_name = string(entry, at, "table")?;
    let Some(table) = declared.iter().find(|table| {
        table.name == table_name && fixed_table(&table.name).is_none() && table.search.is_none()
    }) else {
        return Err(bad(place(at, "table")));
    };
    let here = place(at, "takes");
    let Value::Array(list) = required(entry, at, "takes")? else {
        return Err(bad(here));
    };
    let mut takes: Vec<String> = Vec::with_capacity(list.len());
    for (m, each) in list.iter().enumerate() {
        let handed = |named: &str| {
            !WRITE_FILLED_COLUMNS.contains(&named)
                && table.column.iter().any(|c| {
                    c.name == named
                        && matches!(c.column_type, ColumnType::Text | ColumnType::Integer)
                })
        };
        match each.as_str() {
            Some(named) if handed(named) && !takes.iter().any(|held| held == named) => {
                takes.push(named.to_string());
            }
            _ => return Err(bad(format!("{here}.{m}"))),
        }
    }
    let write = NamedWrite {
        name,
        about,
        does,
        table: table_name.to_string(),
        takes,
    };
    match write.fault(table) {
        None => Ok(write),
        Some(WriteFault::Table) => Err(bad(place(at, "table"))),
        Some(WriteFault::Takes) => Err(bad(here)),
    }
}

/// **Every append, write and rule stays inside its table's `access`**
/// (`weaver-types-Spec` section 2.1), and no fixed table is one a running
/// agent writes. A rule's table takes no prepared write, as it takes no
/// append. Judged on the whole file, since a table that states no `access` is
/// read by what the file lays for it.
fn access_holds(file: &SchemaFile) -> Result<(), ConfigError> {
    for (n, table) in file.table.iter().enumerate() {
        if fixed_table(&table.name).is_some() && file.access(&table.name).adds() {
            return Err(bad(format!("table.{n}.access")));
        }
    }
    for (n, append) in file.append.iter().enumerate() {
        if !file.access(&append.table).adds() {
            return Err(bad(format!("append.{n}.table")));
        }
    }
    for (n, write) in file.write.iter().enumerate() {
        if !write.admitted(file.access(&write.table)) {
            return Err(bad(format!("write.{n}.table")));
        }
    }
    for (n, rule) in file.rule.iter().enumerate() {
        if !file.access(&rule.table).adds()
            || file.write.iter().any(|write| write.table == rule.table)
        {
            return Err(bad(format!("rule.{n}.table")));
        }
    }
    Ok(())
}

/// **`[state-schema]` judged on the declaration's table**, per
/// `weaver-types-Spec` section 2.1, before the deserializer, so each refusal
/// names its member: a diagnostic declaration carrying it refuses `BadValue`
/// naming `state-schema`, a key outside the three `UnknownField` naming
/// `state-schema.<key>`, a missing member `MissingField` naming
/// `state-schema.<member>`, and a value outside its rule `BadValue` naming
/// `state-schema.<member>`. A source that does not read as TOML is left to the
/// parse, which names its own fault.
pub(in crate::config) fn check_state_schema(source: &str) -> Result<(), ConfigError> {
    let Ok(declaration) = source.parse::<Table>() else {
        return Ok(());
    };
    let Some(value) = declaration.get("state-schema") else {
        return Ok(());
    };
    let at = "state-schema";
    if declaration.get("binding-kind").and_then(Value::as_str) == Some("diagnostic") {
        return Err(bad(at));
    }
    let entry = value.as_table().ok_or_else(|| bad(at))?;
    only(entry, at, &["sha256", "version", "origin"])?;
    for member in ["sha256", "version", "origin"] {
        required(entry, at, member)?;
    }
    if !entry
        .get("sha256")
        .and_then(Value::as_str)
        .is_some_and(sha256_admitted)
    {
        return Err(bad(place(at, "sha256")));
    }
    if !entry
        .get("version")
        .and_then(Value::as_integer)
        .and_then(|version| u64::try_from(version).ok())
        .is_some_and(schema_version_admitted)
    {
        return Err(bad(place(at, "version")));
    }
    if !entry
        .get("origin")
        .and_then(Value::as_str)
        .is_some_and(origin_admitted)
    {
        return Err(bad(place(at, "origin")));
    }
    Ok(())
}
