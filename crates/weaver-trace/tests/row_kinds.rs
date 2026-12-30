//! **`state.change` and `state.remove`**, per `weaver-trace-Spec` sections 3
//! and 5: each pairs with its own payload, needs a turn, holds its values and
//! the old row within a write's bound, names sources already recorded, and
//! renders as section 3 spells it.

use std::os::fd::OwnedFd;

use weaver_trace::{
    Envelope, Event, Failure, Kind, MonotonicNs, Origin, Payload, Recorder, RowWrite, RunRef,
    STATE_WRITE_VALUE_BOUND, Sequence, SessionRef, SourceRef, SubmitRefusal, Subsystem, TurnRef,
    TurnlessWrites, raw_payload,
};

struct Scratch(std::path::PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn recorder() -> (Recorder, Scratch) {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = format!("weaver-trace-row-{}-{n}", std::process::id());
    let path = Scratch(std::env::temp_dir().join(name));
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path.0)
        .expect("temp sink");
    let mut r = Recorder::receive(
        OwnedFd::from(file),
        RunRef("r-1".into()),
        SessionRef("s-1".into()),
        TurnlessWrites::Refused,
    )
    .expect("receives");
    r.submit(event(
        Kind::StateWrite,
        Some("t-1"),
        Payload::StateWrite(weaver_trace::StateWrite {
            key: "k".into(),
            value: raw_payload("1").expect("JSON"),
            origin: None,
            derived_from: Vec::new(),
        }),
    ))
    .expect("a first line");
    (r, path)
}

fn event(kind: Kind, turn: Option<&str>, payload: Payload) -> Event {
    Event {
        envelope: Envelope {
            session: SessionRef("s-1".into()),
            run: RunRef("r-1".into()),
            turn: turn.map(|t| TurnRef(t.into())),
            sequence: Sequence(0),
            kind,
            subsystem: Subsystem::Coordinator,
            causal_parent: None,
            wall_ms: 1,
            monotonic_ns: MonotonicNs(5),
        },
        payload: Some(payload),
    }
}

fn row(values: &str, before: &str) -> RowWrite {
    RowWrite {
        table: "notes".into(),
        write: "change_note".into(),
        values: raw_payload(values).expect("JSON"),
        before: raw_payload(before).expect("JSON"),
        origin: Origin::Loop,
        derived_from: Vec::new(),
    }
}

type Wraps = fn(RowWrite) -> Payload;
const BOTH: [(Kind, Wraps); 2] = [
    (Kind::StateChange, Payload::StateChange),
    (Kind::StateRemove, Payload::StateRemove),
];

fn malformed(result: Result<Sequence, Failure>) -> bool {
    matches!(
        result,
        Err(Failure::RefusedOnSubmit {
            reason: SubmitRefusal::PayloadMalformed
        })
    )
}

/// **Each renders its members in section 3's order, the values and the old row
/// as they were spelled.** Perturbation: pair one kind with the other's
/// payload, and its submit is admitted.
#[test]
fn each_renders_its_row_whole_and_pairs_with_its_own_payload() {
    for (n, (kind, payload)) in BOTH.into_iter().enumerate() {
        let (mut r, path) = recorder();
        let mut written = row(r#"{"id":7,"note":"b"}"#, r#"{"id":7,"note":"a"}"#);
        written.derived_from = vec![SourceRef {
            run: "r-1".into(),
            sequence: Sequence(0),
        }];
        r.submit(event(kind, Some("t-1"), payload(written)))
            .expect("admitted");
        r.drain().expect("drains");
        let text = std::fs::read_to_string(&path.0).expect("reads");
        let line = text.lines().last().expect("a line");
        assert!(
            line.contains(concat!(
                r#""payload":{"table":"notes","write":"change_note","#,
                r#""values":{"id":7,"note":"b"},"before":{"id":7,"note":"a"},"#,
                r#""origin":"loop","derived_from":[{"run":"r-1","sequence":"0"}]}"#
            )),
            "{line}"
        );
        let spelled = ["state.change", "state.remove"][n];
        assert!(line.contains(&format!(r#""kind":"{spelled}""#)), "{line}");

        let (mut r, _path) = recorder();
        let (_, other) = BOTH[1 - n];
        let mismatched = r.submit(event(kind, Some("t-1"), other(row("{}", "{}"))));
        assert!(mismatched.is_err(), "{spelled}: {mismatched:?}");
    }
}

/// **Each needs its turn, its bounds and its sources**, refused before a line
/// takes a sequence. Perturbations: drop either kind from the turn rule; judge
/// `values` alone; skip its sources; each fails here.
#[test]
fn each_refuses_what_section_5_refuses() {
    let object = |bytes: usize| format!(r#"{{"a":"{}"}}"#, "x".repeat(bytes - 8));
    let whole = object(STATE_WRITE_VALUE_BOUND);
    let past = object(STATE_WRITE_VALUE_BOUND + 1);
    for (kind, payload) in BOTH {
        let (mut r, _path) = recorder();
        let absent = r.submit(event(kind, None, payload(row("{}", "{}"))));
        assert!(
            matches!(
                &absent,
                Err(Failure::RefusedOnSubmit {
                    reason: SubmitRefusal::RequiredFieldAbsent { field }
                }) if field.0 == "turn"
            ),
            "{absent:?}"
        );
        let (mut r, _path) = recorder();
        r.submit(event(kind, Some("t-1"), payload(row(&whole, &whole))))
            .expect("each at the bound");
        for (values, before) in [
            (past.as_str(), "{}"),
            ("{}", past.as_str()),
            ("[1]", "{}"),
            ("{}", "null"),
        ] {
            let (mut r, _path) = recorder();
            assert!(malformed(r.submit(event(
                kind,
                Some("t-1"),
                payload(row(values, before))
            ))));
        }
        let (mut r, _path) = recorder();
        let mut ahead = row("{}", "{}");
        ahead.derived_from = vec![SourceRef {
            run: "r-1".into(),
            sequence: Sequence(40),
        }];
        assert!(malformed(r.submit(event(
            kind,
            Some("t-1"),
            payload(ahead)
        ))));
    }
}
