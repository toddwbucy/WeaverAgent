//! conforms: web-a-schema-file-is-the-agents-grammar-as-read
//!
//! A table's `access` and the prepared writes, against the agent's grammar
//! as read. The files and the cases are those of WeaverAgent's own tests of
//! its parse (`config/schema/tests/access.rs` at
//! [`super::SCHEMA_FILE_READ_AT`]): each refusal is one change in a file that
//! parses, so a case fails where its rule is removed.

use super::access::{Access, Does, FILLED, WRITES_BOUND};
use super::*;

/// `kept` holds an integer key, `held` a key of two text columns, each with
/// the three columns the agent fills.
fn file(kept: &str, held: &str, more: &str) -> String {
    let column = |name: &str, kind: &str, required: bool| {
        format!("[[table.column]]\nname = \"{name}\"\ntype = \"{kind}\"\nrequired = {required}\n")
    };
    let filled: String = FILLED.iter().map(|c| column(c, "text", true)).collect();
    let mark = |word: &str| match word {
        "" => String::new(),
        word => format!("access = \"{word}\"\n"),
    };
    let kept = format!(
        "[[table]]\nname = \"kept\"\nkey = \"id\"\n{}{}{}{filled}",
        mark(kept),
        column("id", "integer", true),
        column("body", "text", true),
    );
    let held = format!(
        "[[table]]\nname = \"held\"\nkey = [\"place\", \"name\"]\n{}{}{}{}{}{}{filled}",
        mark(held),
        column("place", "text", true),
        column("name", "text", true),
        column("amount", "integer", false),
        column("value", "text", false),
        column("facts", "json", false),
    );
    format!("{kept}\n{held}\n{more}")
}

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

fn write(does: &str, table: &str, takes: &str) -> String {
    format!("[[write]]\nname = \"w\"\ndoes = \"{does}\"\ntable = \"{table}\"\ntakes = [{takes}]\n")
}

fn parses(source: &str) -> SchemaFile {
    parse(source.as_bytes()).unwrap_or_else(|e| panic!("{e}: {source}"))
}

fn bad(source: &str, field: &str) {
    let refused = parse(source.as_bytes()).expect_err(source);
    assert_eq!(
        (refused.word, refused.field.as_str()),
        (Word::BadValue, field),
        "{source}"
    );
}

/// **A table states its `access` or is read only**: the four words, and
/// `adds` where the file lays an append for an unmarked table. A stored
/// version, saved before the word was one, is read so.
///
/// Perturbation (measured 2026-12-29): read an unmarked table as `read`
/// whatever the file lays for it, and the append's file is refused.
#[test]
fn a_table_states_its_access_or_is_read_only() {
    for (word, access) in [
        ("open", Access::Open),
        ("adds", Access::Adds),
        ("read", Access::Read),
        ("hidden", Access::Hidden),
        ("", Access::Read),
    ] {
        assert_eq!(parses(&file(word, "", "")).access("kept"), access, "{word}");
    }
    let laid = parse_saved(file("", "", APPEND).as_bytes()).unwrap();
    assert_eq!(laid.access("kept"), Access::Adds);
    assert_eq!(laid.access("held"), Access::Read);
    assert_eq!(laid.access("no_such"), Access::Hidden);
    for word in ["Open", "none", "write"] {
        bad(&file(word, "", ""), "table.0.access");
    }
    let marked = file("open", "", "").replace("access = \"open\"", "access = true");
    bad(&marked, "table.0.access");
}

/// **An append, a rule and each write stay inside their table's `access`**,
/// and a write gives an unmarked table none.
///
/// Perturbations (measured 2026-12-29): drop the append's check, the rule's
/// or the write's from `access::judge`, and that case's file parses.
#[test]
fn what_lands_in_a_table_stays_inside_its_access() {
    use crate::examples::RULE;
    let ruled = |word: &str| {
        let marked = format!("name = \"seen\"\naccess = \"{word}\"");
        let text = RULE.replacen("name = \"seen\"", &marked, 1);
        assert_ne!(text, RULE);
        text
    };
    let place = parses(RULE).tables.iter().position(|t| t.name == "seen");
    assert!(place.is_some());
    for word in ["open", "adds"] {
        parses(&file(word, "", APPEND));
        parses(&ruled(word));
    }
    for word in ["read", "hidden"] {
        bad(&file(word, "", APPEND), "append.0.table");
        bad(&ruled(word), "rule.0.table");
    }
    for (does, takes) in [
        ("add", r#""place", "name""#),
        ("change", r#""place", "name", "amount""#),
        ("remove", r#""place", "name""#),
    ] {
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

/// **What each write takes**: the whole key for a change and a remove, the
/// key and every required column for an add, but a key the store assigns;
/// text and integer columns alone, each once, none the agent fills.
///
/// Perturbations (measured 2026-12-29): drop, one at a time, the check of a
/// column's type, of one taken twice, of one the agent fills, or
/// `access::misfit`, and that case's file parses.
#[test]
fn a_write_takes_what_its_action_needs() {
    let refuses = |does: &str, table: &str, takes: &str, field: &str| {
        bad(&file("open", "open", &write(does, table, takes)), field);
    };
    for (does, table, takes) in [
        ("add", "kept", r#""body""#),
        ("remove", "kept", r#""id""#),
        ("change", "kept", r#""id", "body""#),
    ] {
        let laid = parses(&file("open", "open", &write(does, table, takes)));
        assert_eq!(laid.writes[0].does, Does::parse(does).unwrap());
        assert!(laid.written(table) && laid.takes_rows(table) && !laid.takes_rows("held"));
    }
    let place_name = r#""place", "name""#;
    let place_name_amount = r#""place", "name", "amount""#;
    for (does, table, takes, field) in [
        ("add", "kept", r#""id", "body""#, "write.0.takes"),
        ("add", "kept", "", "write.0.takes"),
        ("add", "held", r#""place""#, "write.0.takes"),
        (
            "change",
            "held",
            r#""place", "amount", "value""#,
            "write.0.takes",
        ),
        ("change", "held", place_name, "write.0.takes"),
        ("remove", "held", r#""place""#, "write.0.takes"),
        ("remove", "held", place_name_amount, "write.0.takes"),
        ("change", "kept", r#""id", "id""#, "write.0.takes.1"),
        ("change", "kept", r#""id", "nothing""#, "write.0.takes.1"),
        ("change", "kept", r#""id", 3"#, "write.0.takes.1"),
        (
            "change",
            "held",
            r#""place", "name", "facts""#,
            "write.0.takes.2",
        ),
        ("empty", "held", place_name, "write.0.does"),
        ("remove", "no_such", r#""id""#, "write.0.table"),
    ] {
        refuses(does, table, takes, field);
    }
    for filled in FILLED {
        refuses(
            "change",
            "kept",
            &format!(r#""id", "{filled}""#),
            "write.0.takes.1",
        );
    }
    let bare = file("open", "open", &write("remove", "kept", r#""id""#));
    let missing = parse(bare.replace("takes = [\"id\"]\n", "").as_bytes()).unwrap_err();
    assert_eq!(
        (missing.word, missing.field.as_str()),
        (Word::MissingField, "write.0.takes")
    );
}

/// **A write's table carries the three columns the agent fills**, each a
/// required text column, and no search index.
#[test]
fn a_writes_table_carries_the_filled_columns() {
    let laid = file("open", "read", &write("remove", "kept", r#""id""#));
    for filled in FILLED {
        let column = format!("name = \"{filled}\"\ntype = \"text\"\nrequired = true");
        let loose = column.replace("true", "false");
        bad(&laid.replacen(&column, &loose, 1), "write.0.table");
    }
    let search = "[table.search]\nname = \"kept_search\"\ncolumns = [\"body\"]\n";
    let held = "\n[[table]]\nname = \"held\"";
    bad(
        &laid.replacen(held, &format!("{search}{held}"), 1),
        "write.0.table",
    );
}

/// **A write's name is apart from every query's, append's and rule's**, at
/// most 32 are laid, and a rule's table takes none.
///
/// Perturbation (measured 2026-12-29): leave the writes out of the names a
/// rule is judged against, and the rule named as a write parses.
#[test]
fn write_names_are_unique_and_the_writes_are_bounded() {
    use crate::examples::RULE;
    let named =
        |name: &str| write("add", "kept", r#""body""#).replace("\"w\"", &format!("\"{name}\""));
    bad(
        &file("open", "", &format!("{APPEND}{}", named("keep_it"))),
        "write.0.name",
    );
    let twice = format!("{}{}", named("one"), named("one"));
    bad(&file("open", "", &twice), "write.1.name");
    let query = "[[query]]\nname = \"asked\"\nsql = \"SELECT 1\"\n";
    bad(
        &file("open", "", &format!("{query}{}", named("asked"))),
        "write.0.name",
    );
    let ruled = format!("{RULE}\n{}", file("open", "", &named("chat_turns")));
    bad(&ruled, "rule.0.name");

    let many = |n: usize| -> String { (0..n).map(|n| named(&format!("w{n}"))).collect() };
    parses(&file("open", "", &many(WRITES_BOUND)));
    bad(&file("open", "", &many(WRITES_BOUND + 1)), "write");
}

/// **A rule's table takes no write**, and a fixed table is `read` or
/// `hidden` and none a running agent writes.
///
/// Perturbations (measured 2026-12-29): drop either check from
/// `access::judge`, and that case's file parses.
#[test]
fn a_rules_table_and_a_fixed_one_take_no_write() {
    let both = r#"
[[rule]]
name = "each_turn"
kind = "turn.started"
table = "caught"
copy = []

[[write]]
name = "w"
does = "remove"
table = "caught"
takes = ["id"]
"#;
    let column = |name: &str, kind: &str| {
        format!("[[table.column]]\nname = \"{name}\"\ntype = \"{kind}\"\nrequired = true\n")
    };
    let mut caught = "[[table]]\nname = \"caught\"\nkey = \"id\"\naccess = \"open\"\n".to_owned();
    caught.push_str(&column("id", "integer"));
    for name in ["event_run", "event_sequence", "turn", "at", "origin"] {
        caught.push_str(&column(name, "text"));
    }
    let copied = both.replace(
        "copy = []",
        "copy = [{ column = \"turn\", path = \"turn\" }, { column = \"at\", path = \"at\" }]",
    );
    let (rule, _) = copied.split_once("\n[[write]]").unwrap();
    parses(&format!("{caught}{rule}"));
    bad(&format!("{caught}{copied}"), "rule.0.table");

    let routes = |word: &str| {
        let mut table = fixed::shape("routes").unwrap().table();
        table.access = Access::parse(word);
        write::write(&SchemaFile {
            tables: vec![table],
            ..parses("")
        })
    };
    assert_eq!(parses(&routes("")).access("routes"), Access::Read);
    assert_eq!(parses(&routes("hidden")).access("routes"), Access::Hidden);
    for word in ["open", "adds"] {
        bad(&routes(word), "table.0.access");
    }
    let laid = format!(
        "{}\n{}",
        routes(""),
        write("remove", "routes", r#""position""#)
    );
    bad(&laid, "write.0.table");
}

/// **Both are written back whole**, so every form's save keeps them.
///
/// Perturbation (measured 2026-12-29): leave the `access` or the writes out
/// of `write::write`, and the file read again differs.
#[test]
fn the_marks_and_the_writes_are_written_back() {
    let more = format!(
        "{APPEND}{}",
        write("change", "held", r#""place", "name", "value""#)
            .replace("does", "about = \"Another \\\"value\\\".\"\ndoes")
    );
    let read = parses(&file("open", "open", &more));
    assert_eq!(read.writes[0].about.as_deref(), Some("Another \"value\"."));
    assert_eq!(parses(&write::write(&read)), read);
    let unmarked = write::write(&parses(&file("", "", APPEND)));
    assert!(!unmarked.contains("access") && !unmarked.contains("[[write]]"));
}
