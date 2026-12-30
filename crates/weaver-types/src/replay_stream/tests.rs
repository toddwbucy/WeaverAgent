//! The stream's rules, one case for each (`weaver-admin-operator-contract`
//! section 8.21).

use super::*;

const SESSION: &str = "s-replay";

fn source() -> ReplaySource {
    ReplaySource {
        session: "s-1".into(),
        run: "r-1".into(),
        through: 2,
    }
}

fn opener_without(left_out: Option<(&str, &str)>) -> String {
    let keys: Vec<serde_json::Value> = REPLAY_ELECTION
        .iter()
        .map(|(kind, paths)| {
            let paths: Vec<&&str> = paths
                .iter()
                .filter(|path| left_out != Some((*kind, **path)))
                .collect();
            serde_json::json!({"kind": kind, "paths": paths})
        })
        .collect();
    serde_json::json!({"session": SESSION, "election": {"all_kinds": false, "keys": keys}})
        .to_string()
}

fn line(run: &str, turn: Option<&str>, kind: &str, pairs: &str) -> String {
    let turn = turn.map_or(String::new(), |turn| format!(r#""turn":"{turn}","#));
    format!(
        r#"{{"envelope":{{"session":"{SESSION}","run":"{run}",{turn}"kind":"{kind}","sequence":"7"}},"pairs":{pairs}}}"#
    )
}

/// A stream that judges whole: a prompt of the seeding run and two turns.
fn good() -> Vec<String> {
    vec![
        opener_without(None),
        line(
            "r-seed",
            None,
            "message.system",
            r#"{"role":"system","content":[]}"#,
        ),
        line("r-1", None, "load", r#"{"turn_context":"continuous"}"#),
        line("r-1", Some("t-1"), "model.request", r#"{"rendered":"r"}"#),
        line("r-1", Some("t-1"), "model.output", r#"{"capacity":4096}"#),
        line(
            "r-1",
            Some("t-1"),
            "model.measurement",
            r#"{"model":"m","output_tokens":[ 3 ]}"#,
        ),
        line("r-1", Some("t-2"), "model.request", r#"{"rendered":"r"}"#),
        line("r-1", Some("t-2"), "model.output", r#"{"capacity":4096}"#),
        line("r-1", Some("t-2"), "model.measurement", r#"{"model":"m"}"#),
        "{}".into(),
    ]
}

fn joined(lines: &[String]) -> Vec<u8> {
    format!("{}\n", lines.join("\n")).into_bytes()
}

fn judged(lines: &[String]) -> Result<ReplayStream, StreamFault> {
    read_replay_stream(&joined(lines), SESSION, &source())
}

fn refused(lines: &[String], naming: &str) {
    match judged(lines) {
        Err(StreamFault::Stream(why)) => assert!(why.contains(naming), "{naming}: {why}"),
        other => panic!("{naming}: {other:?}"),
    }
}

#[test]
fn a_whole_stream_answers_its_events_turns_models_and_sizes() {
    let read = judged(&good()).expect("judges");
    assert_eq!(read.turns, 2);
    assert_eq!(read.models, BTreeSet::from(["m".to_string()]));
    assert_eq!(read.capacities, BTreeSet::from([4096]));
    assert_eq!(read.events.len(), 8);
    assert_eq!(read.events[0].run, "r-seed");
    // Each value is the raw JSON that crossed, its spaces among it.
    assert_eq!(read.events[4].pair("output_tokens"), Some("[ 3 ]"));
    assert_eq!(stream_session(&joined(&good())), Ok(SESSION.into()));
    assert!(stream_session(b"{}\n").is_err());
}

#[test]
fn the_frame_of_a_stream_is_an_opener_events_and_one_seal() {
    let whole = good();
    assert_eq!(
        read_replay_stream(&[0xff, b'\n'], SESSION, &source()),
        Err(StreamFault::Encoding)
    );
    let mut cut = joined(&whole);
    cut.pop();
    assert!(matches!(
        read_replay_stream(&cut, SESSION, &source()),
        Err(StreamFault::Stream(why)) if why.contains("newline")
    ));
    refused(&whole[1..], "no opener");
    refused(&whole[..9], "no seal");
    refused(&whole[..1], "no seal");
    // A second seal, a blank line and an event after the seal.
    let mut twice = whole.clone();
    twice.push("{}".into());
    refused(&twice, "line 10 is no event");
    let mut blank = whole.clone();
    blank.insert(3, String::new());
    refused(&blank, "line 4 is no event");
    let mut after = whole.clone();
    after.swap(8, 9);
    refused(&after, "no seal");
    // A key spelled twice, and a member no line has.
    let mut doubled = whole.clone();
    doubled[4] = line(
        "r-1",
        Some("t-1"),
        "model.output",
        r#"{"capacity":1,"capacity":2}"#,
    );
    refused(&doubled, "line 5 is no event");
    let mut unknown = whole;
    unknown[4] = unknown[4].replacen(r#"{"envelope""#, r#"{"path":"/x","envelope""#, 1);
    refused(&unknown, "line 5 is no event");
}

/// Perturbation: drop the walk of `REPLAY_ELECTION` and every case passes.
#[test]
fn an_election_naming_fewer_members_than_a_replay_reads_is_refused() {
    for (kind, paths) in REPLAY_ELECTION {
        for path in *paths {
            let mut lines = good();
            lines[0] = opener_without(Some((kind, path)));
            refused(&lines, &format!("does not name {path} of {kind}"));
        }
    }
}

#[test]
fn a_line_of_another_session_run_or_later_turn_is_refused() {
    let mut lines = good();
    lines[0] = lines[0].replace(SESSION, "s-1");
    refused(&lines, "opener stands under another session");
    let mut lines = good();
    lines[4] = lines[4].replace(SESSION, "s-1");
    refused(&lines, "line 5 stands under another session");
    // Another run's prompt passes, and nothing else of it does: not a system
    // message inside a turn, nor its load.
    for (turn, kind) in [(Some("t-1"), "message.system"), (None, "load")] {
        let mut lines = good();
        lines[1] = line("r-seed", turn, kind, "{}");
        refused(&lines, "of another run");
    }
    let mut lines = good();
    lines[8] = line("r-1", Some("t-3"), "model.measurement", r#"{"model":"m"}"#);
    refused(&lines, "line 9 is past the cut");
    // The cut's own turn is there, and with a request: the turn that the walk
    // feeds last. Its other lines alone are a turn that never reached the model.
    let mut short = good();
    short.drain(6..9);
    refused(&short, "no model.request of turn 2");
    let mut unasked = good();
    unasked.remove(6);
    refused(&unasked, "no model.request of turn 2");
    for turn in ["t-01", "t-+1", "1", "t-"] {
        let mut lines = good();
        lines[3] = line("r-1", Some(turn), "model.output", r#"{"capacity":4096}"#);
        refused(&lines, "names no turn");
    }
}

/// **A turn before the cut that has no `model.request` is not counted**: the
/// loop refused it before the model was asked, its lines cross, and the walk
/// feeds nothing of it.
///
/// Perturbation: count a turn by any line of it, and `turns` is 2.
#[test]
fn a_turn_that_never_reached_the_model_is_not_counted() {
    let mut lines = good();
    lines.splice(
        3..6,
        [line("r-1", Some("t-1"), "turn.closed", r#"{"status":"r"}"#)],
    );
    let read = judged(&lines).expect("judges");
    assert_eq!((read.turns, read.events.len()), (1, 6));
}

/// The word that a person wrote and that no fault may repeat.
const PLANTED: &str = "PLANTED-7f3a";

/// **No fault repeats what a line holds**: a planted word in each place where
/// serde's own text would quote it, and in a kind, comes out in no reason, and
/// each reason names its line and, where the line did not read, the column.
///
/// Perturbation: give any of the reasons serde's text, or the kind.
#[test]
fn a_fault_names_its_place_and_no_value_of_the_stream() {
    let whole = good();
    let at = |index: usize, text: String| {
        let mut lines = whole.clone();
        lines[index] = text;
        lines
    };
    let event = whole[4].clone();
    let planted = |from: &str, to: &str| {
        assert!(event.contains(from), "{event}");
        event.replacen(from, &to.replace('P', PLANTED), 1)
    };
    for (lines, place) in [
        (
            at(4, planted(r#"{"envelope""#, r#"{"P":1,"envelope""#)),
            "line 5",
        ),
        (
            at(4, planted(r#""run":"r-1""#, r#""run":"r-1","P":1"#)),
            "line 5",
        ),
        (
            at(4, planted(r#"{"envelope""#, r#"{"P":1,"P":2,"envelope""#)),
            "line 5",
        ),
        (
            at(4, planted(r#""pairs":{"#, r#""pairs":"P","x":{"#)),
            "line 5",
        ),
        (at(4, planted("{\"envelope\"", "P{\"envelope\"")), "line 5"),
        (at(4, format!("{{\"envelope\":\"{PLANTED}\"}}")), "line 5"),
        (at(4, format!("\"{PLANTED}\"")), "line 5"),
        (at(4, format!("{{\"envelope\":\"{PLANTED}")), "line 5"),
        (at(0, format!("{{\"{PLANTED}\":1}}")), "line 1"),
        (
            at(
                0,
                format!("{{\"session\":\"{SESSION}\",\"election\":\"{PLANTED}\"}}"),
            ),
            "line 1",
        ),
    ] {
        let why = match judged(&lines) {
            Err(StreamFault::Stream(why)) => why,
            other => panic!("{other:?}"),
        };
        assert!(!why.contains(PLANTED), "{why}");
        assert!(why.starts_with(place) && why.contains("column "), "{why}");
    }
    // The places that no reader of JSON judges.
    for lines in [
        at(4, line("r-2", Some("t-1"), PLANTED, "{}")),
        at(4, line(PLANTED, Some("t-1"), "load", "{}")),
        at(4, line("r-1", Some(PLANTED), "load", "{}")),
        at(
            5,
            line(
                "r-1",
                Some("t-1"),
                "model.measurement",
                &format!(r#"{{"model":["{PLANTED}"]}}"#),
            ),
        ),
        at(
            4,
            line(
                "r-1",
                Some("t-1"),
                "model.output",
                &format!(r#"{{"capacity":"{PLANTED}"}}"#),
            ),
        ),
        at(4, event.replace(SESSION, PLANTED)),
        at(0, whole[0].replace(SESSION, PLANTED)),
        at(9, format!("{{\"{PLANTED}\":1}}")),
    ] {
        let why = format!("{:?}", judged(&lines).expect_err("refuses"));
        assert!(!why.contains(PLANTED), "{why}");
    }
    let opener = stream_session(&joined(&at(0, format!("{{\"{PLANTED}\":1}}"))));
    let why = format!("{:?}", opener.expect_err("refuses"));
    assert!(why.contains("column ") && !why.contains(PLANTED), "{why}");
}

#[test]
fn a_measurement_names_its_model_and_an_output_its_size() {
    let mut lines = good();
    lines[5] = line("r-1", Some("t-1"), "model.measurement", "{}");
    refused(&lines, "line 6 names no model");
    let mut lines = good();
    lines[4] = line("r-1", Some("t-1"), "model.output", r#"{"capacity":"4096"}"#);
    refused(&lines, "line 5 names no size");
}

#[test]
fn a_source_is_held_to_its_ranges() {
    assert!(source().in_range());
    let with = |change: fn(&mut ReplaySource)| {
        let mut changed = source();
        change(&mut changed);
        changed.in_range()
    };
    assert!(with(|s| s.session = "s".repeat(512)));
    assert!(!with(|s| s.session = "s".repeat(513)));
    // A quote is two bytes as JSON spells it.
    assert!(!with(|s| s.session = "\"".repeat(257)));
    assert!(!with(|s| s.session = String::new()));
    assert!(!with(|s| s.session = "a\nb".into()));
    assert!(with(|s| s.run = "r".repeat(128)));
    assert!(!with(|s| s.run = "r".repeat(129)));
    assert!(!with(|s| s.run = String::new()));
    assert!(!with(|s| s.run = "r\u{e9}".into()));
    assert!(with(|s| s.through = REPLAY_TURN_MAX));
    assert!(!with(|s| s.through = REPLAY_TURN_MAX + 1));
    assert!(!with(|s| s.through = 0));
}

/// The words of `show`'s outcome are the contract's.
#[test]
fn an_end_is_spelled_as_the_contract_spells_it() {
    for (end, spelled) in [
        (ReplayEnd::Certified, r#"{"kind":"certified"}"#),
        (ReplayEnd::Stopped, r#"{"kind":"stopped"}"#),
        (
            ReplayEnd::Diverged {
                divergence: serde_json::json!({"position":3}),
            },
            r#"{"kind":"diverged","divergence":{"position":3}}"#,
        ),
        (
            ReplayEnd::Abandoned {
                reason: serde_json::json!({"kind":"x"}),
            },
            r#"{"kind":"abandoned","reason":{"kind":"x"}}"#,
        ),
    ] {
        assert_eq!(serde_json::to_string(&end).unwrap(), spelled);
        assert_eq!(serde_json::from_str::<ReplayEnd>(spelled).unwrap(), end);
    }
}

/// Perturbation: search what was drawn first, and the first row names it.
#[test]
fn the_first_difference_is_the_inputs_then_the_draws() {
    let at = |input: (&[u32], &[u32]), output: (&[u32], &[u32])| {
        first_difference(input, output).map(|d| (d.in_input, d.index, d.recorded, d.recomputed))
    };
    assert_eq!(
        at((&[1, 2], &[1, 9]), (&[3], &[4])),
        Some((true, 1, Some(2), Some(9)))
    );
    assert_eq!(
        at((&[1], &[1]), (&[3, 4], &[3, 5])),
        Some((false, 1, Some(4), Some(5)))
    );
    // One list a beginning of the other: the side that ended names no token.
    assert_eq!(
        at((&[1], &[1, 0]), (&[], &[])),
        Some((true, 1, None, Some(0)))
    );
    assert_eq!(
        at((&[], &[]), (&[3, 0], &[3])),
        Some((false, 1, Some(0), None))
    );
    assert_eq!(at((&[1], &[1]), (&[3], &[3])), None);
}

/// **`show` names the second trace's session and its source apart**
/// (`weaver-admin-operator-contract` section 8.21): a sender whose connection
/// closed finds its replay by the first.
///
/// Perturbation: name the source's session as the replay's own.
#[test]
fn a_standing_replay_spells_its_own_session_beside_its_source() {
    let standing = ReplayStanding::begun(
        "s-a1.replay-1",
        &EnterReplay {
            source: ReplaySource {
                session: "s-a1".into(),
                run: "r-source".into(),
                through: 3,
            },
            turns: 2,
            bytes: 9,
            sha256: "ab".repeat(32),
            go_on: None,
        },
    );
    assert_eq!(
        serde_json::to_value(&standing).unwrap(),
        serde_json::json!({
            "session": "s-a1.replay-1",
            "source": {"session": "s-a1", "run": "r-source", "through": 3},
            "turns": 2, "done": 0, "outcome": null,
        })
    );
}

/// **A stream weaver-analysis wrote reads whole.** The file is what its
/// `preload --diagnostic` printed at its commit `a5fd919c` for the first turn
/// of the second run of its own recording `two-loads.ndjson`. It elects more
/// than a replay reads, and a line's pairs keep the spelling they came in.
///
/// Perturbation: name one more member in `REPLAY_ELECTION`, and the reader
/// refuses the stream.
#[test]
fn the_analysis_programs_own_stream_reads() {
    let bytes = include_bytes!("../../tests/fixtures/replay-stream.ndjson");
    let source = ReplaySource {
        session: "s-1".into(),
        run: "2026-11-18T21:23:50.100Z-a1-6fce877b6b0deae6".into(),
        through: 1,
    };
    let read = read_replay_stream(bytes, "s-again", &source).expect("reads");
    assert_eq!((read.events.len(), read.turns), (8, 1));
    assert_eq!(Vec::from_iter(read.models), ["/models/model.gguf"]);
    assert_eq!(Vec::from_iter(read.capacities), [32768]);
    let request = &read.events[4];
    assert_eq!(request.kind, "model.request");
    assert!(
        request
            .pair("sampling")
            .unwrap()
            .contains(r#""generation_seed":14458752852352082704"#),
        "the seed keeps every digit"
    );
}

/// **An array is no first line and no line of a stream.** serde reads a struct
/// from an array of its values too, and no document here gives that shape.
///
/// Perturbation: derive `Deserialize` on one of the types, and its row reads.
#[test]
fn an_array_of_values_is_no_object() {
    let sha = "a".repeat(64);
    let line = |source: &str, elect: &str| {
        format!(
            r#"{{"form":"replay","source":{source},"session":"s-2","go_on":null,"elect":{elect},"frames":1,"bytes":9,"sha256":"{sha}"}}"#
        )
    };
    let source = r#"{"session":"s-1","run":"r-1","through":2}"#;
    let elect = r#"{"readout":true,"surprisal":true,"field":4}"#;
    assert!(ReplayLine::read(&line(source, elect)).is_ok());
    for bad in [
        line(r#"["s-1","r-1",2]"#, elect),
        line(source, "[true,true,4]"),
        format!(r#"["replay",{source},"s-2",null,{elect},1,9,"{sha}"]"#),
    ] {
        assert!(ReplayLine::read(&bad).is_err(), "{bad}");
    }
    let object = |line: &str| serde_json::from_str::<serde_json::Value>(line).unwrap();
    // The seal, then the opener, its election, and its election's first entry.
    let mut lines = good();
    *lines.last_mut().unwrap() = "[]".into();
    refused(&lines, "no seal");
    let whole = object(&good()[0]);
    let mut election = whole.clone();
    election["election"] =
        serde_json::json!([whole["election"]["all_kinds"], whole["election"]["keys"]]);
    let mut entry = whole.clone();
    let first = &whole["election"]["keys"][0];
    entry["election"]["keys"][0] = serde_json::json!([first["kind"], first["paths"]]);
    for bad in [
        serde_json::json!([whole["session"], whole["election"]]),
        election,
        entry,
    ] {
        let mut lines = good();
        lines[0] = bad.to_string();
        refused(&lines, "no opener");
    }
    // An event, and its envelope.
    let whole = object(&good()[1]);
    let mut envelope = whole.clone();
    let of = &whole["envelope"];
    envelope["envelope"] = serde_json::json!([
        of["session"],
        of["run"],
        of["turn"],
        of["kind"],
        of["sequence"]
    ]);
    for bad in [
        serde_json::json!([whole["envelope"], whole["pairs"]]),
        envelope,
    ] {
        let mut lines = good();
        lines[1] = bad.to_string();
        refused(&lines, "is no event");
    }
}
