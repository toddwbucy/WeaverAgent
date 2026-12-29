//! conforms: web-a-schema-template-is-kept-as-numbered-versions
//!
//! **A schema file written back to its text** (Spec 6.4): the Structure
//! form's save makes the whole file from the edited structure, since the
//! form edits the parts and not the bytes. For every file the parse
//! accepts, the text written here parses to the same parts
//! (`parse(write(parse(f))) == parse(f)`), which the tests below hold.
//!
//! **What a Structure save does not keep**: the original's comments, its
//! spacing, its key order and its string spellings. The file is written in
//! one fixed layout: the file's `about`, each `[[table]]` with its
//! `[[table.column]]` entries and its `[table.search]`, `[election]`, each
//! `[[query]]`, each `[[append]]`, each `[[write]]`, then each `[[rule]]`. A
//! table's `access` is written only where the file states it. No form edits
//! a search index, an `access`, a prepared write or a rule, so what keeps
//! them through a form's save is this writer, and a file holding one is never written without it. A query's
//! `translate-returns` is written only where it is
//! true, so a file that never states it keeps its bytes. The
//! whole-file editor keeps the bytes as written, so a person who wants a
//! comment kept saves from the file.

use std::fmt::Write as _;

use super::access::Write as Prepared;
use super::rule::{Equals, Rule};
use super::search::Search;
use super::{Append, Column, Query, SchemaFile, Table, TableKey};
use crate::declaration::state_election::StateElection;

/// **The file's text**, in the fixed layout above.
pub fn write(file: &SchemaFile) -> String {
    let mut out = String::new();
    if let Some(about) = &file.about {
        let _ = writeln!(out, "about = {}", quoted(about));
    }
    for table in &file.tables {
        table_text(&mut out, table);
    }
    if let Some(election) = &file.election {
        election_text(&mut out, election);
    }
    for query in &file.queries {
        query_text(&mut out, query);
    }
    for append in &file.appends {
        append_text(&mut out, append);
    }
    for prepared in &file.writes {
        prepared_text(&mut out, prepared);
    }
    for rule in &file.rules {
        rule_text(&mut out, rule);
    }
    out
}

/// A blank line between sections, none at the file's start.
fn gap(out: &mut String) {
    if !out.is_empty() {
        out.push('\n');
    }
}

fn table_text(out: &mut String, table: &Table) {
    gap(out);
    out.push_str("[[table]]\n");
    let _ = writeln!(out, "name = {}", quoted(&table.name));
    if let Some(about) = &table.about {
        let _ = writeln!(out, "about = {}", quoted(about));
    }
    let key = match &table.key {
        TableKey::One(name) => quoted(name),
        TableKey::Two([a, b]) => format!("[{}, {}]", quoted(a), quoted(b)),
    };
    let _ = writeln!(out, "key = {key}");
    if let Some(access) = table.access {
        let _ = writeln!(out, "access = {}", quoted(access.as_str()));
    }
    for column in &table.columns {
        column_text(out, column);
    }
    if let Some(search) = &table.search {
        search_text(out, search);
    }
}

/// `[table.search]`, after the table's columns; the tokenizer where the
/// file states it.
fn search_text(out: &mut String, search: &Search) {
    out.push_str("\n[table.search]\n");
    let _ = writeln!(out, "name = {}", quoted(&search.name));
    let columns: Vec<String> = search.columns.iter().map(|c| quoted(c)).collect();
    let _ = writeln!(out, "columns = [{}]", columns.join(", "));
    if let Some(tokenizer) = search.tokenizer {
        let _ = writeln!(out, "tokenizer = {}", quoted(tokenizer.as_str()));
    }
}

fn column_text(out: &mut String, column: &Column) {
    out.push_str("\n[[table.column]]\n");
    let _ = writeln!(out, "name = {}", quoted(&column.name));
    let _ = writeln!(out, "type = {}", quoted(column.column_type.as_str()));
    let _ = writeln!(out, "required = {}", column.required);
    if let Some(about) = &column.about {
        let _ = writeln!(out, "about = {}", quoted(about));
    }
}

fn election_text(out: &mut String, election: &StateElection) {
    gap(out);
    out.push_str("[election]\n");
    let _ = writeln!(out, "all-kinds = {}", election.all_kinds);
    if election.keys.is_empty() {
        out.push_str("keys = []\n");
        return;
    }
    out.push_str("keys = [\n");
    for key in &election.keys {
        let paths: Vec<String> = key.paths.iter().map(|p| quoted(p)).collect();
        let _ = writeln!(
            out,
            "  {{ kind = {}, paths = [{}] }},",
            quoted(&key.kind),
            paths.join(", ")
        );
    }
    out.push_str("]\n");
}

fn prepared_text(out: &mut String, prepared: &Prepared) {
    gap(out);
    out.push_str("[[write]]\n");
    let _ = writeln!(out, "name = {}", quoted(&prepared.name));
    if let Some(about) = &prepared.about {
        let _ = writeln!(out, "about = {}", quoted(about));
    }
    let _ = writeln!(out, "does = {}", quoted(prepared.does.as_str()));
    let _ = writeln!(out, "table = {}", quoted(&prepared.table));
    let takes: Vec<String> = prepared.takes.iter().map(|c| quoted(c)).collect();
    let _ = writeln!(out, "takes = [{}]", takes.join(", "));
}

fn query_text(out: &mut String, query: &Query) {
    gap(out);
    out.push_str("[[query]]\n");
    let _ = writeln!(out, "name = {}", quoted(&query.name));
    if let Some(about) = &query.about {
        let _ = writeln!(out, "about = {}", quoted(about));
    }
    let sql = if query.sql.contains('\n') {
        multi_line(&query.sql)
    } else {
        quoted(&query.sql)
    };
    let _ = writeln!(out, "sql = {sql}");
    if !query.parameters.is_empty() {
        let parameters: Vec<String> = query
            .parameters
            .iter()
            .map(|p| {
                format!(
                    "{{ name = {}, type = {} }}",
                    quoted(&p.name),
                    quoted(p.parameter_type.as_str())
                )
            })
            .collect();
        let _ = writeln!(out, "parameters = [{}]", parameters.join(", "));
    }
    if query.translate_returns {
        out.push_str("translate-returns = true\n");
    }
}

fn append_text(out: &mut String, append: &Append) {
    gap(out);
    out.push_str("[[append]]\n");
    let _ = writeln!(out, "name = {}", quoted(&append.name));
    if let Some(about) = &append.about {
        let _ = writeln!(out, "about = {}", quoted(about));
    }
    let _ = writeln!(out, "table = {}", quoted(&append.table));
    if append.binding.is_empty() {
        out.push_str("binding = []\n");
        return;
    }
    out.push_str("binding = [\n");
    for b in &append.binding {
        let _ = writeln!(
            out,
            "  {{ column = {}, input = {} }},",
            quoted(&b.column),
            quoted(b.input.as_str())
        );
    }
    out.push_str("]\n");
}

fn rule_text(out: &mut String, rule: &Rule) {
    gap(out);
    out.push_str("[[rule]]\n");
    let _ = writeln!(out, "name = {}", quoted(&rule.name));
    if let Some(about) = &rule.about {
        let _ = writeln!(out, "about = {}", quoted(about));
    }
    let _ = writeln!(out, "kind = {}", quoted(&rule.kind));
    let _ = writeln!(out, "table = {}", quoted(&rule.table));
    if !rule.conditions.is_empty() {
        out.push_str("match = [\n");
        for c in &rule.conditions {
            let equals = match &c.equals {
                Equals::Text(text) => quoted(text),
                Equals::Integer(n) => n.to_string(),
                Equals::Boolean(flag) => flag.to_string(),
            };
            let _ = writeln!(
                out,
                "  {{ path = {}, equals = {equals} }},",
                quoted(&c.path)
            );
        }
        out.push_str("]\n");
    }
    if rule.copies.is_empty() {
        out.push_str("copy = []\n");
        return;
    }
    out.push_str("copy = [\n");
    for c in &rule.copies {
        let _ = writeln!(
            out,
            "  {{ column = {}, path = {} }},",
            quoted(&c.column),
            quoted(&c.path)
        );
    }
    out.push_str("]\n");
}

/// One character as a basic string's escape, where it needs one.
fn escape(out: &mut String, c: char, multi: bool) {
    match c {
        '"' => out.push_str("\\\""),
        '\\' => out.push_str("\\\\"),
        '\n' if multi => out.push('\n'),
        '\t' if multi => out.push('\t'),
        '\n' => out.push_str("\\n"),
        '\t' => out.push_str("\\t"),
        '\r' => out.push_str("\\r"),
        '\u{8}' => out.push_str("\\b"),
        '\u{c}' => out.push_str("\\f"),
        c if c.is_control() => {
            let _ = write!(out, "\\u{:04X}", c as u32);
        }
        c => out.push(c),
    }
}

/// **A basic string**, every quote, backslash and control character
/// escaped, so any text the parse read is spelled back exactly.
pub fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        escape(&mut out, c, false);
    }
    out.push('"');
    out
}

/// **A multi-line basic string** for a statement of several lines, its
/// lines kept as lines: the line break after the opening delimiter is the
/// grammar's to trim, every quote is escaped, so no run of three closes it
/// early, and a carriage return is escaped, so a line ending reads back as
/// it was.
fn multi_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    out.push_str("\"\"\"\n");
    for c in text.chars() {
        escape(&mut out, c, true);
    }
    out.push_str("\"\"\"");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema_file::{TEMPLATE_1, parse};

    /// The parse of `text`, written and parsed again, equals the first.
    fn round_trip(text: &str) {
        let first = parse(text.as_bytes()).expect("the source parses");
        let written = write(&first);
        let again = parse(written.as_bytes())
            .unwrap_or_else(|r| panic!("the written file parses: {r}\n{written}"));
        assert_eq!(again, first, "{written}");
        // Written twice, the same bytes: the layout is fixed.
        assert_eq!(write(&again), written);
    }

    #[test]
    fn template_1_round_trips() {
        round_trip(TEMPLATE_1);
    }

    /// Several tables, queries with parameters and without, a statement of
    /// several lines, an election naming kinds, and strings needing escapes.
    #[test]
    fn a_file_of_several_parts_round_trips() {
        let text = r#"# A comment the Structure save does not keep.
about = "Nodes, \"edges\" and a tab:	here."

[[table]]
name = "node"
about = "One node."
key = "id"

[[table.column]]
name = "id"
type = "integer"
required = true

[[table.column]]
name = "label"
type = "text"
required = false
about = 'A literal string with a \ backslash.'

[[table]]
name = "edge"
key = "pair"

[[table.column]]
name = "pair"
type = "text"
required = true

[[table.column]]
name = "weight"
type = "json"
required = false

[[table.column]]
name = "live"
type = "boolean"
required = true

[election]
all-kinds = false
keys = [
  { kind = "message.user", paths = ["content", "a.b"] },
  { kind = "message.assistant", paths = [] },
]

[[query]]
name = "node_by_id"
about = "One node."
sql = "SELECT label FROM node WHERE id = :id"
parameters = [{ name = "id", type = "integer" }]

[[query]]
name = "edges"
sql = """
SELECT pair, weight
FROM edge
WHERE live = :live AND pair <> :pair"""
parameters = [{ name = "live", type = "boolean" }, { name = "pair", type = "text" }]

[[query]]
name = "every_node"
sql = "SELECT id FROM node"
"#;
        round_trip(text);
    }

    /// A file of no parts but an empty election, and one of nothing.
    #[test]
    fn the_smallest_files_round_trip() {
        round_trip("[election]\nall-kinds = true\nkeys = []\n");
        round_trip("");
    }

    /// A statement whose lines end in a carriage return and line feed, and
    /// one ending in a quote, read back exactly.
    #[test]
    fn a_statement_of_awkward_lines_round_trips() {
        let first = parse(
            b"[[table]]\nname = \"t\"\nkey = \"k\"\n[[table.column]]\nname = \"k\"\ntype = \"text\"\nrequired = true\n[[query]]\nname = \"q\"\nsql = \"SELECT k\\r\\nFROM t WHERE k = '\\\"\\\"\\\"'\\n\"\n",
        )
        .expect("parses");
        let again = parse(write(&first).as_bytes()).expect("the written file parses");
        assert_eq!(again, first);
    }
}
