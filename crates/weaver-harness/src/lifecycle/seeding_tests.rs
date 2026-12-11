//! Test-only: the `Seeding` run, per `weaver-harness-Spec` section 6.1 and
//! `weaver-admin-harness-contract` section 3 (the operator's ruling of
//! 2026-12-02): an enter under the `Seeding` binding against a member double,
//! with no SPU, no gate and no loop, then its graceful leave.

use super::*;
use std::io::{BufRead, BufReader, Write};

/// `You are Ada.`, the prompt the tests seed, and its sha256.
const ADA: &str = "You are Ada.";

fn sha(text: &str) -> String {
    use sha2::Digest as _;
    format!("{:x}", sha2::Sha256::digest(text.as_bytes()))
}

/// A `Seeding` enter's payload: no SPU instruction, no lineage, no loop.
fn seeding_payload(prompt: &str) -> weaver_types::EnterPayload {
    weaver_types::EnterPayload {
        session: SessionId("s-1".into()),
        run: weaver_types::RunId("r-1".into()),
        spu_instruction: None,
        binding: weaver_types::EnterBinding::Seeding {
            prompt: prompt.to_string(),
            entries: None,
        },
        state_store: weaver_types::StateStore::default(),
        declaration: String::new(),
        restore: None,
        reset: None,
        stack: Default::default(),
        boundary: String::new(),
        cause: weaver_types::Cause { uid: 0 },
        operator: 1000,
        library_path: None,
        drain_bound: None,
        wind_down_bound: None,
        state_election: weaver_types::StateElection {
            all_kinds: true,
            keys: Vec::new(),
        },
        turn_context: weaver_types::TurnContext::Continuous,
        wires: None,
    }
}

/// What one seeding showed: the record's events, the enter's refusal where it
/// refused, the member's lines in arrival order, and the leave's answer where
/// the enter stood.
struct Seeded {
    events: Vec<serde_json::Value>,
    refusal: Option<LifecycleRefusal>,
    member: Vec<String>,
    left: Option<weaver_types::Payload>,
}

/// Enters `payload` against a member double where `member` holds, and, where
/// the enter stands, directs a graceful leave and reads its answer. The SPU
/// and gate binaries do not exist, so a run that reached either fork would
/// refuse.
fn seed(payload: weaver_types::EnterPayload, member: bool) -> Seeded {
    let dir = crate::scratch::dir(format!(
        "weaver-seeding-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let listener = crate::channel::bind_coordination(&dir.join("coordination.sock")).expect("bind");
    let sink_path = dir.join("trace.ndjson");
    let sink = OwnedFd::from(File::create(&sink_path).expect("sink"));
    let mut harness = Harness {
        coordination: listener,
        organs: OrganBinaries {
            loop_launch: some_launch(),
            classify: None,
            spu: "/nonexistent/weaver-spu".into(),
            gate: "/nonexistent/weaver-gate".into(),
        },
        parameters: OrganParameters::default(),
        state: ChannelState::BeforeEnter,
        composer: Some(weaver_trace::LoopIdentity::compiled("test")),
    };
    let lines: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
    let (state_end, double) = if member {
        let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
        let seen = lines.clone();
        let double = std::thread::spawn(move || {
            let mut answers = far.try_clone().expect("clone");
            let mut echoed: String;
            for line in BufReader::new(far).lines() {
                let Ok(line) = line else { break };
                seen.lock().unwrap().push(line.clone());
                let answer = if line.starts_with(r#"{"ask":{"grants""#) {
                    r#"{"answer":{"grants":{"surface":[]}}}"#
                } else if line.starts_with(r#"{"ask":{"snapshot""#) {
                    let ordinal = serde_json::from_str::<serde_json::Value>(&line)
                        .ok()
                        .and_then(|v| v["ask"]["snapshot"]["ask"].as_u64())
                        .expect("the snapshot ask carries its ordinal");
                    echoed = format!(
                        concat!(
                            r#"{{"answer":{{"snapshot":{{"ask":{},"save-point":"ab.save-point","run":"r-1","#,
                            r#""sequence":3,"turn":0,"digest":"ab"}}}}}}"#
                        ),
                        ordinal
                    );
                    echoed.as_str()
                } else if line.starts_with(r#"{"acknowledge":{"snapshot""#) {
                    let ordinal = serde_json::from_str::<serde_json::Value>(&line)
                        .ok()
                        .and_then(|v| v["acknowledge"]["snapshot"]["ask"].as_u64())
                        .expect("the acknowledgement carries its ordinal");
                    echoed = format!(
                        r#"{{"answer":{{"finished":{{"ask":{},"save-point":"ab.save-point"}}}}}}"#,
                        ordinal
                    );
                    echoed.as_str()
                } else {
                    // `restored` and `identity` are never answered: a
                    // `Seeding` run that asked either would wait out its
                    // bound and refuse.
                    continue;
                };
                if answers.write_all(format!("{answer}\n").as_bytes()).is_err() {
                    break;
                }
            }
        });
        (Some(OwnedFd::from(near)), Some(double))
    } else {
        (None, None)
    };
    let mut left = None;
    let refusal = match harness.enter(payload, Some(sink), state_end) {
        Ok(run) => {
            harness.state = ChannelState::Entered(Box::new(run));
            let (connection, admin_peer) = OrganChannel::pair().expect("leave pair");
            let admin_peer = admin_peer.into_channel();
            harness
                .dispatch_on(
                    &connection,
                    test_exchange(),
                    LifecycleDirective::Leave {
                        cause: weaver_types::Cause { uid: 0 },
                        forced: false,
                        rollback: false,
                    },
                    None,
                    None,
                )
                .expect("the leave dispatches");
            left = Some(admin_peer.recv().expect("the leave answers").payload);
            None
        }
        Err(EnterFailure::BeforeLoad(refusal)) => Some(refusal),
        Err(EnterFailure::AfterLoad(run, refusal)) => {
            let mut run = *run;
            let _ = leave(&mut run, None, false);
            Some(refusal)
        }
    };
    drop(harness);
    if let Some(double) = double {
        double
            .join()
            .expect("the member finishes when the channel closes");
    }
    let held = std::fs::read_to_string(&sink_path).expect("the sink reads back");
    let _ = std::fs::remove_dir_all(&dir);
    let member = lines.lock().unwrap().clone();
    Seeded {
        events: held
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line parses"))
            .collect(),
        refusal,
        member,
        left,
    }
}

fn kinds(events: &[serde_json::Value]) -> Vec<String> {
    events
        .iter()
        .map(|event| event["kind"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// **A `Seeding` run enters its prompt and leaves with it**, per
/// `weaver-harness-Spec` section 6.1: the member is asked neither `restored`
/// nor `identity`; the run authors `load`, then one turnless `message.system`
/// of the text verbatim, and answers the enter with no SPU, gate or loop
/// forked (their binaries do not exist); its graceful leave stays graceful,
/// takes the save point, and reports the text's sha256 as its `prompt`.
///
/// Perturbations: leave the `restored` ask unskipped, and the enter waits it
/// out and refuses; return before the prompt is authored, and the record has
/// no `message.system` and the report's prompt is `null`; drop the seeding
/// flag from the dead check, and the `Left` reads `forced: true`.
#[test]
fn a_seeding_run_enters_the_prompt_and_leaves_with_it() {
    let seeded = seed(seeding_payload(ADA), true);
    assert_eq!(seeded.refusal, None, "the enter stands");
    assert!(
        !seeded
            .member
            .iter()
            .any(|line| line.starts_with(r#"{"ask":{"restored""#)
                || line.starts_with(r#"{"ask":{"identity""#)),
        "the member is asked neither restored nor identity: {:?}",
        seeded.member
    );
    let kinds = kinds(&seeded.events);
    let load = kinds
        .iter()
        .position(|k| k == "load")
        .expect("load is authored");
    let system: Vec<_> = seeded
        .events
        .iter()
        .filter(|event| event["kind"] == "message.system")
        .collect();
    assert_eq!(system.len(), 1, "one message.system: {kinds:?}");
    let at = kinds
        .iter()
        .position(|k| k == "message.system")
        .expect("the prompt is authored");
    assert!(load < at, "load comes before the prompt: {kinds:?}");
    let text = serde_json::to_string(&system[0]).unwrap();
    assert!(text.contains(r#""text":"You are Ada.""#), "{text}");
    assert!(
        system[0].get("turn").is_none_or(|turn| turn.is_null()),
        "the prompt is turnless: {text}"
    );
    assert!(
        !kinds
            .iter()
            .any(|k| k.starts_with("turn.") || k == "recall"),
        "no turn and no recall: {kinds:?}"
    );
    match seeded.left {
        Some(weaver_types::Payload::Answer(LifecycleAnswer::Left {
            save_point: Some(report),
            forced,
            no_state,
        })) => {
            assert!(!forced, "the leave stays graceful");
            assert!(!no_state, "the run keeps state");
            assert_eq!(report.prompt, weaver_types::HeldPrompt::One(sha(ADA)));
        }
        other => panic!("the leave answers Left with its save point: {other:?}"),
    }
}

/// **A `Seeding` enter that does not judge refuses before `load`**, per
/// `weaver-harness-Spec` section 6.1, the record left clean: an empty text, a
/// text holding a NUL or another control character but tab, line feed and
/// carriage return, a text past 32768 bytes escaped (#743), one naming a
/// lineage, and one with no member standing. Within the escaped bound no
/// prompt reaches the `identity` answer's bound, so its row carries a session
/// name long enough to reach it.
///
/// Perturbations: drop the empty check, the control check, the escaped bound,
/// the answer bound, the lineage check or the member check, and that case
/// authors `load`.
#[test]
fn a_seeding_enter_that_does_not_judge_refuses_before_load() {
    let refuses = |payload: weaver_types::EnterPayload, member: bool, what: &str| {
        let seeded = seed(payload, member);
        // A judgment refuses `Malformed`; a missing member is refused by
        // the descriptors, so a row cannot pass on a later refusal.
        let expected = if member {
            LifecycleRefusal::Malformed
        } else {
            LifecycleRefusal::DescriptorsUnusable
        };
        assert_eq!(seeded.refusal, Some(expected), "{what} refuses");
        assert!(
            !kinds(&seeded.events).iter().any(|k| k == "load"),
            "{what} refuses before load: {:?}",
            kinds(&seeded.events)
        );
    };
    refuses(seeding_payload(""), true, "an empty prompt");
    refuses(seeding_payload("a\0b"), true, "a prompt holding a NUL");
    refuses(seeding_payload("a\u{85}b"), true, "a prompt holding U+0085");
    // The bound is the Spec's number, written out, on the escaped form.
    refuses(
        seeding_payload(&format!("{}a", "\"".repeat(16_384))),
        true,
        "a prompt one byte past 32768 escaped",
    );
    let mut long_session = seeding_payload(ADA);
    long_session.session = SessionId("s".repeat(1024 * 1024));
    refuses(
        long_session,
        true,
        "an identity answer past the seam's bound",
    );
    let mut lineage = seeding_payload(ADA);
    lineage.restore = Some(super::lineage("ab.save-point", "r-0", 1, 0));
    refuses(lineage, true, "a lineage");
    refuses(seeding_payload(ADA), false, "no member");
    // A prompt at the escaped bound, of the worst escape, stands, and so do
    // tab, line feed and carriage return.
    let at_bound = seed(seeding_payload(&"\"".repeat(16_384)), true);
    assert_eq!(at_bound.refusal, None, "a prompt at the bound stands");
    let admitted = seed(seeding_payload("a\tb\nc\rd"), true);
    assert_eq!(
        admitted.refusal, None,
        "tab, line feed and carriage return stand"
    );
}

/// **The SPU instruction agrees with the binding**, per `weaver-types-Spec`
/// section 4.2: a `Seeding` enter carrying one, and a serving enter without
/// one, refuse `Malformed` with nothing authored.
///
/// Perturbation: drop the `well_formed` check, and the first case stands.
#[test]
fn an_enter_whose_instruction_disagrees_with_its_binding_refuses_malformed() {
    let mut carrying = seeding_payload(ADA);
    carrying.spu_instruction = Some(weaver_types::SpuInstruction {
        classify: None,
        decoder: weaver_types::DecoderInstruction {
            model_binding: weaver_types::ModelBinding {
                artifact: weaver_types::ArtifactRef("unreachable".into()),
                devices: vec![weaver_types::DeviceOrdinal(0)],
                sha256: None,
                file_type: None,
                adapter: None,
            },
            residual_readout_election: false,
            field_election: None,
            surprisal_election: false,
            refeed_permission: false,
            column_permission: false,
            tunable_values: crate::lifecycle::test_tunable_values(),
        },
    });
    let seeded = seed(carrying, true);
    assert_eq!(seeded.refusal, Some(LifecycleRefusal::Malformed));
    assert!(seeded.events.is_empty(), "nothing authored");

    let mut serving = seeding_payload(ADA);
    serving.binding = weaver_types::EnterBinding::Serving {
        gate_instruction: weaver_types::GateInstruction {
            access_rule: weaver_types::AccessRule {
                allowed_uids: Default::default(),
                allowed_gids: Default::default(),
                denied_uids: Default::default(),
            },
        },
        shell: None,
    };
    serving.wires = Some(election());
    let seeded = seed(serving, true);
    assert_eq!(seeded.refusal, Some(LifecycleRefusal::Malformed));
    assert!(seeded.events.is_empty(), "nothing authored");
}

/// **The seeded message renders as admin costs it**: admin links no harness
/// crate and writes the same shape by hand (`weaver-admin`'s
/// `prompt_seed::rendered_message`), so the shape is pinned here as a literal
/// and admin's test pins its own to the same literal.
#[test]
fn the_seeded_message_renders_in_the_shape_admin_costs() {
    assert_eq!(
        serde_json::to_string(&seeding_message("x\"y")).unwrap(),
        r#"{"role":"system","content":[{"type":"text","text":"x\"y"}]}"#
    );
}
