//! The harness's side of the `filtered` ask's state table
//! (`state-management-spec-16` TF-RECORD), against a scripted member over a
//! recorder with a tee: Idle, Asked, Read, Missed and Lost.

use super::*;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, channel};
use weaver_trace::{Recorder, RunRef, SessionRef};

/// A run's record, its author and the seam, over a member that answers each
/// `filtered` ask with the next of its script.
struct Stand {
    filtered: Filtered,
    seam: StateSeam,
    author: Author,
    recorder: Record,
    asks: Receiver<(u64, u64)>,
    member: UnixStream,
    sink: Option<UnixStream>,
}

/// The tee's election: every kind, so each line the recorder accepts crosses.
fn every_kind() -> weaver_trace::Election {
    weaver_trace::Election::default()
}

/// Stands the parts. `script` holds one entry an ask, the answer's members
/// after its ordinal, or none for a member that says nothing to it, and a
/// silent ask misses at 100 ms.
fn stand(script: Vec<Option<&'static str>>) -> Stand {
    let (sink, service) = UnixStream::pair().expect("a sink pair");
    let mut serving = Recorder::receive(
        sink.into(),
        RunRef("r-1".into()),
        SessionRef("s-1".into()),
        weaver_trace::TurnlessWrites::Refused,
    )
    .expect("a recorder");
    let (ours, theirs) = UnixStream::pair().expect("a state seam");
    let asking = ours.try_clone().expect("clone");
    serving.attach_tee(
        weaver_trace::Tee::open(ours, "s-1".into(), every_kind(), None).expect("the tee opens"),
    );
    let member = theirs.try_clone().expect("clone");
    let (heard, asks) = channel();
    std::thread::spawn(move || {
        let mut script = script.into_iter();
        let mut answers = theirs.try_clone().expect("clone");
        for line in BufReader::new(theirs).lines().map_while(Result::ok) {
            let line: serde_json::Value = serde_json::from_str(&line).expect("a frame parses");
            if line["ask"] != "filtered" {
                continue;
            }
            let ordinal = line["ordinal"].as_u64().expect("an ordinal");
            let _ = heard.send((ordinal, line["acknowledged"].as_u64().expect("a number")));
            if let Some(Some(members)) = script.next() {
                let _ = writeln!(
                    answers,
                    r#"{{"answer":{{"filtered":{{"ordinal":{ordinal},{members}}}}}}}"#
                );
            }
        }
    });
    let mut seam = StateSeam::new(asking);
    seam.filtered_answer_bound_ms = 100;
    Stand {
        filtered: Filtered::default(),
        seam,
        author: Author::new(
            &weaver_types::SessionId("s-1".into()),
            &weaver_types::RunId("r-1".into()),
        ),
        recorder: serving.into(),
        asks,
        member,
        sink: Some(service),
    }
}

impl Stand {
    fn record(&mut self) {
        self.record_with(|_| true);
    }

    fn record_with(&mut self, room: impl Fn(&Record) -> bool) {
        self.filtered.record(
            "r-1",
            Some(&mut self.seam),
            &self.author,
            &mut self.recorder,
            room,
        );
    }

    /// Every ask the member heard so far, its ordinal and `acknowledged`.
    fn asked(&self) -> Vec<(u64, u64)> {
        let mut heard = Vec::new();
        while let Ok(ask) = self
            .asks
            .recv_timeout(std::time::Duration::from_millis(100))
        {
            heard.push(ask);
        }
        heard
    }

    /// Each `state.filtered` payload on the record, turnless and the
    /// harness's.
    fn recorded(&self) -> Vec<serde_json::Value> {
        self.recorder
            .structure()
            .expect("a serving record")
            .by_kind(Kind::StateFiltered)
            .map(|held| {
                let event: serde_json::Value =
                    serde_json::from_str(held.line.as_ref()).expect("a line parses");
                assert!(event.get("turn").is_none(), "turnless: {event}");
                assert_eq!(event["subsystem"], "coordinator");
                event["payload"].clone()
            })
            .collect()
    }
}

/// **Each outcome is recorded once, and acknowledged by the ask after its
/// record** (TF-RECORD, Read): the first answer names outcomes 1 and 2; the
/// second, from a member still holding 2, names 2 and 3, and the record takes
/// 3 alone; the third holds nothing new and authors nothing.
///
/// Perturbations: keep every outcome the answer holds, and 2 is recorded
/// twice; author an answer with nothing new, and a third record stands; leave
/// `acknowledged` where it was, and the second ask says 0.
#[test]
fn each_outcome_is_recorded_once_and_then_acknowledged() {
    let mut stand = stand(vec![
        Some(
            r#""through":5,"outcomes":[{"n":1,"sequence":4,"rule":"a","row":7},{"n":2,"sequence":5,"rule":"b","refused":"type-mismatch"}]"#,
        ),
        Some(
            r#""through":9,"outcomes":[{"n":2,"sequence":5,"rule":"b","refused":"type-mismatch"},{"n":3,"sequence":8,"rule":"a","row":8}]"#,
        ),
        Some(r#""through":9,"outcomes":[]"#),
    ]);
    for _ in 0..3 {
        stand.record();
    }
    assert_eq!(
        stand.recorded(),
        [
            serde_json::json!({"through":"5","outcomes":[
                {"n":1,"sequence":"4","rule":"a","row":7},
                {"n":2,"sequence":"5","rule":"b","refused":"type-mismatch"}]}),
            serde_json::json!({"through":"9","outcomes":[
                {"n":3,"sequence":"8","rule":"a","row":8}]}),
        ]
    );
    assert_eq!(stand.asked(), [(1, 0), (2, 2), (3, 3)]);
}

/// **A `through` that moved is recorded with no outcome beside it**
/// (TF-RECORD): what a reader tells an event no rule matched by.
/// Perturbation: author on a new outcome alone, and nothing stands.
#[test]
fn a_through_that_moved_is_recorded_alone() {
    let mut stand = stand(vec![
        Some(r#""outcomes":[]"#),
        Some(r#""through":3,"outcomes":[]"#),
    ]);
    stand.record();
    assert!(
        stand.recorded().is_empty(),
        "a member that landed no line of the run names nothing"
    );
    stand.record();
    assert_eq!(stand.recorded(), [serde_json::json!({"through":"3"})]);
}

/// **A gap is recorded where it is new and acknowledged by its last number**
/// (TF-RECORD): the answer's gap raises `acknowledged` past the outcomes, and
/// the same gap in the next answer is not recorded again.
///
/// Perturbations: raise `acknowledged` by the outcomes alone, and the second
/// ask says 1; record the gap whatever its last number, and it stands twice.
#[test]
fn a_gap_is_recorded_once_and_acknowledged_by_its_last_number() {
    const GAP: &str = r#""gap":{"from_n":2,"through_n":6,"from_sequence":5,"through_sequence":9,"landed":4,"refused":1}"#;
    let first =
        format!(r#""through":9,"outcomes":[{{"n":1,"sequence":4,"rule":"a","row":7}}],{GAP}"#);
    let second = format!(r#""through":11,"outcomes":[],{GAP}"#);
    let mut stand = stand(vec![
        Some(first.leak() as &'static str),
        Some(second.leak() as &'static str),
    ]);
    stand.record();
    stand.record();
    let recorded = stand.recorded();
    assert_eq!(
        recorded[0]["gap"],
        serde_json::json!({"from_n":2,"through_n":6,"from_sequence":"5",
            "through_sequence":"9","landed":4,"refused":1})
    );
    assert_eq!(recorded[1], serde_json::json!({"through":"11"}));
    assert_eq!(stand.asked(), [(1, 0), (2, 6)]);
}

/// **A missed answer is recorded and drops nothing** (TF-RECORD, Missed): the
/// member says nothing to the first ask; the record says `unanswered` alone;
/// the next ask still acknowledges 0, and its answer's outcomes are recorded
/// once.
///
/// Perturbations: author nothing on a miss, and the first record is the
/// second's; retire the seam on a miss, and the outcomes are never recorded.
#[test]
fn a_missed_answer_is_recorded_and_the_next_carries_its_outcomes() {
    let mut stand = stand(vec![
        None,
        Some(r#""through":5,"outcomes":[{"n":1,"sequence":4,"rule":"a","row":7}]"#),
        Some(r#""through":5,"outcomes":[]"#),
    ]);
    for _ in 0..3 {
        stand.record();
    }
    assert_eq!(
        stand.recorded(),
        [
            serde_json::json!({"unanswered":true}),
            serde_json::json!({"through":"5","outcomes":[
                {"n":1,"sequence":"4","rule":"a","row":7}]}),
        ]
    );
    assert_eq!(stand.asked(), [(1, 0), (2, 0), (3, 1)]);
}

/// **`acknowledged` moves only once the recorder has accepted the record**
/// (TF-RECORD): the sink is gone, so the submission fails, and the outcome is
/// not acknowledged; the latched record then takes no further ask.
///
/// Perturbation: raise `acknowledged` before the submission, and it reads 1.
#[test]
fn a_record_the_recorder_refuses_acknowledges_nothing() {
    let mut stand = stand(vec![Some(
        r#""through":5,"outcomes":[{"n":1,"sequence":4,"rule":"a","row":7}]"#,
    )]);
    drop(stand.sink.take());
    stand
        .author
        .author_fault(
            &mut stand.recorder,
            Subsystem::Coordinator,
            None,
            &crate::authorship::harness_report(
                weaver_types::FaultCase::OrganDeathObserved,
                "{\"organ\":\"test\"}",
            ),
        )
        .expect("the first line queues");
    // The writer meets the closed sink on its own thread.
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(!stand.recorder.failed(), "no submission has failed yet");
    stand.record();
    assert!(stand.recorder.failed(), "the submission was refused");
    assert_eq!(stand.filtered.acknowledged, 0);
    assert_eq!(stand.filtered.through, None);
    stand.record();
    assert_eq!(stand.asked(), [(1, 0)], "a latched record is asked nothing");
}

/// **A tee that detached is recorded once, and no ask follows** (TF-RECORD,
/// Lost): the member closes, so a line's feed fails, and the next record
/// names that line's sequence as the first the tee did not carry.
///
/// Perturbations: ask whatever the tee's standing, and `unanswered` stands;
/// forget that the loss was recorded, and it stands twice.
#[test]
fn a_detached_tee_is_recorded_once_and_no_ask_follows() {
    let mut stand = stand(vec![Some(r#""through":0,"outcomes":[]"#)]);
    stand.record();
    stand
        .member
        .shutdown(std::net::Shutdown::Both)
        .expect("closes");
    let lost = stand
        .author
        .author_fault(
            &mut stand.recorder,
            Subsystem::Coordinator,
            None,
            &crate::authorship::harness_report(
                weaver_types::FaultCase::OrganDeathObserved,
                "{\"organ\":\"test\"}",
            ),
        )
        .expect("the record takes it");
    assert!(!stand.recorder.tee_standing());
    stand.record();
    stand.record();
    assert_eq!(
        stand.recorded(),
        [
            serde_json::json!({"through":"0"}),
            serde_json::json!({"tee_lost_at": lost.0.to_string()}),
        ]
    );
    assert_eq!(stand.filtered.asked, 1, "no ask after the loss");
}

/// **A member that dies is met by its ask, then named as the tee's loss**
/// (TF-RECORD): the seam shares the tee's socket, so the `unanswered` record
/// is itself the first line the tee did not carry, and the loss is recorded
/// in the same visit, a leave having no later one.
///
/// Perturbation: read the loss before the ask alone, and the second record is
/// missing.
#[test]
fn a_dead_member_is_unanswered_and_then_the_tees_loss() {
    let mut stand = stand(Vec::new());
    stand
        .member
        .shutdown(std::net::Shutdown::Both)
        .expect("closes");
    let both = [
        serde_json::json!({"unanswered":true}),
        serde_json::json!({"tee_lost_at":"0"}),
    ];
    stand.record();
    assert_eq!(stand.recorded(), both, "one visit records both");
    stand.record();
    assert_eq!(stand.recorded(), both, "and no later one records either");
}

/// **A seam retired by a malformed answer is unanswered at each visit while
/// the tee stands** (TF-RECORD, Missed: the seam dead): the rules still run,
/// and a reader is told their outcomes are not on the record.
///
/// Perturbation: skip a dead seam, and the second visit records nothing.
#[test]
fn a_retired_seam_is_unanswered_at_each_visit() {
    let mut stand = stand(vec![Some(r#""outcomes":0"#)]);
    stand.record();
    stand.record();
    let unanswered = serde_json::json!({"unanswered":true});
    assert_eq!(stand.recorded(), [unanswered.clone(), unanswered]);
    assert_eq!(stand.asked(), [(1, 0)], "a retired seam sends nothing");
}

/// **Where the record has no room nothing is asked and nothing authored**
/// (`weaver-coordinator-Spec` section 4, a leave over a full queue), and a run
/// that stood no tee asks nothing either.
///
/// Perturbations: ask whatever the room, and the member hears it; read a run
/// with no tee as one that lost it, and a record stands.
#[test]
fn no_room_and_no_tee_each_ask_nothing() {
    let mut full = stand(vec![Some(r#""through":5,"outcomes":[]"#)]);
    full.record_with(|_| false);
    assert!(full.recorded().is_empty());
    assert!(full.asked().is_empty());

    let mut bare = stand(vec![Some(r#""through":5,"outcomes":[]"#)]);
    let (sink, _service) = UnixStream::pair().expect("a sink pair");
    bare.recorder = Recorder::receive(
        sink.into(),
        RunRef("r-1".into()),
        SessionRef("s-1".into()),
        weaver_trace::TurnlessWrites::Refused,
    )
    .expect("a recorder")
    .into();
    bare.record();
    assert!(bare.recorded().is_empty());
}
