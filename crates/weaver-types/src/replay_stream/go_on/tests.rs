//! The member `go_on` and the state's stream, each rule broken alone.

use super::*;

/// What `weaver-analysis preload --over-save-point` wrote of a run that had
/// been killed: its lines up to the close of its last finished turn.
const REAL: &str = include_str!("../../../tests/fixtures/play-on-state.ndjson");

fn source() -> ReplaySource {
    ReplaySource {
        session: "crasha-001".into(),
        run: "2026-12-29T23:27:14.150Z-crasha-3df4c9e757359607".into(),
        through: 6,
    }
}

fn lines() -> Vec<String> {
    REAL.lines().map(str::to_owned).collect()
}

fn read(lines: &[String]) -> Result<EnterState, StreamFault> {
    read_state_stream(format!("{}\n", lines.join("\n")).as_bytes(), &source())
}

fn refused(lines: &[String], why: &str) {
    match read(lines) {
        Err(StreamFault::Stream(said)) => assert!(said.contains(why), "{said}"),
        other => panic!("{why}: {other:?}"),
    }
}

/// **The stream another program wrote is read as it is**: its size, its lines
/// and the last one's number, which are the figures that the agent's own load
/// gave for the same run.
#[test]
fn a_real_stream_reads_whole() {
    assert_eq!(
        read_state_stream(REAL.as_bytes(), &source()),
        Ok(EnterState {
            bytes: REAL.len() as u64,
            lines: 68,
            sequence: 69,
        })
    );
}

/// **Each rule of the stream refuses alone.** Perturbation: drop one of them
/// from `read_state_stream`, and its row reads.
#[test]
fn each_fault_of_the_states_stream_refuses() {
    let whole = lines();
    let last = whole.len() - 2;
    let changed = |at: usize, from: &str, to: &str| {
        let mut lines = lines();
        assert!(lines[at].contains(from), "{}", lines[at]);
        lines[at] = lines[at].replace(from, to);
        lines
    };
    refused(&changed(0, "crasha-001", "s-2"), "another session");
    refused(&changed(0, "\"keys\"", "\"kinds\""), "no rule for state");
    refused(&changed(4, "\"crasha-001\"", "\"s-2\""), "another session");
    refused(
        &changed(4, "\"pairs\"", "\"pears\""),
        "no line of the tee's",
    );
    refused(
        &changed(4, "\"sequence\":\"5\"", "\"sequence\":\"4\""),
        "out of its order",
    );
    refused(&changed(4, "\"t-1\"", "\"t-01\""), "of the form t-N");
    refused(&changed(4, "\"t-1\"", "\"t-7\""), "past the cut");
    refused(
        &changed(last, "turn.closed", "turn.started"),
        "the cut's turn",
    );
    refused(&whole[..whole.len() - 1], "no seal");
    let mut open = lines();
    open.remove(last);
    refused(&open, "the cut's turn");
    assert!(matches!(
        read_state_stream(&REAL.as_bytes()[..REAL.len() - 1], &source()),
        Err(StreamFault::Stream(why)) if why.contains("newline")
    ));
    assert_eq!(
        read_state_stream(b"\xff\n", &source()),
        Err(StreamFault::Encoding)
    );
}

/// **No fault of the state's stream repeats what a line holds**, as of the
/// first one's. Perturbation: give a reason serde's text.
#[test]
fn a_fault_of_the_states_stream_names_no_value() {
    const PLANTED: &str = "PLANTED-7f3a";
    let member = format!("{{\"{PLANTED}\":1,");
    for at in [0, 4] {
        for text in [
            lines()[at].replacen('{', &member, 1),
            format!("{{\"envelope\":\"{PLANTED}\"}}"),
            format!("\"{PLANTED}"),
        ] {
            let mut lines = lines();
            lines[at] = text;
            let why = format!("{:?}", read(&lines).expect_err("refuses"));
            assert!(why.contains(&format!("line {} is no", at + 1)), "{why}");
            assert!(why.contains("column ") && !why.contains(PLANTED), "{why}");
        }
    }
    for (from, to) in [("\"sequence\":\"5\"", "sequence"), ("\"t-1\"", "turn")] {
        let mut lines = lines();
        assert!(lines[4].contains(from));
        let planted = match to {
            "turn" => format!("\"{PLANTED}\""),
            _ => format!("\"sequence\":\"{PLANTED}\""),
        };
        lines[4] = lines[4].replace(from, &planted);
        let why = format!("{:?}", read(&lines).expect_err("refuses"));
        assert!(!why.contains(PLANTED), "{why}");
    }
}

/// **A run that had died stands before the source and never after it or within
/// it**, its turns being its own and not judged by the source's cut. A line
/// may carry `carried` and `elided`. Perturbation: hold every run to the cut,
/// and the dead run's turn refuses.
#[test]
fn an_earlier_runs_lines_stand_first() {
    let dead = |sequence: u64| {
        format!(
            r#"{{"envelope":{{"session":"crasha-001","run":"r-dead","turn":"t-40","kind":"tool.call.completed","sequence":"{sequence}"}},"pairs":{{}},"carried":{{"v":7}},"elided":["output"]}}"#
        )
    };
    let mut before = lines();
    before.insert(1, dead(3));
    before.insert(2, dead(4));
    assert_eq!(
        read(&before).map(|state| (state.lines, state.sequence)),
        Ok((70, 69))
    );
    let mut within = before.clone();
    within.insert(5, dead(9));
    refused(&within, "goes back to an earlier run");
    let mut after = lines();
    after.insert(after.len() - 1, dead(3));
    refused(&after, "the cut's turn");
}

fn asked(go_on: serde_json::Value) -> Result<Option<ReplayGoOn>, String> {
    let line = serde_json::json!({
        "form": "replay",
        "source": {"session": "s-1", "run": "r-1", "through": 2},
        "session": "s-2",
        "go_on": go_on,
        "elect": {"readout": false, "surprisal": false, "field": null},
        "frames": 1,
        "bytes": 100,
        "sha256": "a".repeat(64),
    });
    ReplayGoOn::read(&ReplayLine::read(&line.to_string()).expect("the line reads"))
}

fn whole() -> serde_json::Value {
    serde_json::json!({
        "tools": "off",
        "change": {"at": 3, "what": "message", "from_sha256": "b".repeat(64)},
        "state": {"save_point": "c".repeat(64), "bytes": 40, "sha256": "d".repeat(64)},
    })
}

/// **`null` is the replay alone, and an object is read whole**, `change` always
/// an object and its `from_sha256` `null` where the source has no message there
/// that a person wrote. **A digest left out is refused**, as every member is.
/// **What is not built is refused
/// by its word**, tools and any change but the message's. Perturbation: take
/// any word of either, and its row reads.
#[test]
fn each_fault_of_go_on_refuses() {
    assert_eq!(asked(serde_json::Value::Null), Ok(None));
    let read = asked(whole()).unwrap().expect("plays on");
    assert_eq!(serde_json::to_value(&read).unwrap(), whole());
    let mut none = whole();
    none["change"]["from_sha256"] = serde_json::Value::Null;
    let read = asked(none).unwrap().expect("plays on").change;
    assert_eq!((read.at, read.from_sha256), (3, None));

    let sha = |digit: &str| serde_json::json!(digit.repeat(64));
    for (at, value, why) in [
        (
            "/tools",
            serde_json::json!("on"),
            "tools \"on\" is not built",
        ),
        (
            "/change/what",
            serde_json::json!("output"),
            "\"output\" is not built",
        ),
        (
            "/change/at",
            serde_json::json!(2),
            "not at the turn after the cut",
        ),
        (
            "/change/at",
            serde_json::json!(4),
            "not at the turn after the cut",
        ),
        ("/change/from_sha256", sha("B"), "change.from_sha256"),
        ("/change", serde_json::Value::Null, "not of its shape"),
        ("/state/save_point", sha("g"), "no sha256"),
        ("/state/sha256", serde_json::json!(""), "no sha256"),
        ("/state/bytes", serde_json::json!(0), "state.bytes"),
        ("/state/bytes", serde_json::json!(100), "state.bytes"),
        ("/state", serde_json::json!(1), "not of its shape"),
    ] {
        let mut asks = whole();
        *asks.pointer_mut(at).expect("the member") = value;
        let said = asked(asks).expect_err(at);
        assert!(said.contains(why), "{at}: {said}");
    }
    for gone in ["tools", "change", "state"] {
        let mut asks = whole();
        asks.as_object_mut().unwrap().remove(gone);
        assert!(asked(asks).unwrap_err().contains(gone), "{gone}");
    }
    for gone in ["at", "what", "from_sha256"] {
        let mut asks = whole();
        asks["change"].as_object_mut().unwrap().remove(gone);
        assert!(asked(asks).unwrap_err().contains(gone), "{gone}");
    }
    let mut more = whole();
    more["keep"] = serde_json::json!(true);
    assert!(asked(more).unwrap_err().contains("keep"));
}
