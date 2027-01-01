//! Test-only: a loop's change of a declared table, from the frame's dialer to
//! the record (`weaver-coordinator-loop-contract` row 13, `weaver-coordinator-Spec`
//! section 6). The last test is an instrument that runs the whole path through
//! the state member's own binary.

use super::filtered::start_member;
use super::seated::{Entered, RECALL, SHAPE, Seating, enter_over};
use super::*;
use std::io::{BufRead, BufReader, Write};

/// One turn whose frame names its dialer.
fn turn_from(entered: &mut Entered, ordinal: u64, text: &str, dialer: Option<u32>) {
    let line = serde_json::json!({ "text": text }).to_string();
    let mut frame = weaver_types::TurnFrame::carry(line.as_bytes());
    frame.dialer = dialer;
    entered
        .gate
        .send(&OrganEnvelope {
            exchange: ExchangeId {
                opener: Opener::Gate,
                ordinal,
            },
            position: Position::Open,
            payload: weaver_types::Payload::Frame(frame),
        })
        .expect("the frame sends");
    entered
        .harness
        .serve_gate_wake(&mut None)
        .expect("the wake serves");
    entered.gate.recv().expect("the response frame returns");
}

/// A loop that keeps each line as a note, then answers it.
const KEEPING: &str = "def on_turn(board, text):\n    \
     board.change_state(\"add_note\", {\"note\": text})\n    \
     board.turn([{\"role\": \"user\", \"content\": [{\"type\": \"text\", \"text\": text}]}])\n";

/// **A copied line is the operator's only where the gate read the operator's
/// uid at the dialer** (`state-management-spec-15` VB-ORIGIN): the same words
/// from another uid, and from a frame that names none, are the world's. The
/// ask names the record it made.
///
/// Perturbations: read the mark from no dialer as the operator's; compare
/// against the exchange's cause; each fails here.
#[test]
fn a_lines_mark_is_the_operators_only_from_the_operators_uid() {
    let scratch = crate::scratch::dir(format!("weaver-changes-{}", std::process::id()));
    let wires = scratch.0.join("keeping.py");
    std::fs::write(&wires, KEEPING).expect("the wires");
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    std::thread::spawn(move || {
        let mut answers = far.try_clone().expect("clone");
        for line in BufReader::new(far).lines().map_while(Result::ok) {
            let answer = if line.starts_with(r#"{"ask":"prepare""#) {
                r#"{"answer":{"prepare":{"does":"add","table":"notes","fills":{"origin":"origin"}}}}"#
            } else if line.starts_with(r#"{"ask":"append""#) {
                r#"{"answer":{"append":"landed"}}"#
            } else if line.starts_with(r#"{"ask":{"grants""#) {
                r#"{"answer":{"grants":{"surface":[]}}}"#
            } else if line.starts_with(r#"{"ask":{"identity""#) {
                KARL_IDENTITY
            } else if line.starts_with(r#"{"ask":{"restored""#) {
                EMPTY_RESTORED
            } else if line.starts_with(r#"{"ask":{"shape""#) {
                SHAPE
            } else if line.starts_with(r#"{"ask":{"recall""#) {
                RECALL
            } else {
                continue;
            };
            if writeln!(answers, "{}", crate::replay::tests::numbered(&line, answer)).is_err() {
                break;
            }
        }
    });
    let mut entered = enter_over(Seating {
        state_end: Some(OwnedFd::from(near)),
        wires: Some(&wires),
        ..Seating::default()
    });
    for (ordinal, dialer) in [(1, Some(1000)), (2, Some(1001)), (3, None)] {
        turn_from(&mut entered, ordinal, "Keep this.", dialer);
    }
    let events = entered.events();
    let of = |kind: &str| -> Vec<&serde_json::Value> {
        events
            .iter()
            .filter(|event| event["kind"] == kind)
            .collect()
    };
    let records = of("state.append");
    let origins: Vec<_> = records.iter().map(|e| &e["payload"]["origin"]).collect();
    assert_eq!(origins, ["operator", "external", "external"]);
    let asks: Vec<_> = of("loop.ask")
        .into_iter()
        .filter(|event| event["payload"]["ask"] == "change_state")
        .collect();
    assert_eq!(asks.len(), 3);
    for (ask, record) in asks.iter().zip(&records) {
        assert_eq!(ask["payload"]["value"], serde_json::json!({"landed": true}));
        assert_eq!(
            ask["payload"]["written"],
            serde_json::json!({"run": record["run"],
                "sequence": record["sequence"].as_str().unwrap().parse::<u64>().unwrap()})
        );
    }
}

/// A loop that runs each line of its text as one change: a name, then its
/// values, and hands the model what the table then holds.
const WRITING: &str = "import json\n\ndef on_turn(board, text):\n    \
     for line in text.splitlines():\n        \
     name, values = line.split(\" \", 1)\n        \
     board.change_state(name, json.loads(values))\n    \
     board.query(\"all\", {})\n    \
     board.turn([{\"role\": \"user\", \"content\": [{\"type\": \"text\", \"text\": text}]}])\n";

const NOTES: &str = r#"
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

[[query]]
name = "all"
sql = "SELECT id, note, amount, turn, origin FROM notes ORDER BY id"
"#;

/// **The writes end to end, through the state member's own binary and the
/// recorder's own tee**: an add, a change and a remove land, each refusal comes
/// back by its reason with nothing changed, and a removed note's number is not
/// given again.
///
/// **An instrument, not a gate**, as `the_rules_run_through_the_real_member`
/// is: `cargo test -p weaver-coordinator --lib --locked -- --ignored
/// the_writes_run`, with the member's binary built beside it.
#[test]
#[ignore = "an instrument: needs the weaver-state binary built beside it"]
fn the_writes_run_through_the_real_member() {
    let scratch = crate::scratch::dir(format!("weaver-writes-{}", std::process::id()));
    let territory = scratch.0.join("territory");
    std::fs::create_dir_all(&territory).expect("a territory");
    let wires = scratch.0.join("writing.py");
    std::fs::write(&wires, WRITING).expect("the wires");
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    let mut member = start_member(&territory, OwnedFd::from(far));
    let mut entered = enter_over(Seating {
        state_end: Some(OwnedFd::from(near)),
        wires: Some(&wires),
        schema: Some(NOTES.as_bytes()),
        ..Seating::default()
    });
    for (ordinal, text) in [
        "add_note {\"note\": \"one\"}\nadd_note {\"note\": \"two\", \"amount\": 2}",
        "change_note {\"id\": 1, \"note\": \"One.\", \"amount\": null}\nremove_note {\"id\": 2}",
        "add_note {\"note\": \"three\"}\nremove_note {\"id\": 9}\nchange_note {\"id\": 1, \"note\": \"x\"}\nno_such {}",
    ]
    .into_iter()
    .enumerate()
    {
        turn_from(&mut entered, ordinal as u64 + 1, text, Some(1000));
    }
    let events = entered.events();
    drop(entered);
    member.wait().expect("the member ends with the seam");
    let asked = |name: &str| -> Vec<serde_json::Value> {
        events
            .iter()
            .filter(|event| event["kind"] == "loop.ask" && event["payload"]["ask"] == name)
            .map(|event| event["payload"]["value"].clone())
            .collect()
    };
    let landed = serde_json::json!({"landed": true});
    let refused = |reason: &str| serde_json::json!({ "refused": reason });
    assert_eq!(
        asked("change_state"),
        [
            landed.clone(),
            landed.clone(),
            landed.clone(),
            landed.clone(),
            landed,
            refused("no-row"),
            refused("values"),
            refused("unknown-write"),
        ]
    );
    let held: Vec<serde_json::Value> = asked("query").iter().map(|v| v["rows"].clone()).collect();
    let of = |n: u8| format!("r-1/t-{n}");
    assert_eq!(
        held,
        [
            serde_json::json!([
                [1, "one", null, of(1), "operator"],
                [2, "two", 2, of(1), "operator"]
            ]),
            serde_json::json!([[1, "One.", null, of(2), "operator"]]),
            serde_json::json!([
                [1, "One.", null, of(2), "operator"],
                [3, "three", null, of(3), "operator"]
            ]),
        ]
    );
    let removed = events.iter().find(|e| e["kind"] == "state.remove").unwrap();
    assert_eq!(removed["payload"]["before"]["note"], "two");
}
