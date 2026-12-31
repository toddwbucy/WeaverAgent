//! **A trace filter rule's parse**, per `weaver-types-Spec` section 2.1 and
//! `state-management-spec-16` TF-RULE: the rule's kind, its conditions, its
//! table's shape and its copies, each refusal `BadValue` naming its place.
//! What needs an engine, the proof of the one `INSERT`, is the state member's
//! at open (`weaver-state-Spec` section 3).

use std::collections::HashSet;

use toml::{Table, Value};

use super::parse::{about, bad, only, place, required, string, tables, unique_name};
use super::{
    ColumnType, DeclaredTable, NamedAppend, RULE_ENVELOPE_PATHS, RULE_MATCH_BOUND, RuleCondition,
    RuleCopy, RuleValue, SCHEMA_COLUMN_BOUND, TRACE_KINDS, TableKey, TraceRule, fixed_table,
    is_identifier,
};
use crate::config::ConfigError;

/// **The kinds a rule never names** (TF-RULE and TF-WRITE): `save_point`,
/// `admin.act` and `tool.files`, which the tee never carries, and the six that are themselves
/// state's records, `state.filtered` among them, so no rule records its own
/// outcomes.
const RULE_REFUSED_KINDS: [&str; 9] = [
    "save_point",
    "admin.act",
    "tool.files",
    "state.write",
    "state.append",
    "state.clear",
    "state.filtered",
    "state.change",
    "state.remove",
];

/// **The three columns the state member fills in a rule's table**, each a
/// required `text` column no rule copies (TF-ROW).
const RULE_FILLED_COLUMNS: [&str; 3] = ["event_run", "event_sequence", "origin"];

/// **The election's dotted path grammar**: not empty, and no empty segment.
fn path_admitted(path: &str) -> bool {
    !path.is_empty() && path.split('.').all(|segment| !segment.is_empty())
}

/// **A payload path only where the tee can carry it** (TF-RULE): no election
/// carries a member of a `turn.path` or a `match` payload, so a rule on either
/// names none, and a turnless `message.system` crosses as its top-level
/// members, so a rule on it names no dotted one. **No kind's payload holds a
/// member `envelope`**, so a path under it that is none of the five a copy
/// takes would match nothing, ever, with nothing on the record.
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

/// **One `[[rule]]`**, judged against the file's declared tables and its
/// named appends: a table takes rows from rules or from appends, never both.
pub(super) fn trace_rule(
    at: &str,
    entry: &Table,
    seen: &mut HashSet<String>,
    declared: &[DeclaredTable],
    appends: &[NamedAppend],
) -> Result<TraceRule, ConfigError> {
    only(
        entry,
        at,
        &["name", "about", "kind", "table", "match", "copy"],
    )?;
    let name = unique_name(entry, at, seen, is_identifier)?;
    let about = about(entry, at)?;

    // The kind: one of the trace's vocabulary, and none of the refused.
    let kind = string(entry, at, "kind")?;
    if !TRACE_KINDS.contains(&kind) || RULE_REFUSED_KINDS.contains(&kind) {
        return Err(bad(place(at, "kind")));
    }

    // The table: declared, not one of the nine, no append's, with no search
    // index, whose writes the member's proof of a rule does not admit, keyed by
    // one integer column the store assigns, and carrying the three required
    // text columns the member fills.
    let table_name = string(entry, at, "table")?;
    let Some(table) = declared.iter().find(|table| {
        table.name == table_name
            && fixed_table(&table.name).is_none()
            && table.search.is_none()
            && !appends.iter().any(|append| append.table == table.name)
    }) else {
        return Err(bad(place(at, "table")));
    };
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
    let filled = RULE_FILLED_COLUMNS.iter().all(|filled| {
        table
            .column
            .iter()
            .any(|c| c.name == *filled && c.required && c.column_type == ColumnType::Text)
    });
    if !filled {
        return Err(bad(place(at, "table")));
    }

    let mut conditions = Vec::new();
    for (m, each) in tables(entry, at, "match", true, 0, RULE_MATCH_BOUND)?
        .into_iter()
        .enumerate()
    {
        let at = format!("{at}.match.{m}");
        only(each, &at, &["path", "equals"])?;
        let path = string(each, &at, "path")?;
        if !path_admitted(path) || !carriable(kind, path) {
            return Err(bad(place(&at, "path")));
        }
        let equals = match required(each, &at, "equals")? {
            Value::String(text) => RuleValue::Text(text.clone()),
            Value::Integer(integer) => RuleValue::Integer(*integer),
            Value::Boolean(flag) => RuleValue::Boolean(*flag),
            _ => return Err(bad(place(&at, "equals"))),
        };
        conditions.push(RuleCondition {
            path: path.to_string(),
            equals,
        });
    }

    let mut copied = HashSet::new();
    let mut copy = Vec::new();
    for (m, each) in tables(entry, at, "copy", false, 0, SCHEMA_COLUMN_BOUND)?
        .into_iter()
        .enumerate()
    {
        let at = format!("{at}.copy.{m}");
        only(each, &at, &["column", "path"])?;
        // A column of the table, copied once: never the key, which the store
        // assigns, and never one of the three the member fills.
        let column = string(each, &at, "column")?;
        let copyable = table.column.iter().any(|c| c.name == column)
            && column != key
            && !RULE_FILLED_COLUMNS.contains(&column);
        if !copyable || !copied.insert(column.to_string()) {
            return Err(bad(place(&at, "column")));
        }
        // One of the envelope's five, or a payload path the tee can carry.
        let path = string(each, &at, "path")?;
        let payload = !RULE_ENVELOPE_PATHS.contains(&path);
        if !path_admitted(path) || (payload && !carriable(kind, path)) {
            return Err(bad(place(&at, "path")));
        }
        copy.push(RuleCopy {
            column: column.to_string(),
            path: path.to_string(),
        });
    }

    // Every other required column has a copy, so no row can fail for a column
    // the rule leaves empty unless its member is absent from the event.
    let covered = table
        .column
        .iter()
        .filter(|c| c.required && &c.name != key && !RULE_FILLED_COLUMNS.contains(&c.name.as_str()))
        .all(|c| copied.contains(&c.name));
    if !covered {
        return Err(bad(place(at, "table")));
    }

    Ok(TraceRule {
        name,
        about,
        kind: kind.to_string(),
        table: table_name.to_string(),
        conditions,
        copy,
    })
}

#[cfg(test)]
mod tests;
