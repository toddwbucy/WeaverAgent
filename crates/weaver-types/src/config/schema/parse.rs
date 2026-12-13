//! **The schema file's parse and `[state-schema]`'s judgment**, per
//! `weaver-types-Spec` section 2.1. Both walk the TOML table rather than
//! deserialize it, so every refusal names its place, by index inside a list
//! (`table.<n>.column.<m>.type`), which a deserializer's message does not
//! carry.

use std::collections::HashSet;

use toml::{Table, Value};

use super::{
    ColumnType, DeclaredColumn, DeclaredTable, NamedQuery, ParameterType, QueryParameter,
    SCHEMA_COLUMN_BOUND, SCHEMA_ELECTION_BOUND, SCHEMA_FILE_BOUND, SCHEMA_QUERY_BOUND,
    SCHEMA_SQL_BOUND, SCHEMA_TABLE_BOUND, SchemaFile, is_identifier, origin_admitted,
    schema_version_admitted, sha256_admitted, table_name_admitted,
};
use crate::config::{ConfigError, ConfigErrorKind, ElectedKindConfig, FieldName, StateElection};

fn refused(field: impl Into<String>, kind: ConfigErrorKind) -> ConfigError {
    ConfigError {
        field: Some(FieldName(field.into())),
        kind,
    }
}

fn bad(field: impl Into<String>) -> ConfigError {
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
fn place(at: &str, member: &str) -> String {
    if at.is_empty() {
        member.to_string()
    } else {
        format!("{at}.{member}")
    }
}

/// **A key no member names refuses `UnknownField` naming it**, at every level
/// alike, judged before the members are.
fn only(table: &Table, at: &str, members: &[&str]) -> Result<(), ConfigError> {
    match table.keys().find(|key| !members.contains(&key.as_str())) {
        Some(key) => Err(refused(place(at, key), ConfigErrorKind::UnknownField)),
        None => Ok(()),
    }
}

fn required<'a>(table: &'a Table, at: &str, member: &str) -> Result<&'a Value, ConfigError> {
    table.get(member).ok_or_else(|| missing(place(at, member)))
}

fn string<'a>(table: &'a Table, at: &str, member: &str) -> Result<&'a str, ConfigError> {
    required(table, at, member)?
        .as_str()
        .ok_or_else(|| bad(place(at, member)))
}

/// An `about`: absent, or a string and nothing more.
fn about(table: &Table, at: &str) -> Result<Option<String>, ConfigError> {
    match table.get("about") {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(bad(place(at, "about"))),
    }
}

/// A list of tables, absent meaning the empty list where `absent` allows it,
/// bounded by `most` and by `least`.
fn tables<'a>(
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
    only(&top, "", &["about", "table", "election", "query"])?;
    let about = about(&top, "")?;

    let mut names = HashSet::new();
    let mut table = Vec::new();
    for (n, entry) in tables(&top, "", "table", true, 0, SCHEMA_TABLE_BOUND)?
        .into_iter()
        .enumerate()
    {
        table.push(declared_table(&format!("table.{n}"), entry, &mut names)?);
    }

    let election = match top.get("election") {
        None => None,
        Some(Value::Table(entry)) => Some(election(entry)?),
        Some(_) => return Err(bad("election")),
    };

    let mut names = HashSet::new();
    let mut query = Vec::new();
    for (n, entry) in tables(&top, "", "query", true, 0, SCHEMA_QUERY_BOUND)?
        .into_iter()
        .enumerate()
    {
        query.push(named_query(&format!("query.{n}"), entry, &mut names)?);
    }

    Ok(SchemaFile {
        about,
        table,
        election,
        query,
    })
}

/// A name under the identifier rule, unique among `seen`, a second use
/// refusing naming the second.
fn unique_name(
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
    only(entry, at, &["name", "about", "key", "column"])?;
    let name = unique_name(entry, at, seen, table_name_admitted)?;
    let about = about(entry, at)?;
    // A list as `key` refuses naming it: a composite key is not in the grammar.
    let key = string(entry, at, "key")?.to_string();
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
    // The key names one of the table's columns, and a required one.
    if !column.iter().any(|c| c.name == key && c.required) {
        return Err(bad(place(at, "key")));
    }
    Ok(DeclaredTable {
        name,
        about,
        key,
        column,
    })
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
    let election = StateElection { all_kinds, keys };
    // **The rendering the enter carries is bounded** (section 2.1), so a
    // laid election always fits the envelope with room.
    let rendered = serde_json::to_vec(&election).map_err(|_| bad(at))?;
    if rendered.len() > SCHEMA_ELECTION_BOUND {
        return Err(bad(at));
    }
    Ok(election)
}

/// A query's statement holds no control character but tab, line feed and
/// carriage return, the prompt's rule (Unicode category Cc).
fn statement_admitted(sql: &str) -> bool {
    (1..=SCHEMA_SQL_BOUND).contains(&sql.len()) && sql.chars().all(crate::wire::prompt_admits)
}

fn named_query(
    at: &str,
    entry: &Table,
    seen: &mut HashSet<String>,
) -> Result<NamedQuery, ConfigError> {
    only(entry, at, &["name", "about", "sql", "parameters"])?;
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
    Ok(NamedQuery {
        name,
        about,
        sql: sql.to_string(),
        parameters,
    })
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
