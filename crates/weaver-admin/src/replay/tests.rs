//! `replay`'s own judgments, one case for each (`weaver-admin-Spec` section
//! 4.2), and the marker's rule for a run that writes none.

use super::*;
use crate::tests::{
    TEST_UNLOAD_BOUNDS, left_forced, recording_worker, scratch_config, seeding_over,
    stand_in_holder, unloaded,
};
use crate::{containment, save_points};
use std::os::fd::AsFd;
use weaver_types::replay_stream::{REPLAY_ELECTION, ReplayStanding};
use weaver_types::{AgentState, Payload};

pub(crate) const MODEL: &str = "/models/decoder.gguf";

/// A stream that judges whole: two turns of one run on `MODEL` at 4096.
pub(crate) fn stream(model: &str, capacity: u64) -> Vec<u8> {
    let keys: Vec<serde_json::Value> = REPLAY_ELECTION
        .iter()
        .map(|(kind, paths)| serde_json::json!({"kind": kind, "paths": paths}))
        .collect();
    let mut lines = vec![
        serde_json::json!({"session": "s-2", "election": {"all_kinds": false, "keys": keys}})
            .to_string(),
    ];
    for turn in ["t-1", "t-2"] {
        for (kind, pairs) in [
            ("model.request", serde_json::json!({"rendered": "r"})),
            ("model.output", serde_json::json!({"capacity": capacity})),
            ("model.measurement", serde_json::json!({"model": model})),
        ] {
            lines.push(format!(
                r#"{{"envelope":{{"session":"s-2","run":"r-1","turn":"{turn}","kind":"{kind}","sequence":"7"}},"pairs":{pairs}}}"#
            ));
        }
    }
    lines.push("{}".into());
    format!("{}\n", lines.join("\n")).into_bytes()
}

/// The first line of an input that carries `stream` in `frames` frames.
fn first(stream: &[u8], frames: usize) -> serde_json::Value {
    serde_json::json!({
        "form": "replay",
        "source": {"session": "s-1", "run": "r-1", "through": 2},
        "session": "s-2",
        "go_on": null,
        "elect": {"readout": true, "surprisal": true, "field": 4},
        "frames": frames,
        "bytes": stream.len(),
        "sha256": loop_folder::hex_digest(stream),
    })
}

/// The whole input: the first line, then `stream` cut into `frames`.
fn input(first: &serde_json::Value, stream: &[u8], frames: usize) -> Vec<u8> {
    let mut sent = format!("{first}\n").into_bytes();
    for (n, part) in stream.chunks(stream.len().div_ceil(frames)).enumerate() {
        sent.extend(
            format!(
                "{{\"length\":{},\"sha256\":\"{}\",\"frame\":{}}}\n",
                part.len(),
                loop_folder::hex_digest(part),
                n + 1
            )
            .bytes(),
        );
        sent.extend(part);
    }
    sent
}

fn good() -> Vec<u8> {
    let stream = stream(MODEL, 4096);
    input(&first(&stream, 3), &stream, 3)
}

/// The state's stream of `r-1` up to `t-2`: a dead run's line, then its own.
pub(crate) fn state_stream() -> Vec<u8> {
    let mut lines =
        vec![r#"{"session":"s-1","election":{"all_kinds":true,"keys":[]}}"#.to_string()];
    for (run, turn, kind, sequence) in [
        ("r-0", "t-9", "turn.closed", 3),
        ("r-1", "t-1", "turn.started", 4),
        ("r-1", "t-2", "turn.closed", 9),
    ] {
        lines.push(format!(
            r#"{{"envelope":{{"session":"s-1","run":"{run}","turn":"{turn}","kind":"{kind}","sequence":"{sequence}"}},"pairs":{{}}}}"#
        ));
    }
    lines.push("{}".into());
    format!("{}\n", lines.join("\n")).into_bytes()
}

/// The input of a playing on over `save_point`, its first line and `state`
/// changed by `change` before it is spelled.
pub(crate) fn playing_on(
    save_point: &str,
    state: &[u8],
    change: impl Fn(&mut serde_json::Value),
) -> Vec<u8> {
    let mut whole = stream(MODEL, 4096);
    whole.extend(state);
    let mut line = first(&whole, 3);
    line["go_on"] = serde_json::json!({
        "tools": "off",
        "change": {"at": 3, "what": "message", "from_sha256": "b".repeat(64)},
        "state": {
            "save_point": save_point,
            "bytes": state.len(),
            "sha256": loop_folder::hex_digest(state),
        },
    });
    change(&mut line);
    input(&line, &whole, 3)
}

fn played_on() -> Replay {
    read(&playing_on(&"c".repeat(64), &state_stream(), |_| {})[..]).expect("judges")
}

fn cause(sent: &[u8]) -> ReplayInput {
    match read(sent) {
        Err(LifecycleRefusal::ReplayRefused {
            cause,
            recorded: None,
            declared: None,
        }) => cause,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_whole_input_answers_its_line_its_bytes_and_its_turns() {
    let replay = read(&good()[..]).expect("judges");
    assert_eq!(replay.bytes, stream(MODEL, 4096));
    assert_eq!(replay.turns, 2);
    assert_eq!(replay.line.session, "s-2");
    assert_eq!(replay.models, [MODEL]);
    assert_eq!(replay.capacities, [4096]);
}

/// Each rule of the input, broken alone. The digests are made right again
/// around the fault wherever the fault is not the digest, so one rule answers.
#[test]
fn each_broken_rule_answers_its_own_cause() {
    use ReplayInput::*;
    let bytes = stream(MODEL, 4096);
    let with = |member: &str, value: serde_json::Value| {
        let mut line = first(&bytes, 3);
        line[member] = value;
        input(&line, &bytes, 3)
    };
    assert_eq!(cause(b"{}\n"), Input);
    assert_eq!(cause(&with("form", "text".into())), Input);
    let source = |run: &str| serde_json::json!({"session": "s-1", "run": run, "through": 2});
    assert_eq!(cause(&with("source", source("r-1-play-on"))), Input);
    assert_eq!(cause(&with("frames", 0.into())), Input);
    assert_eq!(cause(&with("frames", 257.into())), Input);
    let mut wide = vec![b' '; 4096];
    wide.push(b'\n');
    assert_eq!(cause(&wide), Input);
    assert_eq!(cause(&with("go_on", serde_json::json!({}))), GoOn);
    // The frames: one short, one over, and the line's number and form.
    assert_eq!(cause(&with("frames", 2.into())), Frame);
    assert_eq!(cause(&with("frames", 4.into())), Frame);
    assert_eq!(cause(&with("bytes", (bytes.len() - 1).into())), Frame);
    assert_eq!(cause(&with("bytes", (bytes.len() + 1).into())), Frame);
    let whole = good();
    let text = String::from_utf8(whole.clone()).unwrap();
    assert_eq!(
        cause(text.replace("\"frame\":2", "\"frame\":3").as_bytes()),
        Frame
    );
    assert_eq!(cause(&whole[..whole.len() - 1]), Frame);
    assert_eq!(cause(&whole[..20]), Frame);
    let mut more = whole.clone();
    more.push(b'\n');
    assert_eq!(cause(&more), Frame);
    // The digests: a frame's own, and the whole's.
    let mut turned = whole.clone();
    *turned.last_mut().unwrap() = b' ';
    assert_eq!(cause(&turned), Digest);
    assert_eq!(cause(&with("sha256", "0".repeat(64).into())), Digest);
    // One frame's line names another digest, and the whole still agrees.
    let named = text.find("\"frame\":2").unwrap() - 66;
    let mut misnamed = whole.clone();
    misnamed[named..named + 4].copy_from_slice(b"zero".map(|_| b'0').as_ref());
    assert_ne!(misnamed, whole);
    assert_eq!(cause(&misnamed), Digest);
    // What the frames spell.
    let not_text = [0xffu8, b'\n'];
    assert_eq!(cause(&input(&first(&not_text, 1), &not_text, 1)), Encoding);
    let unsealed = &bytes[..bytes.len() - 3];
    assert_eq!(cause(&input(&first(unsealed, 1), unsealed, 1)), Stream);
}

/// **A playing on is read as two streams in the same frames**, each judged by
/// its own rules, and the enter names each by its own size: the digest that
/// the enter names is the fed stream's alone.
#[test]
fn a_playing_on_answers_its_two_streams() {
    let (fed, state) = (stream(MODEL, 4096), state_stream());
    let replay = played_on();
    assert_eq!(replay.turns, 2);
    assert_eq!(replay.bytes, [&fed[..], &state[..]].concat());
    let named = replay.named();
    assert_eq!(named.bytes, fed.len() as u64);
    assert_eq!(named.sha256, loop_folder::hex_digest(&fed));
    assert_eq!(named.handed_bytes(), replay.bytes.len() as u64);
    let go_on = named.go_on.unwrap();
    assert_eq!(go_on.change.at, 3);
    assert_eq!(
        go_on.state,
        Some(EnterState {
            bytes: state.len() as u64,
            lines: 3,
            sequence: 9
        })
    );
}

/// Each fault that only a playing on can have, by its cause.
#[test]
fn each_fault_of_a_playing_on_answers_its_own_cause() {
    use ReplayInput::*;
    let digest = "c".repeat(64);
    let state = state_stream();
    let with = |at: &'static str, value: serde_json::Value| {
        cause(&playing_on(&digest, &state, |line| {
            *line.pointer_mut(at).unwrap() = value.clone();
        }))
    };
    assert_eq!(with("/go_on/tools", "on".into()), GoOn);
    assert_eq!(with("/go_on/change/at", 2.into()), GoOn);
    assert_eq!(with("/go_on/state/sha256", "0".repeat(64).into()), Digest);
    // A state's size that cuts the frames elsewhere is no digest of its own.
    let less = (state.len() - 1).into();
    assert_eq!(with("/go_on/state/bytes", less), Digest);
    let past = String::from_utf8(state_stream())
        .unwrap()
        .replace("\"t-1\"", "\"t-3\"");
    assert_eq!(cause(&playing_on(&digest, past.as_bytes(), |_| {})), Stream);
}

/// **A playing on stays the serving run it is**: the declaration's gate, the
/// source's session, and no tool, its election gone before a grant is made.
/// A declaration that serves nothing refuses. A replay alone keeps its tools'
/// election unread and asks nothing of the binding.
#[test]
fn a_playing_ons_inventory_serves_under_the_sources_session_with_no_tools() {
    let (replay, alone) = (played_on(), read(&good()[..]).unwrap());
    let mut bound = crate::tests::serving_with(None, None);
    let serving = bound.binding.clone();
    assert_eq!(replay.judge_binding(&bound), Ok(()));
    replay.bind(&mut bound);
    assert_eq!(bound.binding, serving);
    assert_eq!(bound.config.session.0, "s-1");
    assert!(bound.config.spu_instruction.decoder.surprisal_election);
    let declared = declaring(MODEL);
    assert_eq!(
        replay.judge_binding(&declared),
        Err(refused(ReplayInput::GoOn))
    );
    assert_eq!(alone.judge_binding(&declared), Ok(()));
    let mut config = declared.config;
    config.tool_set = vec![weaver_types::ToolName("sh".into())];
    alone.elect_tools(&mut config);
    assert_eq!(config.tool_set.len(), 1);
    replay.elect_tools(&mut config);
    assert!(config.tool_set.is_empty());
}

/// **A refusal comes after the input's end**: whoever writes the frames is
/// not cut off by the answer to the first line.
#[test]
fn a_refused_input_is_read_to_its_end() {
    let mut sent = good();
    sent[2] = b'X';
    let mut left = &sent[..];
    assert!(read(&mut left).is_err());
    assert_eq!(left.len(), 0);
}

/// **An input that stands still is let go**: a byte that does not come within
/// the still bound ends the read, however long the whole may take; and one
/// that trickles ends at the whole's bound.
#[test]
fn an_input_that_stands_still_or_trickles_is_let_go() {
    use std::time::{Duration, Instant};
    let (ours, theirs) = nix::unistd::pipe().unwrap();
    nix::unistd::write(&theirs, b"{").unwrap();
    let began = Instant::now();
    let still = loop_folder::Input::standing_still(
        ours.as_fd(),
        Duration::from_millis(100),
        Duration::from_secs(20),
    );
    assert_eq!(
        cause_of(read_judged(&mut { still }, ReplayGoOn::read)),
        ReplayInput::Frame
    );
    assert!(began.elapsed() < Duration::from_secs(5));
    // The read that waited its bound is the last one: the refusal does not
    // read on to the input's end.
    let once = Instant::now();
    let still = loop_folder::Input::standing_still(
        ours.as_fd(),
        Duration::from_millis(600),
        Duration::from_secs(20),
    );
    assert_eq!(cause_of(read(still)), ReplayInput::Frame);
    assert!(
        once.elapsed() < Duration::from_millis(1100),
        "one bound and not two: {:?}",
        once.elapsed()
    );
    let writer = std::thread::spawn(move || {
        while nix::unistd::write(&theirs, b" ").is_ok() && began.elapsed().as_secs() < 5 {
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let trickle = loop_folder::Input::standing_still(
        ours.as_fd(),
        Duration::from_secs(20),
        Duration::from_millis(400),
    );
    let started = Instant::now();
    assert_eq!(
        cause_of(read_judged(&mut { trickle }, ReplayGoOn::read)),
        ReplayInput::Frame
    );
    assert!(started.elapsed() < Duration::from_secs(4));
    drop(ours);
    writer.join().unwrap();
}

fn cause_of(read: Result<Replay, LifecycleRefusal>) -> ReplayInput {
    match read {
        Err(LifecycleRefusal::ReplayRefused { cause, .. }) => cause,
        other => panic!("{other:?}"),
    }
}

/// An inventory whose declaration names `artifact` at a context of 4096.
fn declaring(artifact: &str) -> inventory::Inventory {
    let mut inventory = seeding_over("declared", "a prompt");
    inventory.binding = EnterBinding::Diagnostic;
    let decoder = &mut inventory.config.spu_instruction.decoder;
    decoder.model_binding.artifact.0 = artifact.into();
    decoder
        .tunable_values
        .insert("context-capacity".into(), 4096.0);
    inventory
}

#[test]
fn the_record_is_held_to_the_declared_model_and_context() {
    let judged = |model: &str, capacity: u64, artifact: &str| {
        let bytes = stream(model, capacity);
        read(&input(&first(&bytes, 1), &bytes, 1)[..])
            .unwrap()
            .judge_declared(&declaring(artifact).config)
    };
    let differs = |cause, recorded: &str, declared: &str| {
        Err(LifecycleRefusal::ReplayRefused {
            cause,
            recorded: Some(recorded.into()),
            declared: Some(declared.into()),
        })
    };
    assert_eq!(judged(MODEL, 4096, MODEL), Ok(()));
    // A declared folder holds the file directly, and no deeper.
    assert_eq!(judged(MODEL, 4096, "/models"), Ok(()));
    assert_eq!(judged(MODEL, 4096, "/models/"), Ok(()));
    assert_eq!(
        judged(MODEL, 4096, "/"),
        differs(ReplayInput::Model, MODEL, "/")
    );
    assert_eq!(
        judged(MODEL, 4096, "/models/other.gguf"),
        differs(ReplayInput::Model, MODEL, "/models/other.gguf")
    );
    assert_eq!(
        judged(MODEL, 8192, MODEL),
        differs(ReplayInput::Context, "8192", "4096")
    );
}

/// **The ask's three switches and its session stand in place of the
/// declaration's**, and nothing else of the declaration moves.
#[test]
fn a_replays_inventory_is_diagnostic_under_the_asks_name_and_switches() {
    let replay = read(&good()[..]).unwrap();
    let mut bound = declaring(MODEL);
    bound.binding = crate::tests::serving_with(None, None).binding;
    replay.bind(&mut bound);
    let mut expected = declaring(MODEL);
    expected.config.session.0 = "s-2".into();
    let decoder = &mut expected.config.spu_instruction.decoder;
    decoder.residual_readout_election = true;
    decoder.surprisal_election = true;
    decoder.field_election = Some(weaver_types::FieldElection { depth: 4 });
    assert_eq!(bound.config, expected.config);
    assert_eq!(bound.binding, EnterBinding::Diagnostic);
}

/// **A name too long for a replay's run is refused before a lock**, by one
/// byte, and the run's name of the longest that passes is 128 bytes. A playing on has room for one byte less.
#[test]
fn a_name_whose_runs_name_would_pass_128_bytes_is_refused() {
    let (config, _scratch) = scratch_config("replay-name");
    let played = playing_on(&"c".repeat(64), &state_stream(), |_| {});
    for (sent, suffix, most) in [(good(), RUN_SUFFIX, 79), (played, PLAY_ON_SUFFIX, 78)] {
        let longest = "a".repeat(most);
        let run = crate::channel::mint_run_reference(&longest).unwrap().0 + suffix;
        assert_eq!(run.len(), weaver_types::replay_stream::REPLAY_RUN_BOUND);
        // The longest goes on, and is refused by what is not there.
        assert_ne!(
            run_sent(&config, &longest, &sent),
            Err(LifecycleRefusal::ConfigInvalid { field: None })
        );
        assert_eq!(
            run_sent(&config, &format!("{longest}a"), &sent),
            Err(LifecycleRefusal::ConfigInvalid { field: None })
        );
    }
}

fn run_verb(config: &ServiceConfig, agent: &str) -> Result<LifecycleAnswer, LifecycleRefusal> {
    run_sent(config, agent, &good())
}

fn run_sent(
    config: &ServiceConfig,
    agent: &str,
    sent: &[u8],
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    super::run(config, &AgentName(agent.into()), sent, &mut None)
}

/// **A standing run is never disturbed**, whoever holds the run lock.
#[test]
fn a_replay_beside_a_standing_run_answers_agent_running() {
    let (config, _scratch) = scratch_config("replay-held");
    let mut holder = stand_in_holder(&config);
    assert_eq!(
        run_verb(&config, "alpha"),
        Err(LifecycleRefusal::AgentRunning)
    );
    assert!(holder.try_wait().unwrap().is_none(), "the run still stands");
    let _ = holder.kill();
    let _ = holder.wait();
}

/// The record of a replay's cgroup, the cgroup itself long gone.
fn unmarked_record(config: &ServiceConfig, run: &str) {
    let directory = crate::agent_cgroup::open_run_directory(&config.run_directory()).unwrap();
    containment::write_record(
        directory.as_fd(),
        &containment::Record {
            path: "/nonexistent-replay-test/weaver-alpha".into(),
            dev: 1,
            ino: 2,
            run: run.into(),
            unmarked: true,
        },
    )
    .unwrap();
}

/// **An unmarked run's end leaves a dead run's marker as it stands**, however
/// it ends: by `unload`, by `force-unload`, by a force nothing answers, and by
/// a force that joined a concluding `unload`.
#[test]
fn the_end_of_an_unmarked_run_writes_no_marker() {
    let left = |forced| {
        Payload::Answer(LifecycleAnswer::Left {
            save_point: None,
            forced,
            no_state: true,
            fork_cut: None,
        })
    };
    let seen = |state| {
        Payload::Answer(LifecycleAnswer::State {
            plan: None,
            state,
            load: None,
            constituents: Vec::new(),
            replay: None,
            changes: None,
            fork: None,
        })
    };
    let out_of_order = Payload::Refusal(LifecycleRefusal::OutOfOrder);
    for (case, forced, joined, answers) in [
        (
            "unload",
            false,
            false,
            vec![seen(AgentState::Idle), left(false)],
        ),
        (
            "force",
            true,
            false,
            vec![seen(AgentState::Idle), left(true)],
        ),
        (
            "escalated",
            true,
            false,
            vec![seen(AgentState::Unloaded), out_of_order],
        ),
        ("joined", true, true, vec![left_forced()]),
    ] {
        let (config, _scratch) = scratch_config(&format!("replay-end-{case}"));
        let open = save_points::Marker::Open {
            run: "r-dead".into(),
        };
        save_points::write_marker(&config.root, Some(&open)).unwrap();
        unmarked_record(&config, "r-replay");
        let mut run = stand_in_holder(&config);
        let holder = joined.then(|| crate::tests::holding_as(&config, "unload"));
        let worker = recording_worker(&config, answers);
        let ender = holder.map(|holder| crate::tests::release_after_the_run(&config, holder));
        let answered = crate::unload_within(&config, TEST_UNLOAD_BOUNDS, forced);
        let _ = run.kill();
        let _ = run.wait();
        let _ = worker.join();
        if let Some(ender) = ender {
            ender.join().unwrap();
        }
        assert_eq!(answered, unloaded(), "{case}");
        assert_eq!(save_points::read_marker(&config.root), Some(open), "{case}");
        let directory = crate::agent_cgroup::open_run_directory(&config.run_directory()).unwrap();
        assert_eq!(
            containment::read_record(directory.as_fd(), "alpha").unwrap(),
            None,
            "{case}: the run's record is ended"
        );
    }
}

/// **A record that does not read never spares a run from the force**: the run
/// lock's holder is ended all the same, the run's end then refuses on the
/// record, and the marker of the earlier run stands as it was. Perturbation:
/// refuse in `behind_another_run` on such a record, and the first assertion
/// fails, as a force over a capture then ends nothing.
#[test]
fn a_force_ends_a_run_whose_record_does_not_read() {
    let (config, _scratch) = scratch_config("replay-bad-record");
    let open = save_points::Marker::Open {
        run: "r-dead".into(),
    };
    save_points::write_marker(&config.root, Some(&open)).unwrap();
    unmarked_record(&config, "r-replay");
    let record = std::fs::read_dir(config.run_directory())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| std::fs::read_to_string(path).is_ok_and(|text| text.contains("r-replay")))
        .expect("the record's file");
    std::fs::write(&record, "bad record").unwrap();
    assert_eq!(
        crate::behind_another_run(
            &config,
            TEST_UNLOAD_BOUNDS,
            &crate::RunNoted::marked("r-dead")
        ),
        Ok(None),
        "the marker alone tells the run"
    );
    let mut run = stand_in_holder(&config);
    let answered = crate::unload_within(&config, TEST_UNLOAD_BOUNDS, true);
    assert_eq!(answered, Err(LifecycleRefusal::BoundaryUnverified));
    assert!(
        run.try_wait().unwrap().is_some(),
        "the force ended the run's holder"
    );
    assert_eq!(save_points::read_marker(&config.root), Some(open));
}

/// **A joined force tells an unmarked run from another by the record**, since
/// the marker beside it is neither's.
#[test]
fn another_run_is_told_by_the_record_where_a_run_is_unmarked() {
    let (config, _scratch) = scratch_config("replay-another");
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open {
            run: "r-dead".into(),
        }),
    )
    .unwrap();
    let behind = |noted: &crate::RunNoted| {
        crate::behind_another_run(&config, TEST_UNLOAD_BOUNDS, noted)
            .unwrap()
            .is_some()
    };
    let replay = crate::RunNoted {
        run: Some("r-replay".into()),
        unmarked: true,
    };
    let dead = crate::RunNoted::marked("r-dead");
    assert!(!behind(&replay), "its record is gone, and no other stands");
    assert!(!behind(&dead));
    unmarked_record(&config, "r-replay");
    assert!(!behind(&replay));
    assert!(!behind(&crate::RunNoted::marked("r-replay")));
    assert!(behind(&dead), "a replay stands where the marked run did");
    unmarked_record(&config, "r-replay-2");
    assert!(behind(&replay), "a second replay stands");
}

/// **What `show` says of a replay and of the drive is the worker's**, and
/// `admin.log` names how the replay ended and none of the two tokens' text, with
/// the drive's figure beside it too.
#[test]
fn show_passes_a_replay_on_and_the_log_holds_no_text_of_it() {
    let (config, _scratch) = scratch_config("replay-show");
    let standing: ReplayStanding = serde_json::from_value(serde_json::json!({
        "session": "s-2",
        "source": {"session": "s-1", "run": "r-1", "through": 2},
        "turns": 2,
        "done": 2,
        "outcome": {"kind": "diverged", "divergence": {"turn": "2", "position": 1,
            "recorded_text": "secret", "recomputed_text": "words"}},
    }))
    .unwrap();
    let waiting = weaver_types::ChangesWaiting {
        bytes: 512,
        count: 3,
        oldest_ms: Some(40),
        stopped: None,
    };
    let mut holder = stand_in_holder(&config);
    let worker = recording_worker(
        &config,
        vec![Payload::Answer(LifecycleAnswer::State {
            plan: None,
            state: weaver_types::AgentState::Idle,
            load: None,
            constituents: Vec::new(),
            replay: Some(Box::new(standing.clone())),
            changes: Some(Box::new(waiting.clone())),
            fork: None,
        })],
    );
    let answered = crate::show(&config).unwrap();
    let _ = holder.kill();
    let _ = holder.wait();
    let _ = worker.join();
    let LifecycleAnswer::State {
        replay, changes, ..
    } = &answered
    else {
        panic!("{answered:?}");
    };
    assert_eq!(replay.as_deref(), Some(&standing));
    assert_eq!(changes.as_deref(), Some(&waiting));
    let logged = crate::logged_answer(&answered);
    assert!(logged.contains(r#""outcome":"diverged""#), "{logged}");
    assert!(logged.contains(r#""count":3"#), "{logged}");
    assert!(
        !logged.contains("secret") && !logged.contains("words"),
        "{logged}"
    );
}

/// **A dead run, then replays, then a load** (`weaver-admin-Spec` section
/// 4.2), on a real cgroup with a stand-in worker: a replay stands and is
/// unloaded, one is forced, one is refused by its worker and rolled back, and
/// one's worker is killed, after which `show` and a plain `unload` answer that
/// nothing stands. One plays on over an older save point and is killed too.
/// After each the dead run's marker, its room and its changes stand byte for
/// byte, nothing is published, and the load that follows still restores the
/// latest, lands the changes and records the reset.
#[test]
#[ignore = "root-owned delegated cgroup scope in a private root; accounts and the intake stood here"]
fn a_dead_runs_marker_and_changes_outlive_every_replay() {
    use std::io::{BufRead as _, Write as _};
    use std::os::unix::fs::PermissionsExt as _;
    let map = std::fs::read_to_string("/proc/self/uid_map").unwrap();
    assert!(
        !map.contains("4294967295") && nix::unistd::geteuid().is_root(),
        "run in a private root, never as the machine's"
    );
    let (mut config, _, base) = crate::tests::territory_with_one_room_file("replay-dead-run");
    let _scratch = crate::scratch::Scratch(base.clone());
    let mode = |path: &std::path::Path, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap()
    };
    // The agent's account, and the service that takes the record in.
    for (file, lines) in [
        (
            "passwd",
            "weaver-alpha:x:1001:1001::/nonexistent:/usr/bin/false\n",
        ),
        ("group", "weaver-alpha:x:1001:\nweaver-alpha-gate:x:1002:\n"),
    ] {
        let ours = base.join(file);
        let etc = format!("/etc/{file}");
        std::fs::write(&ours, std::fs::read_to_string(&etc).unwrap() + lines).unwrap();
        mode(&ours, 0o644);
        let bound = std::process::Command::new("/usr/bin/mount")
            .args([
                std::ffi::OsStr::new("--bind"),
                ours.as_os_str(),
                etc.as_ref(),
            ])
            .status();
        assert!(bound.unwrap().success(), "{etc}");
    }
    let service = std::os::unix::net::UnixListener::bind("/run/weaver-admin.sock").unwrap();
    std::thread::spawn(move || {
        for taken in service.incoming() {
            let mut taken = taken.unwrap();
            let mut line = String::new();
            std::io::BufReader::new(taken.try_clone().unwrap())
                .read_line(&mut line)
                .unwrap();
            let asked: serde_json::Value = serde_json::from_str(&line).unwrap();
            let version = &asked["weaver_admin"]["version"];
            let open =
                serde_json::json!({"open": {"version": version, "instance": "0123456789abcdef"}});
            writeln!(taken, "{open}").unwrap();
            std::mem::forget(taken);
        }
    });
    // The stand-in worker and member, and the answers it gives.
    let bin = base.join("bin");
    for folder in ["answers", "kept"] {
        std::fs::create_dir_all(bin.join(folder)).unwrap();
        mode(&bin.join(folder), 0o777);
    }
    for name in ["worker", "weaver-state"] {
        std::fs::write(bin.join(name), include_str!("worker.py")).unwrap();
        mode(&bin.join(name), 0o755);
    }
    mode(&base, 0o755);
    config.worker = bin.join("worker");
    crate::tests::stand_in_driver(&mut config, &base);
    let answer = |to: &str, payload: Payload| {
        std::fs::write(
            bin.join("answers").join(format!("{to}.json")),
            serde_json::to_vec(&payload).unwrap(),
        )
        .unwrap();
    };
    let ready = || answer("enter", Payload::Answer(LifecycleAnswer::Ready));
    let leaves = |forced| {
        answer(
            "leave",
            Payload::Answer(LifecycleAnswer::Left {
                save_point: None,
                forced,
                no_state: true,
                fork_cut: None,
            }),
        )
    };
    answer(
        "observe",
        Payload::Answer(LifecycleAnswer::State {
            plan: None,
            state: weaver_types::AgentState::Idle,
            load: None,
            constituents: Vec::new(),
            replay: None,
            changes: None,
            fork: None,
        }),
    );
    // What the dead run left.
    let room = config.territory.join(save_points::ROOM);
    std::fs::write(room.join("changes-3"), "a turn not saved").unwrap();
    save_points::write_marker(
        &config.root,
        Some(&save_points::Marker::Open {
            run: "r-dead".into(),
        }),
    )
    .unwrap();
    let standing = || {
        let mut held: Vec<_> = [&config.root, &room, &config.territory.join("save-points")]
            .into_iter()
            .flat_map(|folder| std::fs::read_dir(folder).unwrap())
            .map(|entry| entry.unwrap().path())
            // The member's log, which any run of one opens and nothing loads.
            .filter(|path| !path.ends_with("state.log"))
            .map(|path| (std::fs::read(&path).unwrap_or_default(), path))
            .collect();
        held.sort_by(|a, b| a.1.cmp(&b.1));
        held
    };
    // An older save point, published and outranked by nothing but its place.
    let older = {
        let owner = save_points::Owner { uid: 0, gid: 0 };
        let directory = config.save_points_fd().unwrap();
        let bytes = save_points::tests::save_point("r-0", 2, 0, 900_000_000, b"older");
        let judged = save_points::judge(&bytes).unwrap();
        let name = save_points::published_name(&judged);
        let path = config.territory.join("save-points").join(&name);
        std::fs::write(&path, &bytes).unwrap();
        let (uid, gid) = config.file_owner();
        std::os::unix::fs::chown(&path, Some(uid), Some(gid)).unwrap();
        mode(&path, 0o640);
        save_points::name_at_restore(directory, config.file_owner(), &name, owner, 0).unwrap();
        judged.digest
    };
    let before = std::cell::RefCell::new(standing());
    crate::TEST_BENEATH_OWN_CGROUP.with(|seam| seam.set(true));
    let replay = || {
        crate::TEST_INVENTORIES.with(|queued| *queued.borrow_mut() = vec![declaring(MODEL)]);
        run_verb(&config, "alpha")
    };
    let recorded = || crate::recorded_run(&config);
    let stood = |answered: Result<LifecycleAnswer, LifecycleRefusal>| {
        let Ok(LifecycleAnswer::Replaying { run, turns, .. }) = answered else {
            panic!("{answered:?}");
        };
        assert_eq!(turns, 2);
        assert!(
            run.ends_with("-replay") || run.ends_with("-play-on"),
            "{run}"
        );
        assert_eq!(recorded(), Some((run.clone(), true)));
        assert_eq!(
            standing(),
            *before.borrow(),
            "a replay that stands wrote nothing"
        );
        run
    };

    // A replay stands, is refused beside itself, and is unloaded.
    ready();
    leaves(false);
    let run = stood(replay());
    let enter: serde_json::Value =
        serde_json::from_slice(&std::fs::read(bin.join("kept/enter.json")).unwrap()).unwrap();
    let payload = &enter["payload"]["body"]["payload"];
    assert_eq!(enter["descriptors"], 2, "the record and the stream alone");
    assert_eq!(payload["run"], run);
    assert_eq!(payload["replay"]["turns"], 2);
    assert_eq!(payload["reset"], serde_json::Value::Null);
    assert_eq!(
        std::fs::read(bin.join("kept/stream")).unwrap(),
        stream(MODEL, 4096)
    );
    assert_eq!(replay(), Err(LifecycleRefusal::AgentRunning));
    assert_eq!(
        crate::unload_within(&config, TEST_UNLOAD_BOUNDS, false),
        unloaded()
    );
    assert_eq!(
        (recorded(), standing()),
        (None, before.borrow().clone()),
        "unload"
    );

    // One is forced.
    leaves(true);
    stood(replay());
    assert_eq!(
        crate::unload_within(&config, TEST_UNLOAD_BOUNDS, true),
        unloaded()
    );
    assert_eq!(
        (recorded(), standing()),
        (None, before.borrow().clone()),
        "force-unload"
    );

    // One is refused by its worker and rolled back.
    answer("enter", Payload::Refusal(LifecycleRefusal::NoResidency));
    assert_eq!(replay(), Err(LifecycleRefusal::NoResidency));
    assert_eq!(
        (recorded(), standing()),
        (None, before.borrow().clone()),
        "rolled back"
    );

    // One's worker is killed. `show` says that nothing stands. An unload then
    // ends nothing and does what it does for any agent that is down: it
    // publishes what the dead run had left in the room, and its marker and its
    // changes stand for the next load.
    let kill = || {
        crate::start::escalate_within(
            &config.run_directory(),
            TEST_UNLOAD_BOUNDS.term,
            TEST_UNLOAD_BOUNDS.kill,
        )
        .unwrap()
    };
    ready();
    stood(replay());
    kill();
    assert_eq!(standing(), *before.borrow(), "killed");
    assert_eq!(crate::show(&config), unloaded(), "show of a killed replay");
    assert_eq!(
        crate::unload_within(&config, TEST_UNLOAD_BOUNDS, false),
        unloaded(),
        "unload of a killed replay"
    );
    assert_eq!(recorded(), None);
    assert_eq!(
        save_points::read_marker(&config.root),
        Some(save_points::Marker::Open {
            run: "r-dead".into()
        })
    );
    assert!(room.join("changes-3").exists());
    before.replace(standing());

    // One plays on, over a save point that is not the latest.
    let mut serving = declaring(MODEL);
    serving.binding = crate::tests::serving_with(None, None).binding;
    serving.member_account = crate::inventory::MemberAccount { uid: 0, gid: 0 };
    let play_on = |digest: &str| {
        crate::TEST_INVENTORIES.with(|queued| *queued.borrow_mut() = vec![serving.clone()]);
        let sent = playing_on(digest, &state_stream(), |_| {});
        super::run(&config, &AgentName("alpha".into()), &sent[..], &mut None)
    };
    assert_eq!(
        play_on(&"c".repeat(64)),
        Err(LifecycleRefusal::NoSavePoint),
        "one that is gone"
    );
    let Ok(LifecycleAnswer::Replaying { run, session, .. }) = play_on(&older) else {
        panic!("it stands");
    };
    assert!(run.ends_with("-play-on"), "{run}");
    assert_eq!(session, "s-1");
    assert_eq!(recorded(), Some((run, true)));
    let enter: serde_json::Value =
        serde_json::from_slice(&std::fs::read(bin.join("kept/enter.json")).unwrap()).unwrap();
    let payload = &enter["payload"]["body"]["payload"];
    assert_eq!(
        enter["descriptors"], 3,
        "the record, the state member and both streams"
    );
    assert_eq!(payload["session"], "s-1");
    assert_eq!(payload["restore"]["save_point"], older);
    assert_eq!(
        payload["restore"]["built_from"],
        serde_json::json!({"parent": "s-1", "run": "r-1", "through": 2})
    );
    assert_eq!(payload["land-changes"], false, "{payload}");
    assert_eq!(payload["reset"], serde_json::Value::Null);
    assert_eq!(
        std::fs::read(bin.join("kept/stream")).unwrap(),
        [stream(MODEL, 4096), state_stream()].concat()
    );
    assert_eq!(standing(), *before.borrow(), "a playing on wrote nothing");
    kill();
    assert_eq!(
        standing(),
        *before.borrow(),
        "a killed playing on wrote nothing"
    );

    // The load after them is the dead run's own next load: it restores the
    // latest, lands the changes and says that no clean unload was.
    crate::TEST_INVENTORIES.with(|queued| *queued.borrow_mut() = vec![serving.clone()]);
    let mut stands = Standing::default();
    crate::run_load(
        &config,
        &AgentName("alpha".into()),
        &mut stands,
        None,
        &mut None,
    )
    .unwrap();
    let enter: serde_json::Value =
        serde_json::from_slice(&std::fs::read(bin.join("kept/enter.json")).unwrap()).unwrap();
    let payload = &enter["payload"]["body"]["payload"];
    assert_eq!(payload["land-changes"], true, "{payload}");
    assert_ne!(payload["restore"]["save_point"], older, "the latest");
    assert_eq!(payload["reset"]["prior_run"], "r-dead");
    assert_eq!(recorded().map(|(_, unmarked)| unmarked), Some(false));
    assert_ne!(
        standing(),
        *before.borrow(),
        "the load opened its own marker"
    );
    // Admin exits after a load; its copy of the run lock goes with it.
    drop(stands);
    leaves(true);
    crate::unload_within(&config, TEST_UNLOAD_BOUNDS, true).unwrap();
}
