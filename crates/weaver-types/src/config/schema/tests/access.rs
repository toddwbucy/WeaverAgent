//! A table's `access` and the prepared writes at the parse
//! (`weaver-types-Spec` section 2.1). Each refusal is one change in a file
//! that parses, so a test fails where its rule is removed.

use super::*;

const NINE: &str = include_str!("../../../../tests/fixtures/schema-nine-tables.toml");

/// `kept` holds an integer key, `held` a key of two text columns, each with
/// the three columns the harness fills. `MARK` stands where a mark goes.
const FILE: &str = r#"
[[table]]
name = "kept"
key = "id"
KEPT
column = [
  { name = "id", type = "integer", required = true },
  { name = "body", type = "text", required = true },
  { name = "turn", type = "text", required = true },
  { name = "at", type = "text", required = true },
  { name = "origin", type = "text", required = true },
]

[[table]]
name = "held"
key = ["place", "name"]
HELD
column = [
  { name = "place", type = "text", required = true },
  { name = "name", type = "text", required = true },
  { name = "amount", type = "integer", required = false },
  { name = "value", type = "text", required = false },
  { name = "facts", type = "json", required = false },
  { name = "turn", type = "text", required = true },
  { name = "at", type = "text", required = true },
  { name = "origin", type = "text", required = true },
]
"#;

const APPEND: &str = r#"
[[append]]
name = "keep_it"
table = "kept"
binding = [
  { column = "body", input = "received" },
  { column = "turn", input = "turn" },
  { column = "at", input = "time" },
  { column = "origin", input = "origin" },
]
"#;

fn mark(word: &str) -> String {
    if word.is_empty() {
        String::new()
    } else {
        format!("access = \"{word}\"")
    }
}

fn file(kept: &str, held: &str, more: &str) -> String {
    format!(
        "{}\n{more}",
        FILE.replace("KEPT", &mark(kept))
            .replace("HELD", &mark(held))
    )
}

fn write(does: &str, table: &str, takes: &str) -> String {
    format!("[[write]]\nname = \"w\"\ndoes = \"{does}\"\ntable = \"{table}\"\ntakes = [{takes}]\n")
}

fn parses(source: &str) -> SchemaFile {
    parse_schema(source.as_bytes()).unwrap_or_else(|e| panic!("{e:?}: {source}"))
}

/// The four words, and what a table that states none is: read only, and
/// `adds` where the same file lays an append for it. A name no table has is
/// hidden, so nothing reads or writes past a typing error.
#[test]
fn a_table_states_its_access_or_is_read_only() {
    for (word, access) in [
        ("open", TableAccess::Open),
        ("adds", TableAccess::Adds),
        ("read", TableAccess::Read),
        ("hidden", TableAccess::Hidden),
        ("", TableAccess::Read),
    ] {
        assert_eq!(parses(&file(word, "", "")).access("kept"), access, "{word}");
    }
    let laid = parses(&file("", "", APPEND));
    assert_eq!(laid.access("kept"), TableAccess::Adds);
    assert_eq!(laid.access("held"), TableAccess::Read);
    assert_eq!(laid.access("no_such"), TableAccess::Hidden);
    for word in ["Open", "none", "write"] {
        bad(&file(word, "", ""), "table.0.access");
    }
    bad(
        &FILE.replace("KEPT", "access = true").replace("HELD", ""),
        "table.0.access",
    );
}

/// A file that states no `access` and no write is carried as it was, so a
/// member built before them reads it.
#[test]
fn a_file_without_the_two_members_is_carried_without_them() {
    let carried = serde_json::to_string(&parses(&file("", "", APPEND))).expect("carried");
    assert!(!carried.contains("access") && !carried.contains("\"write\""));
    let marked = parses(&file("open", "hidden", APPEND));
    let carried = serde_json::to_string(&marked).expect("carried");
    let read: SchemaFile = serde_json::from_str(&carried).expect("read");
    assert_eq!(read, marked);
}

/// An append needs `open`, `adds` or no mark.
#[test]
fn an_append_stays_inside_its_tables_access() {
    for word in ["open", "adds", ""] {
        parses(&file(word, "", APPEND));
    }
    for word in ["read", "hidden"] {
        bad(&file(word, "", APPEND), "append.0.table");
    }
}

/// An add needs `open` or `adds`, a change and a remove need `open`, and a
/// write never gives an unmarked table its mark.
#[test]
fn a_write_stays_inside_its_tables_access() {
    let writes = [
        ("add", r#""place", "name""#),
        ("change", r#""place", "name", "amount""#),
        ("remove", r#""place", "name""#),
    ];
    for (does, takes) in writes {
        let laid = write(does, "held", takes);
        parses(&file("", "open", &laid));
        if does == "add" {
            parses(&file("", "adds", &laid));
        } else {
            bad(&file("", "adds", &laid), "write.0.table");
        }
        for word in ["read", "hidden", ""] {
            bad(&file("", word, &laid), "write.0.table");
        }
    }
}

/// What each write takes: the whole key for a change and a remove, the key and
/// the required columns for an add, none the harness fills or the store
/// assigns, and only `text` and `integer` columns, each once.
#[test]
fn a_write_takes_what_its_action_needs() {
    let refuses = |does: &str, table: &str, takes: &str, field: &str| {
        bad(&file("open", "open", &write(does, table, takes)), field);
    };
    parses(&file("open", "open", &write("add", "kept", r#""body""#)));
    parses(&file("open", "open", &write("remove", "kept", r#""id""#)));
    let change = r#""id", "body""#;
    parses(&file("open", "open", &write("change", "kept", change)));

    refuses("add", "kept", r#""id", "body""#, "write.0.takes");
    refuses("add", "kept", "", "write.0.takes");
    refuses("add", "held", r#""place""#, "write.0.takes");
    let part = r#""place", "amount", "value""#;
    refuses("change", "held", part, "write.0.takes");
    refuses("change", "held", r#""place", "name""#, "write.0.takes");
    refuses("remove", "held", r#""place""#, "write.0.takes");
    let whole = r#""place", "name", "amount""#;
    refuses("remove", "held", whole, "write.0.takes");
    refuses("change", "kept", r#""id", "id""#, "write.0.takes.1");
    refuses("change", "kept", r#""id", "nothing""#, "write.0.takes.1");
    for filled in WRITE_FILLED_COLUMNS {
        let takes = format!(r#""id", "{filled}""#);
        refuses("change", "kept", &takes, "write.0.takes.1");
    }
    let json = r#""place", "name", "facts""#;
    refuses("change", "held", json, "write.0.takes.2");
    refuses("empty", "held", r#""place", "name""#, "write.0.does");
    refuses("remove", "no_such", r#""id""#, "write.0.table");
}

/// A write's table carries the three columns the harness fills, each required.
#[test]
fn a_writes_table_carries_the_filled_columns() {
    for filled in WRITE_FILLED_COLUMNS {
        let laid = file("open", "read", &write("remove", "kept", r#""id""#));
        let column = format!("{{ name = \"{filled}\", type = \"text\", required = true }}");
        let loose = column.replace("true", "false");
        bad(&laid.replacen(&column, &loose, 1), "write.0.table");
    }
}

/// Write names stand among the query, append and rule names, and at most 32
/// writes are laid.
#[test]
fn write_names_are_unique_and_the_writes_are_bounded() {
    let twice = write("add", "kept", r#""body""#).replace("\"w\"", "\"keep_it\"");
    bad(
        &file("open", "", &format!("{APPEND}{twice}")),
        "write.0.name",
    );
    let many = |n: usize| -> String {
        (0..n)
            .map(|n| write("remove", "kept", r#""id""#).replace("\"w\"", &format!("\"w{n}\"")))
            .collect()
    };
    parses(&file("open", "", &many(SCHEMA_WRITE_BOUND)));
    bad(&file("open", "", &many(SCHEMA_WRITE_BOUND + 1)), "write");
}

/// A fixed table is `read` or `hidden` and nothing a running agent writes.
#[test]
fn a_fixed_table_is_read_or_hidden() {
    let marked = |word: &str| {
        NINE.replacen(
            "name = \"routes\"\n",
            &format!("name = \"routes\"\naccess = \"{word}\"\n"),
            1,
        )
    };
    let place = parses(NINE)
        .table
        .iter()
        .position(|t| t.name == "routes")
        .expect("routes stands");
    assert_eq!(
        parses(&marked("hidden")).access("routes"),
        TableAccess::Hidden
    );
    assert_eq!(parses(&marked("read")).access("routes"), TableAccess::Read);
    for word in ["open", "adds"] {
        bad(&marked(word), &format!("table.{place}.access"));
    }
    let laid = format!("{NINE}\n{}", write("remove", "routes", r#""position""#));
    bad(&laid, "write.0.table");
}
