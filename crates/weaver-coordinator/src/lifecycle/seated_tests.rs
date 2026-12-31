//! Test-only: the seated read and a loop yielding to it, per
//! `weaver-spu-adapter-binding-Spec-amendment` section 4 (ADP-4) and
//! `weaver-coordinator-Spec` section 6's seated read. A real enter stands a
//! stand-in SPU process (this binary run again) against a scripted state
//! member, then the loop library's context-keeping loop,
//! `loop-runner/library/context-keeping.py`, the one loop that reads
//! `seated`, serves frames through the serve
//! loop's frame
//! path and the run's loop arm, and the stand-in records every delta the SPU
//! was handed. The enter is real through the identity ask and the open and
//! stops at the gate's fork, the gate binary being absent: what follows the
//! fork is the gate's step and the loop's start (the tools directory, the
//! pair, the raise, the runner), which set nothing the seated read holds, and
//! the test stands a gate peer and the loop, unwalled, in their place.

use super::*;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::PermissionsExt;

/// The context-keeping loop, so the seat's half of the rule is read through a
/// loop that consumes it rather than a copy of its judgment.
const CONTEXT_KEEPING: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../loop-runner/library/context-keeping.py"
);

/// The loop's own prompt, read from its wires: the
/// `SYSTEM_PROMPT = "..."` line, a string with no escape in it.
fn system_prompt() -> String {
    let wires = std::fs::read_to_string(CONTEXT_KEEPING).expect("the context-keeping wires");
    let line = wires
        .lines()
        .find_map(|line| line.strip_prefix("SYSTEM_PROMPT = "))
        .expect("the wires carry their prompt");
    serde_json::from_str(line).expect("a plain quoted string")
}

/// The variable that turns [`seated_spu_child`] into the stand-in SPU,
/// naming the directory it records into. Set only by the wrapper script
/// [`enter_seated`] writes.
pub(super) const SPU_CHILD: &str = "WEAVER_COORDINATOR_SEATED_SPU_CHILD";

/// The llama family's BOS token, which its renderer prepends to every
/// identity, an empty one included (`weaver-spu`'s
/// `family/llama.rs::render_identity`).
const BOS: u32 = 128_000;

/// The member's identity answer for a seeded agent.
const SEEDED: &str = concat!(
    r#"{"answer":{"identity":{"messages":[{"envelope":{"session":"s-0","#,
    r#""run":"r-0","kind":"message.system","sequence":"3"},"#,
    r#""pairs":{"role":"system","content":[{"type":"text","#,
    r#""text":"You are Karl."}]}}]}}}"#
);

/// The member's identity answer for an agent seeded twice, in seeding
/// order.
const SEEDED_TWICE: &str = concat!(
    r#"{"answer":{"identity":{"messages":[{"envelope":{"session":"s-0","#,
    r#""run":"r-0","kind":"message.system","sequence":"3"},"#,
    r#""pairs":{"role":"system","content":[{"type":"text","#,
    r#""text":"You are Karl."}]}},{"envelope":{"session":"s-0","#,
    r#""run":"r-0","kind":"message.system","sequence":"9"},"#,
    r#""pairs":{"role":"system","content":[{"type":"text","#,
    r#""text":"Answer briefly."}]}}]}}}"#
);

/// The member's identity answer for an agent not yet seeded.
const UNSEEDED: &str = r#"{"answer":{"identity":{"messages":[]}}}"#;

/// One earlier run with two closed turns, so the unseated opening carries
/// a continuity line and the seated case has one to withhold.
pub(super) const SHAPE: &str = concat!(
    r#"{"answer":{"shape":{"runs":[{"run":"r-0","kinds":{"load":1,"#,
    r#""turn.closed":2}},{"run":"r-1","kinds":{"load":1}}]}}}"#
);

/// One recalled user message, quoted by the re-entry.
pub(super) const RECALL: &str = concat!(
    r#"{"answer":{"recall":{"events":[{"envelope":{"session":"s-1","run":"r-1","#,
    r#""turn":"t-1","kind":"message.user","sequence":"11"},"#,
    r#""pairs":{"content":[{"type":"text","text":"the plan"}]}}]}}}"#
);

/// **The stand-in SPU**: admits, opens with a llama-family prefix whose
/// BOS leads whatever identity the Open carried, then answers every append
/// at four fifths of capacity, so the loop's next turn meets pressure, and
/// every flush, recording each delta as one JSON line until the harness
/// closes the decode end. Any other run returns at once.
#[test]
fn seated_spu_child() {
    use nix::sys::socket::{MsgFlags, recv, send};
    let Some(root) = std::env::var_os(SPU_CHILD) else {
        return;
    };
    let root = std::path::PathBuf::from(root);
    // SAFETY: the two child ends `fork_organ` placed for this process, at
    // the numbers `weaver-spu`'s `channel.rs` names.
    let lifecycle = unsafe { OwnedFd::from_raw_fd(3) };
    let decode = unsafe { OwnedFd::from_raw_fd(4) };
    let raw = |value: serde_json::Value| {
        serde_json::value::RawValue::from_string(value.to_string()).unwrap()
    };
    let take = |fd: &OwnedFd| -> Option<Vec<u8>> {
        let mut bytes = vec![0; weaver_types::MAX_ENVELOPE_BYTES];
        match recv(fd.as_raw_fd(), &mut bytes, MsgFlags::empty()) {
            Ok(0) | Err(_) => None,
            Ok(n) => Some(bytes[..n].to_vec()),
        }
    };
    let put = |fd: &OwnedFd, bytes: Vec<u8>| {
        assert_eq!(
            send(fd.as_raw_fd(), &bytes, MsgFlags::MSG_NOSIGNAL),
            Ok(bytes.len())
        );
    };

    let admit: OrganEnvelope =
        serde_json::from_slice(&take(&lifecycle).expect("Admit")).expect("Admit parses");
    assert!(matches!(
        admit.payload,
        weaver_types::Payload::Directive(LifecycleDirective::Admit { .. })
    ));
    put(
        &lifecycle,
        serde_json::to_vec(&OrganEnvelope {
            exchange: admit.exchange,
            position: Position::Close,
            payload: weaver_types::Payload::Answer(LifecycleAnswer::Admitted),
        })
        .unwrap(),
    );

    let opened = |session: SessionId, messages: &[weaver_traits::Message]| {
        let mut ids = vec![BOS];
        ids.extend(messages.iter().map(|_| 9_u32));
        let rendered = format!("<|begin_of_text|>{}", "x".repeat(messages.len()));
        TokenAnswer::Opened(weaver_types::Opened {
            session,
            prefix_tokens: ids.len() as u64,
            capacity: 100,
            generation_limit: 7,
            terminal_tokens: 1,
            request: raw(serde_json::json!({ "rendered": rendered, "template": "llama" })),
            measurement: raw(serde_json::json!({
                "model": "m", "weights_hash": "h", "adapter": null, "engine": null, "device": null, "prefix_token_ids": ids,
                "blocks": [{ "label": "identity-prefix", "start": 0, "end": rendered.len() }],
            })),
        })
    };
    let TokenDirective::Open {
        session, messages, ..
    } = serde_json::from_slice(&take(&decode).expect("Open")).expect("Open parses")
    else {
        panic!("Open follows Admit");
    };
    std::fs::write(
        root.join("open.json"),
        serde_json::to_vec(&messages).unwrap(),
    )
    .unwrap();
    let prefix = 1 + messages.len() as u64;
    put(
        &decode,
        serde_json::to_vec(&opened(session, &messages)).unwrap(),
    );

    let mut deltas = std::fs::File::create(root.join("deltas.ndjson")).unwrap();
    while let Some(bytes) = take(&decode) {
        match serde_json::from_slice::<TokenDirective>(&bytes) {
            Ok(TokenDirective::AppendAndGenerate { delta, .. }) => {
                writeln!(deltas, "{}", serde_json::to_string(&delta).unwrap()).unwrap();
                put(
                    &decode,
                    serde_json::to_vec(&TokenAnswer::Generated(weaver_types::Generation {
                        unrecovered: vec![],
                        content: vec![],
                        emission: "noted".into(),
                        finish: weaver_types::Finish::Completed,
                        resident: 80,
                        capacity: 100,
                        invalid_utf8: Vec::new(),
                        request: raw(serde_json::json!({
                            "rendered": "r", "template": "llama", "sampling": {}
                        })),
                        measurement: raw(serde_json::json!({
                            "model": "m", "weights_hash": "h", "input_tokens": [1],
                            "output_tokens": [2], "blocks": [],
                            "timings": { "prefill_ns": "1", "decode_ns": "2" },
                        })),
                        scale: None,
                        difference: None,
                    }))
                    .unwrap(),
                );
            }
            Ok(TokenDirective::ReFeed {
                turn,
                rendered,
                input_tokens,
                path,
                sampling,
                ..
            }) => {
                writeln!(deltas, "{}", serde_json::json!({ "refed": turn })).unwrap();
                // **The path's first token says what this stand-in does.**
                let mut drawn = path.clone();
                match path.first() {
                    Some(&feed::DIFFERS) => drawn[0] = 1,
                    Some(&feed::DIES) => return,
                    Some(&feed::REFUSED) => {
                        let refusal = weaver_types::TokenRefusal::Overflow {
                            resident: 90,
                            requested: 20,
                            capacity: 100,
                        };
                        put(&decode, serde_json::to_vec(&refusal).unwrap());
                        continue;
                    }
                    Some(&feed::FAULTS) => {
                        let report = crate::authorship::harness_report(
                            weaver_types::FaultCase::DeviceFaultDuringGeneration,
                            "{\"refeed\":true}",
                        );
                        put(
                            &decode,
                            serde_json::to_vec(&TokenAnswer::Fault(report)).unwrap(),
                        );
                        continue;
                    }
                    Some(&(feed::WAITS | feed::DEAF)) => {
                        let cancel = take(&decode).expect("Cancel");
                        assert!(matches!(
                            serde_json::from_slice(&cancel),
                            Ok(TokenDirective::Cancel { turn: named }) if named == turn
                        ));
                        writeln!(deltas, "{}", serde_json::json!({ "cancelled": turn })).unwrap();
                        if path[0] == feed::WAITS {
                            let partial = TokenAnswer::RefeedInterrupted {
                                turn,
                                consumed: 0,
                                resident: 9,
                                capacity: 100,
                            };
                            put(&decode, serde_json::to_vec(&partial).unwrap());
                            put(&decode, serde_json::to_vec(&TokenAnswer::AtRest).unwrap());
                        }
                        continue;
                    }
                    _ => {}
                }
                let resident = (input_tokens.len() + drawn.len()) as u64 + 1;
                put(
                    &decode,
                    serde_json::to_vec(&TokenAnswer::ReFed(weaver_types::Generation {
                        unrecovered: vec![],
                        content: vec![],
                        emission: "noted".into(),
                        finish: weaver_types::Finish::Completed,
                        resident,
                        capacity: 100,
                        invalid_utf8: Vec::new(),
                        request: raw(serde_json::json!({
                            "rendered": rendered, "template": "llama", "sampling": sampling
                        })),
                        measurement: raw(serde_json::json!({
                            "model": "stand-in", "weights_hash": "h",
                            "input_tokens": input_tokens, "output_tokens": drawn,
                        })),
                        scale: None,
                        difference: None,
                    }))
                    .unwrap(),
                );
            }
            Ok(TokenDirective::Flush { keep, .. }) => {
                writeln!(deltas, "{}", serde_json::json!({ "flushed": keep })).unwrap();
                let mut answer = TokenAnswer::Flushed {
                    resident_before: 80,
                    resident_after: prefix,
                    scale: None,
                };
                match keep {
                    feed::CUT_FAULTS => {
                        answer = TokenAnswer::Fault(crate::authorship::harness_report(
                            weaver_types::FaultCase::DeviceFaultDuringGeneration,
                            "{\"flush\":true}",
                        ));
                    }
                    feed::CUT_DEAF => continue,
                    // Answered once the operator's directive stands on its
                    // channel, which the feeding reads before the engine's.
                    feed::CUT_WAITS => {
                        while !root.join("directed").exists() {
                            std::thread::sleep(std::time::Duration::from_millis(2));
                        }
                    }
                    _ => {}
                }
                put(&decode, serde_json::to_vec(&answer).unwrap());
            }
            // A fork's new context, and the real run's after it. A test that
            // writes `reopen` says what becomes of the next one.
            Ok(TokenDirective::Reopen {
                session, messages, ..
            }) => {
                writeln!(
                    deltas,
                    "{}",
                    serde_json::json!({ "reopened": session, "messages": messages.len() })
                )
                .unwrap();
                let told = std::fs::read_to_string(root.join("reopen")).unwrap_or_default();
                let _ = std::fs::remove_file(root.join("reopen"));
                match told.as_str() {
                    "refuses" => {
                        let refusal = weaver_types::TokenRefusal::Overflow {
                            resident: 0,
                            requested: 20,
                            capacity: 100,
                        };
                        put(&decode, serde_json::to_vec(&refusal).unwrap());
                    }
                    "dies" => return,
                    _ => put(
                        &decode,
                        serde_json::to_vec(&opened(session, &messages)).unwrap(),
                    ),
                }
            }
            Ok(TokenDirective::Cancel { .. }) => {
                put(&decode, serde_json::to_vec(&TokenAnswer::AtRest).unwrap());
            }
            _ => {}
        }
    }
}

/// A serving run entered through the real enter against the stand-in SPU,
/// with a gate peer standing where the gate would, ready for frames.
pub(super) struct Entered {
    pub(super) harness: Coordinator,
    pub(super) gate: OrganChannel,
    pub(super) root: crate::scratch::Scratch,
    /// `None` where the enter refused before it stood one.
    spu: Option<nix::unistd::Pid>,
    _coordination: crate::scratch::Scratch,
    _wires: crate::scratch::Scratch,
}

impl Entered {
    /// What the Open carried as the identity's messages.
    fn opened_with(&self) -> Vec<weaver_traits::Message> {
        serde_json::from_slice(&std::fs::read(self.root.0.join("open.json")).unwrap()).unwrap()
    }

    /// Serves one frame through the serve loop's frame path, the deployed
    /// loop composing through the seat, and answers the delta the SPU was
    /// handed.
    pub(super) fn turn(&mut self, ordinal: u64, text: &str) -> Vec<weaver_traits::Message> {
        let line = serde_json::json!({ "text": text }).to_string();
        self.gate
            .send(&OrganEnvelope {
                exchange: ExchangeId {
                    opener: Opener::Gate,
                    ordinal,
                },
                position: Position::Open,
                payload: weaver_types::Payload::Frame(weaver_types::TurnFrame::carry(
                    line.as_bytes(),
                )),
            })
            .expect("the frame sends");
        self.harness
            .serve_gate_wake(&mut None)
            .expect("the wake serves");
        let answer = self.gate.recv().expect("the response frame returns");
        assert_eq!(answer.exchange.ordinal, ordinal);
        let deltas = std::fs::read_to_string(self.root.0.join("deltas.ndjson")).unwrap();
        let last = deltas.lines().last().expect("the SPU was handed a delta");
        serde_json::from_str(last).unwrap()
    }

    /// The record so far, drained first where the run stands.
    pub(super) fn events(&mut self) -> Vec<serde_json::Value> {
        if let ChannelState::Entered(run) = &mut self.harness.state {
            run.recorder.drain().expect("the record drains");
        }
        crate::scratch::read_sink(&self.root.0.join("trace.ndjson"))
            .expect("the sink reads back")
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("each line parses"))
            .collect()
    }

    /// The `seated` member of the record's identity recall, or `None` where
    /// the record holds no identity recall.
    fn identity_seated(&mut self) -> Option<serde_json::Value> {
        self.events()
            .into_iter()
            .find(|e| e["kind"] == "recall" && e["payload"]["ask"]["verb"] == "identity")
            .map(|e| e["payload"]["seated"].clone())
    }

    /// The seat's read, through the seam a loop crosses.
    fn seated(&mut self) -> bool {
        self.harness
            .grant_seat()
            .expect("a loaded-and-idle serving run grants the seat")
            .seated()
    }
}

impl Drop for Entered {
    fn drop(&mut self) {
        // The loop is stopped and reaped first. Dropping the run closes the
        // harness's decode end, which ends the stand-in; the member's thread
        // ends at its own end-of-file.
        if let ChannelState::Entered(run) = &mut self.harness.state
            && let Some(arm) = run.loop_arm.take()
        {
            arm.stop(None);
        }
        self.harness.state = ChannelState::BeforeEnter;
        if let Some(spu) = self.spu {
            let _ = nix::sys::wait::waitpid(spu, None);
        }
    }
}

/// Enters a serving run whose SPU is the stand-in above, against a member
/// answering `identity` with the line given, or against no member at all.
fn enter_seated(identity: Option<&'static str>) -> Entered {
    enter_seated_with(identity, None)
}

/// [`enter_seated`], handing admin's `acts` on the enter where given.
fn enter_seated_with(
    identity: Option<&'static str>,
    acts: Option<&[weaver_types::admin_act::AdminActRecord]>,
) -> Entered {
    let state_end = identity.map(|identity| {
        let (near, far) = std::os::unix::net::UnixStream::pair().expect("pair");
        std::thread::spawn(move || {
            let mut answers = far.try_clone().expect("clone");
            let mut echoed;
            for line in BufReader::new(far).lines() {
                let Ok(line) = line else { break };
                let answer = if line.starts_with(r#"{"ask":{"grants""#) {
                    r#"{"answer":{"grants":{"surface":[]}}}"#
                } else if line.starts_with(r#"{"ask":{"identity""#) {
                    identity
                } else if line.starts_with(r#"{"ask":{"restored""#) {
                    EMPTY_RESTORED
                } else if line.starts_with(r#"{"ask":{"shape""#) {
                    SHAPE
                } else if line.starts_with(r#"{"ask":{"recall""#) {
                    RECALL
                } else if let Some(answer) = filtered_answer(&line, NOTHING_FILTERED) {
                    echoed = answer;
                    echoed.as_str()
                } else {
                    continue;
                };
                if answers.write_all(format!("{answer}\n").as_bytes()).is_err() {
                    break;
                }
            }
        });
        OwnedFd::from(near)
    });
    enter_over(Seating {
        state_end,
        acts,
        ..Seating::default()
    })
}

/// What a test stands the seated enter over.
#[derive(Default)]
pub(super) struct Seating<'a> {
    /// The harness's end of the state seam, or no member.
    pub(super) state_end: Option<OwnedFd>,
    /// Admin's act records, where the enter hands any.
    pub(super) acts: Option<&'a [weaver_types::admin_act::AdminActRecord]>,
    /// The loop's wire file, the context-keeping loop where none.
    pub(super) wires: Option<&'a std::path::Path>,
    /// The decode cap the enter carries for that loop, or no laid loop.
    pub(super) max_decodes: Option<u8>,
    /// Whether every kind crosses the tee, or the rules' alone.
    pub(super) all_kinds: bool,
    /// What the enter names for the operator's rules.
    pub(super) carried: Vec<weaver_types::ElectedKindConfig>,
    /// The laid schema's bytes, where the enter names one.
    pub(super) schema: Option<&'a [u8]>,
    /// The source, the two streams and the save point of a run that plays on.
    /// Its enter reaches no gate, so none is stood.
    pub(super) play_on: Option<(
        weaver_types::replay_stream::EnterReplay,
        Vec<u8>,
        weaver_types::Lineage,
    )>,
    /// The further models the declaration names, each a name and the
    /// artifact that says how its stand-in behaves.
    pub(super) consults: &'a [(&'a str, &'a str)],
    /// The test that is the stand-in SPU, where not [`seated_spu_child`].
    pub(super) stand_in: Option<&'a str>,
}

/// The enter, over what the test stands.
pub(super) fn enter_over(seating: Seating<'_>) -> Entered {
    let Seating {
        state_end,
        acts,
        wires,
        max_decodes,
        all_kinds,
        carried,
        schema,
        play_on,
        consults,
        stand_in,
    } = seating;
    let stand_in = stand_in.unwrap_or("lifecycle::tests::seated::seated_spu_child");
    let wires = wires.map_or(CONTEXT_KEEPING, |wires| wires.to_str().expect("UTF-8"));
    let tag = format!(
        "weaver-seated-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    );
    let root = crate::scratch::dir(tag.clone());
    let coordination_dir = crate::scratch::dir(format!("{tag}-c"));
    let wires_dir = crate::scratch::dir(format!("{tag}-w"));
    let (launch, election) = launch_over(&wires_dir, wires);
    let quote = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let spu = root.0.join("spu");
    std::fs::write(
        &spu,
        format!(
            "#!/bin/sh\nexport {SPU_CHILD}={}\nexec {} --exact \
             {stand_in} --nocapture -q\n",
            quote(root.0.to_str().unwrap()),
            quote(std::env::current_exe().unwrap().to_str().unwrap()),
        ),
    )
    .unwrap();
    std::fs::set_permissions(&spu, std::fs::Permissions::from_mode(0o700)).unwrap();
    let listener =
        crate::channel::bind_coordination(&coordination_dir.0.join("c.sock")).expect("bind");
    let sink = crate::scratch::mirrored_sink(&root.0.join("trace.ndjson"));
    let mut harness = Coordinator {
        coordination: listener,
        organs: OrganBinaries {
            loop_launch: some_launch(),
            classify: None,
            spu,
            gate: "/nonexistent/weaver-gate".into(),
        },
        parameters: OrganParameters::default(),
        state: ChannelState::BeforeEnter,
        composer: Some(weaver_trace::LoopIdentity::compiled("test")),
    };
    let payload = weaver_types::EnterPayload {
        loops: max_decodes
            .map(|max_decodes| weaver_types::laid_loop::LaidLoop {
                name: "default".into(),
                file: election.file.clone(),
                sha256: election.sha256.clone(),
                max_decodes,
            })
            .into_iter()
            .collect(),
        session: SessionId("s-1".into()),
        run: weaver_types::RunId("r-1".into()),
        spu_instruction: Some(weaver_types::SpuInstruction {
            classify: None,
            decoder: weaver_types::DecoderInstruction {
                model_binding: weaver_types::ModelBinding {
                    artifact: weaver_types::ArtifactRef("stand-in".into()),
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
            consults: consults
                .iter()
                .map(|(name, artifact)| {
                    let consult = weaver_types::ConsultInstruction {
                        model_binding: weaver_types::ModelBinding {
                            artifact: weaver_types::ArtifactRef((*artifact).into()),
                            devices: vec![weaver_types::DeviceOrdinal(0)],
                            sha256: None,
                            file_type: None,
                            adapter: None,
                        },
                        // A seed of its own, so an arm's defaults are
                        // told from the decoder's.
                        tunable_values: {
                            let mut values = crate::lifecycle::test_tunable_values();
                            values.insert("seed".into(), 23.0);
                            values
                        },
                    };
                    ((*name).to_string(), consult)
                })
                .collect(),
        }),
        binding: weaver_types::EnterBinding::Serving {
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
            all_kinds,
            keys: Vec::new(),
            carried,
        },
        turn_context: weaver_types::TurnContext::Continuous,
        // Every serving enter names its loop (section 2.5): this one names
        // the context-keeping wires, which the enter never starts, the gate's fork
        // failing first, and the fixture stands below.
        wires: Some(election.clone()),
        schema: None,
        acts: None,
        conversations: Vec::new(),
        land_changes: false,
        replay: None,
    };
    let mut payload = payload;
    let acts_memfd = acts.map(|records| {
        let form = super::acts::canonical(records);
        payload.acts = Some(super::acts::named(form.as_bytes(), records.len() as u64));
        super::seeding::memfd_holding(form.as_bytes(), super::seeding::every_seal())
    });
    let schema_memfd = schema.map(|bytes| {
        payload.schema = Some(super::schema::named(bytes));
        super::seeding::memfd_holding(bytes, super::seeding::every_seal())
    });
    let replay = play_on.map(|(named, streams, lineage)| {
        payload.replay = Some(named);
        payload.restore = Some(lineage);
        payload
            .spu_instruction
            .as_mut()
            .expect("the stand-in's instruction")
            .decoder
            .refeed_permission = true;
        super::seeding::memfd_holding(&streams, super::seeding::every_seal())
    });
    let plays_on = replay.is_some();
    // The gate binary does not exist, so the fan-out stops at the gate's
    // fork with the SPU standing: everything the seat reads is in place,
    // the gate's step being all that the enter leaves unrun.
    let handed = Handed {
        state_end,
        acts: acts_memfd,
        schema: schema_memfd,
        replay,
        ..Handed::default()
    };
    let mut run = match harness.enter_handed(payload, Some(sink), handed) {
        Ok(run) => run,
        Err(EnterFailure::AfterLoad(run, _)) => *run,
        Err(EnterFailure::BeforeLoad(refusal)) => panic!("refused before the load: {refusal:?}"),
    };
    // **The fixture stands in the gate the enter could not fork**, below, so
    // the run is served as an enter that succeeded: the refusal's mark, which
    // keeps a refused run from serving any dialer, is cleared with it.
    run.enter_refused = false;
    let spu_pid = run.spu.as_ref().map(|spu| spu.pid);
    assert!(
        spu_pid.is_some() || plays_on,
        "the stand-in admitted and opened"
    );
    let (gate_end, gate_peer) = OrganChannel::pair().expect("gate pair");
    let gate = gate_peer.into_channel();
    if !plays_on {
        run.gate = Some(GateChannel {
            channel: gate_end,
            pid: nix::unistd::Pid::from_raw(i32::MAX),
            last_word: crate::spawn::LastWord::quiet(),
            granted: crate::tools::GrantedTools::default(),
        });
    }
    // **The fixture stands the loop the enter did not reach**, unwalled, over
    // the wire file and digest the enter named.
    // SAFETY: started on this test's thread, and stopped by `Entered`'s drop.
    let arm = unsafe {
        crate::loop_arm::LoopArm::start_bounded(
            &launch,
            &election,
            crate::loop_relay::Bounds::contract(run.loop_decodes),
        )
    }
    .expect("the context-keeping loop starts");
    run.loop_arm = Some(arm);
    // **What a fresh copy is started from**, as an enter that reached the loop
    // leaves it.
    run.loop_wires = Some(election);
    harness.organs.loop_launch = Some(launch);
    harness.state = ChannelState::Entered(Box::new(run));
    Entered {
        harness,
        gate,
        root,
        spu: spu_pid,
        _coordination: coordination_dir,
        _wires: wires_dir,
    }
}

fn texts(delta: &[weaver_traits::Message]) -> Vec<(weaver_traits::Role, String)> {
    delta
        .iter()
        .map(|message| {
            let text = message
                .content
                .iter()
                .map(|block| match block {
                    weaver_traits::ContentBlock::Text { text } => text.as_str(),
                    _ => "",
                })
                .collect::<String>();
            (message.role.clone(), text)
        })
        .collect()
}

/// **A seated prefix takes no loop prompt, no continuity line and a bare
/// re-entry**, per ADP-4: an agent loaded as admin loads it, with no
/// positional identity and a member whose identity answer carries the
/// seeded prompt, reads seated, and the deployed loop's first delta is the
/// request alone; at pressure the re-entry is the recall text without the
/// loop's prompt.
///
/// Perturbations: push the loop's prompt unconditionally (in the default
/// wires' `contribution` or `reentry_text`) and the delta assertions fail; read
/// `Prompt.identity` as the predicate and the seat reads unseated, the
/// assembled identity being empty; read the Open's `prefix_tokens` and the
/// unseated case below fails, the BOS counting.
#[test]
fn a_seated_prefix_takes_no_loop_prompt_no_continuity_and_a_bare_reentry() {
    let prompt = system_prompt();
    let mut entered = enter_seated(Some(SEEDED));
    assert_eq!(
        entered.opened_with().len(),
        1,
        "the Open carried the member's one identity message"
    );
    assert!(entered.seated(), "the member's answer seated a prefix");

    let first = entered.turn(1, "hello");
    assert_eq!(
        texts(&first),
        vec![(weaver_traits::Role::User, "hello".to_string())],
        "the first delta is the request alone: no loop prompt, no continuity line"
    );

    let second = entered.turn(2, "and again");
    let texts = texts(&second);
    assert_eq!(texts.len(), 2, "the re-entry and the request: {texts:?}");
    assert_eq!(texts[0].0, weaver_traits::Role::System);
    assert!(
        texts[0].1.starts_with("The working context was reset"),
        "the re-entry is the recall text alone: {}",
        texts[0].1
    );
    assert!(texts[0].1.contains("the plan"), "{}", texts[0].1);
    assert!(
        !second
            .iter()
            .chain(first.iter())
            .any(|m| texts_of(m).contains(&prompt)),
        "the loop's prompt rides nowhere"
    );
}

/// **An unseeded open with a BOS prefix carries the loop's prompt**, per
/// ADP-4: a llama-family agent not yet seeded opens with one
/// token, the BOS, and nothing seated, so the seat reads unseated and the
/// deployed loop leads with its own prompt and the continuity line, and
/// re-enters with that prompt at the re-entry's head. The
/// storeless agent reads unseated too.
///
/// Perturbation: read the Open's `prefix_tokens` (non-zero here) as the
/// predicate and the seat reads seated.
#[test]
fn an_unseeded_open_with_a_bos_prefix_carries_the_loops_prompt() {
    let prompt = system_prompt();
    let mut entered = enter_seated(Some(UNSEEDED));
    assert!(
        entered.opened_with().is_empty(),
        "the Open carried no identity message"
    );
    assert!(!entered.seated(), "the BOS alone seats nothing");

    let first = texts(&entered.turn(1, "hello"));
    assert_eq!(first.len(), 2, "the opening and the request: {first:?}");
    assert_eq!(first[0].0, weaver_traits::Role::System);
    assert!(
        first[0].1.starts_with(&prompt),
        "the loop's prompt leads: {}",
        first[0].1
    );
    assert!(
        first[0]
            .1
            .contains("Continuity: this session held 1 earlier run"),
        "the continuity line rides beneath it: {}",
        first[0].1
    );
    assert_eq!(first[1], (weaver_traits::Role::User, "hello".to_string()));

    let second = texts(&entered.turn(2, "and again"));
    assert_eq!(second.len(), 2, "the re-entry and the request: {second:?}");
    assert!(
        second[0].1.starts_with(&prompt),
        "the re-entry restores the loop's prompt: {}",
        second[0].1
    );
    drop(entered);

    let mut storeless = enter_seated(None);
    assert!(storeless.opened_with().is_empty());
    assert!(!storeless.seated(), "no member, nothing seated");
    let first = texts(&storeless.turn(1, "hello"));
    assert!(first[0].1.starts_with(&prompt), "{first:?}");
}

/// **The identity recall names the messages the Open carried, by digest**
/// (#617), per `weaver-coordinator-Spec` section 6.1 and `weaver-trace-Spec`
/// sections 3 and 10: with the stand-in recording the Open, the recall's
/// `seated` holds one sha256 per message the Open carried, over that
/// message's text blocks joined, in the Open's order, for an agent seeded
/// once and one seeded twice. An unseeded Open carries nothing and the
/// record holds no identity recall.
///
/// Perturbation: open with the identity's messages reversed after the recall
/// is authored, and the seeded-twice lists differ.
#[test]
fn the_identity_recall_names_the_messages_the_open_carried() {
    use sha2::{Digest, Sha256};
    let digest =
        |message: &weaver_traits::Message| format!("{:x}", Sha256::digest(texts_of(message)));
    for (identity, count) in [(SEEDED, 1), (SEEDED_TWICE, 2)] {
        let mut entered = enter_seated(Some(identity));
        let opened = entered.opened_with();
        assert_eq!(opened.len(), count, "the Open carried every seeding");
        assert_eq!(
            entered.identity_seated(),
            Some(serde_json::json!(
                opened.iter().map(digest).collect::<Vec<_>>()
            )),
            "seated names the messages the Open carried, in its order"
        );
    }
    let mut unseeded = enter_seated(Some(UNSEEDED));
    assert!(unseeded.opened_with().is_empty());
    assert_eq!(
        unseeded.identity_seated(),
        None,
        "nothing seated writes no identity recall"
    );
}

fn texts_of(message: &weaver_traits::Message) -> String {
    texts(std::slice::from_ref(message))
        .pop()
        .map(|(_, text)| text)
        .unwrap_or_default()
}

/// **The load's context follows `load` and admin's acts** (SCL-4, as the
/// amendment reads since this act): a serving enter handed two act records
/// writes `load`, the two `admin.act` records, then the load's one
/// `model.context`, through the start path itself. The stand-in's load is
/// base-only, so the context names no scale and no adapter.
///
/// Perturbation: record the load's context before the open stands, or
/// before the acts, and this fails.
#[test]
fn the_loads_context_follows_load_and_admins_acts() {
    let records = [
        super::acts::record("0123456789abcdef", "install-loop"),
        super::acts::record("fedcba9876543210", "load"),
    ];
    let mut entered = enter_seated_with(None, Some(&records));
    if let ChannelState::Entered(run) = &mut entered.harness.state {
        run.recorder.drain().expect("the record drains");
    }
    let events: Vec<serde_json::Value> =
        crate::scratch::read_sink(&entered.root.0.join("trace.ndjson"))
            .expect("the sink reads back")
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line parses"))
            .collect();
    let kinds = super::seeding::kinds(&events);
    let at = |kind: &str| kinds.iter().position(|k| k == kind);
    let load = at("load").expect("a load");
    assert_eq!(
        kinds[load..load + 4],
        ["load", "admin.act", "admin.act", "model.context"],
        "{kinds:?}"
    );
    assert_eq!(
        kinds.iter().filter(|k| *k == "model.context").count(),
        1,
        "the load's context alone: {kinds:?}"
    );
    let context = &events[load + 3];
    assert_eq!(
        context["payload"],
        serde_json::json!({"scale": null, "adapter": null}),
        "{context}"
    );
    assert!(context.get("turn").is_none(), "turnless: {context}");
}
