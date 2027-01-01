//! Test-only: a run that plays on (`weaver-coordinator-Spec` section 6.1), from
//! its enter through its feeding, against a stand-in SPU process and a scripted
//! state member. The doors behind a certified feeding need a cgroup scope of
//! the worker's own, which a test has not, so here they refuse, and the turn
//! that follows them is served over a gate the test stands.

use super::acts::digest;
use super::seated::{Entered, SHAPE, Seating, enter_over};
use super::*;
use std::io::{BufRead, BufReader, Write};
use weaver_types::replay_stream::{
    EnterGoOn, EnterReplay, EnterState, REPLAY_ELECTION, ReplayChange, ReplayEnd, ReplaySource,
};

/// What the stand-in SPU does with a re-feed, by its path's first token. Any
/// other token is drawn as it was recorded.
pub(super) const DIFFERS: u32 = 666;
pub(super) const DIES: u32 = 667;
pub(super) const REFUSED: u32 = 668;
pub(super) const FAULTS: u32 = 669;
/// It answers nothing until it is cancelled.
pub(super) const WAITS: u32 = 670;
/// It hears the cancel and answers nothing to that either.
pub(super) const DEAF: u32 = 671;
/// What the stand-in engine does at a cut that keeps this much.
pub(super) const CUT_FAULTS: u64 = 61;
pub(super) const CUT_DEAF: u64 = 62;
pub(super) const CUT_WAITS: u64 = 63;

const DIGEST: &str = "ab";

/// Two streams of a source whose run `r-0` had a turn for each path, cut after
/// the last one: the turns to be fed, under a session of their own, and the
/// state's lines, `prompt` being what the first one says was seated. A `cut`
/// is a flush after the last turn, and what it kept.
pub(super) fn streams(prompt: &str, paths: &[u32], cut: Option<u64>) -> (EnterReplay, Vec<u8>) {
    let through = paths.len() as u64;
    let event = |session: &str, turn: Option<usize>, kind: &str, sequence: usize, pairs| {
        let mut envelope = serde_json::json!({
            "session": session, "run": "r-0", "kind": kind, "sequence": sequence.to_string(),
        });
        if let Some(turn) = turn {
            envelope["turn"] = format!("t-{turn}").into();
        }
        serde_json::json!({"envelope": envelope, "pairs": pairs})
    };
    let keys: Vec<_> = REPLAY_ELECTION
        .iter()
        .map(|(kind, paths)| serde_json::json!({"kind": kind, "paths": paths}))
        .collect();
    let mut fed = vec![
        serde_json::json!({"session": "s-fed", "election": {"all_kinds": false, "keys": keys}}),
        event(
            "s-fed",
            None,
            "message.system",
            1,
            serde_json::json!({"role": "system", "content": [{"type": "text", "text": prompt}]}),
        ),
    ];
    let sampling = crate::engine::test_carried().sampling;
    for (index, path) in paths.iter().enumerate() {
        let turn = index + 1;
        fed.push(event(
            "s-fed",
            Some(turn),
            "model.request",
            turn * 10,
            serde_json::json!({"rendered": "hi", "template": "llama", "sampling": sampling}),
        ));
        fed.push(event(
            "s-fed",
            Some(turn),
            "model.measurement",
            turn * 10 + 1,
            serde_json::json!({
                "input_tokens": [1, 2], "output_tokens": [path], "model": "stand-in",
                "weights_hash": "h",
            }),
        ));
    }
    if let Some(kept) = cut {
        fed.push(event(
            "s-fed",
            None,
            "flush",
            95,
            serde_json::json!({"resident_before": 80, "resident_after": kept}),
        ));
    }
    fed.push(serde_json::json!({}));
    let state = [
        serde_json::json!({"session": "s-1", "election": {"all_kinds": false, "keys": [
            {"kind": "message.user", "paths": ["content"]},
            {"kind": "message.assistant", "paths": ["content"]},
        ]}}),
        event("s-1", None, "load", 0, serde_json::json!({})),
        event(
            "s-1",
            Some(paths.len()),
            "turn.closed",
            90,
            serde_json::json!({}),
        ),
        serde_json::json!({}),
    ];
    let spelled = |lines: &[serde_json::Value]| -> String {
        lines.iter().map(|line| format!("{line}\n")).collect()
    };
    let (fed, state) = (spelled(&fed), spelled(&state));
    let named = EnterReplay {
        source: ReplaySource {
            session: "s-1".into(),
            run: "r-0".into(),
            through,
        },
        turns: through,
        bytes: fed.len() as u64,
        sha256: digest(fed.as_bytes()),
        go_on: Some(EnterGoOn {
            change: ReplayChange {
                at: through + 1,
                what: "message".into(),
                from_sha256: Some(digest(b"What was asked.")),
            },
            state: EnterState {
                bytes: state.len() as u64,
                lines: 2,
                sequence: 90,
            },
        }),
    };
    (named, [fed, state].concat().into_bytes())
}

/// The run, entered, and every line its state member read.
struct Played {
    entered: Entered,
    read: std::sync::mpsc::Receiver<String>,
    /// What the member answers to `recall`.
    said: std::sync::Arc<std::sync::Mutex<String>>,
}

fn enter(named: EnterReplay, streams: Vec<u8>) -> Played {
    enter_with(named, streams, None)
}

/// As [`enter`], with a loop of the test's choice.
fn enter_with(named: EnterReplay, streams: Vec<u8>, wires: Option<&std::path::Path>) -> Played {
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    let (tell, read) = std::sync::mpsc::channel();
    let said = std::sync::Arc::new(std::sync::Mutex::new(RECALL_NOTHING.to_string()));
    let recalled = said.clone();
    std::thread::spawn(move || {
        let mut answers = far.try_clone().expect("clone");
        for line in BufReader::new(far).lines().map_while(Result::ok) {
            let recalled = recalled.lock().expect("the script").clone();
            let answer = if line.starts_with(r#"{"ask":{"grants""#) {
                r#"{"answer":{"grants":{"surface":[]}}}"#
            } else if line.starts_with(r#"{"ask":{"identity""#) {
                KARL_IDENTITY
            } else if line.starts_with(r#"{"ask":{"restored""#) {
                r#"{"answer":{"restored":{"lineage":{"digest":"ab","run":"r-9","sequence":5,"turn":1,"files":null},"changes":{"run":"r-0","count":2,"sequence":90}}}}"#
            } else if line.starts_with(r#"{"ask":{"shape""#) {
                SHAPE
            } else if line.starts_with(r#"{"ask":{"recall""#) {
                recalled.as_str()
            } else {
                ""
            };
            // An ask with no answer here meets silence, never a bare number.
            let sent = match answer {
                "" => String::new(),
                answer => crate::replay::tests::numbered(&line, answer),
            };
            let _ = tell.send(line);
            if !sent.is_empty() && writeln!(answers, "{sent}").is_err() {
                break;
            }
        }
    });
    let entered = enter_over(Seating {
        state_end: Some(OwnedFd::from(near)),
        play_on: Some((named, streams, lineage(DIGEST, "r-9", 5, 1))),
        wires,
        max_decodes: wires.map(|_| 8),
        ..Seating::default()
    });
    Played {
        entered,
        read,
        said,
    }
}

const RECALL_NOTHING: &str = r#"{"answer":{"recall":{"events":[]}}}"#;

/// A short bound on the answer to a cancel, for a test whose engine gives none.
/// Every other test has the real one, so a busy machine cannot make an engine
/// that answers look like one that is lost.
fn silent_engine_bound() {
    crate::lifecycle::feed::TEST_CANCEL_BOUND_MS.set(300);
}

fn playing(paths: &[u32]) -> Played {
    let (named, streams) = streams("You are Karl.", paths, None);
    enter(named, streams)
}

/// One turn is fed, and then the context is cut to `kept`.
fn cutting(kept: u64) -> Played {
    let (named, streams) = streams("You are Karl.", &[3], Some(kept));
    enter(named, streams)
}

impl Played {
    fn run(&mut self) -> &mut Run {
        match &mut self.entered.harness.state {
            ChannelState::Entered(run) => run,
            _ => panic!("the run stands"),
        }
    }

    fn outcome(&mut self) -> Option<ReplayEnd> {
        let play_on = self.run().play_on.as_ref().expect("it plays on");
        play_on.standing().outcome
    }

    fn feed(&mut self) -> Result<(), ChannelFault> {
        self.entered.harness.feed(&mut None)
    }

    /// Feeds while `directives` arrive one after another on one connection,
    /// the first when the engine holds an ask of the kind `held`. Answers what
    /// came back.
    fn feed_under(
        &mut self,
        held: &'static str,
        directives: Vec<LifecycleDirective>,
    ) -> (Result<(), ChannelFault>, Vec<weaver_types::Payload>) {
        let (near, far) = OrganChannel::pair().expect("dial pair");
        let far = far.into_channel();
        let deltas = self.entered.root.0.join("deltas.ndjson");
        let directed = self.entered.root.0.join("directed");
        let operator = std::thread::spawn(move || {
            let patience = std::time::Duration::from_secs(20);
            let by = std::time::Instant::now() + patience;
            while !std::fs::read_to_string(&deltas).is_ok_and(|asked| asked.contains(held)) {
                assert!(
                    std::time::Instant::now() < by,
                    "the engine was asked no {held}"
                );
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            let mut answers = Vec::new();
            for (ordinal, directive) in directives.into_iter().enumerate() {
                far.send(&OrganEnvelope {
                    exchange: ExchangeId {
                        opener: Opener::Admin,
                        ordinal: ordinal as u64 + 1,
                    },
                    position: Position::Open,
                    payload: weaver_types::Payload::Directive(directive),
                })
                .expect("the directive sends");
                std::fs::write(&directed, "").expect("the mark is made");
                let mut fds = [nix::poll::PollFd::new(
                    std::os::fd::AsFd::as_fd(&far),
                    nix::poll::PollFlags::POLLIN,
                )];
                let came = nix::poll::poll(&mut fds, patience.as_millis() as u16);
                assert_eq!(came, Ok(1), "directive {} has no answer", ordinal + 1);
                match far.recv() {
                    Ok(answer) => answers.push(answer.payload),
                    Err(_) => break,
                }
            }
            answers
        });
        let mut pending = Some(near);
        let fed = self.entered.harness.feed(&mut pending);
        drop(pending);
        (fed, operator.join().expect("the operator's end"))
    }

    fn of_kind(&mut self, kind: &str) -> Vec<serde_json::Value> {
        let mut events = self.entered.events();
        events.retain(|event| event["kind"] == kind);
        events
    }

    /// The gate that a certified feeding opens, stood by hand as
    /// [`enter_over`] stands one.
    fn stand_a_gate(&mut self) {
        let (near, far) = OrganChannel::pair().expect("gate pair");
        self.entered.gate = far.into_channel();
        let run = self.run();
        run.enter_refused = false;
        run.play_on.as_mut().expect("it plays on").certified();
        run.gate = Some(GateChannel {
            channel: near,
            pid: nix::unistd::Pid::from_raw(i32::MAX),
            last_word: crate::spawn::LastWord::quiet(),
            granted: crate::tools::GrantedTools::default(),
        });
    }
}

fn leave() -> LifecycleDirective {
    LifecycleDirective::Leave {
        cause: weaver_types::Cause { uid: 7 },
        forced: false,
        rollback: false,
    }
}

/// **The enter hands the member the source's lines before it asks what was
/// restored**, asks for no landing of a changes file and keeps none, names in
/// `load` what the member landed, and numbers the turns on from the cut. It
/// answers with no gate and nothing fed.
///
/// Perturbations: ask `restored` first; hand no line; keep a changes file;
/// number the turns from the save point's.
#[test]
fn an_enter_that_plays_on_lands_the_sources_lines_and_waits() {
    let mut played = playing(&[3, 4]);
    let read: Vec<String> = played.read.try_iter().collect();
    let opener: serde_json::Value = serde_json::from_str(&read[0]).unwrap();
    assert!(opener.get("changes").is_none(), "{opener}");
    assert_eq!(read[1], r#"{"landing":{"count":2}}"#);
    assert!(read[2].contains(r#""kind":"load""#), "{}", read[2]);
    assert!(read[3].contains(r#""kind":"turn.closed""#), "{}", read[3]);
    assert!(read[4].starts_with(r#"{"ask":{"restored""#), "{}", read[4]);
    let load = &played.of_kind("load")[0]["payload"];
    assert_eq!(
        load["changes"],
        serde_json::json!({"run": "r-0", "count": 2, "sequence": 90})
    );
    let run = played.run();
    assert_eq!(run.turn_ordinal, 2);
    assert!(run.gate.is_none() && !run.enter_refused);
    assert_eq!(played.outcome(), None);
}

/// **A prompt in the stream that is not the state's refuses the enter**: what
/// is fed must follow the prompt it followed. No engine is started. Perturbation:
/// judge the prompt nowhere, and one is.
#[test]
fn a_stream_of_another_prompt_refuses_the_enter() {
    let engine_stands = |prompt: &str| {
        let (named, streams) = streams(prompt, &[3], None);
        enter(named, streams).run().spu.is_some()
    };
    assert!(!engine_stands("You are Ada."));
    assert!(engine_stands("You are Karl."));
}

/// **A feeding that is certified writes one line of what was fed**, none of
/// its turns, and tells the loop's first question about its room from the
/// source's own fullness. The doors are tried next, and here they refuse: the
/// refusal is recorded and nothing serves. A second pass feeds nothing.
///
/// Perturbations: write a line per turn; count the drawn tokens alone; leave
/// the counts out of the contexts; open the doors before the line.
#[test]
fn a_certified_feeding_says_what_it_fed_and_then_opens() {
    let mut played = playing(&[3, 4]);
    let before = played.entered.events().len();
    played.feed().expect("the run stands");
    let events = played.entered.events();
    let after = &events[before..];
    let kinds: Vec<_> = after.iter().map(|event| &event["kind"]).collect();
    assert_eq!(kinds, ["replay.fed", "refusal"], "{after:?}");
    assert!(after[0].get("turn").is_none(), "{}", after[0]);
    let (named, _) = streams("You are Karl.", &[3, 4], None);
    assert_eq!(
        after[0]["payload"],
        serde_json::json!({
            "run": "r-0", "through": 2, "turns": 2, "tokens": 6, "sha256": named.sha256,
            "outcome": {"kind": "certified"}, "tools": "off",
        })
    );
    assert!(
        after[1].to_string().contains("boundary_unverified"),
        "{}",
        after[1]
    );
    let run = played.run();
    assert!(run.enter_refused && run.gate.is_none());
    assert_eq!(run.contexts.fullness(None), Some((4, 100)));
    assert_eq!(played.outcome(), Some(ReplayEnd::Stopped));
    played.feed().expect("nothing is left to feed");
    assert_eq!(played.entered.events().len(), events.len());
}

/// **A feeding that ends otherwise opens nothing**: one that differs says
/// where, one that a refusal or a fault of the engine's ended has no line of
/// its own beside theirs, and the run stands for the operator to unload.
///
/// Perturbation: open the doors whatever the end, and a second refusal stands.
#[test]
fn a_feeding_that_ends_otherwise_opens_nothing() {
    for (path, kinds) in [
        (DIFFERS, ["replay.fed"]),
        (REFUSED, ["refusal"]),
        (FAULTS, ["fault"]),
    ] {
        let mut played = playing(&[3, path]);
        let before = played.entered.events().len();
        played.feed().expect("the run stands");
        let events = played.entered.events();
        let after = &events[before..];
        let said: Vec<_> = after.iter().map(|event| &event["kind"]).collect();
        assert_eq!(said, kinds, "{path}: {after:?}");
        assert!(after[0].get("turn").is_none(), "{}", after[0]);
        let run = played.run();
        assert!(run.gate.is_none() && run.spu.is_some() && !run.enter_refused);
        let standing = run.play_on.as_ref().unwrap().standing();
        assert_eq!(standing.done, 1, "{path}");
        if path == DIFFERS {
            let payload = &after[0]["payload"];
            assert_eq!(payload["turns"], 1);
            assert_eq!(payload["tokens"], 6);
            assert_eq!(payload["outcome"]["kind"], "diverged", "{payload}");
            assert!(matches!(standing.outcome, Some(ReplayEnd::Diverged { .. })));
        } else {
            assert_eq!(standing.outcome, Some(ReplayEnd::Stopped));
        }
    }
}

/// **An unload ends the feeding at once**, and is answered with no save point
/// and as having no state, no save point having been asked of the member.
/// `show` before it says how far the feeding is.
///
/// Perturbations: hear the operator only between turns; send no cancel; take
/// the leave's save point.
#[test]
fn an_unload_ends_the_feeding_and_leaves_no_state() {
    let mut played = playing(&[3, WAITS]);
    let (fed, answers) = played.feed_under("refed", vec![LifecycleDirective::Observe, leave()]);
    fed.expect("the leave is carried out");
    let [
        weaver_types::Payload::Answer(LifecycleAnswer::State { state, replay, .. }),
        weaver_types::Payload::Answer(LifecycleAnswer::Left {
            save_point,
            forced,
            no_state,
        }),
    ] = &answers[..]
    else {
        panic!("{answers:?}");
    };
    assert_eq!(*state, weaver_types::AgentState::Active);
    let replay = replay.as_ref().expect("a run that plays on says so");
    assert_eq!((replay.turns, replay.outcome.as_ref()), (2, None));
    assert_eq!((save_point, *forced, *no_state), (&None, false, true));
    assert!(matches!(played.entered.harness.state, ChannelState::Left));
    let read: Vec<String> = played.read.try_iter().collect();
    assert!(
        !read.iter().any(|line| line.contains("snapshot")),
        "{read:?}"
    );
    assert!(played.of_kind("replay.fed").is_empty());
}

/// **A dialer that asks and never reads does not hold up the feeding**: its
/// queue is full, its answer is not written, and it is let go.
///
/// Perturbation: wait for room in its queue, and the feeding stands until the
/// dialer goes.
#[test]
fn a_dialer_that_never_reads_does_not_hold_up_the_feeding() {
    use std::os::fd::AsFd;
    let mut played = playing(&[3, 4]);
    let (near, far) = OrganChannel::pair().expect("dial pair");
    let far = far.into_channel();
    while crate::channel::managed::try_send(near.as_fd(), &[b'x'; 4096]).expect("it fills") {}
    far.send(&OrganEnvelope {
        exchange: ExchangeId {
            opener: Opener::Admin,
            ordinal: 1,
        },
        position: Position::Open,
        payload: weaver_types::Payload::Directive(LifecycleDirective::Observe),
    })
    .expect("the directive sends");
    let (ended, end) = std::sync::mpsc::channel();
    let dialer = std::thread::spawn(move || {
        let stood = end.recv_timeout(std::time::Duration::from_secs(5)).is_err();
        drop(far);
        stood
    });
    let mut pending = Some(near);
    let _ = played.entered.harness.feed(&mut pending);
    let _ = ended.send(());
    assert!(!dialer.join().unwrap(), "the feeding waited for the dialer");
    assert!(pending.is_none(), "it is let go");
    assert_eq!(played.of_kind("replay.fed")[0]["payload"]["turns"], 2);
}

/// **A stop ends the feeding and leaves the run**, answered at rest. The same
/// words refuse a save point and a second enter while it is fed.
#[test]
fn a_stop_ends_the_feeding_and_a_save_point_is_out_of_order() {
    let mut played = playing(&[WAITS]);
    let cause = weaver_types::Cause { uid: 7 };
    let (fed, answers) = played.feed_under(
        "refed",
        vec![
            LifecycleDirective::SavePoint { cause },
            LifecycleDirective::Stop { cause },
        ],
    );
    fed.expect("the run stands");
    assert_eq!(
        answers,
        [
            weaver_types::Payload::Refusal(LifecycleRefusal::OutOfOrder),
            weaver_types::Payload::Answer(LifecycleAnswer::AtRest),
        ]
    );
    assert_eq!(played.outcome(), Some(ReplayEnd::Stopped));
    assert!(played.run().gate.is_none());
    assert!(played.of_kind("replay.fed").is_empty());
}

/// **An engine that answers no cancel does not hold an unload**: past the
/// cancel's bound the leave goes on forced. **One that dies is recorded as a
/// death**, and the run stands without it.
///
/// Perturbations: wait on the engine without a bound, and this never ends;
/// end service on the death.
#[test]
fn an_engine_that_is_deaf_or_dead_ends_the_feeding() {
    silent_engine_bound();
    let mut deaf = playing(&[DEAF]);
    let (fed, answers) = deaf.feed_under("refed", vec![leave()]);
    fed.expect("the leave is carried out");
    assert!(
        matches!(
            answers[..],
            [weaver_types::Payload::Answer(LifecycleAnswer::Left {
                forced: true,
                no_state: true,
                ..
            })]
        ),
        "{answers:?}"
    );
    let mut dead = playing(&[DIES]);
    dead.feed().expect("the run stands");
    assert!(dead.run().spu.is_none());
    assert_eq!(dead.outcome(), Some(ReplayEnd::Stopped));
    let faults = dead.of_kind("fault");
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(dead.of_kind("replay.fed").is_empty());
}

/// **A cut of the source's is an ask like a re-feed.** A stop or an unload heard
/// while the last one is answered opens no door and says no `replay.fed`, though
/// every token had come out again. A fault at one is recorded and leaves the run
/// shut. An engine that answers none does not hold an unload.
///
/// Perturbations: take the walk's close where a stop was heard; end service on a
/// cut's fault; bound the wait at a re-feed alone, and the last never ends.
#[test]
fn a_cut_of_the_source_is_heard_through_and_may_fail() {
    let cause = weaver_types::Cause { uid: 7 };
    let mut stopped = cutting(CUT_WAITS);
    let before = stopped.entered.events().len();
    let (fed, answers) = stopped.feed_under("flushed", vec![LifecycleDirective::Stop { cause }]);
    fed.expect("the run stands");
    assert_eq!(
        answers,
        [weaver_types::Payload::Answer(LifecycleAnswer::AtRest)]
    );
    assert_eq!(stopped.outcome(), Some(ReplayEnd::Stopped));
    let after = stopped.entered.events().split_off(before);
    assert!(after.is_empty(), "no door was tried: {after:?}");

    let mut faulted = cutting(CUT_FAULTS);
    let before = faulted.entered.events().len();
    faulted.feed().expect("the run stands");
    let after = faulted.entered.events().split_off(before);
    let said: Vec<_> = after.iter().map(|event| &event["kind"]).collect();
    assert_eq!(said, ["fault"], "{after:?}");
    assert_eq!(faulted.outcome(), Some(ReplayEnd::Stopped));
    assert!(faulted.run().spu.is_some());

    silent_engine_bound();
    let mut deaf = cutting(CUT_DEAF);
    let (fed, answers) = deaf.feed_under("flushed", vec![leave()]);
    fed.expect("the leave is carried out");
    assert!(
        matches!(
            answers[..],
            [weaver_types::Payload::Answer(LifecycleAnswer::Left {
                forced: true,
                ..
            })]
        ),
        "{answers:?}"
    );
}

/// **The first new turn is numbered after the cut and says what was changed**,
/// both digests of the line as typed, in one line after its `turn.started`. The
/// next turn has none. **Where the ask named no digest there is no such line.**
/// A run whose doors stood and whose gate is gone has lost an organ, and one
/// that is not yet fed has not.
///
/// Perturbations: write the line at every turn; digest what the loop sends;
/// write it with no digest named; owe a gate from the enter on.
#[test]
fn the_first_new_turn_says_what_was_changed() {
    for digested in [true, false] {
        let (mut named, streams) = streams("You are Karl.", &[3, 4], None);
        if !digested {
            named.go_on.as_mut().unwrap().change.from_sha256 = None;
        }
        let mut played = enter(named, streams);
        assert!(!played.run().lost_an_organ());
        played.feed().expect("the run stands");
        played.stand_a_gate();
        played.entered.turn(1, "What now?");
        played.entered.turn(2, "And then?");
        let events = played.entered.events();
        let at = events
            .iter()
            .position(|event| event["kind"] == "turn.started")
            .expect("a turn");
        assert_eq!(events[at]["turn"], "t-3");
        let changed = played.of_kind("replay.changed");
        if digested {
            assert_eq!(changed, [events[at + 1].clone()]);
            assert_eq!(changed[0]["turn"], "t-3");
            assert_eq!(
                changed[0]["payload"],
                serde_json::json!({
                    "at": 3, "what": "message", "from_sha256": digest(b"What was asked."),
                    "to_sha256": digest(b"What now?"),
                })
            );
        } else {
            assert!(changed.is_empty(), "{changed:?}");
        }
        assert!(!played.run().lost_an_organ());
        played.run().gate = None;
        assert!(played.run().lost_an_organ());
    }
}

/// The Chat template's loop, which puts back the turns of the newest run alone.
const CHAT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../templates/chat/1/loop.py"
);

/// **To the loop, a run that plays on is the source's conversation gone on**
/// (#1075): its first new turn is not told that it is a conversation's first,
/// so the loop asks how full the context is, and after a flush the source's
/// turns come back beside the new one. An older run's stay out. The trace
/// names each event's own run.
///
/// Perturbations: answer `first_turn` from this run's turns alone; hand the
/// loop the member's own run names; rename every run's; record what the loop
/// got.
#[test]
fn a_flush_puts_the_sources_turns_back() {
    let (named, streams) = streams("You are Karl.", &[3, 4], None);
    let mut played = enter_with(named, streams, Some(std::path::Path::new(CHAT)));
    let fed = |played: &mut Played| played.run().play_on.as_ref().unwrap().source().fed;
    assert!(!fed(&mut played));
    played.feed().expect("the run stands");
    assert!(fed(&mut played));
    played.stand_a_gate();
    played.entered.turn(1, "What now?");
    let answered = |played: &mut Played, turn: &str, ask: &str| {
        let mut asked = played.of_kind("loop.ask");
        asked.retain(|event| event["turn"] == turn && event["payload"]["ask"] == ask);
        asked
    };
    assert_eq!(
        answered(&mut played, "t-3", "fullness").len(),
        1,
        "{:?}",
        played.of_kind("loop.ask")
    );

    let own = played.of_kind("load")[0]["run"].clone();
    let line = |run: &serde_json::Value, turn: &str, kind: &str, sequence: &str, text: &str| {
        serde_json::json!({
            "envelope": {"session": "s-1", "run": run, "turn": turn, "kind": kind,
                "sequence": sequence},
            "pairs": {"content": [{"type": "text", "text": text}]},
        })
    };
    let (source, older) = ("r-0".into(), "r-9".into());
    // Short, so that the stand-in's small context has room for all four.
    *played.said.lock().unwrap() = serde_json::json!({"answer": {"recall": {"events": [
        line(&older, "t-1", "message.user", "3", "cat"),
        line(&source, "t-1", "message.user", "12", "a dog"),
        line(&source, "t-2", "message.assistant", "24", "Rex."),
        line(&own, "t-3", "message.user", "9", "What now?"),
    ]}}})
    .to_string();
    let delta = played.entered.turn(2, "And then?");
    let sent = serde_json::to_string(&delta).unwrap();
    assert!(sent.contains("What now?"), "{sent}");
    assert!(sent.contains("user: a dog"), "{sent}");
    assert!(sent.contains("assistant: Rex."), "{sent}");
    assert!(!sent.contains("cat"), "{sent}");
    let recorded = played.of_kind("recall");
    let returned = &recorded.last().expect("the recall is recorded")["payload"]["returned"];
    let runs: Vec<_> = returned
        .as_array()
        .expect("a list")
        .iter()
        .map(|event| event["run"].clone())
        .collect();
    assert_eq!(runs, [older, source.clone(), source, own]);
}

/// **Both streams are judged against what the enter says of them**, and the
/// state's is handed on without its opener and its seal.
///
/// Perturbations: drop any one check of `judge_replay_memfd`, and its case is
/// taken.
#[test]
fn the_two_streams_are_judged_as_the_enter_names_them() {
    let judge = |named: &EnterReplay, bytes: &[u8], session: &str| {
        let memfd = super::seeding::memfd_holding(bytes, super::seeding::every_seal());
        judge_replay_memfd(&memfd, named, session)
    };
    let (named, whole) = streams("You are Karl.", &[3, 4], None);
    let held = judge(&named, &whole, "s-1").expect("both judge");
    assert_eq!(held.events.len(), 5);
    let state = String::from_utf8(whole[named.bytes as usize..].to_vec()).unwrap();
    let lines: Vec<&str> = state.split_inclusive('\n').collect();
    let handed = held.state.expect("the state's lines");
    assert_eq!((handed.count, handed.text()), (2, &*lines[1..3].concat()));
    let refused = |named: &EnterReplay, bytes: &[u8], session: &str, why: &str| {
        let said = judge(named, bytes, session).err().expect(why);
        assert!(said.contains(why), "{why}: {said}");
    };
    refused(&named, &whole, "s-2", "another session");
    let mut other = named.clone();
    other.go_on.as_mut().unwrap().state.lines = 3;
    refused(&other, &whole, "s-1", "not the one the enter names");
    let mut other = named.clone();
    other.go_on.as_mut().unwrap().state.bytes += 1;
    refused(&other, &whole, "s-1", "not of the size");
    // The state's stream of another cut.
    let moved = [
        &whole[..named.bytes as usize],
        state.replace("t-2", "t-1").as_bytes(),
    ]
    .concat();
    refused(&named, &moved, "s-1", "the cut's turn");
    // The turns' stream under the source's own session.
    let own = String::from_utf8(whole[..named.bytes as usize].to_vec())
        .unwrap()
        .replace("s-fed", "s-1");
    let mut other = named.clone();
    (other.bytes, other.sha256) = (own.len() as u64, digest(own.as_bytes()));
    let own = [own.as_bytes(), state.as_bytes()].concat();
    refused(&other, &own, "s-1", "the source's own session");
}
