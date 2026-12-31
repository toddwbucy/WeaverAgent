/// **The artifact refusal's account names the path and the identity**,
/// per `weaver-spu-Spec` section 3, and the cases the floor carries whole
/// leave no line.
///
/// Perturbation: drop `path` or `uid` from the line and this test fails.
/// Watched under exactly that removal.
#[test]
fn the_artifact_refusal_line_names_the_path_and_the_identity() {
    use weaver_spu::residency::AdmitRefusal;
    let refusal = AdmitRefusal::Unreadable {
        path: "/models/denied/model.gguf".into(),
        step: "resolve",
    };
    let line = super::admit_refusal_line(&refusal).expect("the artifact case has an account");
    let parsed: serde_json::Value = serde_json::from_str(&line).expect("one typed line");
    assert_eq!(parsed["refusal"], "artifact_unreadable");
    assert_eq!(parsed["path"], "/models/denied/model.gguf");
    assert_eq!(parsed["step"], "resolve");
    assert_eq!(parsed["uid"], nix::unistd::geteuid().as_raw());
    assert_eq!(parsed["gid"], nix::unistd::getegid().as_raw());
    let absent = AdmitRefusal::Unresolvable {
        path: "/models/absent.gguf".into(),
        step: "resolve",
    };
    let line = super::admit_refusal_line(&absent).expect("absent has an account too");
    assert!(line.contains("artifact_unresolvable") && line.contains("/models/absent.gguf"));
    assert!(
        super::admit_refusal_line(&AdmitRefusal::AlreadyAttempted).is_none(),
        "a case the floor carries whole leaves no line"
    );
}

/// **An adapter refusal's account names the artifact and the check**, per
/// the adapter binding amendment ADP-2: the floor answers
/// `ArtifactUnreadable` for a digest the pinned file does not hash to and
/// `DeviceCannotAdmit` for a base it was not trained on, and the base meets
/// both of those refusals too, so the line says it was the adapter, at which
/// stage, and as which identity.
///
/// Perturbation: drop the `Adapter` arm, or the `stage` member, and this
/// fails.
#[test]
fn the_adapter_refusal_line_names_the_artifact_and_the_stage() {
    use weaver_spu::lora::{Failure, FailureKind};
    use weaver_spu::residency::AdmitRefusal;
    use weaver_types::LifecycleRefusal;
    for (kind, stage, detail, floor) in [
        (
            FailureKind::Unreadable,
            "adapter-hash",
            "adapter SHA-256 mismatch",
            LifecycleRefusal::ArtifactUnreadable,
        ),
        (
            FailureKind::Incompatible,
            "adapter-base-identity",
            "runtime base BLAKE3 mismatch",
            LifecycleRefusal::DeviceCannotAdmit,
        ),
    ] {
        let failure = Failure {
            kind,
            path: "/models/adapter.gguf".into(),
            stage,
            detail: detail.into(),
            uid: 7,
            gid: 8,
        };
        assert_eq!(failure.lifecycle(), floor, "{stage}");
        let refusal = AdmitRefusal::Adapter(failure);
        let line = super::admit_refusal_line(&refusal).expect("an adapter case has an account");
        let parsed: serde_json::Value = serde_json::from_str(&line).expect("one typed line");
        assert_eq!(
            parsed,
            serde_json::json!({
                "refusal": "adapter",
                "path": "/models/adapter.gguf",
                "stage": stage,
                "detail": detail,
                "uid": 7,
                "gid": 8,
            })
        );
    }
}

/// **Every generation's measurement leads with the adapter, written typed**,
/// per the adapter binding amendment ADP-3: `null` for base-only, the closed
/// object for an adapted load, and the scale as the f32 itself, which a
/// generic value renders `0.699999988079071`. The rest of the measurement
/// follows as it rendered before, and an empty member list still closes a
/// valid object.
///
/// Perturbation: set the member through `serde_json::json!`, or omit it for
/// a base-only load, and this fails.
#[test]
fn every_generation_measurement_leads_with_the_typed_adapter() {
    let rest = serde_json::json!({"model": "m", "blocks": []});
    let rest = rest.as_object().expect("an object");
    assert_eq!(
        super::lead_with_adapter(None, None, rest),
        r#"{"adapter":null,"engine":null,"device":null,"blocks":[],"model":"m"}"#
    );
    assert_eq!(
        super::lead_with_adapter(None, None, &serde_json::Map::new()),
        r#"{"adapter":null,"engine":null,"device":null}"#
    );
    let adapter = weaver_spu::lora::RecordedAdapter {
        artifact: "/models/adapter.gguf".into(),
        sha256: "a".repeat(64),
        scale: 0.7,
    };
    let rendered = super::lead_with_adapter(Some(&adapter), None, rest);
    assert_eq!(
        rendered,
        format!(
            r#"{{"adapter":{{"artifact":"/models/adapter.gguf","sha256":"{}","scale":0.7}},"engine":null,"device":null,"blocks":[],"model":"m"}}"#,
            "a".repeat(64)
        )
    );
    let parsed: serde_json::Value = serde_json::from_str(&rendered).expect("one object");
    assert_eq!(
        parsed["adapter"]["scale"].as_f64().map(|s| s as f32),
        Some(0.7)
    );
}

use super::*;
use weaver_traits::{ContentBlock, Role};
use weaver_types::{
    AgentName, ArtifactRef, DecoderInstruction, DeviceOrdinal, ModelBinding, SpuInstruction,
};

/// **Every argument is read before the answer is given.**
///
/// Perturbation: return on the first `--headroom-bytes` rather than
/// recording it and continuing, and the trailing-unknown case passes with
/// the value served and the mistake unseen. Watched under exactly that.
#[test]
fn the_whole_vector_is_judged() {
    let of = |v: &[&str]| headroom_from(v.iter().map(|s| s.to_string()));
    assert_eq!(
        of(&[]),
        Ok(HEADROOM_BYTES),
        "nothing stated keeps the compiled default"
    );
    assert_eq!(of(&["--headroom-bytes", "1024"]), Ok(1024));
    assert!(
        of(&["--headroom-bytes", "1024", "--bogus"]).is_err(),
        "a misspelled parameter after a good one is still a mistake"
    );
    assert!(
        of(&["--headroom-bytes", "1024", "--headroom-bytes", "2048"]).is_err(),
        "stated twice picks for a deployment that meant one of them"
    );
    assert!(
        of(&["--headroom-bytes"]).is_err(),
        "the value is not optional"
    );
    assert!(
        of(&["--headroom-bytes", "many"]).is_err(),
        "and it is a byte count"
    );
}

fn directive(directive: LifecycleDirective) -> OrganEnvelope {
    OrganEnvelope {
        exchange: ExchangeId {
            opener: Opener::Coordinator,
            ordinal: 1,
        },
        position: Position::Open,
        payload: Payload::Directive(directive),
    }
}

fn binding() -> ModelBinding {
    ModelBinding {
        artifact: ArtifactRef("/nonexistent/artifact".into()),
        devices: vec![DeviceOrdinal(0)],
        sha256: None,
        file_type: None,
        adapter: None,
    }
}

fn instruction() -> SpuInstruction {
    SpuInstruction {
        classify: None,
        decoder: DecoderInstruction {
            model_binding: binding(),
            residual_readout_election: false,
            field_election: None,
            surprisal_election: false,
            refeed_permission: false,
            column_permission: false,
            tunable_values: [
                ("max-tokens-per-turn".to_string(), 4096.0),
                ("context-capacity".to_string(), 4096.0),
            ]
            .into_iter()
            .collect(),
        },
        consults: std::collections::BTreeMap::new(),
    }
}

/// **A release before any admit answers `OutOfOrder`,** per Spec sections 9
/// and 10: the order is judged against the seam's recorded position before
/// the directive reaches residency, so the refusal is the position's and
/// not residency's `NoResidency`.
///
/// Perturbation: route `(BeforeAdmit, Release)` through
/// `residency.release()` and this test fails, because the answer becomes
/// `NoResidency`. Watched under exactly that change.
#[test]
fn a_release_before_any_admit_answers_out_of_order() {
    let mut residency = Residency::new();
    let mut position = SeamPosition::BeforeAdmit;
    assert_eq!(
        dispatch(
            &mut position,
            &mut residency,
            &directive(LifecycleDirective::Release),
            &mut None,
            HEADROOM_BYTES,
        ),
        Payload::Refusal(LifecycleRefusal::OutOfOrder)
    );
    assert_eq!(position, SeamPosition::BeforeAdmit, "and is not queued");
}

/// **The released position is terminal.** A directive of any kind arriving
/// after a release answers `OutOfOrder`. The seam cannot reach this
/// position today, no build being able to admit, so the machine is driven
/// to it directly: the state is this crate's own and the test reads the
/// judgment, not the journey.
#[test]
fn any_directive_after_a_release_answers_out_of_order() {
    let mut residency = Residency::new();
    let mut position = SeamPosition::Released;
    for case in [
        LifecycleDirective::Admit {
            instruction: instruction(),
        },
        LifecycleDirective::Release,
        LifecycleDirective::Stop {
            cause: weaver_types::Cause { uid: 0 },
        },
    ] {
        assert_eq!(
            dispatch(
                &mut position,
                &mut residency,
                &directive(case.clone()),
                &mut None,
                HEADROOM_BYTES
            ),
            Payload::Refusal(LifecycleRefusal::OutOfOrder),
            "{case:?} after a release is out of order"
        );
        assert_eq!(position, SeamPosition::Released, "terminal stays terminal");
    }
}

/// **A second admit answers `OutOfOrder` whatever the first answered.** The
/// first spends the one admission even when it refuses, and the second is
/// refused at the position rather than reaching residency's resolution
/// step.
#[test]
fn a_second_admit_is_refused_at_the_position() {
    let mut residency = Residency::new();
    let mut position = SeamPosition::BeforeAdmit;

    let first = dispatch(
        &mut position,
        &mut residency,
        &directive(LifecycleDirective::Admit {
            instruction: instruction(),
        }),
        &mut None,
        HEADROOM_BYTES,
    );
    assert_eq!(
        first,
        Payload::Refusal(LifecycleRefusal::ArtifactUnresolvable),
        "the first admit runs and refuses on the artifact"
    );
    assert_eq!(position, SeamPosition::AdmitRefused);

    let second = dispatch(
        &mut position,
        &mut residency,
        &directive(LifecycleDirective::Admit {
            instruction: instruction(),
        }),
        &mut None,
        HEADROOM_BYTES,
    );
    assert_eq!(second, Payload::Refusal(LifecycleRefusal::OutOfOrder));
}

/// **An admit carrying any sampling name refuses, naming it**, per
/// `weaver-spu-Spec` section 8 and `weaver-coordinator-spu-contract` section 2:
/// the harness takes the six names out before it forwards the instruction,
/// so a name standing here is a value arriving by a second route. The refusal
/// comes before residency is asked, so the artifact this fixture names, which
/// does not resolve, is never reached, and the one admission is spent.
///
/// Perturbation: drop the sampling-name check from `dispatch` and every case
/// answers `ArtifactUnresolvable`.
#[test]
fn an_admit_carrying_a_sampling_name_refuses_naming_it() {
    for name in weaver_types::SAMPLING_DEFAULT_NAMES {
        let mut residency = Residency::new();
        let mut position = SeamPosition::BeforeAdmit;
        let mut carrying = instruction();
        carrying
            .decoder
            .tunable_values
            .insert(name.to_string(), 1.0);
        assert_eq!(
            dispatch(
                &mut position,
                &mut residency,
                &directive(LifecycleDirective::Admit {
                    instruction: carrying,
                }),
                &mut None,
                HEADROOM_BYTES,
            ),
            Payload::Refusal(LifecycleRefusal::ConfigInvalid {
                field: Some(weaver_types::FieldName(format!("tunable-values.{name}"))),
            }),
            "{name} at admit refuses by name"
        );
        assert_eq!(
            position,
            SeamPosition::AdmitRefused,
            "{name} spends the admission"
        );
    }
}

/// **Only admit and release cross this seam.** Every other case of the
/// floor's closed set refuses as out of order, at every position, the
/// position unchanged (#99 area 3, S01): an admitted SPU that answered a
/// `SavePoint`, a `ForceUnload` or a `Restore` would claim a part of a
/// protocol the contract never gave it. `Enter` is the harness's whole
/// instruction and is refused by the same arm.
///
/// Perturbation: answer `Stop` with `AtRest` in `dispatch` and this test
/// fails on the `Stop` case; answer `SavePoint` or `ForceUnload` while
/// admitted and it fails on that case.
#[test]
fn a_directive_outside_the_drawn_vocabulary_refuses_out_of_order() {
    let cause = weaver_types::Cause { uid: 0 };
    let agent = || AgentName("alpha".into());
    let outside = || {
        vec![
            LifecycleDirective::Leave {
                cause,
                forced: false,
                rollback: false,
            },
            LifecycleDirective::Leave {
                cause,
                forced: true,
                rollback: false,
            },
            LifecycleDirective::JoinLeave { cause },
            LifecycleDirective::Quiesce,
            LifecycleDirective::SavePoint { cause },
            LifecycleDirective::PlanUpdate {
                cause,
                document_sha256: weaver_types::state_flow::Digest::new("1".repeat(64)).unwrap(),
                document: "{}".into(),
            },
            LifecycleDirective::Stop { cause },
            LifecycleDirective::Observe,
            LifecycleDirective::Raise {
                instruction: weaver_types::GateInstruction {
                    access_rule: weaver_types::AccessRule {
                        allowed_uids: Default::default(),
                        allowed_gids: Default::default(),
                        denied_uids: Default::default(),
                    },
                },
                socket: "/nonexistent/gate.sock".into(),
                shell: None,
                shell_con: None,
                files: None,
            },
            LifecycleDirective::Lower,
            LifecycleDirective::Load { agent: agent() },
            LifecycleDirective::Unload { agent: agent() },
            LifecycleDirective::Validate { agent: agent() },
            LifecycleDirective::Show { agent: agent() },
            LifecycleDirective::SavePointVerb { agent: agent() },
            LifecycleDirective::Restore { agent: agent() },
            LifecycleDirective::ForceUnload { agent: agent() },
        ]
    };
    for (start, name) in [
        (SeamPosition::BeforeAdmit, "before the admit"),
        (SeamPosition::AdmitRefused, "after a refused admit"),
        (SeamPosition::Admitted, "while admitted"),
        (SeamPosition::Released, "after the release"),
    ] {
        let mut position = start;
        let mut residency = Residency::new();
        for case in outside() {
            assert_eq!(
                dispatch(
                    &mut position,
                    &mut residency,
                    &directive(case.clone()),
                    &mut None,
                    HEADROOM_BYTES
                ),
                Payload::Refusal(LifecycleRefusal::OutOfOrder),
                "{case:?} {name} is outside this seam's vocabulary"
            );
            assert_eq!(position, start, "{case:?} {name}: not queued");
        }
    }
}

/// A directive that does not open its exchange, or an exchange claiming an
/// opener that is not the harness, is the peer speaking out of turn, judged
/// before the directive's own case is looked at.
///
/// Perturbation: remove the position-and-opener check at the top of
/// `dispatch` and this test fails, because the well-formed admit inside the
/// mis-shapen envelope executes and spends the one admission. Watched under
/// exactly that removal.
#[test]
fn a_mis_shapen_exchange_refuses_before_the_directive_runs() {
    let mut residency = Residency::new();
    let mut position = SeamPosition::BeforeAdmit;

    let mut closing = directive(LifecycleDirective::Admit {
        instruction: instruction(),
    });
    closing.position = Position::Close;
    assert_eq!(
        dispatch(
            &mut position,
            &mut residency,
            &closing,
            &mut None,
            HEADROOM_BYTES
        ),
        Payload::Refusal(LifecycleRefusal::OutOfOrder)
    );

    let mut wrong_opener = directive(LifecycleDirective::Admit {
        instruction: instruction(),
    });
    wrong_opener.exchange.opener = Opener::Spu;
    assert_eq!(
        dispatch(
            &mut position,
            &mut residency,
            &wrong_opener,
            &mut None,
            HEADROOM_BYTES
        ),
        Payload::Refusal(LifecycleRefusal::OutOfOrder)
    );

    assert_eq!(
        position,
        SeamPosition::BeforeAdmit,
        "neither mis-shapen envelope spent the admission"
    );
}

/// A payload that is not a directive is the peer speaking out of turn.
#[test]
fn a_non_directive_payload_refuses_out_of_order() {
    let mut residency = Residency::new();
    let mut position = SeamPosition::BeforeAdmit;
    let envelope = OrganEnvelope {
        exchange: ExchangeId {
            opener: Opener::Coordinator,
            ordinal: 1,
        },
        position: Position::Open,
        payload: Payload::Answer(LifecycleAnswer::Ready),
    };
    assert_eq!(
        dispatch(
            &mut position,
            &mut residency,
            &envelope,
            &mut None,
            HEADROOM_BYTES
        ),
        Payload::Refusal(LifecycleRefusal::OutOfOrder)
    );
}

fn open() -> TokenDirective {
    TokenDirective::Open {
        session: weaver_types::SessionId("s-1".into()),
        messages: vec![],
        column_ask: false,
    }
}

fn append() -> TokenDirective {
    TokenDirective::AppendAndGenerate {
        tool_schemas: vec![],
        turn: weaver_types::TurnKey("t-1".into()),
        delta: vec![],
        sampling: weaver_spu::sampling::Sampling {
            temperature: 0.7,
            top_k: 40,
            top_p: 0.95,
            repetition_penalty: 1.1,
            repetition_window: 64,
            seed: 0,
        },
        max_tokens: 512,
        scale: None,
    }
}

/// **An open before the residency it serves is confirmed refuses and is
/// not queued,** per Spec section 9, one contract's ordering read against
/// the other's. The judgment is pure and precedes the session, so the
/// refusal is about the order and never about work already run.
///
/// Perturbation: make `judge_decode` hold an early open for later and
/// this test fails, there being no refusal to read. Watched under exactly
/// that change.
#[test]
fn an_open_before_residency_refuses_and_after_it_is_in_order() {
    assert_eq!(
        judge_decode(DecodePosition::BeforeOpen, false, &open()),
        Some(TokenRefusal::OutOfOrder),
        "before residency, out of order"
    );
    assert_eq!(
        judge_decode(DecodePosition::BeforeOpen, true, &open()),
        None,
        "after residency, in order"
    );
}

/// **A directive before any open answers `NotOpen`,** the refusal case
/// `weaver-types-Spec` section 4.4 gives the not-open session, distinct
/// from the ordering refusal because the harness reads the two
/// differently: one says open first, the other says never.
#[test]
fn a_directive_before_any_open_answers_not_open() {
    for directive in [
        append(),
        TokenDirective::Cancel {
            turn: weaver_types::TurnKey("t-1".into()),
        },
        TokenDirective::Flush {
            keep: 0,
            scale: None,
        },
        TokenDirective::MeasureDelta {
            keep: 0,
            delta: vec![],
            tool_schemas: vec![],
            scale: None,
        },
    ] {
        assert_eq!(
            judge_decode(DecodePosition::BeforeOpen, true, &directive),
            Some(TokenRefusal::NotOpen),
            "{directive:?} before any open"
        );
    }
}

/// **A second open refuses rather than rewinding,** per the contract's
/// open-first-and-once, the flush being what a rewind has instead.
#[test]
fn a_second_open_refuses_rather_than_rewinding_on_the_seam() {
    assert_eq!(
        judge_decode(DecodePosition::AtRest, true, &open()),
        Some(TokenRefusal::OutOfOrder)
    );
}

/// **A reopen is in order at rest alone** (`weaver-spu-Spec` section 4.2):
/// before the first open there is no session to replace. Perturbation: admit
/// it before the open, and the first arm fails.
#[test]
fn a_reopen_is_in_order_at_rest_and_not_before_the_open() {
    let reopen = TokenDirective::Reopen {
        session: weaver_types::SessionId("s-2".into()),
        messages: vec![],
        column_ask: false,
    };
    assert_eq!(
        judge_decode(DecodePosition::BeforeOpen, true, &reopen),
        Some(TokenRefusal::NotOpen)
    );
    assert_eq!(judge_decode(DecodePosition::AtRest, true, &reopen), None);
}

/// **The old session is gone before the new one is made**, since one card may
/// not hold both contexts (`weaver-spu-Spec` section 4.2), and a maker that
/// fails leaves none. Perturbation: make first and assign after, and the maker
/// finds the old one standing.
#[test]
fn a_session_is_dropped_before_its_successor_is_made() {
    use std::rc::Rc;
    let old = Rc::new(());
    let gone = Rc::downgrade(&old);
    let mut standing = Some(old);
    let made = placement::replace(&mut standing, || {
        assert_eq!(gone.strong_count(), 0, "the old one still stands");
        Ok::<_, ()>((Rc::new(()), 7))
    });
    assert_eq!(made, Ok(7));
    assert!(standing.is_some());

    let gone = Rc::downgrade(standing.as_ref().unwrap());
    let failed = placement::replace(&mut standing, || {
        assert_eq!(gone.strong_count(), 0, "the old one still stands");
        Err::<(Rc<()>, ()), _>("no room")
    });
    assert_eq!(failed, Err("no room"));
    assert!(standing.is_none());
}

/// **A block the family cannot render refuses as the delta malformed for
/// the family,** the contract's own case. The tool workflow lifted the
/// blanket block, so the subject here is a shape no party authors: a
/// tool call riding a user turn, which qwen2 renders for the assistant
/// alone.
///
/// What this reads is the refusal arriving at the seam's own vocabulary,
/// so it exercises the live generation preparation and refusal mapping,
/// before tokenization. The role arm's wildcard is the future's alone and no
/// test can construct its subject, `Role` being non-exhaustive with every
/// current case rendered by the families that call the shared name kernel.
#[test]
fn a_non_text_block_refuses_as_malformed_delta() {
    let message = Message {
        role: Role::User,
        content: vec![ContentBlock::ToolCall(weaver_traits::ToolCall {
            name: "calculator".into(),
            arguments: "{}".into(),
        })],
    };
    assert_eq!(
        placement::prepare_generation(
            family::qwen2::renderer(),
            family::qwen2::GENERATION_OPENER,
            &[message],
            &[],
            |_| panic!("malformed input reached tokenization"),
        ),
        Err(placement::PlacementFailure::Render(
            TokenRefusal::MalformedDelta
        )),
    );
}

/// **A tool result is not renderable under gemma4, and the refusal is the
/// family's rather than the root's.**
///
/// The family has no tool turn: its template carries tool results as
/// standalone blocks outside the turn structure. Rendering one as
/// `<|turn>tool` would be a silent substitution, so it refuses until the
/// tool workflow names the block shape.
///
/// Perturbation: give `Gemma4::role_name` a `Role::ToolResult => "tool"`
/// arm and this fails, the render then succeeding on a turn shape the
/// artifact's template never produces.
#[test]
fn gemma4_refuses_a_tool_result_rather_than_inventing_a_turn() {
    let message = Message {
        role: Role::ToolResult,
        content: vec![ContentBlock::Text {
            text: "42".to_string(),
        }],
    };
    assert_eq!(
        placement::prepare_generation(
            family::gemma4::renderer(),
            family::gemma4::GENERATION_OPENER,
            &[message],
            &[],
            |_| panic!("unrenderable tool result reached tokenization"),
        ),
        Err(placement::PlacementFailure::Render(
            TokenRefusal::MalformedDelta
        )),
    );

    // The contrast, so this reads as a distinction rather than as a family
    // that refuses everything: the authored shape - the granted door's
    // result block in the tool-result role - renders under qwen2.
    let message = Message {
        role: Role::ToolResult,
        content: vec![ContentBlock::ToolResult(weaver_traits::ToolResultBlock {
            content: "42".to_string(),
        })],
    };
    let mut tokenized = false;
    let prepared = placement::prepare_generation(
        family::qwen2::renderer(),
        family::qwen2::GENERATION_OPENER,
        &[message],
        &[],
        |_| {
            tokenized = true;
            Ok(vec![])
        },
    );
    assert!(prepared.is_ok());
    assert!(tokenized, "a renderable tool result reaches tokenization");
}

/// At rest, a cancel and a flush are both in order for the seam: the
/// cancel answers at rest rather than refusing, which is the executor's
/// answer and not this judgment's refusal.
#[test]
fn cancel_and_flush_are_in_order_at_rest() {
    assert_eq!(
        judge_decode(
            DecodePosition::AtRest,
            true,
            &TokenDirective::MeasureDelta {
                keep: u64::MAX,
                delta: vec![],
                tool_schemas: vec!["schema".into()],
                scale: None,
            },
        ),
        None
    );
    assert_eq!(
        judge_decode(
            DecodePosition::AtRest,
            true,
            &TokenDirective::Cancel {
                turn: weaver_types::TurnKey("t-1".into()),
            },
        ),
        None
    );
    assert_eq!(
        judge_decode(
            DecodePosition::AtRest,
            true,
            &TokenDirective::Flush {
                keep: 0,
                scale: None,
            }
        ),
        None
    );
}

#[test]
fn active_decode_refuses_measurement_without_cancelling_or_queuing_it() {
    use nix::sys::socket::{AddressFamily, SockFlag, SockType, setsockopt, socketpair};
    use nix::sys::time::TimeVal;
    use weaver_spu::channel::decode_from_owned;

    let (client, server) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    setsockopt(
        &client,
        nix::sys::socket::sockopt::ReceiveTimeout,
        &TimeVal::new(2, 0),
    )
    .unwrap();
    let client = decode_from_owned(client);
    let server = decode_from_owned(server);
    client
        .send_octets(
            &serde_json::to_vec(&TokenDirective::MeasureDelta {
                keep: 0,
                delta: vec![],
                tool_schemas: vec!["schema".into()],
                scale: None,
            })
            .unwrap(),
        )
        .unwrap();
    // This is the same poll used by active generation and diagnostic re-feed.
    let mut poll = SeamCancel {
        socket: &server,
        refeed_turn: None,
        cancelled: false,
        fatal: false,
        halt: None,
    };
    assert!(!poll.cancelled());
    assert!(!poll.cancelled && !poll.fatal);
    assert_eq!(
        serde_json::from_slice::<TokenRefusal>(&client.recv_octets().unwrap()).unwrap(),
        TokenRefusal::OutOfOrder,
    );
    assert!(client.try_recv_octets().unwrap().is_none());
    assert!(!poll.cancelled());
    client
        .send_octets(
            &serde_json::to_vec(&TokenDirective::Cancel {
                turn: weaver_types::TurnKey("active".into()),
            })
            .unwrap(),
        )
        .unwrap();
    assert!(poll.cancelled());
    assert!(poll.cancelled && !poll.fatal);
}

/// **The report crosses on the answer**, per Spec section 10 on the
/// operator's ruling of 2026-10-13 (#31): a parse that met an unrecovered call
/// yields the block in the content, in emission order, and the entry in the
/// report, its reason and grammar carried onto the floor's types, at the one
/// site both the generation and the re-feed build their answers from.
///
/// Perturbation: return an empty report, as the operator-channel print did,
/// and the entry assertion fails.
#[test]
fn the_report_crosses_on_the_answer() {
    let emission = format!(
        "ok {}not json{}",
        family::qwen2::CALL_OPEN,
        family::qwen2::CALL_CLOSE
    );
    let parsed = family::Family::parse(&family::qwen2::Qwen2, &emission, None);
    let (content, unrecovered) = answer_parts(parsed);
    let fragment = format!(
        "{}not json{}",
        family::qwen2::CALL_OPEN,
        family::qwen2::CALL_CLOSE
    );
    assert_eq!(
        content,
        vec![
            weaver_traits::ContentBlock::Text { text: "ok ".into() },
            weaver_traits::ContentBlock::UnrecoveredCall {
                fragment: fragment.clone()
            },
        ]
    );
    assert_eq!(unrecovered.len(), 1);
    assert_eq!(unrecovered[0].fragment, fragment);
    assert!(matches!(
        unrecovered[0].reason,
        weaver_types::UnrecoveredReason::Unparsed { .. }
    ));
    assert_eq!(
        unrecovered[0].grammar,
        weaver_types::CallGrammar {
            family: "qwen2".into(),
            open: family::qwen2::CALL_OPEN.into(),
            close: Some(family::qwen2::CALL_CLOSE.into()),
        }
    );
}

/// **The drawn stop names the condition that ended the generation**, per Spec
/// section 5: the parse reads that name to meet a closer that came as the
/// stop, and a generation no stop ended names none.
///
/// Perturbation: name the family's first condition whatever was drawn, and
/// the second assertion fails.
#[test]
fn the_drawn_stop_names_its_condition() {
    let stop = weaver_spu::residency::StopSet {
        tokens: vec![TokenId(7), TokenId(9)],
        terminator: TokenId(7),
        unpromoted: vec![],
        named: vec![("<|eot_id|>", TokenId(7)), ("<|eom_id|>", TokenId(9))],
    };
    assert_eq!(ended_by(&stop, Some(TokenId(7))), Some("<|eot_id|>"));
    assert_eq!(ended_by(&stop, Some(TokenId(9))), Some("<|eom_id|>"));
    assert_eq!(ended_by(&stop, Some(TokenId(3))), None, "an unnamed token");
    assert_eq!(ended_by(&stop, None), None, "no stop ended it");
}

/// **SCL-4: the request's and the measurement's `adapter` carry the scale
/// the generation ran at**, not the load's. A generation at 0.5 on a load
/// declaring 1.0 writes 0.5 in both. One at the declared scale writes it. A
/// base-only load writes `null`. A scale of 0, asked as `-0` or declared as
/// `-0`, writes `0.0` and never `-0.0` (SCL-2). The request leads with the
/// member written as the f32 itself, so 0.7 reads `0.7` and never the
/// widened `0.699999988079071` (ADP-3), its other members after it in their
/// order.
///
/// Perturbation: let `adapter_at` keep the load's scale, write the
/// request's member through a generic value, or write the scale
/// unnormalized, and this fails.
#[test]
fn the_records_adapter_carries_the_generations_scale() {
    let loaded = weaver_spu::lora::RecordedAdapter {
        artifact: "/models/adapter.gguf".into(),
        sha256: "a".repeat(64),
        scale: 1.0,
    };
    let rest = serde_json::Map::new();
    let scale_of = |adapter: Option<&weaver_spu::lora::RecordedAdapter>| {
        let request: serde_json::Value = serde_json::from_str(&super::render_request(
            adapter,
            &serde_json::json!({"rendered": "r"}),
        ))
        .expect("one object");
        let request = request["adapter"].clone();
        let measurement: serde_json::Value =
            serde_json::from_str(&super::lead_with_adapter(adapter, None, &rest))
                .expect("one object");
        assert_eq!(request, measurement["adapter"], "both carry one member");
        request
    };

    let at_half = super::adapter_at(Some(&loaded), Some(0.5));
    assert_eq!(at_half.as_ref().map(|a| a.scale), Some(0.5));
    assert_eq!(scale_of(at_half.as_ref())["scale"], serde_json::json!(0.5));
    assert_eq!(
        scale_of(at_half.as_ref())["sha256"],
        serde_json::json!("a".repeat(64))
    );

    let declared = super::adapter_at(Some(&loaded), Some(1.0));
    assert_eq!(scale_of(declared.as_ref())["scale"], serde_json::json!(1.0));
    assert_eq!(
        super::adapter_at(Some(&loaded), None).map(|a| a.scale),
        Some(1.0)
    );

    assert_eq!(super::adapter_at(None, None), None);
    assert_eq!(scale_of(None), serde_json::Value::Null);

    let zero = super::adapter_at(Some(&loaded), Some(-0.0)).expect("an adapter");
    let declared_zero = weaver_spu::lora::RecordedAdapter {
        scale: -0.0,
        ..loaded.clone()
    };
    for adapter in [&zero, &declared_zero] {
        let mut written = Vec::new();
        weaver_spu::lora::RecordedAdapter::write_member(Some(adapter), &mut written)
            .expect("the member writes");
        let written = String::from_utf8(written).expect("utf-8");
        assert!(written.ends_with(r#""scale":0.0}"#), "{written}");
    }
    assert!(
        super::adapter_at(Some(&declared_zero), None)
            .expect("an adapter")
            .scale
            .is_sign_positive()
    );

    let at_seven_tenths = super::adapter_at(Some(&loaded), Some(0.7));
    assert_eq!(
        super::render_request(
            at_seven_tenths.as_ref(),
            &serde_json::json!({"template": "t", "rendered": "r"}),
        ),
        format!(
            r#"{{"adapter":{{"artifact":"/models/adapter.gguf","sha256":"{}","scale":0.7}},"rendered":"r","template":"t"}}"#,
            "a".repeat(64)
        ),
        "the f32 itself, first, the rest in their order"
    );
    assert_eq!(
        super::render_request(None, &serde_json::json!({"rendered": "r"})),
        r#"{"adapter":null,"rendered":"r"}"#
    );
}

/// **A replay's byte counts stand only beside the draws they were counted
/// on** (Spec section 6): one draw that is another token, or fewer draws,
/// leaves the member out. Perturbation: hand the counts on as they are.
#[test]
fn a_replays_byte_counts_go_where_a_draw_differs() {
    let of = |ids: &[u32]| ids.iter().map(|id| TokenId(*id)).collect::<Vec<_>>();
    let counts = [1u64, 2, 3];
    let recorded = of(&[7, 8, 9]);
    let kept = |drawn: &[u32]| counts_of_draws(Some(&counts), &of(drawn), &recorded);
    assert_eq!(kept(&[7, 8, 9]), Some(&counts[..]));
    assert_eq!(kept(&[7, 5, 9]), None);
    assert_eq!(kept(&[7, 8]), None);
    assert_eq!(counts_of_draws(None, &recorded, &recorded), None);
}

/// **A replay's first difference is spelled in the two tokens' own text**
/// (Spec section 4.6), the input searched before the draws, and a token that
/// is a part of a character is left out.
///
/// Perturbations: show the replaced text of a part, and the second case holds
/// a mark; spell the draws first, and the third names them.
#[test]
fn a_replays_first_difference_is_spelled() {
    let of = |ids: &[u32]| ids.iter().map(|id| TokenId(*id)).collect::<Vec<_>>();
    let spell = |token: TokenId| {
        let bytes: &[u8] = match token.0 {
            7 => b" red",
            8 => b" blue",
            9 => &[0xf0, 0x9f],
            _ => return None,
        };
        let (text, invalid_utf8) = weaver_spu::emission::replaced(bytes);
        Some(Emission {
            text,
            invalid_utf8,
            token_bytes: None,
        })
    };
    let told = |input: (&[u32], &[u32]), output: (&[u32], &[u32])| {
        difference_text(
            (&of(input.0), &of(input.1)),
            (&of(output.0), &of(output.1)),
            &spell,
        )
        .map(|text| (text.recorded, text.recomputed))
    };
    let text = |text: &str| Some(text.to_string());
    let same: (&[u32], &[u32]) = (&[1], &[1]);
    assert_eq!(
        told(same, (&[7], &[8])),
        Some((text(" red"), text(" blue")))
    );
    assert_eq!(told(same, (&[7], &[9])), Some((text(" red"), None)));
    assert_eq!(
        told((&[8], &[7]), (&[7], &[9])),
        Some((text(" blue"), text(" red")))
    );
    assert_eq!(told(same, (&[7, 8], &[7])), Some((text(" blue"), None)));
    assert_eq!(told(same, (&[7], &[7])), None);
}
