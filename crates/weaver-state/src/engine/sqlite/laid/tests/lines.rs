//! **The four queries of the notes and the working data**
//! (`templates/chat/1/queries.toml`): the list of notes, one note, the places of
//! the working data and one thing of it, each asked by name of the Chat
//! template's store. The rows land through the schema's own append and writes,
//! as a loop's change does: prepared, then recorded and landed.

use serde_json::{Value, json};
use weaver_types::write_grammar::{Strict, parse_strict};

use super::remember::ask;
use super::templates::chat;
use super::*;
use crate::store::PrepareAnswer;

/// Above every number a line can name: nine digits at most.
const ALL: i64 = 1_000_000_000;

/// A store standing the Chat template, and the number of its next record.
struct Held {
    store: Sqlite,
    sequence: i64,
}

fn held() -> Held {
    Held {
        store: chat().store(),
        sequence: 100,
    }
}

impl Held {
    /// One change by the schema's `name`, as the harness makes it: `prepare`
    /// judges the loop's values and gives the old row, and the record with what
    /// the harness fills is landed.
    fn change(&mut self, name: &str, values: Value) {
        let spelled = values.to_string();
        let Strict::Object(members) = parse_strict(spelled.as_bytes()).expect("strict") else {
            panic!("not an object")
        };
        let prepared = match self.store.prepare(name, &members).expect("answers") {
            PrepareAnswer::Prepared(prepared) => prepared,
            other => panic!("{name} {spelled}: {other:?}"),
        };
        self.sequence += 1;
        let mut values = values;
        for (column, _) in &prepared.fills {
            values[column] = match column.as_str() {
                "turn" => json!("r/t-1"),
                "at" => json!(format!("2026-12-28T10:00:{:02}Z", self.sequence % 60)),
                _ => json!("operator"),
            };
        }
        let (kind, naming) = match name.split_once('_').expect("a verb").0 {
            "add" => ("state.append", "append"),
            "change" => ("state.change", "write"),
            _ => ("state.remove", "write"),
        };
        let mut pairs = vec![
            ("table".into(), json!(prepared.table).to_string()),
            (naming.into(), json!(name).to_string()),
            ("values".into(), values.to_string()),
        ];
        pairs.extend(prepared.before.map(|row| ("before".into(), row)));
        self.store
            .land(&Distillate {
                carried: Vec::new(),
                elided: Vec::new(),
                past_carrying: false,
                session: "s".into(),
                run: "r".into(),
                turn: Some("t-1".into()),
                kind: kind.into(),
                sequence: self.sequence,
                pairs,
            })
            .expect("the change lands");
    }

    fn note(&mut self, text: &str) {
        self.change("add_note", json!({"note": text}));
    }

    fn thing(&mut self, place: &str, name: &str, value: Option<&str>, amount: Option<i64>) {
        self.change(
            "add_working",
            json!({"place": place, "name": name, "value": value, "amount": amount}),
        );
    }
}

/// The rows of one answer, its columns held to `columns`.
fn rows(held: &Held, name: &str, parameters: Value, columns: &[&str]) -> Vec<Value> {
    let answer = ask(&held.store, name, &parameters.to_string());
    assert_eq!(answer["columns"], json!(columns), "{name}");
    answer["rows"].as_array().expect("rows").clone()
}

fn listed(held: &Held, before: i64, most: i64) -> Vec<Value> {
    rows(
        held,
        "notes",
        json!({"before": before, "most": most, "caller": "operator"}),
        &["id", "at", "origin", "note", "length", "below", "total"],
    )
}

fn opened(held: &Held, number: i64) -> Vec<Value> {
    rows(
        held,
        "note",
        json!({"number": number, "caller": "operator"}),
        &["id", "at", "origin", "note"],
    )
}

fn places(held: &Held, most: i64) -> Vec<Value> {
    rows(
        held,
        "working_places",
        json!({"most": most, "caller": "operator"}),
        &["place", "things", "origin"],
    )
}

fn thing(held: &Held, place: &str, name: &str) -> Vec<Value> {
    rows(
        held,
        "working_thing",
        json!({"place": place, "name": name, "caller": "operator"}),
        &["place", "name", "value", "amount", "at", "origin"],
    )
}

/// The members of each row at `at`.
fn column(rows: &[Value], at: usize) -> Vec<Value> {
    rows.iter().map(|row| row[at].clone()).collect()
}

/// **The four rows are prepared reads with no frame**: each a `SELECT` that
/// translates no return, with exactly its parameters and room for the rows the
/// loop asks. Perturbation: give one a `frame`, another parameter or fewer
/// `most_rows`.
#[test]
fn the_four_rows_of_the_lines_stand_as_designed() {
    let rows = chat().queries();
    for (name, parameters, most) in [
        ("notes", &["before", "caller", "most"][..], 15),
        ("note", &["caller", "number"], 1),
        ("working_places", &["caller", "most"], 50),
        ("working_thing", &["caller", "name", "place"], 1),
    ] {
        let row = rows
            .iter()
            .find(|row| row["name"] == name)
            .unwrap_or_else(|| panic!("{name} stands"));
        assert_eq!(row["statement"], "SELECT", "{name}");
        assert_eq!(row["translate_returns"], false, "{name}");
        assert!(row["most_rows"].as_i64() >= Some(most), "{name}");
        assert!(!row.contains_key("frame"), "{name}");
        let mut found: Vec<&str> = row["parameters"]
            .as_array()
            .expect("a list")
            .iter()
            .map(|p| p["name"].as_str().expect("a name"))
            .collect();
        found.sort();
        assert_eq!(found, parameters, "{name}");
    }
}

/// **The notes are listed the newest first, those below `before`, `most` at
/// most**, each with `below`, how many stand under `before`, and `total`, all of
/// them. Perturbations: `<=` for `<`; the oldest first; drop `LIMIT`; count
/// `below` as every note, or `total` under `before`; give `total` the highest
/// number.
#[test]
fn notes_are_listed_newest_first_and_counted() {
    let mut held = held();
    for text in ["one", "two", "three", "four", "five"] {
        held.note(text);
    }
    held.change("remove_note", json!({"id": 2}));
    held.change("change_note", json!({"id": 3, "note": "third"}));
    let all = listed(&held, ALL, 15);
    assert_eq!(column(&all, 0), [5, 4, 3, 1]);
    assert_eq!(column(&all, 3), ["five", "four", "third", "one"]);
    assert_eq!(column(&all, 5), [4, 4, 4, 4]);
    assert_eq!(column(&all, 6), [4, 4, 4, 4]);
    assert_eq!(all[0][2], "operator");
    assert_eq!(all[0][1].as_str().expect("a time").len(), 20);

    let two = listed(&held, 5, 2);
    assert_eq!(column(&two, 0), [4, 3]);
    assert_eq!(column(&two, 5), [3, 3]);
    assert_eq!(column(&two, 6), [4, 4]);
    assert!(listed(&held, 1, 15).is_empty(), "no note below the first");
}

/// **The list gives the first 200 characters and the length of the whole, and
/// one note is given whole**, both counted in characters. Perturbations: cut
/// 201, or 200 bytes; give the length of the cut; give the length in bytes; cut
/// the one note.
#[test]
fn a_listed_note_is_cut_at_200_characters_and_one_note_is_whole() {
    let mut held = held();
    let long = "\u{e9}".repeat(5000);
    let exact = "\u{20ac}".repeat(200);
    held.note(&long);
    held.note(&exact);
    let rows = listed(&held, ALL, 15);
    assert_eq!(
        column(&rows, 3),
        [json!(exact), json!("\u{e9}".repeat(200))]
    );
    assert_eq!(column(&rows, 4), [200, 5000]);
    assert_eq!(opened(&held, 1)[0][3], json!(long));
}

/// **One note by its number, or none.** Perturbations: give the newest
/// whatever the number; give a row of nulls where there is none.
#[test]
fn a_note_is_found_by_its_number() {
    let mut held = held();
    held.note("first");
    held.note("second\nline.");
    let found = opened(&held, 2);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (&found[0][0], &found[0][3]),
        (&json!(2), &json!("second\nline."))
    );
    assert_eq!(opened(&held, 1)[0][3], "first");
    assert!(opened(&held, 3).is_empty());
    held.change("remove_note", json!({"id": 1}));
    assert!(opened(&held, 1).is_empty());
}

/// **The places are listed by name, each with how many things it holds**,
/// `most` at most. Perturbations: order by the count or by what was added first;
/// drop `GROUP BY` or `LIMIT`.
#[test]
fn places_are_counted_and_listed_by_name() {
    let mut held = held();
    held.thing("room", "door", None, None);
    held.thing("inventory", "lamp", Some("brass"), Some(2));
    held.thing("room", "key", None, Some(1));
    for name in ["box", "crate", "sack"] {
        held.thing("attic", name, None, None);
    }
    held.thing("room", "rug", None, None);
    held.change("remove_working", json!({"place": "room", "name": "rug"}));
    let found = places(&held, 50);
    assert_eq!(column(&found, 0), ["attic", "inventory", "room"]);
    assert_eq!(column(&found, 1), [3, 1, 2]);
    assert_eq!(column(&found, 2), ["operator", "operator", "operator"]);
    assert_eq!(column(&places(&held, 2), 0), ["attic", "inventory"]);
}

/// **One thing by its place and its name, both exactly**, its value and its
/// amount null where it has none. Perturbations: compare with `LIKE`, or
/// without case; match the name alone or the place alone; give `''` or 0 for
/// null.
#[test]
fn a_thing_is_found_by_its_place_and_name_exactly() {
    let mut held = held();
    held.thing("inventory", "lamp", Some("brass"), Some(2));
    held.thing("inventory", "rope", None, None);
    held.thing("room", "lamp", Some("tin"), Some(9));
    let row = |held: &Held, place: &str, name: &str| {
        let found = thing(held, place, name);
        assert_eq!(found.len(), 1, "{place} {name}");
        json!([found[0][0], found[0][1], found[0][2], found[0][3]])
    };
    assert_eq!(
        row(&held, "inventory", "lamp"),
        json!(["inventory", "lamp", "brass", 2])
    );
    assert_eq!(
        row(&held, "inventory", "rope"),
        json!(["inventory", "rope", null, null])
    );
    held.change(
        "change_working",
        json!({"place": "room", "name": "lamp", "value": null, "amount": 3}),
    );
    assert_eq!(row(&held, "room", "lamp"), json!(["room", "lamp", null, 3]));
    for (place, name) in [
        ("inventory", "Lamp"),
        ("Inventory", "lamp"),
        ("inventory", "lam"),
        ("inventory", "lam%"),
        ("shed", "lamp"),
        ("room", "rope"),
    ] {
        assert!(thing(&held, place, name).is_empty(), "{place} {name}");
    }
}

/// **A store with nothing kept gives no rows, and no query answers a caller
/// that names no one.** Perturbation: drop `:caller <> ''` from any of the four.
#[test]
fn nothing_kept_and_an_unnamed_caller_give_no_rows() {
    let mut held = held();
    assert!(listed(&held, ALL, 15).is_empty());
    assert!(opened(&held, 1).is_empty());
    assert!(places(&held, 50).is_empty());
    assert!(thing(&held, "inventory", "lamp").is_empty());

    held.note("kept");
    held.thing("inventory", "lamp", None, None);
    for (name, parameters) in [
        ("notes", json!({"before": ALL, "most": 15, "caller": ""})),
        ("note", json!({"number": 1, "caller": ""})),
        ("working_places", json!({"most": 50, "caller": ""})),
        (
            "working_thing",
            json!({"place": "inventory", "name": "lamp", "caller": ""}),
        ),
    ] {
        assert_eq!(
            ask(&held.store, name, &parameters.to_string())["rows"],
            json!([]),
            "{name}"
        );
    }
}

/// **The live check of the lines reads a save point as this crate writes it**
/// (`tools/lines-check/check.py`, `stored`): the rows of `notes` and `working`,
/// out of a file the real writer finished in a room. Perturbations: have the
/// check open the file as a bare store, or read another version of the stamp.
#[test]
fn the_live_check_reads_a_save_point_this_crate_wrote() {
    use crate::save_point::{Room, SavePoint};
    let mut held = held();
    held.note("The locker code is 7194.");
    held.note("The bell rings at noon.");
    held.change("remove_note", json!({"id": 1}));
    held.thing("inventory", "lamp", None, Some(2));
    held.thing("inventory", "map", Some("of the coast"), None);

    let digest = "0".repeat(64);
    let schema = held.store.schema().expect("the schema");
    let position = held.store.position().expect("reads").expect("a position");
    let image = held.store.image().expect("the image");
    let point = SavePoint::take(position, &schema, &digest, None, image);
    let room = std::env::temp_dir().join(format!("wa-lines-point-{}", std::process::id()));
    std::fs::create_dir(&room).expect("a room of its own");
    let name = Room::open(&room).and_then(|open| open.write(&point));
    let check = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tools/lines-check/check.py"
    );
    let read = name.as_ref().map(|name| {
        std::process::Command::new("python3")
            .args(["-I", "-B", "-c"])
            .arg(
                "import json, runpy, sys\n\
                 print(json.dumps(runpy.run_path(sys.argv[1])['stored'](sys.argv[2])))",
            )
            .arg(check)
            .arg(room.join(name))
            .output()
    });
    std::fs::remove_dir_all(&room).expect("the room goes");
    let read = read
        .expect("the save point is written")
        .expect("python3 runs");
    assert!(
        read.status.success(),
        "{}",
        String::from_utf8_lossy(&read.stderr)
    );
    let rows: Value = serde_json::from_slice(&read.stdout).expect("JSON");
    let of = |table: &str, members: &[&str]| -> Value {
        let rows = rows[table].as_array().expect("rows").iter();
        rows.map(|row| {
            members
                .iter()
                .map(|each| row[*each].clone())
                .collect::<Value>()
        })
        .collect()
    };
    assert_eq!(
        of("notes", &["id", "note", "turn", "origin"]),
        json!([[2, "The bell rings at noon.", "r/t-1", "operator"]])
    );
    assert_eq!(
        of("working", &["place", "name", "value", "amount"]),
        json!([
            ["inventory", "lamp", null, 2],
            ["inventory", "map", "of the coast", null]
        ])
    );
}
