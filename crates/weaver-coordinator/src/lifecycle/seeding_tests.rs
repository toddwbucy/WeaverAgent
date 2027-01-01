//! Test-only: the `Seeding` run, per `weaver-coordinator-Spec` section 6.1 and
//! `weaver-admin-coordinator-contract` section 3 (the operator's ruling of
//! 2026-12-02): an enter under the `Seeding` binding against a member double,
//! with no SPU, no gate and no loop, then its graceful leave.

use super::*;
use std::io::{BufRead, BufReader, Write};

/// `You are Ada.`, the prompt the tests seed, and its sha256.
pub(super) const ADA: &str = "You are Ada.";

pub(super) fn sha(text: &str) -> String {
    use sha2::Digest as _;
    format!("{:x}", sha2::Sha256::digest(text.as_bytes()))
}

/// A `Seeding` enter's payload: no SPU instruction, no lineage, no loop.
pub(super) fn seeding_payload(prompt: &str) -> weaver_types::EnterPayload {
    weaver_types::EnterPayload {
        loops: Vec::new(),
        session: SessionId("s-1".into()),
        run: weaver_types::RunId("r-1".into()),
        spu_instruction: None,
        binding: weaver_types::EnterBinding::Seeding {
            prompt: Some(prompt.to_string()),
            entries: None,
        },
        state_store: weaver_types::StateStore::default(),
        declaration: String::new(),
        restore: None,
        reset: None,
        stack: Default::default(),
        cause: weaver_types::Cause { uid: 0 },
        operator: 1000,
        library_path: None,
        drain_bound: None,
        wind_down_bound: None,
        state_election: weaver_types::StateElection {
            all_kinds: true,
            keys: Vec::new(),
            carried: Vec::new(),
        },
        turn_context: weaver_types::TurnContext::Continuous,
        wires: None,
        schema: None,
        acts: None,
        conversations: Vec::new(),
        land_changes: false,
        replay: None,
    }
}

/// What one seeding showed: the record's events, the enter's refusal where it
/// refused, the member's lines in arrival order, and the leave's answer where
/// the enter stood.
pub(super) struct Seeded {
    pub(super) events: Vec<serde_json::Value>,
    pub(super) refusal: Option<LifecycleRefusal>,
    pub(super) member: Vec<String>,
    pub(super) left: Option<weaver_types::Payload>,
}

/// How the member double answers a `read` ask.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum ReadBack {
    /// The newest write it took under the key, as it crossed, with its run,
    /// sequence and landing ordinal.
    Honest,
    /// The same, naming a sequence one past the write's.
    OtherSequence,
    /// Nothing at all.
    Silent,
    /// Every read honestly, and `restored` refused as a member answers a
    /// laid schema whose named query does not prove.
    RestoredRefused,
    /// A member that restored a save point, as a tables-form run's does:
    /// every read honestly, `restored` answering the stamp `cd`, `r-0`, 7, 2,
    /// and `identity` the restored prompt, [`KARL`].
    Restoring,
    /// [`ReadBack::Restoring`], each read naming the restored write's run in
    /// place of this run's, as a member answering a restored event of the
    /// same key would.
    RestoredRun,
    /// [`ReadBack::Restoring`] by a member whose schema declares `queries`:
    /// the row the save point held does not prove, `old`, and after the
    /// writes the rows prove, or do not where one is named `bad`.
    RestoringQueries,
    /// [`ReadBack::Restoring`], with `identity` never answered, as a member
    /// that restored and then fell silent.
    RestoredMute,
    /// [`ReadBack::Restoring`], with `identity` answered by [`PAST_BOUND`].
    RestoredPastBound,
}

/// An identity that does not fit: its size and the bound.
pub(super) const PAST_BOUND: &str =
    r#"{"answer":{"identity":{"past-bound":{"bytes":1048577,"bound":1048576}}}}"#;

/// The prompt a restoring double's `identity` answers.
pub(super) const KARL: &str = "You are Karl.";

/// Enters `payload` against a member double where `member` holds, and, where
/// the enter stands, directs a graceful leave and reads its answer. The SPU
/// and gate binaries do not exist, so a run that reached either fork would
/// refuse.
fn seed(payload: weaver_types::EnterPayload, member: bool) -> Seeded {
    seed_with(payload, member, None, ReadBack::Honest)
}

/// [`seed`], handing `memfd` as the enter's third descriptor, and the member
/// double answering each `read` as `read_back` says.
fn seed_with(
    payload: weaver_types::EnterPayload,
    member: bool,
    memfd: Option<OwnedFd>,
    read_back: ReadBack,
) -> Seeded {
    seed_handing(payload, member, memfd, None, read_back)
}

/// [`seed_with`], handing `acts` as the act records' memfd, the enter's last
/// descriptor.
pub(super) fn seed_handing(
    payload: weaver_types::EnterPayload,
    member: bool,
    memfd: Option<OwnedFd>,
    acts: Option<OwnedFd>,
    read_back: ReadBack,
) -> Seeded {
    seed_carrying(payload, member, memfd, None, acts, read_back)
}

/// [`seed_handing`], handing `schema` as the laid schema's memfd, before the
/// act records'.
pub(super) fn seed_carrying(
    payload: weaver_types::EnterPayload,
    member: bool,
    memfd: Option<OwnedFd>,
    schema: Option<OwnedFd>,
    acts: Option<OwnedFd>,
    read_back: ReadBack,
) -> Seeded {
    let dir = crate::scratch::dir(format!(
        "weaver-seeding-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let listener = crate::channel::bind_coordination(&dir.join("coordination.sock")).expect("bind");
    let sink_path = dir.join("trace.ndjson");
    let sink = crate::scratch::mirrored_sink(&sink_path);
    let mut harness = Coordinator {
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
            // The writes the tee carried, by key: the value as it crossed,
            // the run, the sequence and the landing ordinal.
            let mut held: std::collections::HashMap<String, (String, String, u64, u64)> =
                Default::default();
            let mut landed = 0;
            for line in BufReader::new(far).lines() {
                let Ok(line) = line else { break };
                seen.lock().unwrap().push(line.clone());
                if line.starts_with(r#"{"envelope""#) {
                    #[derive(serde::Deserialize)]
                    struct Frame {
                        envelope: serde_json::Value,
                        pairs: std::collections::BTreeMap<String, Box<serde_json::value::RawValue>>,
                    }
                    let frame: Frame = serde_json::from_str(&line).expect("a distillate");
                    landed += 1;
                    if frame.envelope["kind"] == "state.write" {
                        let key: String =
                            serde_json::from_str(frame.pairs["key"].get()).expect("a key");
                        held.insert(
                            key,
                            (
                                frame.pairs["value"].get().to_string(),
                                frame.envelope["run"].as_str().unwrap().to_string(),
                                frame.envelope["sequence"]
                                    .as_str()
                                    .unwrap()
                                    .parse()
                                    .unwrap(),
                                landed,
                            ),
                        );
                    }
                    continue;
                }
                let answer = if line.starts_with(r#"{"ask":{"read""#) {
                    let key = serde_json::from_str::<serde_json::Value>(&line).unwrap()["ask"]
                        ["read"]["key"]
                        .as_str()
                        .unwrap()
                        .to_string();
                    echoed = match (read_back, held.get(&key)) {
                        (ReadBack::Silent, _) => continue,
                        (_, None) => r#"{"answer":{"read":{"found":false}}}"#.to_string(),
                        (_, Some((value, run, sequence, landed))) => {
                            let sequence = if read_back == ReadBack::OtherSequence {
                                sequence + 1
                            } else {
                                *sequence
                            };
                            let run = if read_back == ReadBack::RestoredRun {
                                "r-0"
                            } else {
                                run.as_str()
                            };
                            format!(
                                r#"{{"answer":{{"read":{{"found":true,"value":{value},"written":{{"run":{},"sequence":{sequence},"landed":{landed}}}}}}}}}"#,
                                serde_json::to_string(run).unwrap()
                            )
                        }
                    };
                    echoed.as_str()
                } else if let Some(answer) = filtered_answer(&line, NOTHING_FILTERED) {
                    echoed = answer;
                    echoed.as_str()
                } else if line.starts_with(r#"{"ask":{"grants""#) {
                    r#"{"answer":{"grants":{"surface":[]}}}"#
                } else if line.starts_with(r#"{"ask":{"snapshot""#) {
                    let asked = serde_json::from_str::<serde_json::Value>(&line)
                        .ok()
                        .map(|v| v["ask"]["snapshot"].clone())
                        .expect("the snapshot ask reads");
                    echoed = format!(
                        concat!(
                            r#"{{"answer":{{"snapshot":{{"ask":{},"save-point":"ab.save-point","run":"r-1","#,
                            r#""sequence":3,"turn":0,"digest":"ab","files":{}}}}}}}"#
                        ),
                        asked["ask"]
                            .as_u64()
                            .expect("the snapshot ask carries its ordinal"),
                        asked["files"]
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
                } else if line.starts_with(r#"{"ask":{"restored""#) {
                    // **`restored` is answered empty**: a `Seeding` run
                    // restores no save point, so the member names none, or
                    // refused, as a member whose laid schema did not stand.
                    match read_back {
                        ReadBack::RestoringQueries => {
                            let queries = match held.get("queries") {
                                None => r#"{"refused":"old"}"#,
                                Some((rows, ..)) if rows.contains("bad") => r#"{"refused":"bad"}"#,
                                Some(_) => "[]",
                            };
                            echoed = format!(
                                concat!(
                                    r#"{{"answer":{{"restored":{{"lineage":{{"digest":"cd","#,
                                    r#""run":"r-0","sequence":7,"turn":2,"files":null}},"queries":{}}}}}}}"#
                                ),
                                queries
                            );
                            echoed.as_str()
                        }
                        ReadBack::RestoredRefused => {
                            r#"{"answer":{"restored":{"refused":"query-refused: notes"}}}"#
                        }
                        ReadBack::Restoring
                        | ReadBack::RestoredRun
                        | ReadBack::RestoredMute
                        | ReadBack::RestoredPastBound => {
                            concat!(
                                r#"{"answer":{"restored":{"lineage":{"digest":"cd","#,
                                r#""run":"r-0","sequence":7,"turn":2,"#,
                                r#""files":"5555555555555555555555555555555555555555555555555555555555555555"}}}}"#
                            )
                        }
                        _ => r#"{"answer":{"restored":{}}}"#,
                    }
                } else if line.starts_with(r#"{"ask":{"identity""#)
                    && matches!(read_back, ReadBack::RestoredPastBound)
                {
                    PAST_BOUND
                } else if line.starts_with(r#"{"ask":{"identity""#)
                    && matches!(
                        read_back,
                        ReadBack::Restoring | ReadBack::RestoringQueries | ReadBack::RestoredRun
                    )
                {
                    concat!(
                        r#"{"answer":{"identity":{"messages":[{"envelope":{"session":"s-0","#,
                        r#""run":"r-0","kind":"message.system","sequence":"3"},"#,
                        r#""pairs":{"role":"system","content":[{"type":"text","#,
                        r#""text":"You are Karl."}]}}]}}}"#
                    )
                } else {
                    // `identity` is never answered: a `Seeding` run that
                    // asked it would wait out its bound and refuse.
                    continue;
                };
                if answers
                    .write_all(
                        format!("{}\n", crate::replay::tests::numbered(&line, answer)).as_bytes(),
                    )
                    .is_err()
                {
                    break;
                }
            }
        });
        (Some(OwnedFd::from(near)), Some(double))
    } else {
        (None, None)
    };
    let mut left = None;
    let handed = Handed {
        state_end,
        entries: memfd,
        schema,
        acts,
        replay: None,
    };
    let refusal = match harness.enter_handed(payload, Some(sink), handed) {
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
    let held = crate::scratch::read_sink(&sink_path).expect("the sink reads back");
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

pub(super) fn kinds(events: &[serde_json::Value]) -> Vec<String> {
    events
        .iter()
        .map(|event| event["kind"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// **A `Seeding` run enters its prompt and leaves with it**, per
/// `weaver-coordinator-Spec` section 6.1: the member is asked `restored` once,
/// on the rulings of 2026-12-11, and never `identity`; the run authors
/// `load`, then one turnless `message.system`
/// of the text verbatim, and answers the enter with no SPU, gate or loop
/// forked (their binaries do not exist); its graceful leave stays graceful,
/// takes the save point, and reports the text's sha256 as its `prompt`.
///
/// Perturbations: skip the `restored` ask under `Seeding`, and the member is
/// asked nothing; return before the prompt is authored, and the record has
/// no `message.system` and the report's prompt is `null`; drop the seeding
/// flag from the dead check, and the `Left` reads `forced: true`.
#[test]
fn a_seeding_run_enters_the_prompt_and_leaves_with_it() {
    let seeded = seed(seeding_payload(ADA), true);
    assert_eq!(seeded.refusal, None, "the enter stands");
    assert_eq!(
        seeded
            .member
            .iter()
            .filter(|line| line.starts_with(r#"{"ask":{"restored""#))
            .count(),
        1,
        "the member is asked restored once: {:?}",
        seeded.member
    );
    assert!(
        !seeded
            .member
            .iter()
            .any(|line| line.starts_with(r#"{"ask":{"identity""#)),
        "the member is never asked identity: {:?}",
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
/// `weaver-coordinator-Spec` section 6.1, the record left clean: an empty text, a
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
            LifecycleRefusal::DescriptorsUnusable { word: None }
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
        consults: std::collections::BTreeMap::new(),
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
        shell_con: None,
        turn_tool_seconds: 180,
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

/// A memfd holding `bytes`, sealed with `seals`.
pub(super) fn memfd_holding(bytes: &[u8], seals: nix::fcntl::SealFlag) -> OwnedFd {
    let memfd = nix::sys::memfd::memfd_create(
        c"weaver-seed-entries",
        nix::sys::memfd::MFdFlags::MFD_CLOEXEC | nix::sys::memfd::MFdFlags::MFD_ALLOW_SEALING,
    )
    .expect("a memfd");
    let mut written = 0;
    while written < bytes.len() {
        written += nix::unistd::write(&memfd, &bytes[written..]).expect("written");
    }
    nix::fcntl::fcntl(&memfd, nix::fcntl::FcntlArg::F_ADD_SEALS(seals)).expect("sealed");
    memfd
}

pub(super) fn every_seal() -> nix::fcntl::SealFlag {
    use nix::fcntl::SealFlag;
    SealFlag::F_SEAL_WRITE | SealFlag::F_SEAL_GROW | SealFlag::F_SEAL_SHRINK | SealFlag::F_SEAL_SEAL
}

/// The canonical form of `entries`, given as key and value spelling.
pub(super) fn canonical(entries: &[(&str, &str)]) -> String {
    weaver_types::write_grammar::canonical_form(
        &entries
            .iter()
            .map(|(key, spelling)| weaver_types::write_grammar::SeedEntry {
                key: key.to_string(),
                spelling: spelling.to_string(),
            })
            .collect::<Vec<_>>(),
    )
}

/// A state-form seed's payload, naming `bytes`' digest and `count`.
fn state_form_payload(bytes: &[u8], count: u64) -> weaver_types::EnterPayload {
    let mut payload = seeding_payload(ADA);
    payload.binding = weaver_types::EnterBinding::Seeding {
        prompt: Some(ADA.into()),
        entries: Some(weaver_types::SeedEntries {
            sha256: {
                use sha2::Digest as _;
                format!("{:x}", sha2::Sha256::digest(bytes))
            },
            count,
        }),
    };
    payload
}

const ENTRIES: &[(&str, &str)] = &[
    ("plan", r#"{"verbs":["add"],"n":-9223372036854775808}"#),
    ("goal", r#""ship""#),
    ("\u{e9}t\u{e9}", "[1,{\"b\":2,\"a\":3}]"),
];

/// **A state-form seed writes each entry turnless and reads it back before
/// the next** (`weaver-coordinator-Spec` section 6.1, W(k)): after the prompt's
/// `message.system`, one turnless `state.write` per entry in the canonical
/// form's order, each value spelled as the form holds it; the member sees
/// each write's distillate and then the read of its key before the next
/// write, so at most one stands unread; and the report names the entries.
/// A seed of no entries reports a count of zero.
///
/// Perturbations: skip the read-back, and the member sees three writes and
/// no read; report no entries, and the `Left` carries none.
#[test]
fn a_state_form_seed_writes_each_entry_turnless_and_reads_it_back() {
    let form = canonical(ENTRIES);
    let seeded = seed_with(
        state_form_payload(form.as_bytes(), 3),
        true,
        Some(memfd_holding(form.as_bytes(), every_seal())),
        ReadBack::Honest,
    );
    assert_eq!(seeded.refusal, None, "{:?}", seeded.member);
    let kinds = kinds(&seeded.events);
    assert_eq!(
        kinds[..5],
        [
            "load",
            "message.system",
            "state.write",
            "state.write",
            "state.write"
        ],
        "{kinds:?}"
    );
    for ((key, spelling), event) in ENTRIES.iter().zip(&seeded.events[2..5]) {
        assert!(event.get("turn").is_none(), "turnless: {event}");
        assert_eq!(event["payload"]["key"], *key);
        let line = serde_json::to_string(&event["payload"]["value"]).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&line).unwrap(),
            serde_json::from_str::<serde_json::Value>(spelling).unwrap()
        );
    }
    // The member's lines after the opener: each write's distillate, then the
    // read of its key, before the next.
    let order: Vec<String> = seeded
        .member
        .iter()
        .filter_map(|line| {
            if line.contains(r#""kind":"state.write""#) {
                Some("write".to_string())
            } else if line.starts_with(r#"{"ask":{"read""#) {
                Some("read".to_string())
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        order,
        ["write", "read", "write", "read", "write", "read"],
        "one write stands unread at a time"
    );
    match seeded.left {
        Some(weaver_types::Payload::Answer(weaver_types::LifecycleAnswer::Left {
            save_point: Some(report),
            ..
        })) => assert_eq!(
            report.entries,
            Some(weaver_types::SeedEntries {
                sha256: sha(&form),
                count: 3
            })
        ),
        other => panic!("a graceful Left with its save point: {other:?}"),
    }

    let none = seed_with(
        state_form_payload(b"[]", 0),
        true,
        Some(memfd_holding(b"[]", every_seal())),
        ReadBack::Honest,
    );
    assert_eq!(none.refusal, None);
    assert_eq!(kinds_of(&none), ["load", "message.system"]);
    match none.left {
        Some(weaver_types::Payload::Answer(weaver_types::LifecycleAnswer::Left {
            save_point: Some(report),
            ..
        })) => assert_eq!(
            report.entries,
            Some(weaver_types::SeedEntries {
                sha256: sha("[]"),
                count: 0
            }),
            "a count of zero is reported"
        ),
        other => panic!("a graceful Left with its save point: {other:?}"),
    }
}

/// The kinds a seeding recorded, the save point's own event left out.
fn kinds_of(seeded: &Seeded) -> Vec<String> {
    kinds(&seeded.events)
        .into_iter()
        .filter(|kind| kind != "save_point" && kind != "unload")
        .collect()
}

/// **A state-form seed's memfd is judged before `load`** (`weaver-coordinator-Spec`
/// section 6.1, E0): no memfd, a memfd lacking any one of its four seals,
/// bytes that digest otherwise, a count otherwise, bytes that are not the
/// canonical form though their digest matches, an entry past the grammar, and
/// no member standing to read back each refuse `Malformed` with nothing on
/// the record and nothing sent the member.
///
/// Perturbations: drop the seal check, the digest check, the count check, or
/// the member check; each fails here.
#[test]
fn a_state_form_seeds_memfd_is_judged_before_load() {
    use nix::fcntl::SealFlag;
    let form = canonical(ENTRIES);
    let loose = r#"[ {"key":"plan","value":1} ]"#;
    let past = canonical(&[("k", "1.5")]);
    let mut cases: Vec<(&str, weaver_types::EnterPayload, Option<OwnedFd>, bool)> = vec![
        (
            "no memfd",
            state_form_payload(form.as_bytes(), 3),
            None,
            true,
        ),
        (
            "a digest otherwise",
            state_form_payload(b"[]", 3),
            Some(memfd_holding(form.as_bytes(), every_seal())),
            true,
        ),
        (
            "a count otherwise",
            state_form_payload(form.as_bytes(), 2),
            Some(memfd_holding(form.as_bytes(), every_seal())),
            true,
        ),
        (
            "not the canonical form",
            state_form_payload(loose.as_bytes(), 1),
            Some(memfd_holding(loose.as_bytes(), every_seal())),
            true,
        ),
        (
            "an entry past the grammar",
            state_form_payload(past.as_bytes(), 1),
            Some(memfd_holding(past.as_bytes(), every_seal())),
            true,
        ),
        (
            "no member",
            state_form_payload(form.as_bytes(), 3),
            Some(memfd_holding(form.as_bytes(), every_seal())),
            false,
        ),
    ];
    for (name, missing) in [
        ("no write seal", SealFlag::F_SEAL_WRITE),
        ("no grow seal", SealFlag::F_SEAL_GROW),
        ("no shrink seal", SealFlag::F_SEAL_SHRINK),
        ("no seal seal", SealFlag::F_SEAL_SEAL),
    ] {
        cases.push((
            name,
            state_form_payload(form.as_bytes(), 3),
            Some(memfd_holding(form.as_bytes(), every_seal() - missing)),
            true,
        ));
    }
    for (name, payload, memfd, member) in cases {
        let seeded = seed_with(payload, member, memfd, ReadBack::Honest);
        assert_eq!(seeded.refusal, Some(LifecycleRefusal::Malformed), "{name}");
        assert!(seeded.events.is_empty(), "{name}: nothing recorded");
        assert!(
            !seeded
                .member
                .iter()
                .any(|line| line.starts_with(r#"{"envelope""#)),
            "{name}: nothing sent the member"
        );
    }
}

/// **A read-back that answers otherwise refuses after `load`, before
/// `Ready`** (`weaver-coordinator-Spec` section 6.1, W(k)): a `written` naming
/// another sequence, and a member that does not answer within the serving
/// ask's bound, each refuse the enter `Malformed` after the first entry's
/// write, and no second write follows.
///
/// Perturbations: accept any `written`, or take a missed read as read; each
/// fails here.
#[test]
fn a_read_back_that_answers_otherwise_refuses_after_load() {
    let form = canonical(ENTRIES);
    for read_back in [ReadBack::OtherSequence, ReadBack::Silent] {
        let seeded = seed_with(
            state_form_payload(form.as_bytes(), 3),
            true,
            Some(memfd_holding(form.as_bytes(), every_seal())),
            read_back,
        );
        assert_eq!(seeded.refusal, Some(LifecycleRefusal::Malformed));
        assert!(seeded.left.is_none(), "the enter never stood");
        assert_eq!(
            kinds(&seeded.events)
                .iter()
                .filter(|kind| *kind == "state.write")
                .count(),
            1,
            "no write after the first entry's read: {:?}",
            kinds(&seeded.events)
        );
    }
}
