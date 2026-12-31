//! Test-only: a fork beside a run that serves (`weaver-coordinator-Spec`
//! section 6.3), against the stand-in SPU process of the seated tests, a
//! scripted state member and Chat's own loop. The tests that name an
//! invariant say FK1 to FK9 as that section does.

use super::feed::{CHAT, DIES, DIFFERS, FAULTS, WAITS, streams};
use super::seated::{Entered, SHAPE, Seating, enter_over};
use super::*;
use std::io::{BufRead, BufReader, Write};
use std::sync::{Arc, Mutex};
use weaver_types::replay_stream::{ForkCut, ReplayEnd};
use weaver_types::{ForkInput, Payload as Said, ReplayInput};

const SIDE: &str = "r-1-side";
const FORKED: &str = r#"{"answer":{"fork":{"forked":{"run":"r-0","sequence":90,"changes":2}}}}"#;
const RECALLED: &str = concat!(
    r#"{"answer":{"recall":{"events":[{"envelope":{"session":"s-1","run":"r-1","#,
    r#""turn":"t-1","kind":"message.user","sequence":"11"},"#,
    r#""pairs":{"content":[{"type":"text","text":"the plan"}]}}]}}}"#
);

/// What the member says where a test does not leave it at the common answer.
/// An empty word closes its end.
struct Script {
    fork: &'static str,
    restored: &'static str,
    identity: &'static str,
    end: Option<&'static str>,
}

/// A run that serves, and what a fork of it needs.
struct Stand {
    entered: Entered,
    read: Arc<Mutex<Vec<String>>>,
    script: Arc<Mutex<Script>>,
}

fn stand() -> Stand {
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
    let read = Arc::new(Mutex::new(Vec::new()));
    let script = Arc::new(Mutex::new(Script {
        fork: FORKED,
        restored: r#"{"answer":{"restored":{"lineage":{"digest":"ab","run":"r-9","sequence":5,"turn":1,"files":null}}}}"#,
        identity: KARL_IDENTITY,
        end: None,
    }));
    let (log, says) = (read.clone(), script.clone());
    std::thread::spawn(move || {
        let mut answers = far.try_clone().expect("clone");
        let mut forked = false;
        for line in BufReader::new(far).lines().map_while(Result::ok) {
            let ask = |verb: &str| line.starts_with(&format!(r#"{{"ask":{{"{verb}""#));
            let script = says.lock().expect("the script");
            let answer = if ask("grants") {
                r#"{"answer":{"grants":{"surface":[]}}}"#.into()
            } else if ask("identity") {
                script.identity.into()
            } else if ask("restored") {
                if forked {
                    script.restored
                } else {
                    EMPTY_RESTORED
                }
                .to_string()
            } else if ask("shape") {
                SHAPE.into()
            } else if ask("recall") {
                RECALLED.into()
            } else if let Some(answer) = filtered_answer(&line, NOTHING_FILTERED) {
                answer
            } else if line.contains(r#""ask":"fork""#) {
                forked = true;
                script.fork.into()
            } else if line.contains(r#""ask":"end_fork""#) {
                forked = false;
                let ended = format!(r#"{{"answer":{{"end_fork":{{"ended":"{SIDE}"}}}}}}"#);
                script.end.map_or(ended, str::to_string)
            } else if ask("snapshot") {
                let asked: serde_json::Value = serde_json::from_str(&line).expect("it reads");
                let asked = &asked["ask"]["snapshot"];
                serde_json::json!({"answer": {"snapshot": {"ask": asked["ask"],
                    "save-point": "ab.save-point", "run": "r-1", "sequence": 5, "turn": 1,
                    "digest": "ab", "files": asked["files"]}}})
                .to_string()
            } else if line.starts_with(r#"{"acknowledge":{"snapshot""#) {
                let asked: serde_json::Value = serde_json::from_str(&line).expect("it reads");
                serde_json::json!({"answer": {"finished": {
                    "ask": asked["acknowledge"]["snapshot"]["ask"],
                    "save-point": "ab.save-point"}}})
                .to_string()
            } else {
                log.lock().expect("the log").push(line);
                continue;
            };
            drop(script);
            log.lock().expect("the log").push(line);
            if answer.is_empty() || writeln!(answers, "{answer}").is_err() {
                let _ = answers.shutdown(std::net::Shutdown::Both);
                break;
            }
        }
    });
    let mut entered = enter_over(Seating {
        state_end: Some(OwnedFd::from(near)),
        wires: Some(std::path::Path::new(CHAT)),
        max_decodes: Some(8),
        all_kinds: true,
        ..Seating::default()
    });
    if let ChannelState::Entered(run) = &mut entered.harness.state {
        run.recorder.entered();
    }
    Stand {
        entered,
        read,
        script,
    }
}

/// How a fork is asked for.
struct Asks {
    paths: Vec<u32>,
    prompt: &'static str,
    /// The state's lines are sent, and not read from the member's own file.
    lines: bool,
}

impl Default for Asks {
    fn default() -> Asks {
        Asks {
            paths: vec![3, 4],
            prompt: "You are Karl.",
            lines: true,
        }
    }
}

impl Stand {
    fn run(&mut self) -> &mut Run {
        match &mut self.entered.harness.state {
            ChannelState::Entered(run) => run,
            _ => panic!("the run stands"),
        }
    }

    fn side_path(&self) -> std::path::PathBuf {
        self.entered.root.0.join("side.ndjson")
    }

    /// The side run's trace.
    fn side(&mut self) -> Vec<serde_json::Value> {
        crate::scratch::read_sink(&self.side_path())
            .expect("the side sink")
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line parses"))
            .collect()
    }

    /// The real run's trace, read as it stands on the sink.
    fn real(&mut self) -> Vec<serde_json::Value> {
        if self.run().fork.is_none() {
            let _ = self.run().recorder.drain();
        }
        crate::scratch::read_sink(&self.entered.root.0.join("trace.ndjson"))
            .expect("the real sink")
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line parses"))
            .collect()
    }

    fn kinds(events: &[serde_json::Value]) -> Vec<&str> {
        let kinds = events.iter().map(|event| event["kind"].as_str());
        kinds.map(|kind| kind.expect("a kind")).collect()
    }

    /// One directive on a connection of its own, and its answer.
    fn direct(
        &mut self,
        directive: LifecycleDirective,
        fds: [Option<OwnedFd>; 3],
    ) -> (Result<Option<Outcome>, ChannelFault>, Said) {
        let (near, far) = OrganChannel::pair().expect("dial pair");
        let exchange = ExchangeId {
            opener: Opener::Admin,
            ordinal: 1,
        };
        let [first, second, third] = fds;
        let done = self.entered.harness.dispatch_handed(
            &near,
            exchange,
            directive,
            first,
            second,
            third,
            [None, None],
        );
        let far = far.into_channel();
        (done, far.recv().expect("an answer").payload)
    }

    fn ask_fork(&mut self, asks: Asks) -> Said {
        let (mut named, mut bytes) = streams(asks.prompt, &asks.paths, None);
        if !asks.lines {
            named.go_on.as_mut().expect("it plays on").state = None;
            bytes.truncate(named.bytes as usize);
        }
        let directive = LifecycleDirective::Fork {
            cause: weaver_types::Cause { uid: 7 },
            run: weaver_types::RunId(SIDE.into()),
            replay: Box::new(named),
            lineage: lineage("ab", "r-9", 5, 1),
        };
        let sink = crate::scratch::mirrored_sink(&self.side_path());
        let memfd = super::seeding::memfd_holding(&bytes, super::seeding::every_seal());
        let save_point = OwnedFd::from(std::fs::File::open("/dev/null").expect("it opens"));
        let (done, said) = self.direct(directive, [Some(sink), Some(memfd), Some(save_point)]);
        done.expect("the run stands");
        said
    }

    /// A fork that stands and serves.
    fn forked(&mut self) {
        let said = self.ask_fork(Asks::default());
        assert!(
            matches!(&said, Said::Answer(LifecycleAnswer::Forking { .. })),
            "{said:?}"
        );
        self.entered.harness.feed(&mut None).expect("it is fed");
        assert_eq!(self.outcome(), Some(ReplayEnd::Certified));
    }

    fn outcome(&mut self) -> Option<ReplayEnd> {
        self.run().fork_standing().expect("a fork stands").outcome
    }

    fn end(&mut self) -> Said {
        let (done, said) = self.direct(LifecycleDirective::EndFork, [None, None, None]);
        done.expect("the run stands");
        said
    }

    fn send_line(&mut self, ordinal: u64, line: serde_json::Value) {
        self.entered
            .gate
            .send(&OrganEnvelope {
                exchange: ExchangeId {
                    opener: Opener::Gate,
                    ordinal,
                },
                position: Position::Open,
                payload: Said::Frame(weaver_types::TurnFrame::carry(line.to_string().as_bytes())),
            })
            .expect("the frame sends");
    }

    fn close(&mut self) -> serde_json::Value {
        let Said::Frame(frame) = self.entered.gate.recv().expect("a close").payload else {
            panic!("a frame closes a frame");
        };
        serde_json::from_slice(&frame.octets().expect("canonical")).expect("JSON")
    }

    /// One line through the serve loop's frame path, and its close.
    fn say(&mut self, ordinal: u64, line: serde_json::Value) -> serde_json::Value {
        self.send_line(ordinal, line);
        let served = self.entered.harness.serve_gate_wake(&mut None);
        served.expect("the wake serves");
        self.close()
    }

    /// The loop's process, where one stands.
    fn loop_pid(&mut self) -> Option<nix::unistd::Pid> {
        self.run().loop_arm.as_ref().map(|arm| arm.pid())
    }

    /// What the engine was asked, as the stand-in noted it.
    fn engine(&self, word: &str) -> usize {
        std::fs::read_to_string(self.entered.root.0.join("deltas.ndjson"))
            .expect("the engine's notes")
            .matches(word)
            .count()
    }

    fn feed_under(
        &mut self,
        held: &'static str,
        act: impl FnOnce(OrganChannel) + Send + 'static,
    ) -> Result<(), ChannelFault> {
        let (near, far) = OrganChannel::pair().expect("dial pair");
        let far = far.into_channel();
        let notes = self.entered.root.0.join("deltas.ndjson");
        let operator = std::thread::spawn(move || {
            let by = std::time::Instant::now() + std::time::Duration::from_secs(20);
            while !std::fs::read_to_string(&notes).is_ok_and(|asked| asked.contains(held)) {
                assert!(std::time::Instant::now() < by, "the engine met no {held}");
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            act(far);
        });
        let fed = self.entered.harness.feed(&mut Some(near));
        operator.join().expect("the operator's end");
        fed
    }
}

fn directed(channel: &OrganChannel, ordinal: u64, directive: LifecycleDirective) {
    let exchange = ExchangeId {
        opener: Opener::Admin,
        ordinal,
    };
    channel
        .send(&OrganEnvelope {
            exchange,
            position: Position::Open,
            payload: Said::Directive(directive),
        })
        .expect("the directive sends");
}

fn leaving(forced: bool) -> LifecycleDirective {
    LifecycleDirective::Leave {
        cause: weaver_types::Cause { uid: 7 },
        forced,
        rollback: false,
    }
}

/// **A fork from its beginning to its end** (section 6.3). The side run's
/// `load` names the run beside it and what was landed, its turns are numbered
/// on from the cut, and its trace closes with an `unload`. On the real run's
/// trace the fork is three lines and no other (FK3), and its next turn is
/// numbered as if there had been none (FK4), on a context whose `flush` says
/// that it was emptied, so the loop reads the talk back (FK9). No line of the
/// real run's reaches the member between the two answers (FK1), each of the
/// three talks has a loop's process of its own (FK7), and the run is one that
/// did nothing where nothing but the fork came to pass.
///
/// Perturbations: leave the tee with the real run; write a line of the feeding
/// on the real trace; keep the loop's process through the fork; write no
/// `flush`; count the fork's lines as the run's own work.
#[test]
fn a_fork_stands_beside_the_run_and_the_run_goes_on() {
    let mut stand = stand();
    stand.entered.turn(1, "What is the plan?");
    let before = stand.real().len();
    let first_loop = stand.loop_pid().expect("a loop");
    let from = stand.read.lock().unwrap().len();

    let said = stand.ask_fork(Asks::default());
    let Said::Answer(LifecycleAnswer::Forking {
        run, beside, turns, ..
    }) = &said
    else {
        panic!("{said:?}");
    };
    assert_eq!((run.as_str(), beside.as_str(), *turns), (SIDE, "r-1", 2));
    assert!(
        stand.run().loop_arm.is_none(),
        "no loop stands while it is fed"
    );
    stand.entered.harness.feed(&mut None).expect("it is fed");
    let second_loop = stand.loop_pid().expect("the side run's loop");
    let answered = stand.say(2, serde_json::json!({"text": "And if not?", "run": SIDE}));
    assert_eq!(
        (&answered["kind"], &answered["run"], &answered["turn"]),
        (&"answered".into(), &SIDE.into(), &"t-3".into())
    );
    let side = stand.side();
    let load = &side[0]["payload"];
    assert_eq!(load["beside"], "r-1");
    assert_eq!(
        load["changes"],
        serde_json::json!({"run": "r-0", "count": 2, "sequence": 90})
    );
    assert_eq!(load["lineage"]["save_point"], "ab");
    assert_eq!(load["cause"]["uid"], 7);
    assert!(side.iter().all(|event| event["run"] == SIDE));

    let said = stand.end();
    assert_eq!(
        said,
        Said::Answer(LifecycleAnswer::ForkEnded {
            run: SIDE.into(),
            outcome: ReplayEnd::Certified,
            lost: 0,
        })
    );
    let side = stand.side();
    let kinds = Stand::kinds(&side);
    assert_eq!(kinds[0], "load");
    assert_eq!(
        kinds.iter().filter(|kind| **kind == "replay.fed").count(),
        1
    );
    assert_eq!(kinds.last(), Some(&"unload"));
    let real = stand.real();
    assert_eq!(
        Stand::kinds(&real[before..]),
        ["fork.opened", "flush", "fork.closed"]
    );
    assert_eq!(
        real[before]["payload"],
        serde_json::json!({"run": SIDE, "source": {"session": "s-1", "run": "r-0", "through": 2}})
    );
    let flush = &real[before + 1];
    assert!(flush.get("turn").is_none(), "{flush}");
    assert_eq!(
        flush["payload"],
        serde_json::json!({"keep": 0, "resident_before": 80, "resident_after": 2, "scale": null})
    );
    assert_eq!(
        real[before + 2]["payload"],
        serde_json::json!({"run": SIDE, "outcome": {"kind": "certified"}, "lost": 0})
    );
    {
        let read = stand.read.lock().unwrap();
        let at = |word: &str| read.iter().position(|line| line.contains(word)).unwrap();
        let (begun, ended) = (at(r#""ask":"fork""#), at(r#""ask":"end_fork""#));
        assert!(begun >= from);
        let own = r#""run":"r-1","#;
        assert!(
            !read[begun + 1..ended]
                .iter()
                .any(|line| line.contains(own) && line.contains("envelope")),
            "{read:#?}"
        );
        assert!(
            read[begun + 1..ended]
                .iter()
                .any(|line| line.contains(SIDE) && line.contains(r#""turn.closed""#))
        );
    }
    let third_loop = stand.loop_pid().expect("the real run's new loop");
    assert!(first_loop != second_loop && second_loop != third_loop && first_loop != third_loop);
    let delta = stand.entered.turn(3, "Go on.");
    let sent = serde_json::to_string(&delta).unwrap();
    assert!(sent.contains("the plan"), "the talk is read back: {sent}");
    let real = stand.real();
    let next = real[before + 3..]
        .iter()
        .find(|event| event["kind"] == "turn.started")
        .expect("a turn");
    assert_eq!(next["turn"], "t-2");
    assert_eq!(stand.engine("reopened"), 2);
}

/// **A fork alone is no work of the run's** (FK4), and where no turn had asked
/// the model there is no count and so no `flush`.
///
/// Perturbations: count one of the three lines as work; write a `flush` of a
/// count that nobody held.
#[test]
fn a_fork_alone_leaves_an_idle_run_idle() {
    let mut stand = stand();
    let before = stand.real().len();
    assert!(stand.run().recorder.idle());
    stand.forked();
    stand.end();
    assert!(stand.run().recorder.idle());
    let real = stand.real();
    assert_eq!(
        Stand::kinds(&real[before..]),
        ["fork.opened", "fork.closed"]
    );
    // The member's own file is a source of the tables too.
    let said = stand.ask_fork(Asks {
        lines: false,
        ..Asks::default()
    });
    assert!(
        matches!(&said, Said::Answer(LifecycleAnswer::Forking { .. })),
        "{said:?}"
    );
}

/// **A line that names a run is a turn of that run or of none** (FK8): of the
/// real one it is refused in a fork, and of the side run after it. A report of
/// the real run's reply is refused in a fork too.
///
/// Perturbations: judge the name nowhere; judge it against the real run
/// throughout.
#[test]
fn a_line_that_names_another_run_opens_no_turn() {
    let mut stand = stand();
    let other = "the line is meant for another run";
    let to = |run: &str| serde_json::json!({"text": "Hello.", "run": run});
    assert_eq!(stand.say(1, to("r-1"))["kind"], "answered");
    assert_eq!(stand.say(2, to(SIDE))["reason"], other);
    stand.forked();
    let refused = stand.say(3, to("r-1"));
    assert_eq!(refused["reason"], other);
    assert!(refused.get("turn").is_none(), "{refused}");
    let report = serde_json::json!({"delivered": {"run": "r-1",
        "exchange": {"opener": "gate", "ordinal": 1}}});
    assert_eq!(
        stand.say(4, report)["reason"],
        "the report names another run of this agent"
    );
    assert_eq!(stand.say(5, to(SIDE))["kind"], "answered");
    stand.end();
    assert_eq!(stand.say(6, to(SIDE))["reason"], other);
    assert_eq!(stand.say(7, to("r-1"))["kind"], "answered");
    let refusals: Vec<_> = stand.real();
    let refusals: Vec<_> = refusals
        .iter()
        .filter(|event| event["kind"] == "refusal")
        .map(|event| event["payload"].to_string())
        .collect();
    assert_eq!(refusals.len(), 2, "{refusals:?}");
    assert!(refusals.iter().all(|said| said.contains("other_run")));
}

/// **A fork that fails before the new context stands leaves the run as it
/// was** (the steps of F1, and FK6): the trace says that it kept its context,
/// the loop's process is the same one, and no `flush` stands. Each cause has
/// the word that it is refused by.
///
/// Perturbations: end the loop before the new context stands; say `stopped`
/// for `context_kept`; leave the second set standing.
#[test]
fn a_fork_that_fails_early_changes_nothing() {
    let refused = |cause| {
        Said::Refusal(LifecycleRefusal::ForkRefused {
            cause,
            recorded: None,
            declared: None,
            needed: None,
            free: None,
        })
    };
    type Case = (&'static str, fn(&mut Stand) -> Asks, Said, bool);
    let cases: [Case; 5] = [
        (
            "the member's file does not reach the cut",
            |stand| {
                stand.script.lock().unwrap().fork = r#"{"answer":{"fork":{"refused":"cut"}}}"#;
                Asks::default()
            },
            refused(ForkInput::Cut),
            false,
        ),
        (
            "the lines do not land",
            |stand| {
                stand.script.lock().unwrap().fork = r#"{"answer":{"fork":{"refused":"landing"}}}"#;
                Asks::default()
            },
            refused(ForkInput::Replay(ReplayInput::Stream)),
            false,
        ),
        (
            "another prompt",
            |_| Asks {
                prompt: "You are Ada.",
                ..Asks::default()
            },
            refused(ForkInput::Replay(ReplayInput::Stream)),
            true,
        ),
        (
            "another save point",
            |stand| {
                stand.script.lock().unwrap().restored = r#"{"answer":{"restored":{"lineage":{"digest":"cd","run":"r-9","sequence":5,"turn":1,"files":null}}}}"#;
                Asks::default()
            },
            Said::Refusal(LifecycleRefusal::DescriptorsUnusable),
            true,
        ),
        (
            "no room for the context",
            |stand| {
                std::fs::write(stand.entered.root.0.join("reopen"), "refuses").unwrap();
                Asks::default()
            },
            refused(ForkInput::Replay(ReplayInput::Context)),
            true,
        ),
    ];
    for (case, arrange, expected, made) in cases {
        let mut stand = stand();
        stand.entered.turn(1, "What is the plan?");
        let before = stand.real().len();
        let same = stand.loop_pid();
        let asks = arrange(&mut stand);
        assert_eq!(stand.ask_fork(asks), expected, "{case}");
        let real = stand.real();
        assert_eq!(
            Stand::kinds(&real[before..]),
            ["fork.opened", "fork.closed"],
            "{case}"
        );
        assert_eq!(
            real[before + 1]["payload"]["outcome"],
            serde_json::json!({"kind": "context_kept"}),
            "{case}"
        );
        let ended = |line: &String| line.contains(r#""ask":"end_fork""#);
        assert_eq!(stand.read.lock().unwrap().iter().any(ended), made, "{case}");
        assert_eq!(stand.loop_pid(), same, "{case}");
        let went_on = stand.say(2, serde_json::json!({"text": "Go on."}));
        assert_eq!(went_on["turn"], "t-2", "{case}");
        let side = stand.side();
        let kinds = Stand::kinds(&side);
        assert_eq!(
            kinds.first() == Some(&"load"),
            kinds.last() == Some(&"unload"),
            "{case}: {kinds:?}"
        );
    }
}

/// **What is asked at the wrong time is refused** (the table of section 6.3):
/// an end where no fork stands, a second fork, and a save point in one (FK2). A
/// fork's stream that is not whole is refused before the trace says anything.
///
/// Perturbations: drop one precondition of `make_fork`; take a save point of
/// the second set.
#[test]
fn a_fork_refuses_what_it_has_no_place_for() {
    let mut stand = stand();
    let out = Said::Refusal(LifecycleRefusal::OutOfOrder);
    assert_eq!(stand.end(), out);
    stand.forked();
    let second = Asks::default();
    let forks = |stand: &mut Stand| {
        let real = stand.real();
        Stand::kinds(&real)
            .iter()
            .filter(|kind| **kind == "fork.opened")
            .count()
    };
    let (mut named, bytes) = streams(second.prompt, &second.paths, None);
    let directive = |named| LifecycleDirective::Fork {
        cause: weaver_types::Cause { uid: 7 },
        run: weaver_types::RunId("r-1-other".into()),
        replay: Box::new(named),
        lineage: lineage("ab", "r-9", 5, 1),
    };
    let (done, said) = stand.direct(directive(named.clone()), [None, None, None]);
    done.expect("the run stands");
    assert_eq!(said, out);
    let cause = weaver_types::Cause { uid: 7 };
    let save = LifecycleDirective::SavePoint { cause };
    let (_, said) = stand.direct(save, [None, None, None]);
    assert_eq!(said, out);
    let (_, said) = stand.direct(LifecycleDirective::Stop { cause }, [None, None, None]);
    assert_eq!(said, Said::Answer(LifecycleAnswer::AtRest));
    stand.end();
    assert_eq!(forks(&mut stand), 1);

    named.sha256 = "0".repeat(64);
    let fds = || {
        let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
        std::mem::forget(far);
        [
            Some(OwnedFd::from(near)),
            Some(super::seeding::memfd_holding(
                &bytes,
                super::seeding::every_seal(),
            )),
            Some(OwnedFd::from(std::fs::File::open("/dev/null").unwrap())),
        ]
    };
    let (_, said) = stand.direct(directive(named), fds());
    assert!(
        matches!(
            said,
            Said::Refusal(LifecycleRefusal::ForkRefused {
                cause: ForkInput::Replay(ReplayInput::Stream),
                ..
            })
        ),
        "{said:?}"
    );
    assert_eq!(forks(&mut stand), 1, "the trace says nothing of it");
}

/// **A run that has a further model is not forked**, since nothing feeds one
/// again: the refusal names the declaration's own table, and the trace says
/// nothing.
///
/// Perturbation: drop the check in `make_fork`, and the fork stands.
#[test]
fn a_run_with_a_further_model_is_not_forked() {
    let mut stand = stand();
    stand.run().consults.push(ConsultArm::idle("second"));
    let said = stand.ask_fork(Asks::default());
    let named = weaver_types::FieldName("spu-instruction.consults".into());
    let field = Some(named);
    assert_eq!(
        said,
        Said::Refusal(LifecycleRefusal::ConfigInvalid { field })
    );
    stand.run().consults.clear();
    let real = stand.real();
    assert!(!Stand::kinds(&real).contains(&"fork.opened"));
}

/// **A side run whose feeding does not come out again is shut** (FK5): no loop
/// stands, a line is refused by the fork's own words, and the end still puts
/// the real run back.
///
/// Perturbations: stand the loop whatever the outcome; refuse by the words of
/// a load that is rolled back.
#[test]
fn a_side_run_that_is_not_certified_serves_nothing() {
    for (path, certified) in [(DIFFERS, false), (FAULTS, false)] {
        let mut stand = stand();
        stand.ask_fork(Asks {
            paths: vec![3, path],
            ..Asks::default()
        });
        stand
            .entered
            .harness
            .feed(&mut None)
            .expect("the run stands");
        assert_eq!(stand.outcome() == Some(ReplayEnd::Certified), certified);
        assert!(stand.loop_pid().is_none(), "{path}");
        let refused = stand.say(1, serde_json::json!({"text": "Hello."}));
        assert_eq!(refused["reason"], "the agent stands in a fork");
        let refused = stand.say(2, serde_json::json!({"text": "Hello.", "run": "r-1"}));
        assert_eq!(refused["reason"], "the line is meant for another run");
        let Said::Answer(LifecycleAnswer::ForkEnded { outcome, .. }) = stand.end() else {
            panic!("it ends");
        };
        assert_ne!(outcome, ReplayEnd::Certified);
        let served = stand.say(3, serde_json::json!({"text": "Hello."}));
        assert_eq!(served["kind"], "answered");
    }
}

/// **The loop of a side run is not replaced** (section 6.3): one that dies
/// shuts it, and the real run's stands again after the end.
///
/// Perturbation: start a fresh copy, as a run beside no other does.
#[test]
fn a_side_runs_loop_is_not_replaced() {
    let mut stand = stand();
    stand.forked();
    let pid = stand.loop_pid().expect("a loop");
    nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGKILL).expect("it is killed");
    std::thread::sleep(std::time::Duration::from_millis(50));
    let refused = stand.say(1, serde_json::json!({"text": "Hello."}));
    assert_eq!(refused["reason"], "the agent stands in a fork", "{refused}");
    assert!(stand.loop_pid().is_none());
    stand.end();
    let served = stand.say(2, serde_json::json!({"text": "Hello."}));
    assert_eq!(served["kind"], "answered");
}

/// **While a side run is fed** the world's lines are refused at once, `show`
/// tells the real run's facts and where the fork stands, and an end cancels the
/// feeding.
///
/// Perturbations: leave the gate out of the feeding's wait; tell the side run's
/// facts; hear `EndFork` after the feeding alone.
#[test]
fn a_feeding_is_seen_and_refuses_and_ends() {
    let mut stand = stand();
    stand.ask_fork(Asks {
        paths: vec![3, WAITS],
        ..Asks::default()
    });
    stand.send_line(9, serde_json::json!({"text": "Hello."}));
    let (tell, heard) = std::sync::mpsc::channel();
    let fed = stand.feed_under("refed\":\"t-2", move |admin| {
        directed(&admin, 1, LifecycleDirective::Observe);
        tell.send(admin.recv().expect("an answer").payload).unwrap();
        directed(&admin, 2, LifecycleDirective::EndFork);
        tell.send(admin.recv().expect("an answer").payload).unwrap();
    });
    fed.expect("the run stands");
    assert_eq!(stand.close()["reason"], "the agent stands in a fork");
    let Said::Answer(LifecycleAnswer::State {
        load, fork, replay, ..
    }) = heard.recv().unwrap()
    else {
        panic!("a state");
    };
    assert_eq!(load.expect("facts").run.0, "r-1");
    assert!(replay.is_none());
    let fork = fork.expect("a fork stands");
    assert_eq!(
        (fork.run.as_str(), fork.turns, fork.done, fork.outcome),
        (SIDE, 2, 1, None)
    );
    assert_eq!(
        heard.recv().unwrap(),
        Said::Answer(LifecycleAnswer::ForkEnded {
            run: SIDE.into(),
            outcome: ReplayEnd::Stopped,
            lost: 0,
        })
    );
    assert!(stand.run().fork.is_none());
    assert_eq!(
        stand.say(10, serde_json::json!({"text": "Hello."}))["kind"],
        "answered"
    );
}

/// Answers the gate's side of a leave, on a thread of its own.
fn a_gate_that_lowers(stand: &mut Stand) -> std::thread::JoinHandle<()> {
    let (_, other) = OrganChannel::pair().expect("pair");
    let gate = std::mem::replace(&mut stand.entered.gate, other.into_channel());
    std::thread::spawn(move || {
        while let Ok(asked) = gate.recv() {
            let answer = match asked.payload {
                Said::Directive(LifecycleDirective::Quiesce) => LifecycleAnswer::GateQuiesced,
                Said::Directive(LifecycleDirective::Lower) => LifecycleAnswer::GateStopped,
                _ => continue,
            };
            let _ = gate.send(&OrganEnvelope {
                exchange: asked.exchange,
                position: Position::Close,
                payload: Said::Answer(answer),
            });
        }
    })
}

/// **A leave cuts the fork and saves the real run** (the cut): the side run's
/// trace closes, no context is made and no `flush` is written, no wind-down
/// turn runs, the save point is asked for once the second set is gone (FK2),
/// and the answer names the fork that was cut. The same from a feeding.
///
/// Perturbations: take the save point before the cut; run the wind-down; make
/// the real run's context first; leave the cut out of the answer.
#[test]
fn a_leave_cuts_the_fork_and_saves_the_run() {
    for (forced, fed) in [(false, true), (true, true), (false, false)] {
        let mut stand = stand();
        stand.entered.turn(1, "What is the plan?");
        let before = stand.real().len();
        let said = if fed {
            stand.forked();
            let gate = a_gate_that_lowers(&mut stand);
            let (done, said) = stand.direct(leaving(forced), [None, None, None]);
            assert!(matches!(done, Ok(Some(Outcome::Left))), "{done:?}");
            drop(gate);
            said
        } else {
            stand.ask_fork(Asks {
                paths: vec![3, WAITS],
                ..Asks::default()
            });
            let gate = a_gate_that_lowers(&mut stand);
            let (tell, heard) = std::sync::mpsc::channel();
            let left = stand.feed_under("refed\":\"t-2", move |admin| {
                directed(&admin, 1, leaving(forced));
                tell.send(admin.recv().expect("an answer").payload).unwrap();
            });
            left.expect("the leave is carried out");
            drop(gate);
            heard.recv().unwrap()
        };
        let Said::Answer(LifecycleAnswer::Left {
            save_point,
            no_state,
            fork_cut,
            ..
        }) = said
        else {
            panic!("{said:?}");
        };
        assert!(save_point.is_some() && !no_state);
        assert_eq!(
            fork_cut,
            Some(ForkCut {
                run: SIDE.into(),
                lost: 0
            })
        );
        assert_eq!(stand.engine("reopened"), 1);
        let side = stand.side();
        assert_eq!(Stand::kinds(&side).last(), Some(&"unload"));
        let real = crate::scratch::read_sink(&stand.entered.root.0.join("trace.ndjson")).unwrap();
        let real: Vec<serde_json::Value> = real
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let kinds = Stand::kinds(&real[before..]);
        assert_eq!(kinds[..2], ["fork.opened", "fork.closed"], "{kinds:?}");
        assert!(!kinds.contains(&"flush") && !kinds.contains(&"turn.started"));
        assert_eq!(kinds.last(), Some(&"unload"));
        let read = stand.read.lock().unwrap();
        let at = |word: &str| read.iter().position(|line| line.contains(word));
        assert!(
            at(r#""ask":"end_fork""#) < at(r#"{"ask":{"snapshot""#),
            "{read:?}"
        );
    }
}

/// **A side trace that takes no more ends the fork and not the service**
/// (section 6.3): the caller of the turn that it broke is answered, the lines
/// that were not written are counted, and the real run goes on. **The real
/// run's own trace ends service**, as in every run.
///
/// Perturbations: end service on the side sink; leave the caller waiting; count
/// no lost line; watch the side run's flow alone.
#[test]
fn a_side_sink_that_fails_ends_the_fork_alone() {
    use std::net::Shutdown;
    let mut stand = stand();
    stand.forked();
    let service = crate::scratch::sink_service(&stand.side_path());
    service.shutdown(Shutdown::Both).expect("it is shut");
    stand.send_line(1, serde_json::json!({"text": "Hello."}));
    if let Err(fault) = stand.entered.harness.serve_gate_wake(&mut None) {
        assert!(stand.entered.harness.side_ends(&fault), "{fault:?}");
    }
    assert_eq!(stand.close()["kind"], "stopped");
    stand.entered.harness.fork_holds().expect("service goes on");
    assert!(stand.run().fork.is_none());
    let real = stand.real();
    let closed = &real.last().expect("a line")["payload"];
    assert!(closed["lost"].as_u64() > Some(0), "{closed}");
    let served = stand.say(2, serde_json::json!({"text": "Hello."}));
    assert_eq!(served["kind"], "answered");

    stand.forked();
    let service = crate::scratch::sink_service(&stand.entered.root.0.join("trace.ndjson"));
    service.shutdown(Shutdown::Both).expect("it is shut");
    let by = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while stand.entered.harness.service_holds().is_ok() {
        assert!(std::time::Instant::now() < by, "nobody saw the sink end");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// **A process that dies in a fork cuts it** (section 6.3): the engine's death
/// and the gate's are told on the real run's trace, after `fork.closed`, and
/// the run then stands as it does without a fork. A dead member ends service.
///
/// Perturbations: author the death on the side run; keep the fork; serve on
/// over a dead member.
#[test]
fn a_death_in_a_fork_cuts_it() {
    for engine in [true, false] {
        let mut stand = stand();
        stand.entered.turn(1, "What is the plan?");
        let before = stand.real().len();
        if engine {
            stand.ask_fork(Asks {
                paths: vec![DIES],
                ..Asks::default()
            });
            stand
                .entered
                .harness
                .feed(&mut None)
                .expect("the run stands");
            assert!(stand.run().spu.is_none());
        } else {
            stand.forked();
            let (_, other) = OrganChannel::pair().expect("pair");
            stand.entered.gate = other.into_channel();
            let served = stand.entered.harness.serve_gate_wake(&mut None);
            // A test has no `tools/` to empty, so the death may end service.
            let _ = served;
        }
        assert!(stand.run().fork.is_none());
        let real = stand.real();
        assert_eq!(
            Stand::kinds(&real[before..]),
            ["fork.opened", "fork.closed", "fault"],
            "engine: {engine}"
        );
    }
    let mut stand = stand();
    stand.forked();
    stand.script.lock().unwrap().end = Some("");
    let member = stand.run().state.as_mut().expect("a member");
    assert!(!member.ask_end_fork(SIDE), "it is gone");
    assert!(stand.entered.harness.fork_holds().is_err());
}

/// **A real run whose new context does not come is a run without a model**
/// (section 6.3): the fork is closed, no `flush` stands, and a line is refused.
///
/// Perturbation: write the `flush` before the engine answered.
#[test]
fn a_real_run_that_gets_no_context_back_has_no_model() {
    let mut stand = stand();
    stand.entered.turn(1, "What is the plan?");
    let before = stand.real().len();
    stand.forked();
    std::fs::write(stand.entered.root.0.join("reopen"), "dies").unwrap();
    let said = stand.end();
    assert!(
        matches!(&said, Said::Answer(LifecycleAnswer::ForkEnded { .. })),
        "{said:?}"
    );
    let real = stand.real();
    assert_eq!(
        Stand::kinds(&real[before..]),
        ["fork.opened", "fork.closed", "fault"]
    );
    let refused = stand.say(2, serde_json::json!({"text": "Hello."}));
    assert_eq!(refused["reason"], "no model is resident");
}
