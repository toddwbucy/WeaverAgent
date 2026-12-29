//! A loop's change of a declared table's row: the `prepare` ask, the landing
//! of the three kinds, and the numbers of removed rows (`weaver-state-Spec`
//! sections 3 and 4).

use super::*;
use crate::store::{Election, FillInput, PrepareAnswer};
use weaver_types::write_grammar::{Strict, WRITTEN_BOUND, parse_strict};

const TABLES: &str = r#"
[election]
all-kinds = false
keys = []

[[table]]
name = "notes"
key = "id"
access = "open"
column = [
  { name = "id", type = "integer", required = true },
  { name = "note", type = "text", required = true },
  { name = "amount", type = "integer", required = false },
  { name = "extra", type = "json", required = false },
  { name = "kept", type = "boolean", required = false },
  { name = "turn", type = "text", required = true },
  { name = "at", type = "text", required = true },
  { name = "origin", type = "text", required = true },
]

[[table]]
name = "working"
key = ["place", "name"]
access = "open"
column = [
  { name = "place", type = "text", required = true },
  { name = "name", type = "text", required = true },
  { name = "amount", type = "integer", required = false },
  { name = "turn", type = "text", required = true },
  { name = "at", type = "text", required = true },
  { name = "origin", type = "text", required = true },
]

[[write]]
name = "add_note"
does = "add"
table = "notes"
takes = ["note", "amount"]

[[write]]
name = "change_note"
does = "change"
table = "notes"
takes = ["id", "note", "amount"]

[[write]]
name = "remove_note"
does = "remove"
table = "notes"
takes = ["id"]

[[write]]
name = "add_working"
does = "add"
table = "working"
takes = ["place", "name", "amount"]

[[write]]
name = "change_working"
does = "change"
table = "working"
takes = ["place", "name", "amount"]

[[write]]
name = "remove_working"
does = "remove"
table = "working"
takes = ["place", "name"]

[[query]]
name = "notes_all"
sql = "SELECT id, note, origin FROM notes ORDER BY id"
"#;

/// The turn and the time as every record here holds them.
const FILLED: &str = r#""turn":"r/t","at":"T","#;

fn store() -> Sqlite {
    let schema = weaver_types::parse_schema(TABLES.as_bytes()).expect("the schema parses");
    let mut store = Sqlite::stand().expect("stands");
    store.stand_schema(&schema).expect("the schema stands");
    store
}

fn object(spelled: &str) -> Vec<(String, Strict)> {
    match parse_strict(spelled.as_bytes()).expect("parses") {
        Strict::Object(members) => members,
        other => panic!("no object: {other:?}"),
    }
}

fn asked(store: &Sqlite, name: &str, values: &str) -> PrepareAnswer {
    store
        .prepare(name, &object(values))
        .expect("the store answers")
}

fn refusal(store: &Sqlite, name: &str, values: &str) -> &'static str {
    match asked(store, name, values) {
        PrepareAnswer::Refused(reason) => reason,
        other => panic!("{name} {values}: {other:?}"),
    }
}

/// The `before` a prepare hands back.
fn before(store: &Sqlite, name: &str, values: &str) -> String {
    match asked(store, name, values) {
        PrepareAnswer::Prepared(prepared) => prepared.before.expect("a row stands"),
        other => panic!("{name} {values}: {other:?}"),
    }
}

/// A record's distillate. Its values name the origin alone, and the turn and
/// the time stand before it as the harness fills them.
fn record(
    sequence: i64,
    kind: &str,
    table: &str,
    name: &str,
    values: &str,
    before: Option<&str>,
) -> Distillate {
    let naming = if kind == "state.append" {
        "append"
    } else {
        "write"
    };
    let mut pairs = vec![
        ("table".into(), format!("\"{table}\"")),
        (naming.into(), format!("\"{name}\"")),
        (
            "values".into(),
            values.replace(r#""origin""#, &format!(r#"{FILLED}"origin""#)),
        ),
    ];
    pairs.extend(before.map(|row| ("before".into(), row.into())));
    Distillate {
        carried: Vec::new(),
        elided: Vec::new(),
        past_carrying: false,
        session: "s".into(),
        run: "r".into(),
        turn: Some("t".into()),
        kind: kind.into(),
        sequence,
        pairs,
    }
}

fn add(sequence: i64, note: &str, origin: &str) -> Distillate {
    let values = format!(r#"{{"note":"{note}","origin":"{origin}"}}"#);
    record(sequence, "state.append", "notes", "add_note", &values, None)
}

/// Prepare and remove the note `id`, as the harness does.
fn remove(store: &mut Sqlite, sequence: i64, id: i64) {
    let values = format!(r#"{{"id":{id}}}"#);
    let row = before(store, "remove_note", &values);
    store
        .land(&record(
            sequence,
            "state.remove",
            "notes",
            "remove_note",
            &values,
            Some(&row),
        ))
        .expect("removes");
}

/// Every note, by its number and its words.
fn notes(store: &Sqlite) -> Vec<(i64, String)> {
    let mut statement = store
        .connection
        .prepare("SELECT id, note FROM notes ORDER BY id")
        .unwrap();
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
    rows.unwrap().collect::<Result<_, _>>().unwrap()
}

fn events(store: &Sqlite) -> i64 {
    store
        .connection
        .query_row("SELECT count(*) FROM event", [], |row| row.get(0))
        .unwrap()
}

fn refused_landing(store: &mut Sqlite, record: &Distillate) {
    let (held, rows) = (events(store), notes(store));
    let landed = store.land(record);
    assert!(
        matches!(landed, Err(CustodyFault::LandingRefused(_))),
        "{record:?}: {landed:?}"
    );
    assert_eq!((events(store), notes(store)), (held, rows), "{record:?}");
}

/// **A prepare says what the change would do and changes nothing**: the
/// columns the harness fills, and the whole old row, every column in the
/// table's order, an empty one `null`, a `boolean` `true` or `false` and a
/// `json` column's text a string.
///
/// Perturbations: spell a `boolean` as its integer; leave an empty column out;
/// each fails here.
#[test]
fn a_prepare_says_what_the_change_would_do() {
    let mut store = store();
    assert_eq!(
        asked(&store, "add_note", r#"{"note":"a"}"#).answer(),
        r#"{"does":"add","table":"notes","fills":{"turn":"turn","at":"time","origin":"origin"}}"#
    );
    // A `json` and a `boolean` come by an install alone.
    let laid = r#"[{"id":1,"note":"a \"q\"","amount":null,"extra":{"a":[1]},"kept":true,"turn":"r/t","at":"T","origin":"tool"}]"#;
    store
        .land(&install_write("r", 1, "notes", laid))
        .expect("lands");
    store.land(&add(2, "b", "loop")).expect("lands");
    assert_eq!(
        asked(&store, "change_note", r#"{"id":1,"note":"b","amount":4}"#).answer(),
        concat!(
            r#"{"does":"change","table":"notes","fills":{"turn":"turn","at":"time","origin":"origin"},"before":"#,
            r#"{"id":1,"note":"a \"q\"","amount":null,"extra":"{\"a\":[1]}","kept":true,"turn":"r/t","at":"T","origin":"tool"}}"#
        )
    );
    assert_eq!(
        asked(&store, "remove_note", r#"{"id":2}"#).answer(),
        concat!(
            r#"{"does":"remove","table":"notes","fills":{},"before":"#,
            r#"{"id":2,"note":"b","amount":null,"extra":null,"kept":null,"turn":"r/t","at":"T","origin":"loop"}}"#
        )
    );
    assert_eq!(
        notes(&store),
        [(1, "a \"q\"".to_string()), (2, "b".to_string())]
    );
}

/// **Each refusal of a prepare, by its reason**: a name no append and no write
/// holds; a value of another type, an unknown column, one the harness fills, a
/// required one left out or empty, a key that is empty, a
/// change that leaves a column out; no row under the key; a row already there.
///
/// Perturbations: admit an unnamed column on a change, and a value is emptied
/// in silence; admit the loop's own `origin`; each fails here.
#[test]
fn a_prepare_refuses_by_its_reason() {
    let mut store = store();
    store.land(&add(1, "a", "loop")).expect("lands");
    store
        .land(&record(
            2,
            "state.append",
            "working",
            "add_working",
            r#"{"place":"bag","name":"rope","amount":1,"origin":"loop"}"#,
            None,
        ))
        .expect("lands");
    assert_eq!(refusal(&store, "no_such", "{}"), "unknown-write");
    assert_eq!(refusal(&store, "notes_all", "{}"), "unknown-write");
    for (name, values) in [
        ("add_note", "{}"),
        ("add_note", r#"{"note":7}"#),
        ("add_note", r#"{"note":null}"#),
        ("add_note", r#"{"note":"a","id":9}"#),
        ("add_note", r#"{"note":"a","origin":"operator"}"#),
        ("add_note", r#"{"note":"a","colour":"red"}"#),
        ("add_note", r#"{"note":"a","extra":"{}"}"#),
        ("add_note", r#"{"note":"a","amount":true}"#),
        ("add_note", r#"{"note":"a","amount":"1"}"#),
        ("change_note", r#"{"id":1,"note":"b"}"#),
        ("change_note", r#"{"note":"b","amount":null}"#),
        ("remove_note", "{}"),
        ("remove_note", r#"{"id":null}"#),
        ("remove_note", r#"{"id":"1"}"#),
        ("remove_note", r#"{"id":1,"note":"a"}"#),
        ("add_working", r#"{"place":"bag","name":null}"#),
        ("remove_working", r#"{"place":"bag","name":null}"#),
        (
            "add_working",
            r#"{"place":"bag","name":"x","amount":9223372036854775808}"#,
        ),
    ] {
        assert_eq!(refusal(&store, name, values), "values", "{name} {values}");
    }
    for (name, values) in [
        ("change_note", r#"{"id":2,"note":"b","amount":null}"#),
        ("remove_note", r#"{"id":2}"#),
        (
            "change_working",
            r#"{"place":"bag","name":"Rope","amount":2}"#,
        ),
        ("remove_working", r#"{"place":"shed","name":"rope"}"#),
    ] {
        assert_eq!(refusal(&store, name, values), "no-row", "{name} {values}");
    }
    assert_eq!(
        refusal(&store, "add_working", r#"{"place":"bag","name":"rope"}"#),
        "row-stands"
    );
}

/// **A row past the record's bound is not changed or removed**, since the
/// record must hold it whole.
///
/// Perturbation: hand it back, and the recorder refuses the record and latches.
#[test]
fn a_row_the_record_cannot_hold_is_refused() {
    let mut store = store();
    let spelled =
        r#"{"id":1,"note":"","amount":null,"extra":null,"kept":null,"turn":"r/t","at":"T","origin":"loop"}"#.len();
    for (id, more, stands) in [(1, 0, true), (2, 1, false)] {
        let note = "x".repeat(WRITTEN_BOUND - spelled + more);
        store.land(&add(id, &note, "loop")).expect("lands");
        let asked = asked(&store, "remove_note", &format!(r#"{{"id":{id}}}"#));
        assert_eq!(asked != PrepareAnswer::Refused("values"), stands, "{more}");
    }
}

/// **A change lands on the one row its record names and only while that row is
/// the one before it** (the planning seat's answer of 2026-12-29): the row
/// gone, or changed by another record, between the prepare and the landing
/// refuses the record, and nothing of it stands.
///
/// Perturbations: run the statement without the comparison, and the changed row
/// is written over; take a row that is not there as landed; each fails here.
#[test]
fn a_change_lands_only_on_the_row_before_it() {
    let mut store = store();
    for (sequence, note) in [(1, "a"), (2, "b"), (3, "c")] {
        store.land(&add(sequence, note, "loop")).expect("lands");
    }
    let change = |sequence, id: i64, note: &str, row: &str| {
        let values = format!(r#"{{"id":{id},"note":"{note}","amount":null,"origin":"loop"}}"#);
        record(
            sequence,
            "state.change",
            "notes",
            "change_note",
            &values,
            Some(row),
        )
    };
    let asking = |id: i64| format!(r#"{{"id":{id},"note":"n","amount":null}}"#);
    let row = before(&store, "change_note", &asking(1));
    store.land(&change(4, 1, "A", &row)).expect("changes");
    assert_eq!(notes(&store)[0], (1, "A".to_string()));
    // The row as it was is no longer the row.
    refused_landing(&mut store, &change(5, 1, "again", &row));

    // The row goes between the prepare and the landing.
    let gone = before(&store, "change_note", &asking(2));
    remove(&mut store, 5, 2);
    refused_landing(&mut store, &change(6, 2, "back", &gone));
    refused_landing(
        &mut store,
        &record(
            6,
            "state.remove",
            "notes",
            "remove_note",
            r#"{"id":2}"#,
            Some(&gone),
        ),
    );
    assert_eq!(notes(&store), [(1, "A".to_string()), (3, "c".to_string())]);

    // A record with no old row, one of another kind than its write, one of
    // another table, one that names no write and one the harness did not fill.
    let row = before(&store, "remove_note", r#"{"id":3}"#);
    for (kind, table, name, values, held) in [
        ("state.remove", "notes", "remove_note", r#"{"id":3}"#, None),
        (
            "state.change",
            "notes",
            "remove_note",
            r#"{"id":3}"#,
            Some(row.as_str()),
        ),
        (
            "state.remove",
            "working",
            "remove_note",
            r#"{"id":3}"#,
            Some(row.as_str()),
        ),
        (
            "state.remove",
            "notes",
            "no_such",
            r#"{"id":3}"#,
            Some(row.as_str()),
        ),
        (
            "state.append",
            "notes",
            "add_note",
            r#"{"note":"no mark"}"#,
            None,
        ),
        (
            "state.append",
            "notes",
            "add_note",
            r#"{"id":40,"note":"own number","origin":"loop"}"#,
            None,
        ),
    ] {
        refused_landing(&mut store, &record(7, kind, table, name, values, held));
    }
}

/// **An add under a key that already stands is refused at the landing too**, the
/// row there kept.
#[test]
fn an_add_under_a_standing_key_changes_nothing() {
    let mut store = store();
    let add = |sequence, amount| {
        let values =
            format!(r#"{{"place":"bag","name":"rope","amount":{amount},"origin":"loop"}}"#);
        record(
            sequence,
            "state.append",
            "working",
            "add_working",
            &values,
            None,
        )
    };
    store.land(&add(1, 1)).expect("lands");
    refused_landing(&mut store, &add(2, 2));
    let amount: i64 = store
        .connection
        .query_row("SELECT amount FROM working", [], |row| row.get(0))
        .unwrap();
    assert_eq!(amount, 1);
}

/// **A number names one row for good** (the planning seat's answer of
/// 2026-12-29): the number of a removed note is not given again, whether it was
/// the highest or the last one, nor after a save point is taken and restored.
///
/// Perturbations: let the engine number every row; read no removed numbers at a
/// restore; each fails here.
#[test]
fn a_removed_rows_number_is_not_given_again() {
    let mut first = store();
    for (sequence, note) in [(1, "a"), (2, "b"), (3, "c")] {
        first.land(&add(sequence, note, "loop")).expect("lands");
    }
    remove(&mut first, 4, 3);
    remove(&mut first, 5, 1);
    first.land(&add(6, "d", "loop")).expect("lands");
    assert_eq!(notes(&first), [(2, "b".to_string()), (4, "d".to_string())]);
    remove(&mut first, 7, 4);
    remove(&mut first, 8, 2);
    assert!(notes(&first).is_empty());

    let image = first.image().expect("images");
    let mut second = store();
    second.land(&add(1, "elsewhere", "loop")).expect("lands");
    second.adopt(&image, &Election::default()).expect("adopts");
    second.land(&add(9, "e", "loop")).expect("lands");
    second.land(&add(10, "f", "loop")).expect("lands");
    assert_eq!(notes(&second), [(5, "e".to_string()), (6, "f".to_string())]);
}

/// **A change lowers its table's mark as an append does**, a removal leaves it,
/// and the outcome a member holds is by the record's kind and name.
///
/// Perturbation: lower on an append alone, and a changed row's `external`
/// reads as the loop's.
#[test]
fn a_changed_rows_origin_lowers_the_mark() {
    let mut store = store();
    assert_eq!(store.mark("notes_all"), None);
    store.land(&add(1, "a", "operator")).expect("lands");
    assert_eq!(store.mark("notes_all"), Some("operator"));
    let row = before(
        &store,
        "change_note",
        r#"{"id":1,"note":"b","amount":null}"#,
    );
    let changed = record(
        2,
        "state.change",
        "notes",
        "change_note",
        r#"{"id":1,"note":"b","amount":null,"origin":"external"}"#,
        Some(&row),
    );
    assert_eq!(store.append_named(&changed), Some(true));
    store.land(&changed).expect("lands");
    assert_eq!(store.mark("notes_all"), Some("external"));
    remove(&mut store, 3, 1);
    assert_eq!(store.mark("notes_all"), Some("external"), "never raised");
    let other = record(4, "state.remove", "notes", "change_note", "{}", None);
    assert_eq!(store.append_named(&other), Some(false));
}

/// The fills a proven write holds are the schema's own.
#[test]
fn a_proven_write_names_what_the_harness_fills() {
    let store = store();
    let add = store
        .writes()
        .iter()
        .find(|w| w.name == "add_note")
        .unwrap();
    assert_eq!(
        add.fills,
        [
            ("turn".to_string(), FillInput::Turn),
            ("at".to_string(), FillInput::Time),
            ("origin".to_string(), FillInput::Origin)
        ]
    );
    assert_eq!(add.numbered.as_deref(), Some("id"));
    let working = store
        .writes()
        .iter()
        .find(|w| w.name == "add_working")
        .unwrap();
    assert_eq!(working.numbered, None);
}
