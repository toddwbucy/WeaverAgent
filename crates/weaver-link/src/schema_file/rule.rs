//! conforms: web-a-schema-file-is-the-agents-grammar-as-read
//!
//! **A trace filter rule**, `[[rule]]` (Spec 6.4; WeaverAgent's
//! `weaver-types-Spec` section 2.1, held beside this module's parent as
//! read): one event kind, the conditions an event of it must meet, one
//! declared table and the members the rule copies into its columns. The
//! agent's state member runs every rule as it lands each line and builds
//! the one `INSERT` from the copies, so a rule holds no SQL and no person
//! writes its table's rows: Install state leaves the table out.
//!
//! The judgment is the agent's (`weaver-types` `config/schema/rule.rs` at
//! [`super::SCHEMA_FILE_READ_AT`]), in its order, each refusal naming the
//! member the agent's names.

use toml::Value as Toml;

use super::{
    Append, COLUMNS_BOUND, ColumnType, Refused, Table, Word, about_of, fixed, join, name_of, only,
    refused, required_string,
};
use crate::declaration::state_election::ElectedKind;

/// The most rules a file declares.
pub const RULES_BOUND: usize = 32;
/// The most conditions one rule holds.
pub const MATCH_BOUND: usize = 8;

/// **The trace's vocabulary as the agent's floor holds it**, `TRACE_KINDS`:
/// the forty-six spellings a rule's `kind` is judged against. The
/// election's kinds are its own list
/// ([`crate::declaration::state_election::KINDS`]).
pub const TRACE_KINDS: [&str; 46] = [
    "load",
    "unload",
    "session.closed",
    "turn.started",
    "turn.closed",
    "flush",
    "elision",
    "refusal",
    "message.system",
    "message.user",
    "message.assistant",
    "message.tool_result",
    "tool.call.started",
    "tool.call.completed",
    "fault",
    "model.request",
    "model.output",
    "model.field",
    "model.measurement",
    "model.context",
    "classify.request",
    "classify.output",
    "recall",
    "message.restored",
    "score",
    "save_point",
    "model.unrecovered_call",
    "loop.ask",
    "state.write",
    "admin.act",
    "turn.path",
    "match",
    "state.clear",
    "state.append",
    "conversation.set",
    "state.filtered",
    "state.change",
    "state.remove",
    "reply.ended",
    "replay.fed",
    "replay.changed",
    "tool.files",
    "consult.request",
    "consult.output",
    "fork.opened",
    "fork.closed",
];

/// The kinds no rule names, though the trace holds them.
pub const REFUSED_KINDS: [&str; 9] = [
    "save_point",
    "admin.act",
    "tool.files",
    "state.write",
    "state.append",
    "state.change",
    "state.remove",
    "state.clear",
    "state.filtered",
];

/// The three required `text` columns the member fills in a rule's table,
/// which no rule copies into.
pub const FILLED_COLUMNS: [&str; 3] = ["event_run", "event_sequence", "origin"];

/// The envelope's members a copy may name.
pub const ENVELOPE_PATHS: [&str; 5] = [
    "envelope.session",
    "envelope.run",
    "envelope.turn",
    "envelope.kind",
    "envelope.sequence",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub name: String,
    pub about: Option<String>,
    pub kind: String,
    pub table: String,
    /// The file's `match`: every one must hold, and none matches every
    /// event of the kind.
    pub conditions: Vec<Condition>,
    /// The file's `copy`.
    pub copies: Vec<Copied>,
}

/// One condition: a payload member by its dotted path, and what it equals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
    pub path: String,
    pub equals: Equals,
}

/// What a condition compares with: a TOML string, integer or boolean.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Equals {
    Text(String),
    Integer(i64),
    Boolean(bool),
}

/// One column a rule fills, and the member it copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copied {
    pub column: String,
    pub path: String,
}

/// The election's dotted path grammar: not empty, and no empty segment.
fn is_path(path: &str) -> bool {
    !path.is_empty() && path.split('.').all(|segment| !segment.is_empty())
}

/// **Whether the tee can carry a payload path of `kind`**: no election
/// carries a member of `turn.path` or `match`, a `message.system` crosses
/// as its top-level members, and no payload holds a member `envelope`.
fn carriable(kind: &str, path: &str) -> bool {
    if path.split('.').next() == Some("envelope") {
        return false;
    }
    match kind {
        "turn.path" | "match" => false,
        "message.system" => !path.contains('.'),
        _ => true,
    }
}

/// **A list of tables at most `most` long**, each entry seen to be a table
/// before any is judged, as the agent's parse reads one; absent is empty
/// unless `required`.
pub(super) fn tables_in<'a>(
    table: &'a toml::Table,
    at: &str,
    member: &str,
    required: bool,
    most: usize,
) -> Result<Vec<&'a toml::Table>, Refused> {
    let here = join(at, member);
    let items = match table.get(member) {
        None if required => return Err(refused(Word::MissingField, here, "is required")),
        None => return Ok(Vec::new()),
        Some(Toml::Array(items)) => items,
        Some(_) => return Err(refused(Word::BadValue, here, "is a list")),
    };
    if items.len() > most {
        return Err(refused(
            Word::BadValue,
            here,
            format!("holds at most {most} entries"),
        ));
    }
    items
        .iter()
        .enumerate()
        .map(|(n, value)| {
            value
                .as_table()
                .ok_or_else(|| refused(Word::BadValue, format!("{here}.{n}"), "is not a table"))
        })
        .collect()
}

/// **One `[[rule]]`**, judged against the file's tables and its named
/// appends: a table takes rows from rules or from appends, never both.
/// `taken` answers whether a query, an append or an earlier rule holds a
/// name.
pub(super) fn rule_of(
    entry: &toml::Table,
    at: &str,
    tables: &[Table],
    appends: &[Append],
    taken: &dyn Fn(&str) -> bool,
) -> Result<Rule, Refused> {
    only(
        entry,
        at,
        &["name", "about", "kind", "table", "match", "copy"],
    )?;
    let name = name_of(entry, at)?;
    if taken(&name) {
        return Err(refused(
            Word::BadValue,
            join(at, "name"),
            "names a query, an append, a write or a rule an earlier one names",
        ));
    }
    let about = about_of(entry, &join(at, "about"))?;

    let kind = required_string(entry, at, "kind")?;
    if !TRACE_KINDS.contains(&kind.as_str()) {
        return Err(refused(
            Word::BadValue,
            join(at, "kind"),
            "names a kind of the trace's vocabulary",
        ));
    }
    if REFUSED_KINDS.contains(&kind.as_str()) {
        return Err(refused(
            Word::BadValue,
            join(at, "kind"),
            format!("names none of {}", REFUSED_KINDS.join(", ")),
        ));
    }

    let table_name = required_string(entry, at, "table")?;
    let bad_table = |why: String| refused(Word::BadValue, join(at, "table"), why);
    let Some(table) = tables.iter().find(|t| t.name == table_name) else {
        return Err(bad_table("names a table the file declares".into()));
    };
    if fixed::shape(&table.name).is_some() {
        return Err(bad_table("names no fixed table".into()));
    }
    if let Some(search) = &table.search {
        return Err(bad_table(format!(
            "names a table with no search index, and {} carries {}",
            table.name, search.name
        )));
    }
    if appends.iter().any(|a| a.table == table.name) {
        return Err(bad_table(
            "names no table a named append names: a table takes rows from rules or from appends, never both".into(),
        ));
    }
    let integer_key = table
        .key
        .one()
        .filter(|k| {
            table
                .column(k)
                .is_some_and(|c| c.column_type == ColumnType::Integer)
        })
        .ok_or_else(|| {
            bad_table(
                "names a table keyed by one integer column, since the store assigns it".into(),
            )
        })?;
    if let Some(missing) = FILLED_COLUMNS.iter().find(|name| {
        !table
            .column(name)
            .is_some_and(|c| c.required && c.column_type == ColumnType::Text)
    }) {
        return Err(bad_table(format!(
            "names a table with the required text columns {}, which the agent fills, and {} has no such {missing}",
            FILLED_COLUMNS.join(", "),
            table.name
        )));
    }

    let mut conditions = Vec::new();
    for (m, each) in tables_in(entry, at, "match", false, MATCH_BOUND)?
        .into_iter()
        .enumerate()
    {
        let at = format!("{at}.match.{m}");
        only(each, &at, &["path", "equals"])?;
        let path = required_string(each, &at, "path")?;
        judge_path(&kind, &path, false, &at)?;
        let equals = match each.get("equals") {
            None => {
                return Err(refused(
                    Word::MissingField,
                    join(&at, "equals"),
                    "is required",
                ));
            }
            Some(Toml::String(text)) => Equals::Text(text.clone()),
            Some(Toml::Integer(n)) => Equals::Integer(*n),
            Some(Toml::Boolean(flag)) => Equals::Boolean(*flag),
            Some(_) => {
                return Err(refused(
                    Word::BadValue,
                    join(&at, "equals"),
                    "is a string, an integer or a boolean",
                ));
            }
        };
        conditions.push(Condition { path, equals });
    }

    let mut copies: Vec<Copied> = Vec::new();
    for (m, each) in tables_in(entry, at, "copy", true, COLUMNS_BOUND)?
        .into_iter()
        .enumerate()
    {
        let at = format!("{at}.copy.{m}");
        only(each, &at, &["column", "path"])?;
        let column = required_string(each, &at, "column")?;
        let bad_column = |why: String| Err(refused(Word::BadValue, join(&at, "column"), why));
        if table.column(&column).is_none() {
            return bad_column(format!("names a column of the table {}", table.name));
        }
        if column == integer_key || FILLED_COLUMNS.contains(&column.as_str()) {
            return bad_column(
                "names a column the rule fills: the store assigns the key, and the agent fills event_run, event_sequence and origin".into(),
            );
        }
        if copies.iter().any(|c| c.column == column) {
            return bad_column("names a column an earlier copy of the rule names".into());
        }
        let path = required_string(each, &at, "path")?;
        judge_path(&kind, &path, true, &at)?;
        copies.push(Copied { column, path });
    }

    if let Some(c) = table.columns.iter().find(|c| {
        c.required
            && c.name != integer_key
            && !FILLED_COLUMNS.contains(&c.name.as_str())
            && !copies.iter().any(|copied| copied.column == c.name)
    }) {
        return Err(bad_table(format!(
            "names a table whose every other required column the rule copies into, and {} has no copy",
            c.name
        )));
    }

    Ok(Rule {
        name,
        about,
        kind,
        table: table_name,
        conditions,
        copies,
    })
}

/// **A path of a condition or a copy**: in the election's grammar, and a
/// payload path the tee can carry, or in a copy one of the envelope's five.
fn judge_path(kind: &str, path: &str, copy: bool, at: &str) -> Result<(), Refused> {
    if !is_path(path) {
        return Err(refused(
            Word::BadValue,
            join(at, "path"),
            "is a dotted path with no empty segment",
        ));
    }
    if (copy && ENVELOPE_PATHS.contains(&path)) || carriable(kind, path) {
        return Ok(());
    }
    Err(refused(
        Word::BadValue,
        join(at, "path"),
        format!("names a member the tee can carry, and no {kind} event carries it so"),
    ))
}

/// **What the tee carries for the rules**, the agent's
/// `SchemaFile::carried`: for each kind a rule names, one entry with every
/// payload path its rules' conditions name, then every other its copies
/// name, each in the order the rules first name them.
pub fn carried(rules: &[Rule]) -> Vec<ElectedKind> {
    fn entry<'a>(carried: &'a mut Vec<ElectedKind>, kind: &str) -> &'a mut Vec<String> {
        let at = match carried.iter().position(|e| e.kind == kind) {
            Some(at) => at,
            None => {
                carried.push(ElectedKind {
                    kind: kind.to_owned(),
                    paths: Vec::new(),
                });
                carried.len() - 1
            }
        };
        &mut carried[at].paths
    }
    fn add(paths: &mut Vec<String>, path: &str) {
        if !paths.iter().any(|p| p == path) {
            paths.push(path.to_owned());
        }
    }
    let mut carried = Vec::new();
    for rule in rules {
        let paths = entry(&mut carried, &rule.kind);
        for condition in &rule.conditions {
            add(paths, &condition.path);
        }
    }
    for rule in rules {
        let paths = entry(&mut carried, &rule.kind);
        for copied in &rule.copies {
            if !ENVELOPE_PATHS.contains(&copied.path.as_str()) {
                add(paths, &copied.path);
            }
        }
    }
    carried
}
