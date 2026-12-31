//! A turn's tool time (`weaver-coordinator-Spec` section 6, the operator's
//! approval of 2026-12-25), on a clock the peers drive: no test here sleeps.
use super::tests::{send_decode_frame, shell_con_grant, tempfile, test_listener};
use super::*;
use crate::tools::tests::GrantedFor as _;
use nix::sys::socket::{AddressFamily, MsgFlags, SockFlag, SockType, recv, socketpair};
use std::os::fd::AsRawFd;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use weaver_trace::{Recorder, RunRef, SessionRef};
use weaver_types::{Finish, Generation, KillCause, SessionId, ToolOutcome};

/// A monotonic clock that moves only when a peer moves it.
#[derive(Clone)]
struct Driven {
    base: Instant,
    past: Arc<AtomicU64>,
}

impl Driven {
    fn new() -> Self {
        Self {
            base: Instant::now(),
            past: Arc::default(),
        }
    }

    fn pass(&self, time: Duration) {
        let nanos = u64::try_from(time.as_nanos()).expect("a test's time");
        self.past.fetch_add(nanos, Ordering::SeqCst);
    }

    fn now(&self) -> Instant {
        self.base + Duration::from_nanos(self.past.load(Ordering::SeqCst))
    }
}

/// One scripted call: the tool asked, how long the gate takes over it and
/// what the gate answers.
#[derive(Clone)]
struct Call {
    tool: &'static str,
    takes: Duration,
    answer: ToolOutcome,
}

fn call(tool: &'static str, takes: Duration, answer: ToolOutcome) -> Call {
    Call {
        tool,
        takes,
        answer,
    }
}

fn ran(tool: &'static str, millis: u64) -> Call {
    let content = "ran".into();
    call(
        tool,
        Duration::from_millis(millis),
        ToolOutcome::Result { content },
    )
}

fn clocked_out(tool: &'static str, millis: u64) -> Call {
    let (partial, by) = (Some("partial".into()), KillCause::Clock);
    call(
        tool,
        Duration::from_millis(millis),
        ToolOutcome::Killed { partial, by },
    )
}

/// A decode's rounds, each the calls one generation asks.
type Decode = Vec<Vec<Call>>;

/// What the turns left, in the order the calls were asked.
struct Left {
    /// Each call that crossed the gate: its place in the script and its clock.
    sent: Vec<(usize, u64)>,
    /// Each tool-result content the model was given.
    results: Vec<String>,
    /// The `tool_call.started` and `tool_call.completed` events.
    started: Vec<serde_json::Value>,
    completed: Vec<serde_json::Value>,
    /// Each turn's outcome text.
    emissions: Vec<String>,
    /// Whether a call of shell-con's tools was sent.
    files_touched: bool,
}

impl Left {
    /// The call at `place` closed `Refused` for the turn's time, in this
    /// crate's word, with nothing sent.
    fn refused_for_time(&self, place: usize) {
        assert!(self.sent.iter().all(|(sent, _)| *sent != place), "{place}");
        for words in [
            "the call was refused: ",
            "this turn's tool time is used up",
            "nothing ran",
            "No further tool call runs in this turn",
            "Answer with what you have",
        ] {
            assert!(self.results[place].contains(words), "{words}");
        }
        assert_eq!(self.completed[place]["subsystem"], "coordinator");
        let outcome = self.completed[place]["payload"].to_string();
        assert!(outcome.contains("refused"), "{outcome}");
        assert!(outcome.contains("tool time is used up"), "{outcome}");
    }
}

/// A generation of the decode peer: the calls it asks, by their places in the
/// script, or the answer where it asks none.
fn generation(calls: &[(usize, &'static str)]) -> weaver_types::TokenAnswer {
    let raw = |text: &str| serde_json::value::RawValue::from_string(text.to_string()).unwrap();
    let content = if calls.is_empty() {
        vec![ContentBlock::Text {
            text: "answered.".into(),
        }]
    } else {
        calls
            .iter()
            .map(|(place, tool)| {
                ContentBlock::ToolCall(weaver_traits::ToolCall {
                    name: (*tool).into(),
                    arguments: place.to_string(),
                })
            })
            .collect()
    };
    weaver_types::TokenAnswer::Generated(Generation {
        invalid_utf8: Vec::new(),
        unrecovered: vec![],
        content,
        emission: if calls.is_empty() { "answered." } else { "" }.into(),
        finish: Finish::Completed,
        resident: 64,
        capacity: 4096,
        request: raw(r#"{"rendered":"r","template":"qwen2","sampling":{}}"#),
        measurement: raw(
            r#"{"model":"m","weights_hash":"h","input_tokens":[1],"output_tokens":[2],"blocks":[{"label":"turn-delta","start":0,"end":1}],"timings":{"prefill_ns":"1","decode_ns":"2"}}"#,
        ),
        scale: None,
        difference: None,
    })
}

/// Runs `turns`, each a pass of its decodes, under `granted`. The gate's peer
/// takes each call's time off the driven clock and answers as scripted, and
/// the model's peer takes 100 seconds over every generation, which spends no
/// tool time. A decode of more rounds than the bound answers with a call.
fn drive(granted: crate::tools::GrantedTools, turns: &[Vec<Decode>]) -> Left {
    drive_ending(granted, turns, &[])
}

/// [`drive`], the decodes `at_bound` names by turn and place ending with a call
/// the turn's round bound leaves unrun.
fn drive_ending(
    granted: crate::tools::GrantedTools,
    turns: &[Vec<Decode>],
    at_bound: &[(usize, usize)],
) -> Left {
    let clock = Driven::new();
    let script: Vec<Call> = turns
        .iter()
        .flatten()
        .flatten()
        .flatten()
        .cloned()
        .collect();
    let mut place = 0;
    let mut generations = Vec::new();
    let named = turns.iter().enumerate().flat_map(|(turn, decodes)| {
        let named = decodes.iter().enumerate();
        named.map(move |(place, rounds)| ((turn, place), rounds))
    });
    for (at, rounds) in named {
        for round in rounds {
            let calls: Vec<_> = round
                .iter()
                .enumerate()
                .map(|(index, call)| (place + index, call.tool))
                .collect();
            place += round.len();
            generations.push(generation(&calls));
        }
        if rounds.len() <= crate::tools::MAX_TOOL_ROUNDS && !at_bound.contains(&at) {
            generations.push(generation(&[]));
        }
    }

    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);
    let models = clock.clone();
    let peer = std::thread::spawn(move || {
        let mut results = Vec::new();
        let mut buf = vec![0u8; 65536];
        for generation in generations {
            let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
            let directive = serde_json::from_slice(&buf[..n]).expect("the append parses");
            let weaver_types::TokenDirective::AppendAndGenerate { delta, .. } = directive else {
                panic!("an append");
            };
            for message in &delta {
                for block in &message.content {
                    if let ContentBlock::ToolResult(block) = block {
                        results.push(block.content.clone());
                    }
                }
            }
            models.pass(Duration::from_secs(100));
            let bytes = serde_json::to_vec(&generation).expect("the answer renders");
            send_decode_frame(far.as_raw_fd(), &bytes);
        }
        results
    });

    let (gate_near, gate_child) = crate::channel::OrganChannel::pair().expect("gate pair");
    let gates = clock.clone();
    let gate_peer = std::thread::spawn(move || {
        let gate_far = gate_child.into_channel();
        let mut sent = Vec::new();
        // The harness's end closes after the turns.
        while let Ok(envelope) = gate_far.recv() {
            let weaver_types::Payload::Tool(execution) = envelope.payload else {
                panic!("the exchange carries the call");
            };
            let place: usize = execution.arguments.parse().expect("its place");
            assert_eq!(execution.name.0, script[place].tool);
            sent.push((place, execution.clock_ms));
            gates.pass(script[place].takes);
            gate_far
                .send(&weaver_types::OrganEnvelope {
                    exchange: envelope.exchange,
                    position: weaver_types::Position::Close,
                    payload: weaver_types::Payload::ToolAnswer(script[place].answer.clone()),
                })
                .expect("the answer closes");
        }
        sent
    });

    let mut recorder = loaded_record();
    let author = Author::new(&SessionId("s-t".into()), &weaver_types::RunId("r-1".into()));
    let (mut turn_ordinal, mut turn_in_flight) = (0, None);
    let (mut gate_ordinal, mut held) = (0, std::collections::VecDeque::new());
    let (listener, _dir) = test_listener();
    let mut fullness = crate::contexts::Contexts::default();
    let mut pressure_reported = false;
    let load_facts = test_load_facts();
    let now = || clock.now();
    let mut emissions = Vec::new();
    let mut files_touched = false;
    // A seat is granted per turn, as the serve loop grants one.
    for decodes in turns {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            Some(GatePort {
                channel: &gate_near,
                ordinal: &mut gate_ordinal,
                held: &mut held,
                tools: None,
                shell_con: None,
                contained: None,
                granted,
                called: Some(&mut files_touched),
                now: &now,
            }),
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(test_carried()),
        );
        ports.open_pass("the request").expect("the pass opens");
        for _ in decodes {
            let delta = vec![Message {
                role: Role::User,
                content: vec![ContentBlock::Text { text: "go".into() }],
            }];
            let decoded = ports.decode(delta, None, None, None);
            assert!(matches!(decoded, Decoded::Generated(_)), "{decoded:?}");
        }
        let closed = ports
            .close_pass(PassEnd::Decode(decodes.len() as u64))
            .expect("the pass closes");
        emissions.push(closed.emission);
    }
    let results = peer.join().expect("the decode peer finishes");
    drop(gate_near);
    let sent = gate_peer.join().expect("the gate peer finishes");
    let events = |kind| {
        recorder
            .structure()
            .expect("the serving record")
            .by_kind(kind)
            .map(|event| serde_json::from_str(&event.line).expect("a line"))
            .collect::<Vec<serde_json::Value>>()
    };
    Left {
        sent,
        results,
        started: events(Kind::ToolCallStarted),
        completed: events(Kind::ToolCallCompleted),
        emissions,
        files_touched,
    }
}

/// A record with its load event authored.
fn loaded_record() -> crate::record::Record {
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            tempfile(),
            RunRef("r-1".into()),
            SessionRef("s-t".into()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    Author::new(&SessionId("s-t".into()), &weaver_types::RunId("r-1".into()))
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
                beside: None,
                loops: Vec::new(),
                residual_readout: false,
                field: None,
                surprisal: false,
                tee: Some(weaver_trace::Election::default()),
                state_member: false,
                declaration: Default::default(),
                lineage: None,
                reset: None,
                stack: Default::default(),
                boundary: None,
                cause: weaver_trace::Cause { uid: 0 },
                library_path: None,
                state_store: Default::default(),
                composer: weaver_trace::LoopIdentity::compiled("test"),
                schema: None,
                turn_context: weaver_trace::TurnContext::Continuous,
                runner: None,
                shell_con: None,
                changes: None,
                files: None,
            }))),
        )
        .expect("load");
    recorder
}

/// The shell and both shell-con tools at the default clocks, in turns of
/// `seconds` of tool time.
fn granted(seconds: u64) -> crate::tools::GrantedTools {
    let grant = shell_con_grant(&["run_python", "write_file"], 240);
    crate::tools::GrantedTools::in_turns_of(true, Some(&grant), seconds)
}

/// **The calls of one turn share its tool time** (`weaver-coordinator-Spec`
/// section 6): under 180 seconds a `run_python` call is sent on 180 and not
/// its own 240, the second on what the first left, and a third, asked with
/// nothing left, is refused with nothing sent. It holds the same in one
/// round, over three rounds and over three decodes, every call started and
/// completed once, and the turn goes on to its answer each time. The second
/// call's containment runs 5 seconds past its kill and is counted.
///
/// Perturbations: send the greater of the two clocks, and the first call reads
/// 240; drop the sum at the answer, and the second reads 180; keep the sum in
/// the decode in place of the pass, and the three decodes read 180 each; drop
/// the refusal, and the third crosses.
#[test]
fn a_turns_calls_share_one_total_over_its_rounds_and_decodes() {
    let calls = [
        ran("run_python", 100_000),
        clocked_out("run_python", 85_000),
        ran("run_python", 1),
    ];
    let one = |call: &Call| vec![call.clone()];
    let shapes: [(&str, Vec<Decode>); 3] = [
        ("one round", vec![vec![calls.to_vec()]]),
        ("three rounds", vec![calls.iter().map(one).collect()]),
        (
            "three decodes",
            calls.iter().map(|call| vec![one(call)]).collect(),
        ),
    ];
    for (shape, turn) in shapes {
        let left = drive(granted(180), &[turn]);
        assert_eq!(left.sent, [(0, 180_000), (1, 80_000)], "{shape}");
        assert_eq!(left.results.len(), 3, "{shape}");
        assert_eq!(left.results[0], "ran", "{shape}");
        left.refused_for_time(2);
        assert_eq!(left.started.len(), 3, "{shape}");
        assert_eq!(left.completed.len(), 3, "{shape}");
        assert_eq!(left.emissions, ["answered."], "{shape}");
    }
}

/// **A kill at the turn's remainder reads apart from one at the call's own
/// clock** (`weaver-coordinator-Spec` section 6): the outcome on the record is the
/// same clock kill, and the text the model is given names the turn's total or
/// the clock. Where the two are equal the clock is the call's own.
///
/// Perturbation: word both the same, and one of the two rows fails.
#[test]
fn a_kill_at_the_turns_remainder_names_the_turns_total() {
    let own = "the command ran past the clock and was killed. Partial output before the kill:\n";
    let turns = "the turn's total tool time ran out and the command was killed. \
                 Partial output before the kill:\n";
    for (seconds, clock, words) in [
        (60, 30_000, own),
        (30, 30_000, own),
        (29, 29_000, turns),
        (1, 1_000, turns),
    ] {
        let left = drive(
            granted(seconds),
            &[vec![vec![vec![clocked_out("sh", clock)]]]],
        );
        assert_eq!(left.sent, [(0, clock)], "{seconds}");
        assert_eq!(left.results, [format!("{words}partial")], "{seconds}");
        let outcome = left.completed[0]["payload"].to_string();
        assert!(outcome.contains("clock"), "{outcome}");
        assert!(!outcome.contains("total tool time"), "{outcome}");
    }
}

/// **The least left that a call is sent with is one second**
/// (`weaver-coordinator-Spec` section 6): with exactly that left the call crosses
/// on 1000 ms, and with a nanosecond less it is refused, the remainder read
/// down to a whole millisecond.
///
/// Perturbations: refuse at the least itself, and the first row's call does
/// not cross; send on any remainder, and the second row's does.
#[test]
fn a_call_with_less_than_a_second_left_is_refused() {
    let first = |takes| {
        call(
            "run_python",
            takes,
            ToolOutcome::Result {
                content: "ran".into(),
            },
        )
    };
    let spent = Duration::from_secs(179);
    let left = drive(
        granted(180),
        &[vec![vec![vec![first(spent), ran("sh", 1)]]]],
    );
    assert_eq!(left.sent, [(0, 180_000), (1, 1_000)]);
    let spent = spent + Duration::from_nanos(1);
    let left = drive(
        granted(180),
        &[vec![vec![vec![first(spent), ran("sh", 1)]]]],
    );
    assert_eq!(left.sent, [(0, 180_000)]);
    left.refused_for_time(1);
}

/// **What counts** (`weaver-coordinator-Spec` section 6): the time a call takes at
/// the gate counts where the gate refuses it, and a call this crate refuses
/// takes none. A name the enter did not grant is refused as such with time
/// left and with none.
///
/// Perturbations: count a result's time alone, and the third call reads
/// 180000; judge the time before the name, and the last refusal names the
/// time.
#[test]
fn a_refusal_at_the_gate_counts_and_one_in_the_harness_does_not() {
    let refused = call(
        "run_python",
        Duration::from_secs(20),
        ToolOutcome::Refused {
            reason: "busy".into(),
        },
    );
    let calls = vec![
        refused,
        ran("bash", 0),
        ran("run_python", 160_000),
        ran("bash", 0),
        ran("sh", 0),
    ];
    let left = drive(granted(180), &[vec![vec![calls]]]);
    assert_eq!(left.sent, [(0, 180_000), (2, 160_000)]);
    for place in [1, 3] {
        assert!(left.results[place].contains("bash is not a tool"));
    }
    left.refused_for_time(4);
}

/// **A new turn starts whole** (`weaver-coordinator-Spec` section 6): after a turn
/// that used its time up, the next turn's first call is sent as a first
/// call's is.
///
/// Perturbation: keep the sum past the turn, and the second turn's call is
/// refused.
#[test]
fn a_new_turn_starts_with_all_its_tool_time() {
    let turn = || {
        vec![vec![vec![
            clocked_out("run_python", 180_000),
            ran("run_python", 1),
        ]]]
    };
    let left = drive(granted(180), &[turn(), turn()]);
    assert_eq!(left.sent, [(0, 180_000), (2, 180_000)]);
    left.refused_for_time(1);
    left.refused_for_time(3);
    assert_eq!(left.emissions, ["answered.", "answered."]);
}

/// **A model that keeps calling after the refusal meets the round bound**
/// (`weaver-coordinator-Spec` section 6): one call uses the turn's time up, every
/// later round's is refused with nothing sent, and the 33rd generation's call
/// is not executed, the turn closing on what the model last said.
///
/// Perturbation: raise `MAX_TOOL_ROUNDS`, and the peer's script ends before
/// the turn does.
#[test]
fn a_model_that_keeps_calling_is_ended_by_the_round_bound() {
    let mut rounds = vec![vec![clocked_out("sh", 5_000)]];
    rounds.extend(std::iter::repeat_n(vec![ran("sh", 1)], 32));
    let left = drive(granted(5), &[vec![rounds]]);
    assert_eq!(left.sent, [(0, 5_000)]);
    assert_eq!(left.completed.len(), 32);
    assert_eq!(left.results.len(), 32);
    (1..32).for_each(|place| left.refused_for_time(place));
    assert_eq!(left.emissions, [""]);
}

/// **The round bound is the turn's, over all its decodes** (the same
/// section): two decodes that each ask twenty rounds run 32 together, the
/// second ending at its twelfth, and the next turn has its rounds whole.
///
/// Perturbation: count each decode's rounds from zero, and the second decode
/// runs on into the next turn's script. Or start the second decode one round too
/// high, and as many calls run, but not the same ones.
#[test]
fn the_round_bound_is_shared_by_a_turns_decodes() {
    let rounds = |n| vec![vec![ran("sh", 1)]; n];
    let mut second = rounds(12);
    second.push(vec![ran("sh", 1)]);
    let left = drive_ending(
        granted(180),
        &[vec![rounds(20), second], vec![rounds(3)]],
        &[(0, 1)],
    );
    // The call at place 32 is the second decode's thirteenth, which no round runs.
    let places: Vec<usize> = left.sent.iter().map(|(place, _)| *place).collect();
    assert_eq!(places, (0..32).chain(33..36).collect::<Vec<_>>());
    assert_eq!(left.emissions, ["", "answered."]);
}

/// A graceful leave held on `connection`, its drain unbounded.
fn a_graceful_leave(connection: OrganChannel) -> PendingLeave {
    PendingLeave {
        connection,
        exchange: weaver_types::ExchangeId {
            opener: weaver_types::Opener::Admin,
            ordinal: 4,
        },
        cause: weaver_types::Cause { uid: 7 },
        rollback: false,
        forced_by: None,
        progress: crate::lifecycle_table::LeaveProgress {
            directed: crate::lifecycle_table::Leave::Graceful,
            leave: crate::lifecycle_table::Leave::Graceful,
            step: crate::lifecycle_table::LeaveStep::Draining,
        },
        drain_deadline: None,
        joins: Vec::new(),
    }
}

/// **A leave is judged before the turn's time** (`weaver-coordinator-Spec`
/// section 6): with the time used up and a leave held, the call closes killed
/// by the unload, since a later turn could run it, and is not refused.
///
/// Perturbation: judge the time whatever is held, and the call reads refused.
#[test]
fn a_call_asked_after_the_leave_is_the_unloads_with_no_time_left() {
    for (leaving, words) in [
        (true, "interrupted by the agent's unload"),
        (false, "tool time is used up"),
    ] {
        let (near, _far) = socketpair(
            AddressFamily::Unix,
            SockType::SeqPacket,
            None,
            SockFlag::SOCK_CLOEXEC,
        )
        .expect("socketpair");
        let decode = crate::channel::decode_from_owned(near);
        let (gate_near, _gate_child) = crate::channel::OrganChannel::pair().expect("gate pair");
        let (verb, _admin) = crate::channel::OrganChannel::pair().expect("verb pair");
        let mut leave = leaving.then(|| a_graceful_leave(verb));
        let mut recorder = loaded_record();
        let author = Author::new(&SessionId("s-t".into()), &weaver_types::RunId("r-1".into()));
        let (mut turn_ordinal, mut turn_in_flight) = (0, None);
        let (mut gate_ordinal, mut held) = (0, std::collections::VecDeque::new());
        let (listener, _dir) = test_listener();
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            Some(GatePort {
                channel: &gate_near,
                ordinal: &mut gate_ordinal,
                held: &mut held,
                tools: None,
                shell_con: None,
                contained: None,
                granted: granted(180),
                called: None,
                now: &Instant::now,
            }),
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(test_carried()),
        );
        ports.hold_leave(&mut leave, None);
        let turn = ports.open_pass("the request").expect("the pass opens");
        ports.pass.as_mut().expect("the pass").tool_time = Duration::from_secs(180);
        let asked = weaver_traits::ToolCall {
            name: "sh".into(),
            arguments: "{}".into(),
        };
        let result = ports
            .execute_call(&turn, &asked, &mut None)
            .expect("the call closes");
        let content = result.block().content;
        assert!(content.contains(words), "{leaving}: {content}");
    }
}

/// **A sent call of shell-con's tools is noted, whatever it answers**, and no
/// other call is: the next save point saves the files. Perturbation: note
/// every call, or none.
#[test]
fn only_a_sent_call_of_shell_cons_tools_is_noted() {
    let one = |call: Call| drive(granted(240), &[vec![vec![vec![call]]]]).files_touched;
    let failed = ToolOutcome::Errored {
        detail: r#"{"word":"start_failed"}"#.into(),
    };
    assert!(one(ran("run_python", 1)));
    assert!(one(call("write_file", Duration::from_millis(1), failed)));
    assert!(!one(ran("sh", 1)));
}

/// **A gate that answers `shell_con_lost` and hangs up ends the turn at the
/// call**, and the word from a gate that stands does not. Perturbations: end
/// no turn on the word; end it with no hang-up.
#[test]
fn a_gate_that_lost_shell_con_ends_the_turn_at_the_call() {
    for hangs_up in [true, false] {
        let (gate_near, gate_child) = crate::channel::OrganChannel::pair().expect("gate pair");
        let gate_peer = std::thread::spawn(move || {
            let gate_far = gate_child.into_channel();
            let envelope = gate_far.recv().expect("the call");
            gate_far
                .send(&weaver_types::OrganEnvelope {
                    exchange: envelope.exchange,
                    position: weaver_types::Position::Close,
                    payload: weaver_types::Payload::ToolAnswer(ToolOutcome::Errored {
                        detail: r#"{"word":"shell_con_lost","detail":"gone"}"#.into(),
                    }),
                })
                .expect("the answer closes");
            if !hangs_up {
                // Holds its end until the coordinator loop drops its own.
                let _ = gate_far.recv();
            }
        });
        let (near, far) = socketpair(
            AddressFamily::Unix,
            SockType::SeqPacket,
            None,
            SockFlag::SOCK_CLOEXEC,
        )
        .expect("socketpair");
        let decode = crate::channel::decode_from_owned(near);
        let peer = std::thread::spawn(move || {
            let mut buf = vec![0u8; 65536];
            // The second round's generation is asked only of a turn that goes on.
            for calls in [&[(0, "run_python")][..], &[]] {
                let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
                if n == 0 {
                    return;
                }
                let bytes = serde_json::to_vec(&generation(calls)).expect("renders");
                send_decode_frame(far.as_raw_fd(), &bytes);
            }
        });
        let mut recorder = loaded_record();
        let author = Author::new(&SessionId("s-t".into()), &weaver_types::RunId("r-1".into()));
        let (mut turn_ordinal, mut turn_in_flight) = (0, None);
        let (mut gate_ordinal, mut held) = (0, std::collections::VecDeque::new());
        let (listener, _dir) = test_listener();
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            Some(GatePort {
                channel: &gate_near,
                ordinal: &mut gate_ordinal,
                held: &mut held,
                tools: None,
                shell_con: None,
                contained: None,
                granted: granted(240),
                called: None,
                now: &Instant::now,
            }),
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(test_carried()),
        );
        let delta = vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text { text: "go".into() }],
        }];
        let outcome = ports.turn("the request", delta);
        if hangs_up {
            assert!(
                matches!(outcome, Err(TurnError::ChannelLost)),
                "{outcome:?}"
            );
        } else {
            assert_eq!(outcome.expect("the turn completes").emission, "answered.");
        }
        drop(ports);
        drop(decode);
        drop(gate_near);
        peer.join().expect("the decode peer finishes");
        gate_peer.join().expect("the gate peer finishes");
    }
}
