//! conforms: types-loop0-encoding-json
//! conforms: types-tagging-test
//! conforms: types-frame-survives-arbitrary-octets
//!
//! The wire-shape tests of `weaver-types-Spec` section 4.3. The Spec states the
//! envelope's layout rather than leaving it to a reader, and these tests hold
//! the code to the stated octets, including the two failure shapes an earlier
//! draft of the Spec verified against serde 1.x: duplicate tag names and
//! newtype variants that cannot serialize.

use weaver_types::{
    AgentName, AgentState, ExchangeId, LifecycleAnswer, LifecycleDirective, LifecycleRefusal,
    Opener, OrganEnvelope, Payload, Position, RefusingOrgan,
};

/// The envelope's layout, exactly as the Spec states it.
#[test]
fn envelope_layout_is_the_stated_shape() {
    let envelope = OrganEnvelope {
        exchange: ExchangeId {
            opener: Opener::Admin,
            ordinal: 7,
        },
        position: Position::Open,
        payload: Payload::Directive(LifecycleDirective::Load {
            agent: AgentName("alpha".to_string()),
        }),
    };
    let json = serde_json::to_string(&envelope).expect("serializes");
    assert_eq!(
        json,
        concat!(
            "{\"exchange\":{\"opener\":\"admin\",\"ordinal\":7},",
            "\"position\":\"open\",",
            "\"payload\":{\"kind\":\"directive\",\"body\":{\"kind\":\"load\",\"agent\":\"alpha\"}}}"
        )
    );
    let back: OrganEnvelope = serde_json::from_str(&json).expect("deserializes");
    assert_eq!(envelope, back);
}

/// The boxed aggregate case round-trips: a refusing organ's reason reaches
/// admin without translation.
#[test]
fn organ_refused_carries_the_inner_reason_unchanged() {
    let refusal = LifecycleRefusal::OrganRefused {
        organ: RefusingOrgan::Spu,
        reason: Box::new(LifecycleRefusal::DeviceCannotAdmit),
    };
    let json = serde_json::to_string(&refusal).expect("serializes");
    assert_eq!(
        json,
        "{\"kind\":\"organ_refused\",\"organ\":\"spu\",\"reason\":{\"kind\":\"device_cannot_admit\"}}"
    );
    let back: LifecycleRefusal = serde_json::from_str(&json).expect("deserializes");
    assert_eq!(refusal, back);
}

/// **The two boxed payloads cross as the payloads do**, per
/// `weaver-types-Spec` section 4.2 as of 2026-09-06 and issue #475: `Enter`
/// carries its payload boxed and `State` its load boxed, and the box is not
/// on the wire. Each value is serialized, read back, and compared whole, and
/// the state's rendering is pinned to the shape a reader of `main` met, so
/// a change to the wire's spelling fails here rather than at a peer.
#[test]
fn the_boxed_payloads_cross_as_the_payloads_do() {
    let enter = LifecycleDirective::Enter {
        payload: Box::new(sample_enter_payload()),
    };
    let json = serde_json::to_string(&enter).expect("serializes");
    assert!(json.starts_with("{\"kind\":\"enter\",\"payload\":{\"session\":\"s-1\""));
    let back: LifecycleDirective = serde_json::from_str(&json).expect("deserializes");
    assert_eq!(enter, back);

    let state = LifecycleAnswer::State {
        plan: None,
        state: AgentState::Idle,
        load: Some(Box::new(weaver_types::LoadFacts {
            session: weaver_types::SessionId("s-1".into()),
            run: weaver_types::RunId("r-1".into()),
            declaration: "d".into(),
            artifact: weaver_types::ArtifactRef("/models/a.gguf".into()),
            residual_readout: false,
            field: None,
            surprisal: false,
            state_election: weaver_types::StateElection {
                all_kinds: false,
                keys: Vec::new(),
                carried: Vec::new(),
            },
            state_store: weaver_types::StateStore::default(),
            state_member: false,
            composer: weaver_types::Composer {
                binary: "weaver-coordinator".into(),
                file: None,
                sha256: None,
            },
            drain_bound: None,
            wind_down_bound: None,
        })),
        constituents: Vec::new(),
        replay: None,
        changes: None,
        fork: None,
    };
    let json = serde_json::to_string(&state).expect("serializes");
    assert_eq!(
        json,
        concat!(
            "{\"kind\":\"state\",\"state\":\"idle\",\"load\":{",
            "\"session\":\"s-1\",\"run\":\"r-1\",\"declaration\":\"d\",",
            "\"artifact\":\"/models/a.gguf\",\"residual_readout\":false,",
            "\"surprisal\":false,",
            "\"state_election\":{\"all-kinds\":false,\"keys\":[],\"carried\":[]},",
            "\"state_store\":{\"engine\":\"sqlite\"},",
            "\"state_member\":false,\"composer\":{\"binary\":\"weaver-coordinator\"}}}"
        ),
        "the load crosses unboxed and in the Spec's spelling"
    );
    let back: LifecycleAnswer = serde_json::from_str(&json).expect("deserializes");
    assert_eq!(state, back);
}

/// **The election's `carried` crosses beside `keys`, and an election that
/// names none reads as none** (`weaver-types-Spec` section 2,
/// `state-management-spec-16` TF-CARRY): the member is always written, in the
/// floor's spelling, and a rendering without it, as an admin that resolves no
/// rule sends, reads with `carried` empty and not as a refusal.
///
/// Perturbations: drop the member's default and the rendering without it
/// refuses; skip the member where it is empty and the default's rendering
/// names no `carried`.
#[test]
fn the_elections_carried_crosses_and_defaults_to_none() {
    let election = weaver_types::StateElection {
        all_kinds: false,
        keys: Vec::new(),
        carried: vec![weaver_types::ElectedKindConfig {
            kind: "turn.started".into(),
            paths: vec!["loop".into()],
        }],
    };
    let json = serde_json::to_string(&election).expect("serializes");
    assert_eq!(
        json,
        concat!(
            "{\"all-kinds\":false,\"keys\":[],",
            "\"carried\":[{\"kind\":\"turn.started\",\"paths\":[\"loop\"]}]}"
        )
    );
    let back: weaver_types::StateElection = serde_json::from_str(&json).expect("reads");
    assert_eq!(back, election);

    assert_eq!(
        serde_json::to_string(&weaver_types::StateElection::default()).unwrap(),
        "{\"all-kinds\":true,\"keys\":[],\"carried\":[]}"
    );
    let without: weaver_types::StateElection =
        serde_json::from_str("{\"all-kinds\":true,\"keys\":[]}").expect("reads without it");
    assert_eq!(without, weaver_types::StateElection::default());
    assert!(
        serde_json::from_str::<weaver_types::StateElection>(
            "{\"all-kinds\":true,\"keys\":[],\"carry\":[]}"
        )
        .is_err(),
        "a member outside the three still refuses"
    );
}

/// **The enter always carries `conversations`** (`weaver-types-Spec`
/// section 4.2, `weaver-admin-coordinator-contract` section 3): `[]` where no
/// channel has one, each line as admin keeps it, and an enter without the
/// member refuses at the parse, as every member the enter always carries
/// does. Perturbation: give the member a default, and the stripped enter
/// parses.
#[test]
fn the_enter_always_carries_the_conversations() {
    let mut payload = sample_enter_payload();
    let json = serde_json::to_value(&payload).expect("serializes");
    assert_eq!(json["conversations"], serde_json::json!([]));
    payload.conversations = vec![weaver_types::conversation::ConversationLine {
        channel: 2,
        conversation: "c-1".into(),
        uid: 1000,
    }];
    let json = serde_json::to_value(&payload).expect("serializes");
    assert_eq!(
        json["conversations"],
        serde_json::json!([{"channel": 2, "conversation": "c-1", "uid": 1000}])
    );
    let mut stripped = json.clone();
    stripped
        .as_object_mut()
        .expect("an object")
        .remove("conversations");
    assert!(serde_json::from_value::<weaver_types::EnterPayload>(stripped).is_err());
    let back: weaver_types::EnterPayload = serde_json::from_value(json).expect("parses");
    assert_eq!(back, payload);
}

/// An unknown payload kind refuses rather than defaulting, the same refusal
/// posture the message model holds.
#[test]
fn unknown_payload_kind_refuses() {
    let json = "{\"kind\":\"telemetry\",\"body\":{}}";
    assert!(serde_json::from_str::<Payload>(json).is_err());
}

/// **The measurement splices and never quotes**, per `weaver-types-Spec`
/// section 4.4: the payload of `Generated` carries pre-serialized JSON as a
/// member of the answer's object, and a quoted string in its place is the
/// double encoding the `RawValue` election exists to prevent.
///
/// The round trip is through bytes, because the read side is where a tagging
/// that buffers fails: a shape that serializes clean and cannot come back is
/// a wire type only one party can use.
#[test]
fn the_measurement_splices_and_never_quotes() {
    let measurement = serde_json::value::RawValue::from_string(
        r#"{"tokens":[151643,872],"timings":{"prefill_ms":12}}"#.to_string(),
    )
    .expect("valid JSON splices");
    let request = serde_json::value::RawValue::from_string(
        serde_json::json!({"rendered":"<|im_start|>user\nhi<|im_end|>\n","template":"qwen2","sampling":{}}).to_string(),
    )
    .expect("valid JSON splices");
    let answer = weaver_types::TokenAnswer::Generated(weaver_types::Generation {
        invalid_utf8: Vec::new(),
        content: vec![weaver_traits::ContentBlock::ToolCall(
            weaver_traits::ToolCall {
                name: "calculator".to_string(),
                arguments: r#"{"expression":"1+1"}"#.to_string(),
            },
        )],
        unrecovered: vec![],
        emission: "two words".to_string(),
        finish: weaver_types::Finish::Completed,
        request,
        measurement,
        resident: 64,
        capacity: 4096,
        scale: None,
        difference: None,
    });

    let bytes = serde_json::to_string(&answer).expect("serializes");
    let encoded: serde_json::Value = serde_json::from_str(&bytes).expect("valid JSON");
    assert_eq!(
        encoded["kind"], "generated",
        "adjacently tagged under the spliced-member arm, not externally: {bytes}"
    );
    assert!(
        encoded["body"]["measurement"].is_object(),
        "the measurement nests in the adjacent body as an object: {bytes}"
    );
    assert_eq!(
        encoded["body"]["resident"], 64,
        "the fullness rides as typed members of the body: {bytes}"
    );
    assert_eq!(encoded["body"]["capacity"], 4096, "{bytes}");
    assert!(
        bytes.contains(r#""measurement":{"tokens":[151643,872]"#),
        "the measurement is a member, spliced: {bytes}"
    );
    assert!(
        !bytes.contains(r#""measurement":"{"#),
        "and never a quoted string: {bytes}"
    );

    let back: weaver_types::TokenAnswer = serde_json::from_str(&bytes).expect("deserializes");
    assert_eq!(back, answer, "and the round trip holds through bytes");
}

/// The directive's ask round-trips, carrying the generation's values.
///
/// **Every generation carries the values it samples with**, per
/// `weaver-spu-Spec` section 8 on the operator's ruling of 2026-11-11: the six
/// members by name, and no tunable map, which left this seam when the values
/// became the generation's own.
#[test]
fn the_token_directive_round_trips_through_bytes() {
    let directive = weaver_types::TokenDirective::AppendAndGenerate {
        turn: weaver_types::TurnKey("t-7".into()),
        delta: vec![],
        tool_schemas: vec![],
        sampling: weaver_types::Sampling {
            temperature: 0.5,
            top_k: 40,
            top_p: 0.75,
            repetition_penalty: 1.25,
            repetition_window: 64,
            seed: 11,
        },
        max_tokens: 9,
        scale: None,
    };
    let bytes = serde_json::to_string(&directive).expect("serializes");
    assert!(
        bytes.contains(r#""kind":"append_and_generate""#),
        "internally tagged, snake case: {bytes}"
    );
    assert!(
        bytes.contains(
            r#""sampling":{"temperature":0.5,"top_k":40,"top_p":0.75,"repetition_penalty":1.25,"repetition_window":64,"seed":11},"max_tokens":9"#
        ) && !bytes.contains("tunable"),
        "the six members by name and the bound, no tunable map: {bytes}"
    );
    let back: weaver_types::TokenDirective = serde_json::from_str(&bytes).expect("deserializes");
    assert_eq!(back, directive);
}

/// **One rule judges every carried set**, per `weaver-spu-Spec` section 8's
/// table: the first member outside its range is named, in declaration order,
/// and every edge the table states is read on both sides.
///
/// Perturbation: admit a `top_p` of zero, a negative temperature, or a count
/// at `SAMPLING_COUNT_CEILING`, and the matching case fails.
#[test]
fn a_carried_set_outside_its_range_names_the_member() {
    use weaver_types::{SAMPLING_COUNT_CEILING, Sampling, SamplingMember};
    let within = Sampling {
        temperature: 0.0,
        top_k: 0,
        top_p: 1.0,
        repetition_penalty: 1.0,
        repetition_window: SAMPLING_COUNT_CEILING - 1,
        seed: u64::MAX,
    };
    assert_eq!(within.out_of_range(), None, "every edge inside its range");
    for (member, outside) in [
        (
            SamplingMember::Temperature,
            Sampling {
                temperature: -0.1,
                ..within
            },
        ),
        (
            SamplingMember::Temperature,
            Sampling {
                temperature: f32::NAN,
                ..within
            },
        ),
        (
            SamplingMember::Temperature,
            Sampling {
                temperature: f32::INFINITY,
                ..within
            },
        ),
        (
            SamplingMember::TopK,
            Sampling {
                top_k: SAMPLING_COUNT_CEILING,
                ..within
            },
        ),
        (
            SamplingMember::TopP,
            Sampling {
                top_p: 0.0,
                ..within
            },
        ),
        (
            SamplingMember::TopP,
            Sampling {
                top_p: 1.01,
                ..within
            },
        ),
        (
            SamplingMember::TopP,
            Sampling {
                top_p: f32::NAN,
                ..within
            },
        ),
        (
            SamplingMember::RepetitionPenalty,
            Sampling {
                repetition_penalty: 0.0,
                ..within
            },
        ),
        (
            SamplingMember::RepetitionPenalty,
            Sampling {
                repetition_penalty: f32::INFINITY,
                ..within
            },
        ),
        (
            SamplingMember::RepetitionWindow,
            Sampling {
                repetition_window: SAMPLING_COUNT_CEILING,
                ..within
            },
        ),
    ] {
        assert_eq!(outside.out_of_range(), Some(member), "{outside:?}");
    }
}

/// **A field reports past no cutoff it is below, nor past zero's**, per
/// `weaver-spu-Spec` section 7.5: a `top_k` above the depth, or zero, whose
/// cutoff is the whole vocabulary, is below the cutoff, and a depth at or
/// above a nonzero `top_k` is not.
///
/// Perturbation: drop the zero arm from `field_below_cutoff` and the second
/// case fails. Watched under exactly that removal.
#[test]
fn the_field_is_below_a_cutoff_above_its_depth_and_below_zeros() {
    assert!(weaver_types::field_below_cutoff(8, 9));
    assert!(weaver_types::field_below_cutoff(64, 0));
    assert!(!weaver_types::field_below_cutoff(8, 8));
    assert!(!weaver_types::field_below_cutoff(8, 1));
}

/// The refusal's overflow carries the session's own account, per the decode
/// contract's section 5, and the fieldless cases are plain tagged strings.
#[test]
fn the_token_refusal_carries_the_account() {
    let refusal = weaver_types::TokenRefusal::Overflow {
        resident: 4096,
        requested: 512,
        capacity: 4352,
    };
    let bytes = serde_json::to_string(&refusal).expect("serializes");
    assert!(bytes.contains(r#""kind":"overflow""#) && bytes.contains(r#""resident":4096"#));
    let back: weaver_types::TokenRefusal = serde_json::from_str(&bytes).expect("deserializes");
    assert_eq!(back, refusal);
    let not_open: weaver_types::TokenRefusal =
        serde_json::from_str(r#"{"kind":"not_open"}"#).expect("a fieldless case reads");
    assert_eq!(not_open, weaver_types::TokenRefusal::NotOpen);
}

/// Arbitrary octets round-trip the frame and the envelope, per the frame
/// election of `weaver-types-Spec` section 4.1: every byte value, no UTF-8
/// assumed, the encoding surviving what a splice would not.
#[test]
fn the_frame_survives_arbitrary_octets() {
    let octets: Vec<u8> = (0u8..=255).cycle().take(700).collect();
    let envelope = OrganEnvelope {
        exchange: ExchangeId {
            opener: Opener::Gate,
            ordinal: 3,
        },
        position: Position::Open,
        payload: Payload::Frame(weaver_types::TurnFrame::carry(&octets)),
    };
    let json = serde_json::to_string(&envelope).expect("serializes");
    let back: OrganEnvelope = serde_json::from_str(&json).expect("deserializes");
    let Payload::Frame(frame) = back.payload else {
        panic!("the frame came back as something else");
    };
    assert_eq!(frame.octets().expect("canonical"), octets);
}

/// Empty octets are a legal frame: the empty member, decoding to nothing.
#[test]
fn the_empty_frame_carries_and_returns_nothing() {
    let frame = weaver_types::TurnFrame::carry(b"");
    assert_eq!(frame.octets, "");
    assert_eq!(frame.octets().expect("canonical"), Vec::<u8>::new());
}

/// The decode refuses what the encode would not produce, per the election:
/// one octet sequence, exactly one carried form. Each rejected member is a
/// second spelling, off-boundary, whitespace-bearing, interior-padded, or
/// carrying trailing bits the encode zeroes.
#[test]
fn the_decode_refuses_the_noncanonical_forms() {
    for bad in [
        "QQ",       // off the four-boundary
        "QQ=",      // off the four-boundary with padding
        " QQ==",    // leading whitespace
        "Q Q==",    // interior whitespace
        "Q\nQ==",   // a line break
        "QR==",     // trailing bits set where two octets are absent
        "QUJ=",     // trailing bits set where one octet is absent
        "QQ==QQ==", // padding anywhere but the tail
        "=QQ=",     // padding leading a group
    ] {
        let frame = weaver_types::TurnFrame {
            octets: bad.to_string(),
            dialer: None,
            dialer_groups: None,
        };
        assert!(frame.octets().is_none(), "{bad:?} decoded as canonical");
    }
    let canonical = weaver_types::TurnFrame {
        octets: "QUI=".to_string(),
        dialer: None,
        dialer_groups: None,
    };
    assert_eq!(canonical.octets().expect("canonical"), b"AB");
}

/// **A request line decodes typed, each member once**, per
/// `weaver-gate-world-contract` section 2: a repeated `role` or `text` refuses,
/// an unknown member refuses, a missing `text` refuses, a bare line carries no
/// role, and a `role` of any value crosses as written for the harness to judge,
/// `null` among them, and an array refuses, which serde alone would read by
/// position. Perturbations: read the line as a `serde_json::Value` instead and
/// the repeated role reads as its last spelling, `system`; drop the opening
/// byte's check and `["x","system"]` reads as a system line.
#[test]
fn a_request_line_decodes_typed_with_each_member_once() {
    let parse = |line: &str| weaver_types::TurnRequest::parse(line.as_bytes());
    let bare = parse(r#"{"text":"hi"}"#).expect("a bare line");
    assert_eq!((bare.text.as_str(), bare.role), ("hi", None));
    let system = parse(r#"{"role":"system","text":"You are Karl."}"#).expect("a system line");
    assert_eq!(
        system.role,
        Some(serde_json::Value::String("system".into()))
    );
    let null = parse(r#"{"role":null,"text":"hi"}"#).expect("null crosses as written");
    assert_eq!(null.role, Some(serde_json::Value::Null));
    for (line, why) in [
        (
            r#"{"text":"x","role":"user","role":"system"}"#,
            "a repeated role",
        ),
        (r#"{"text":"a","text":"b"}"#, "a repeated text"),
        (r#"{"text":"x","kind":"answered"}"#, "an unknown member"),
        (r#"{"role":"system"}"#, "a missing text"),
        (r#"{"text":5}"#, "a text that is not a string"),
        (r#"["text"]"#, "not an object"),
        (r#"["x","system"]"#, "an array read by position"),
        (r#""text""#, "a string"),
    ] {
        assert!(parse(line).is_err(), "{why} refuses: {line}");
    }
}

/// **A refusal reason quotes at most `ECHO_BOUND` octets of client
/// content**, per `weaver-types-Spec` section 4 (#504): content within the
/// bound is quoted whole, longer content is cut on a character boundary
/// with a marker naming the full length, and the parse's own refusal of an
/// unknown member stays within the bound however long the member's name.
/// Perturbation: return the content whole from `echoed` and the long cases
/// fail.
#[test]
fn a_refusal_reason_quotes_client_content_within_the_echo_bound() {
    use weaver_types::{ECHO_BOUND, echoed};
    assert_eq!(ECHO_BOUND, 256);
    let short = "x".repeat(ECHO_BOUND);
    assert_eq!(echoed(&short), short.as_str(), "within the bound, whole");
    let long = "x".repeat(ECHO_BOUND + 44);
    assert_eq!(
        echoed(&long),
        format!("{}... [cut at 256 of 300 octets]", "x".repeat(ECHO_BOUND))
    );
    // A four-octet character straddling the bound is left out whole.
    let straddle = format!("{}\u{1f600}tail", "x".repeat(ECHO_BOUND - 1));
    assert_eq!(
        echoed(&straddle),
        format!(
            "{}... [cut at 255 of 263 octets]",
            "x".repeat(ECHO_BOUND - 1)
        )
    );
    let line = format!(r#"{{"text":"","{}":0}}"#, "k".repeat(40_000));
    let reason = weaver_types::TurnRequest::parse(line.as_bytes()).expect_err("unknown member");
    let (_, quote) = reason
        .split_once("each once: ")
        .expect("the parse's refusal text leads the quote");
    let (quoted, marker) = quote.split_once("... [cut at ").expect("the cut is marked");
    assert!(quoted.len() <= ECHO_BOUND, "{} octets quoted", quoted.len());
    assert!(marker.starts_with("256 of "), "{marker}");
}

/// **The dialer and its groups ride an inbound frame and are absent from a
/// response**, per `weaver-coordinator-gate-contract` section 2 on the rulings of
/// 2026-10-06 and 2026-12-17: a frame carried from a
/// dialer serializes both members, its groups as an array even where empty, a
/// frame carried with none omits both, and a line without them reads as none,
/// so a gate built before a member still parses. Perturbation: drop the serde
/// default and the member-less line refuses; skip an empty group list and the
/// second line differs.
#[test]
fn the_dialer_rides_inbound_frames_only() {
    let inbound = weaver_types::TurnFrame::carry_from(b"AB", 1000, vec![5, 900]);
    let bytes = serde_json::to_string(&inbound).expect("serializes");
    assert_eq!(
        bytes,
        r#"{"octets":"QUI=","dialer":1000,"dialer_groups":[5,900]}"#
    );
    assert_eq!(
        serde_json::to_string(&weaver_types::TurnFrame::carry_from(
            b"AB",
            1000,
            Vec::new()
        ))
        .expect("serializes"),
        r#"{"octets":"QUI=","dialer":1000,"dialer_groups":[]}"#
    );
    let back: weaver_types::TurnFrame = serde_json::from_str(&bytes).expect("returns");
    assert_eq!(back, inbound);
    let response = weaver_types::TurnFrame::carry(b"AB");
    assert_eq!(
        serde_json::to_string(&response).expect("serializes"),
        r#"{"octets":"QUI="}"#
    );
    let bare: weaver_types::TurnFrame =
        serde_json::from_str(r#"{"octets":"QUI="}"#).expect("a member-less line reads");
    assert_eq!(bare.dialer, None);
    assert_eq!(bare.dialer_groups, None);
}

/// **A frame carrying `dialer_groups` reads in a party built before the
/// member** (`weaver-coordinator-gate-contract` section 2: a harness below the
/// loop seam's version 7 ignores it): the frame as the floor declared it
/// before the member, a mirror here, reads the gate's frame with its octets
/// and dialer, because the frame denies no unknown member. Perturbation: give
/// the mirror `deny_unknown_fields`, as the frame would need to refuse the
/// member, and this fails.
#[test]
fn a_frame_carrying_groups_reads_where_the_member_is_unknown() {
    #[derive(serde::Deserialize)]
    struct BeforeGroups {
        octets: String,
        #[serde(default)]
        dialer: Option<u32>,
    }
    let carried = serde_json::to_string(&weaver_types::TurnFrame::carry_from(
        b"AB",
        1000,
        vec![900, 1000],
    ))
    .expect("serializes");
    let read: BeforeGroups = serde_json::from_str(&carried).expect("reads");
    assert_eq!(read.octets, "QUI=");
    assert_eq!(read.dialer, Some(1000));
}

/// The label trio round-trips through bytes, per `weaver-types-Spec` section
/// 4.5: the directive and refusal internally tagged, the answer adjacent
/// because the fault's account splices, which is the shared tagging test's
/// spliced-member arm and would fail internal tagging at deserialization.
///
/// Perturbation: drop `content = "body"` from `LabelAnswer` and the answer
/// tags internally, which flattens the members the adjacent body nests and,
/// at the fault arm further down, cannot represent the spliced account on the
/// read side. Verified by removing that member and watching this test fail at
/// the `Scored` arm's adjacent-body assertion, `the labels nest in the
/// adjacent body`, which is reached before the fault arm and so before the
/// splice's return.
#[test]
fn the_label_trio_round_trips_through_bytes() {
    let ask = weaver_types::LabelDirective::Classify {
        turn: Some(weaver_types::TurnKey("t-3".into())),
        content: "the recalled passage".to_string(),
    };
    let bytes = serde_json::to_string(&ask).expect("serializes");
    assert!(bytes.contains(r#""kind":"classify""#), "{bytes}");
    let back: weaver_types::LabelDirective = serde_json::from_str(&bytes).expect("returns");
    assert_eq!(back, ask);

    let no_turn = weaver_types::LabelDirective::Classify {
        turn: None,
        content: "between turns".to_string(),
    };
    let bytes = serde_json::to_string(&no_turn).expect("serializes");
    let back: weaver_types::LabelDirective = serde_json::from_str(&bytes).expect("returns");
    assert_eq!(back, no_turn, "the turn identity is conditional: {bytes}");

    let scored = weaver_types::LabelAnswer::Scored {
        turn: Some(weaver_types::TurnKey("t-3".into())),
        labels: vec![
            weaver_types::ScoredLabel {
                label: "entailment".into(),
                score: 0.91,
            },
            weaver_types::ScoredLabel {
                label: "not_entailment".into(),
                score: 0.09,
            },
        ],
    };
    let ready = weaver_types::LabelAnswer::Ready;
    let bytes = serde_json::to_string(&ready).expect("serializes");
    let encoded: serde_json::Value = serde_json::from_str(&bytes).expect("valid JSON");
    assert_eq!(
        encoded["kind"], "ready",
        "the readiness emission carries the adjacent envelope: {bytes}"
    );
    let back: weaver_types::LabelAnswer = serde_json::from_str(&bytes).expect("returns");
    assert_eq!(back, ready);

    let bytes = serde_json::to_string(&scored).expect("serializes");
    let encoded: serde_json::Value = serde_json::from_str(&bytes).expect("valid JSON");
    assert_eq!(
        encoded["kind"], "scored",
        "the answer is adjacently tagged: {bytes}"
    );
    assert!(
        encoded["body"]["labels"].is_array() && encoded["body"]["labels"][0]["label"].is_string(),
        "the labels nest in the adjacent body: {bytes}"
    );
    let back: weaver_types::LabelAnswer = serde_json::from_str(&bytes).expect("returns");
    assert_eq!(back, scored);

    let account = serde_json::value::RawValue::from_string(
        r#"{"organ":"spu-classify","detail":"device lost"}"#.to_string(),
    )
    .expect("valid JSON splices");
    let fault = weaver_types::LabelAnswer::Fault(weaver_types::FaultReport {
        case: weaver_types::FaultCase::DeviceFaultDuringGeneration,
        account,
    });
    let bytes = serde_json::to_string(&fault).expect("serializes");
    let encoded: serde_json::Value = serde_json::from_str(&bytes).expect("valid JSON");
    assert_eq!(encoded["kind"], "fault", "{bytes}");
    assert!(
        encoded["body"]["account"].is_object(),
        "the account is a member, spliced as an object: {bytes}"
    );
    assert_eq!(
        encoded["body"]["account"]["organ"], "spu-classify",
        "{bytes}"
    );
    let back: weaver_types::LabelAnswer = serde_json::from_str(&bytes).expect("the splice returns");
    assert_eq!(back, fault);

    let refusal = weaver_types::LabelRefusal::Oversized {
        requested: 9000,
        bound: 8192,
    };
    let bytes = serde_json::to_string(&refusal).expect("serializes");
    let encoded: serde_json::Value = serde_json::from_str(&bytes).expect("valid JSON");
    assert_eq!(encoded["kind"], "oversized", "{bytes}");
    let back: weaver_types::LabelRefusal = serde_json::from_str(&bytes).expect("returns");
    assert_eq!(back, refusal);
}

/// The seam's receive distinguishes an answer from a refusal by trying the
/// two vocabularies in order, so the property it rests on is watched here:
/// no refusal's serialization deserializes as an answer.
#[test]
fn no_label_refusal_reads_as_an_answer() {
    for refusal in [
        weaver_types::LabelRefusal::NotAdmitted {
            reason: "device lost".into(),
        },
        weaver_types::LabelRefusal::NotReady,
        weaver_types::LabelRefusal::Oversized {
            requested: 9000,
            bound: 8192,
        },
        weaver_types::LabelRefusal::MalformedContent,
    ] {
        let bytes = serde_json::to_string(&refusal).expect("serializes");
        assert!(
            serde_json::from_str::<weaver_types::LabelAnswer>(&bytes).is_err(),
            "{bytes} must not read as an answer"
        );
        let back: weaver_types::LabelRefusal = serde_json::from_str(&bytes).expect("returns");
        assert_eq!(back, refusal);
    }
}

/// **The cause rides the leave and the stop**, per `weaver-types-Spec`
/// section 3.1, and the run's constituents ride `show`'s state only where
/// admin found any. Perturbation: drop `skip_serializing_if` from
/// `constituents` and the harness's own observation answer renders an empty
/// list it never knew.
#[test]
fn the_cause_and_the_constituents_render_as_stated() {
    let leave = LifecycleDirective::Leave {
        cause: weaver_types::Cause { uid: 1000 },
        forced: false,
        rollback: false,
    };
    assert_eq!(
        serde_json::to_string(&leave).unwrap(),
        r#"{"kind":"leave","cause":{"uid":1000},"forced":false,"rollback":false}"#
    );
    let stop = LifecycleDirective::Stop {
        cause: weaver_types::Cause { uid: 0 },
    };
    assert_eq!(
        serde_json::to_string(&stop).unwrap(),
        r#"{"kind":"stop","cause":{"uid":0}}"#
    );
    let bare = LifecycleAnswer::State {
        plan: None,
        state: AgentState::Unloaded,
        load: None,
        constituents: Vec::new(),
        replay: None,
        changes: None,
        fork: None,
    };
    assert_eq!(
        serde_json::to_string(&bare).unwrap(),
        r#"{"kind":"state","state":"unloaded"}"#
    );
    let held = LifecycleAnswer::State {
        plan: None,
        state: AgentState::Unloaded,
        load: None,
        constituents: vec![4100, 4101, 4102],
        replay: None,
        changes: None,
        fork: None,
    };
    assert_eq!(
        serde_json::to_string(&held).unwrap(),
        r#"{"kind":"state","state":"unloaded","constituents":[4100,4101,4102]}"#
    );
    for (oldest_ms, stopped, rendered) in [
        (None, None, r#"{"bytes":0,"count":0}"#),
        (
            Some(12),
            Some("why".to_string()),
            r#"{"bytes":0,"count":0,"oldest_ms":12,"stopped":"why"}"#,
        ),
    ] {
        let behind = LifecycleAnswer::State {
            plan: None,
            state: AgentState::Idle,
            load: None,
            constituents: Vec::new(),
            replay: None,
            changes: Some(Box::new(weaver_types::ChangesWaiting {
                bytes: 0,
                count: 0,
                oldest_ms,
                stopped,
            })),
            fork: None,
        };
        assert_eq!(
            serde_json::to_string(&behind).unwrap(),
            format!(r#"{{"kind":"state","state":"idle","changes":{rendered}}}"#)
        );
    }
    assert_eq!(
        serde_json::to_string(&LifecycleAnswer::InTransition {
            constituents: Vec::new()
        })
        .unwrap(),
        r#"{"kind":"in_transition"}"#
    );
    assert_eq!(
        serde_json::to_string(&LifecycleRefusal::Unanswered).unwrap(),
        r#"{"kind":"unanswered"}"#
    );
    // **No default carries an older writer forward** (the operator's ruling
    // of 2026-10-08 on #1, which re-pins #99 area 3's T02): a leave without
    // `forced`, written by an admin of before A3.2, refuses, as does an open
    // without `column_ask`; and a `Left` that names no save point renders bare
    // (T03). Perturbation: give `forced` or `column_ask` a `serde(default)`
    // again and its old form reads; drop `Left.save_point`'s
    // `skip_serializing_if` and it renders a null.
    assert!(
        serde_json::from_str::<LifecycleDirective>(r#"{"kind":"leave","cause":{"uid":1000}}"#)
            .is_err(),
        "a leave without forced refuses"
    );
    assert!(
        serde_json::from_str::<weaver_types::TokenDirective>(
            r#"{"kind":"open","session":"s","messages":[]}"#
        )
        .is_err(),
        "an open without column_ask refuses"
    );
    assert!(
        serde_json::from_str::<weaver_types::TokenDirective>(
            r#"{"kind":"open","session":"s","messages":[],"column_ask":false}"#
        )
        .is_ok(),
        "and one carrying it reads, so the refusal is the field's"
    );
    assert_eq!(
        serde_json::to_string(&LifecycleAnswer::Left {
            save_point: None,
            forced: false,
            no_state: false,
            fork_cut: None,
        })
        .unwrap(),
        r#"{"kind":"left","forced":false,"no_state":false}"#
    );
}

/// `Left.forced` is required on the wire with no default (`weaver-types-Spec`
/// section 4.2, the lifecycle act): a `Left` without it refuses at the parse,
/// so a worker that predates the act is never read as a clean leave.
#[test]
fn a_left_without_forced_refuses_at_the_parse() {
    let v = r#"{"kind":"left","no_state":false}"#;
    assert!(serde_json::from_str::<LifecycleAnswer>(v).is_err());
}

/// `Left.no_state` is required on the wire with no default, as `forced` is.
#[test]
fn a_left_without_no_state_refuses_at_the_parse() {
    let v = r#"{"kind":"left","forced":true}"#;
    assert!(serde_json::from_str::<LifecycleAnswer>(v).is_err());
}

/// `Leave.rollback` is required on the wire with no default: the harness tells
/// a load's rollback by the directive, never by its own position.
#[test]
fn a_leave_without_rollback_refuses_at_the_parse() {
    let v = r#"{"kind":"leave","cause":{"uid":0},"forced":true}"#;
    assert!(serde_json::from_str::<LifecycleDirective>(v).is_err());
}

/// The lifecycle act's vocabulary crosses as stated and round-trips.
#[test]
fn the_lifecycle_vocabulary_round_trips() {
    let join = LifecycleDirective::JoinLeave {
        cause: weaver_types::Cause { uid: 7 },
    };
    assert_eq!(
        serde_json::to_string(&join).unwrap(),
        r#"{"kind":"join_leave","cause":{"uid":7}}"#
    );
    assert_eq!(
        serde_json::to_string(&LifecycleDirective::Quiesce).unwrap(),
        r#"{"kind":"quiesce"}"#
    );
    assert_eq!(
        serde_json::to_string(&LifecycleAnswer::GateQuiesced).unwrap(),
        r#"{"kind":"gate_quiesced"}"#
    );
    assert_eq!(
        serde_json::to_string(&LifecycleRefusal::Unloading).unwrap(),
        r#"{"kind":"unloading"}"#
    );
    let left = LifecycleAnswer::Left {
        save_point: None,
        forced: true,
        no_state: true,
        fork_cut: None,
    };
    assert_eq!(
        serde_json::to_string(&left).unwrap(),
        r#"{"kind":"left","forced":true,"no_state":true}"#
    );
    for directive in [
        join,
        LifecycleDirective::Quiesce,
        LifecycleDirective::Leave {
            cause: weaver_types::Cause { uid: 0 },
            forced: true,
            rollback: true,
        },
    ] {
        let text = serde_json::to_string(&directive).unwrap();
        assert_eq!(
            serde_json::from_str::<LifecycleDirective>(&text).unwrap(),
            directive
        );
    }
    for answer in [LifecycleAnswer::GateQuiesced, left] {
        let text = serde_json::to_string(&answer).unwrap();
        assert_eq!(
            serde_json::from_str::<LifecycleAnswer>(&text).unwrap(),
            answer
        );
    }
    for (cause, spelled) in [
        (weaver_types::KillCause::Unload, r#""unload""#),
        (weaver_types::KillCause::Fault, r#""fault""#),
        (weaver_types::KillCause::Memory, r#""memory""#),
    ] {
        assert_eq!(serde_json::to_string(&cause).unwrap(), spelled);
        assert_eq!(
            serde_json::from_str::<weaver_types::KillCause>(spelled).unwrap(),
            cause
        );
    }
    let interrupt = serde_json::to_string(&Payload::ToolInterrupt {
        by: weaver_types::KillCause::Unload,
    })
    .unwrap();
    assert_eq!(
        serde_json::from_str::<Payload>(&interrupt).unwrap(),
        Payload::ToolInterrupt {
            by: weaver_types::KillCause::Unload
        }
    );
}

/// One enter payload, the shape every enter test starts from.
fn sample_enter_payload() -> weaver_types::EnterPayload {
    weaver_types::EnterPayload {
        loops: Vec::new(),
        session: weaver_types::SessionId("s-1".into()),
        run: weaver_types::RunId("r-1".into()),
        spu_instruction: Some(weaver_types::SpuInstruction {
            classify: None,
            decoder: weaver_types::DecoderInstruction {
                model_binding: weaver_types::ModelBinding {
                    artifact: weaver_types::ArtifactRef("/models/a.gguf".into()),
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
                tunable_values: Default::default(),
            },
            consults: std::collections::BTreeMap::new(),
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
            all_kinds: false,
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

/// **The turn-context election crosses on the enter resolved and always
/// present** (#423, `weaver-types-Spec` section 2 and
/// `weaver-admin-coordinator-contract` section 5): each value serializes by its
/// declaration spelling and round-trips, and an enter missing the key refuses
/// at the parse, so no harness re-derives an absence.
///
/// Perturbation: give the field `#[serde(default)]` and the missing key reads
/// `continuous` instead of refusing; spell it `skip_serializing` and neither
/// value crosses. Watched to fail under both.
#[test]
fn the_turn_context_crosses_on_the_enter_and_is_required() {
    for (elected, spelled) in [
        (
            weaver_types::TurnContext::Continuous,
            "\"turn-context\":\"continuous\"",
        ),
        (
            weaver_types::TurnContext::Independent,
            "\"turn-context\":\"independent\"",
        ),
    ] {
        let mut payload = sample_enter_payload();
        payload.turn_context = elected;
        let json = serde_json::to_string(&payload).expect("serializes");
        assert!(json.contains(spelled), "{json}");
        let back: weaver_types::EnterPayload = serde_json::from_str(&json).expect("reads");
        assert_eq!(back, payload);
    }
    let json = serde_json::to_string(&sample_enter_payload()).expect("serializes");
    let silent = json.replace(",\"turn-context\":\"continuous\"", "");
    assert_ne!(silent, json, "the key was present to remove");
    serde_json::from_str::<weaver_types::EnterPayload>(&silent)
        .expect_err("an enter without the election refuses");
}

/// **The loop admin found crosses on the enter, and is absent rather than
/// null where none stands** (`weaver-types-Spec` section 4,
/// `weaver-admin-coordinator-contract` section 5): the wire file's path and the
/// digest round-trip by their spelling, an enter without the key reads as
/// none, and an unknown member of the election refuses. Perturbation: drop
/// `skip_serializing_if`, and the absent case carries `"wires":null`; drop
/// `deny_unknown_fields`, and the extra member is admitted.
#[test]
fn the_loop_crosses_on_the_enter_and_is_absent_when_none_stands() {
    let json = serde_json::to_string(&sample_enter_payload()).expect("serializes");
    assert!(!json.contains("wires"), "{json}");
    let mut payload = sample_enter_payload();
    payload.wires = Some(weaver_types::WiresElection {
        file: "/etc/weaver/a1/loop/wires.py".into(),
        sha256: "ab".repeat(32),
    });
    let json = serde_json::to_string(&payload).expect("serializes");
    let spelled = format!(
        "\"wires\":{{\"file\":\"/etc/weaver/a1/loop/wires.py\",\"sha256\":\"{}\"}}",
        "ab".repeat(32)
    );
    assert!(json.contains(&spelled), "{json}");
    let back: weaver_types::EnterPayload = serde_json::from_str(&json).expect("reads");
    assert_eq!(back, payload);
    let extra = json.replace("\"sha256\":", "\"interpreter\":\"x\",\"sha256\":");
    assert_ne!(extra, json, "the member was present to precede");
    serde_json::from_str::<weaver_types::EnterPayload>(&extra)
        .expect_err("an unknown member of the election refuses");
}

/// **The bounds cross to the harness on the enter**, per `weaver-types-Spec`
/// section 2: an enter from a silent declaration carries neither, absent
/// rather than null.
#[test]
fn an_enter_from_a_silent_declaration_carries_no_bound() {
    let json = serde_json::to_string(&sample_enter_payload()).expect("serializes");
    assert!(!json.contains("drain-bound"), "{json}");
    assert!(!json.contains("wind-down-bound"), "{json}");
}

/// **The shell's grant crosses on the enter and the raise where elected, and
/// is absent rather than null where not** (#29, `weaver-types-Spec` sections 2
/// and 4.2). Perturbation: drop `skip_serializing_if` from either `shell` field
/// and the absent case carries `"shell":null`.
#[test]
fn the_shell_grant_round_trips_and_is_absent_when_not_elected() {
    let grant = weaver_types::ShellGrant {
        binary: "/usr/local/libexec/weaver/busybox".into(),
        commands: "/run/weaver.run/a/commands".into(),
        answer_bytes: 16_384,
    };
    let mut payload = sample_enter_payload();
    let json = serde_json::to_string(&payload).expect("serializes");
    assert!(!json.contains("\"shell\""), "{json}");
    let weaver_types::EnterBinding::Serving { shell, .. } = &mut payload.binding else {
        panic!("the sample is serving");
    };
    *shell = Some(grant.clone());
    let json = serde_json::to_string(&payload).expect("serializes");
    let back: weaver_types::EnterPayload = serde_json::from_str(&json).expect("parses");
    assert_eq!(back, payload);
    let raise = |shell| weaver_types::LifecycleDirective::Raise {
        instruction: weaver_types::GateInstruction {
            access_rule: weaver_types::AccessRule {
                allowed_uids: Default::default(),
                allowed_gids: Default::default(),
                denied_uids: Default::default(),
            },
        },
        socket: "/run/gate.sock".into(),
        shell,
        shell_con: None,
        files: None,
    };
    let bare = serde_json::to_string(&raise(None)).expect("serializes");
    assert!(!bare.contains("\"shell\""), "{bare}");
    let granted = raise(Some(grant));
    let json = serde_json::to_string(&granted).expect("serializes");
    let back: weaver_types::LifecycleDirective = serde_json::from_str(&json).expect("parses");
    assert_eq!(back, granted);
}

/// **The shell's grant carries the answer bound, required and in range**
/// (`weaver-types-Spec` section 2, the operator's approval of 2026-12-25): it
/// parses at both ends of the range the declaration's key has, and refuses
/// one past either end, `0`, `u64::MAX` and its absence. The grant stays
/// closed to a member it does not name.
///
/// Perturbations: drop `deserialize_with` from the member, and the numbers
/// out of range parse; give it a `#[serde(default)]`, and the grant without
/// it parses with a bound of 0.
#[test]
fn a_shell_grant_carries_an_answer_bound_in_its_range() {
    let parse = |answer: Option<u64>| {
        let mut grant = serde_json::json!({
            "binary": "/usr/local/libexec/weaver/busybox",
            "commands": "/run/weaver.run/a/commands",
        });
        if let Some(answer) = answer {
            grant["answer-bytes"] = answer.into();
        }
        serde_json::from_value::<weaver_types::ShellGrant>(grant)
    };
    for within in [1_024, 16_384, 61_440] {
        let grant = parse(Some(within)).expect("a number in range parses");
        assert_eq!(grant.answer_bytes, within);
        let back = serde_json::to_value(&grant).expect("serializes");
        assert_eq!(back["answer-bytes"], within);
    }
    for outside in [0, 1_023, 61_441, u64::MAX] {
        let refused = parse(Some(outside)).expect_err("a number out of range refuses");
        let named = format!("answer-bytes {outside}, outside 1024 to 61440");
        assert!(refused.to_string().contains(&named), "{refused}");
    }
    let refused = parse(None).expect_err("a grant without the number refuses");
    assert!(
        refused.to_string().contains("missing field `answer-bytes`"),
        "{refused}"
    );
}

/// **The serving binding carries the turn's tool time, required and in range**
/// (`weaver-types-Spec` sections 2 and 4.2, the operator's approval of
/// 2026-12-25): it parses at both ends of the range the declaration's key has,
/// with no tool's grant beside it, and refuses one past either end,
/// `u64::MAX` and its absence.
///
/// Perturbations: drop `deserialize_with` from the member, and the numbers
/// out of range parse; give it a `#[serde(default)]`, and the binding without
/// it parses with a time of 0.
#[test]
fn the_serving_binding_carries_a_turns_tool_time_in_its_range() {
    let parse = |seconds: Option<u64>| {
        let mut binding = serde_json::to_value(sample_enter_payload().binding).expect("serializes");
        let members = binding.as_object_mut().expect("an object");
        members.remove("turn_tool_seconds").expect("it is carried");
        if let Some(seconds) = seconds {
            members.insert("turn_tool_seconds".into(), seconds.into());
        }
        serde_json::from_value::<weaver_types::EnterBinding>(binding)
    };
    for within in [1, 180, 3_600] {
        let binding = parse(Some(within)).expect("a number in range parses");
        let weaver_types::EnterBinding::Serving {
            turn_tool_seconds, ..
        } = binding
        else {
            panic!("the sample is serving");
        };
        assert_eq!(turn_tool_seconds, within);
    }
    for outside in [0, 3_601, u64::MAX] {
        let refused = parse(Some(outside)).expect_err("a number out of range refuses");
        let named = format!("turn_tool_seconds {outside}, outside 1 to 3600");
        assert!(refused.to_string().contains(&named), "{refused}");
    }
    let refused = parse(None).expect_err("a binding without the number refuses");
    assert!(
        refused
            .to_string()
            .contains("missing field `turn_tool_seconds`"),
        "{refused}"
    );
}

/// **shell-con's grant crosses on the enter and the raise where elected, and
/// is absent rather than null where not** (`weaver-types-Spec` sections 2 and
/// 4.2), in kebab-case beside the shell's.
///
/// Perturbation: drop `skip_serializing_if` from either `shell_con` field and the
/// absent case carries `"shell_con":null`; drop `rename_all` from `ShellConGrant`
/// and the `tree-sha256` assertion fails.
#[test]
fn the_shell_con_grant_round_trips_and_is_absent_when_not_elected() {
    let grant = weaver_types::ShellConGrant {
        tools: vec![
            weaver_types::ToolName(weaver_types::RUN_PYTHON_TOOL.into()),
            weaver_types::ToolName(weaver_types::WRITE_FILE_TOOL.into()),
        ],
        socket: "/run/weaver.run/a/shell-con/shell-con.sock".into(),
        uid: 61234,
        python: Some(weaver_types::PythonGrant {
            interpreter: "/opt/weaver/python/bin/python3".into(),
            tree_sha256: "a".repeat(64),
            address_space_bytes: 4_294_967_296,
            processes: 1_024,
            open_files: 1_024,
            file_size_bytes: 1_073_741_824,
        }),
        clock_max_seconds: 240,
        answer_bytes: 16_384,
    };
    let mut payload = sample_enter_payload();
    let json = serde_json::to_string(&payload).expect("serializes");
    assert!(!json.contains("\"shell_con\""), "{json}");
    let weaver_types::EnterBinding::Serving { shell_con, .. } = &mut payload.binding else {
        panic!("the sample is serving");
    };
    *shell_con = Some(grant.clone());
    let json = serde_json::to_string(&payload).expect("serializes");
    assert!(json.contains("\"tree-sha256\""), "{json}");
    assert!(json.contains("\"clock-max-seconds\":240"), "{json}");
    assert!(json.contains("\"answer-bytes\":16384"), "{json}");
    assert!(
        json.contains("\"tools\":[\"run_python\",\"write_file\"]"),
        "{json}"
    );
    let back: weaver_types::EnterPayload = serde_json::from_str(&json).expect("parses");
    assert_eq!(back, payload);
    let raise = |shell_con| weaver_types::LifecycleDirective::Raise {
        instruction: weaver_types::GateInstruction {
            access_rule: weaver_types::AccessRule {
                allowed_uids: Default::default(),
                allowed_gids: Default::default(),
                denied_uids: Default::default(),
            },
        },
        socket: "/run/gate.sock".into(),
        shell: None,
        shell_con,
        files: None,
    };
    let bare = serde_json::to_string(&raise(None)).expect("serializes");
    assert!(!bare.contains("\"shell_con\""), "{bare}");
    let granted = raise(Some(grant));
    let json = serde_json::to_string(&granted).expect("serializes");
    let back: weaver_types::LifecycleDirective = serde_json::from_str(&json).expect("parses");
    assert_eq!(back, granted);
}

/// **A shell-con grant with a member it does not name refuses** (`weaver-types-Spec`
/// section 2): the grant is closed as the shell's is.
///
/// Perturbation: drop `deny_unknown_fields` from `ShellConGrant` and it parses.
#[test]
fn a_shell_con_grant_with_an_unknown_member_refuses() {
    let grant = |extra: bool| {
        let mut grant = whole_shell_con_grant();
        if extra {
            grant["extra"] = serde_json::Value::Bool(true);
        }
        grant
    };
    // The same grant without the stray member parses, so the refusal is the
    // stray member's alone.
    assert!(serde_json::from_value::<weaver_types::ShellConGrant>(grant(false)).is_ok());
    assert!(serde_json::from_value::<weaver_types::ShellConGrant>(grant(true)).is_err());
    // The three bounds the grant no longer carries are stray members too.
    for member in ["capture-bytes", "code-bytes", "file-bytes"] {
        let mut grant = whole_shell_con_grant();
        grant[member] = 1_048_576.into();
        assert!(
            serde_json::from_value::<weaver_types::ShellConGrant>(grant).is_err(),
            "{member}"
        );
    }
}

/// shell-con's grant as it crosses, every member present.
fn whole_shell_con_grant() -> serde_json::Value {
    serde_json::json!({
        "tools": ["run_python"],
        "socket": "/run/r.sock",
        "uid": 1,
        "python": {
            "interpreter": "/opt/p",
            "tree-sha256": "a",
            "address-space-bytes": 4_294_967_296u64,
            "processes": 1_024,
            "open-files": 1_024,
            "file-size-bytes": 1_073_741_824,
        },
        "clock-max-seconds": 240,
        "answer-bytes": 16_384,
    })
}

/// **A shell-con grant that lacks a member refuses, the clock maximum among
/// them** (`weaver-types-Spec` section 2, the operator's approval of
/// 2026-12-24): the coordinator loop clocks shell-con's calls by `clock-max-seconds`,
/// so a grant from an admin that does not author it never reaches a raise, and
/// admin, the worker and the gate change together.
///
/// Perturbation: give `clock_max_seconds` a `#[serde(default)]`, and the grant
/// without it parses with a clock of 0.
#[test]
fn a_shell_con_grant_without_a_member_refuses() {
    let whole = whole_shell_con_grant();
    assert!(serde_json::from_value::<weaver_types::ShellConGrant>(whole.clone()).is_ok());
    // `python` alone may be absent, where `run_python` is not elected; within
    // it every member is required, and no other is taken.
    let mut without = whole.clone();
    without.as_object_mut().expect("an object").remove("python");
    let without = serde_json::from_value::<weaver_types::ShellConGrant>(without)
        .expect("a grant without python parses");
    assert_eq!(without.python, None);
    let written = serde_json::to_value(&without).expect("serializes");
    assert!(written.get("python").is_none(), "{written}");
    for member in whole["python"].as_object().expect("an object").keys() {
        let mut grant = whole.clone();
        grant["python"]
            .as_object_mut()
            .expect("an object")
            .remove(member);
        let refused = serde_json::from_value::<weaver_types::ShellConGrant>(grant)
            .expect_err("python without a member refuses");
        assert!(
            refused
                .to_string()
                .contains(&format!("missing field `{member}`")),
            "{member}: {refused}"
        );
    }
    let mut stray = whole.clone();
    stray["python"]["extra"] = serde_json::Value::Bool(true);
    assert!(serde_json::from_value::<weaver_types::ShellConGrant>(stray).is_err());
    for member in whole.as_object().expect("an object").keys() {
        if member == "python" {
            continue;
        }
        let mut grant = whole.clone();
        grant.as_object_mut().expect("an object").remove(member);
        let refused = serde_json::from_value::<weaver_types::ShellConGrant>(grant)
            .expect_err("a grant without a member refuses");
        assert!(
            refused
                .to_string()
                .contains(&format!("missing field `{member}`")),
            "{member}: {refused}"
        );
    }
}

/// **Every number of the grant is judged at the parse** (`weaver-types-Spec`
/// section 2, the review of 2026-12-24): each bound parses at both ends of
/// its declared range and refuses one past either end and at `u64::MAX`,
/// naming its key, and `uid` refuses 0. The ranges here are the Spec's,
/// written out, so a slip in the floor's table is caught. The enter and the
/// raise refuse with the grant they carry, so the harness and the gate alike
/// never read one.
///
/// Perturbations: drop `deserialize_with` from a member, and its refused
/// rows parse; judge one member by another's key, and its rows disagree;
/// exclude either end of the range, and that end's row refuses.
#[test]
fn a_shell_con_grant_with_a_number_outside_its_range_refuses() {
    let parse = |member: &str, value: u64| {
        let mut grant = whole_shell_con_grant();
        grant[member] = value.into();
        serde_json::from_value::<weaver_types::ShellConGrant>(grant)
    };
    for (member, low, high) in [
        ("clock-max-seconds", 1, 3_600),
        ("answer-bytes", 1_024, 61_440),
    ] {
        for within in [low, high] {
            let grant = parse(member, within).expect("an end of the range parses");
            let back = serde_json::to_value(&grant).expect("serializes");
            assert_eq!(back[member], within, "{member}");
        }
        for outside in [0, low - 1, high + 1, u64::MAX] {
            let refused = parse(member, outside).expect_err("a number out of range refuses");
            let named = format!("{member} {outside}, outside {low} to {high}");
            assert!(refused.to_string().contains(&named), "{refused}");
        }
    }
    for (member, low, high) in [
        ("address-space-bytes", 268_435_456, 68_719_476_736),
        ("processes", 16, 4_096),
        ("open-files", 64, 65_536),
        ("file-size-bytes", 1_048_576, 17_179_869_184),
    ] {
        let parse = |value: u64| {
            let mut grant = whole_shell_con_grant();
            grant["python"][member] = value.into();
            serde_json::from_value::<weaver_types::ShellConGrant>(grant)
        };
        for within in [low, high] {
            let grant = parse(within).expect("an end of the range parses");
            let back = serde_json::to_value(&grant).expect("serializes");
            assert_eq!(back["python"][member], within, "{member}");
        }
        for outside in [0, low - 1, high + 1, u64::MAX] {
            let refused = parse(outside).expect_err("a number out of range refuses");
            let named = format!("{member} {outside}, outside {low} to {high}");
            assert!(refused.to_string().contains(&named), "{refused}");
        }
    }
    let refused = parse("uid", 0).expect_err("root's uid refuses");
    assert!(refused.to_string().contains("uid 0"), "{refused}");
    assert!(parse("uid", 1).is_ok());

    // The two frames that carry a grant refuse with it.
    let mut grant: weaver_types::ShellConGrant =
        serde_json::from_value(whole_shell_con_grant()).expect("the whole grant parses");
    let frames = |grant: &weaver_types::ShellConGrant| {
        let mut payload = sample_enter_payload();
        let weaver_types::EnterBinding::Serving { shell_con, .. } = &mut payload.binding else {
            panic!("the sample is serving");
        };
        *shell_con = Some(grant.clone());
        let raise = weaver_types::LifecycleDirective::Raise {
            instruction: weaver_types::GateInstruction {
                access_rule: weaver_types::AccessRule {
                    allowed_uids: Default::default(),
                    allowed_gids: Default::default(),
                    denied_uids: Default::default(),
                },
            },
            socket: "/run/gate.sock".into(),
            shell: None,
            shell_con: Some(grant.clone()),
            files: None,
        };
        [
            serde_json::from_str::<weaver_types::EnterPayload>(
                &serde_json::to_string(&payload).expect("serializes"),
            )
            .is_ok(),
            serde_json::from_str::<weaver_types::LifecycleDirective>(
                &serde_json::to_string(&raise).expect("serializes"),
            )
            .is_ok(),
        ]
    };
    assert_eq!(frames(&grant), [true, true]);
    grant.clock_max_seconds = 3_601;
    assert_eq!(frames(&grant), [false, false]);
}

/// **The grant's `tools` is one or two of shell-con's tools, each once**
/// (the operator's approval of 2026-12-21), and `grants` names what
/// it holds. Perturbation: drop the duplicate check, and `[run_python,
/// run_python]` reads in shape; drop the membership check, and `sh` does.
#[test]
fn the_shell_con_grant_names_its_tools_in_shape() {
    let grant = |names: &[&str]| weaver_types::ShellConGrant {
        tools: names
            .iter()
            .map(|name| weaver_types::ToolName((*name).to_string()))
            .collect(),
        socket: "/run/weaver.run/a/shell-con/shell-con.sock".into(),
        uid: 61234,
        python: Some(weaver_types::PythonGrant {
            interpreter: "/opt/weaver/python/bin/python3".into(),
            tree_sha256: "a".repeat(64),
            address_space_bytes: 4_294_967_296,
            processes: 1_024,
            open_files: 1_024,
            file_size_bytes: 1_073_741_824,
        }),
        clock_max_seconds: 240,
        answer_bytes: 16_384,
    };
    let (run, write) = (weaver_types::RUN_PYTHON_TOOL, weaver_types::WRITE_FILE_TOOL);
    for names in [&[run][..], &[write], &[run, write], &[write, run]] {
        assert!(grant(names).tools_in_shape(), "{names:?}");
    }
    for names in [
        &[][..],
        &[run, run],
        &[weaver_types::SHELL_TOOL],
        &[run, "python"],
        &[run, write, run],
    ] {
        assert!(!grant(names).tools_in_shape(), "{names:?}");
    }
    let only = grant(&[run]);
    assert!(only.grants(run));
    assert!(!only.grants(write));
}

/// **Each lone bound crosses with the other absent, and round-trips**.
/// Perturbation: carry the drain bound into the wind-down field and the
/// first case fails.
#[test]
fn an_enter_with_one_bound_round_trips_with_the_other_absent() {
    for (drain, wind_down) in [(Some(30), None), (None, Some(60)), (Some(30), Some(60))] {
        let mut payload = sample_enter_payload();
        payload.drain_bound = drain;
        payload.wind_down_bound = wind_down;
        let json = serde_json::to_string(&payload).expect("serializes");
        assert_eq!(
            json.contains("\"drain-bound\":30"),
            drain.is_some(),
            "{json}"
        );
        assert_eq!(
            json.contains("\"wind-down-bound\":60"),
            wind_down.is_some(),
            "{json}"
        );
        let back: weaver_types::EnterPayload = serde_json::from_str(&json).expect("reads");
        assert_eq!(back, payload);
    }
}

/// **The load's facts carry the declared bounds only where declared**
/// (`weaver-types-Spec` section 4.2, on the Planner's ruling of 2026-10-12,
/// B3): a run that declared none answers byte-identical to the shape
/// `the_boxed_payloads_cross_as_the_payloads_do` pins; one that declared both
/// carries them, and both read back. Perturbation: drop the skip, and the
/// undeclared run's answer gains two fields on the wire.
#[test]
fn load_facts_carry_the_declared_bounds_only_where_declared() {
    let facts = |drain_bound, wind_down_bound| weaver_types::LoadFacts {
        session: weaver_types::SessionId("s-1".into()),
        run: weaver_types::RunId("r-1".into()),
        declaration: "d".into(),
        artifact: weaver_types::ArtifactRef("a".into()),
        residual_readout: false,
        field: None,
        surprisal: false,
        state_election: weaver_types::StateElection {
            all_kinds: false,
            keys: Vec::new(),
            carried: Vec::new(),
        },
        state_store: weaver_types::StateStore::default(),
        state_member: false,
        composer: weaver_types::Composer {
            binary: "b".into(),
            file: None,
            sha256: None,
        },
        drain_bound,
        wind_down_bound,
    };
    let silent = serde_json::to_string(&facts(None, None)).expect("renders");
    assert!(
        silent.ends_with(r#""composer":{"binary":"b"}}"#),
        "{silent}"
    );
    let declared = facts(Some(30), Some(60));
    let wire = serde_json::to_string(&declared).expect("renders");
    assert!(
        wire.ends_with(r#""composer":{"binary":"b"},"drain_bound":30,"wind_down_bound":60}"#),
        "{wire}"
    );
    assert_eq!(
        serde_json::from_str::<weaver_types::LoadFacts>(&wire).expect("reads"),
        declared
    );
    assert_eq!(
        serde_json::from_str::<weaver_types::LoadFacts>(&silent).expect("reads"),
        facts(None, None)
    );
}

/// **`InTransition` names the run's constituents only where admin fills
/// them** (`weaver-types-Spec` section 3.1, on the Planner's ruling of
/// 2026-10-12, B3): sent empty, as the harness's `Observe` answer and
/// `show`'s rung (0) send it, it is byte-identical to the unit answer it
/// was; filled by `show`'s rungs (i) and (iii) from the run lock's
/// holders, it carries their pids, and both read back. Perturbation: drop
/// the skip, and the empty answer gains a field on the wire.
#[test]
fn in_transition_carries_its_constituents_only_where_filled() {
    use weaver_types::LifecycleAnswer;
    let empty = LifecycleAnswer::InTransition {
        constituents: Vec::new(),
    };
    let wire = serde_json::to_string(&empty).expect("renders");
    assert_eq!(wire, r#"{"kind":"in_transition"}"#);
    assert_eq!(
        serde_json::from_str::<LifecycleAnswer>(&wire).expect("reads"),
        empty
    );
    let named = LifecycleAnswer::InTransition {
        constituents: vec![7, 9],
    };
    let wire = serde_json::to_string(&named).expect("renders");
    assert_eq!(wire, r#"{"kind":"in_transition","constituents":[7,9]}"#);
    assert_eq!(
        serde_json::from_str::<LifecycleAnswer>(&wire).expect("reads"),
        named
    );
}

/// **`Validated` carries the tools' text only where a tool is elected**
/// (`weaver-types-Spec` section 4.2, the operator's ruling of 2026-12-25):
/// without one it is the unit answer's bytes, which an older reader compares
/// whole, and the text's line feeds and quotes survive the one-line answer.
///
/// Perturbations: drop the member's `skip_serializing_if`, and the first
/// answer gains a null; drop its `default`, and the unit answer no longer
/// reads.
#[test]
fn validated_carries_the_tools_text_only_where_there_is_one() {
    let bare = LifecycleAnswer::Validated { tool_text: None };
    let wire = serde_json::to_string(&bare).expect("renders");
    assert_eq!(wire, r#"{"kind":"validated"}"#);
    assert_eq!(
        serde_json::from_str::<LifecycleAnswer>(&wire).expect("reads"),
        bare
    );
    let text = "{\"name\":\"sh\"}\n{\"name\":\"run_python\"}";
    let told = LifecycleAnswer::Validated {
        tool_text: Some(text.into()),
    };
    let wire = serde_json::to_string(&told).expect("renders");
    assert_eq!(
        wire,
        r#"{"kind":"validated","tool_text":"{\"name\":\"sh\"}\n{\"name\":\"run_python\"}"}"#
    );
    assert_eq!(
        serde_json::from_str::<LifecycleAnswer>(&wire).expect("reads"),
        told
    );
}

/// **The emission's mark crosses the seam**, per `weaver-types-Spec` section
/// 4.4 and `weaver-spu-Spec` section 6 (#493): present when the emission was
/// not UTF-8, absent when it was, and an answer written before the member
/// reads with it empty.
///
/// Perturbation: drop the member's `skip_serializing_if` or its `default`,
/// and this fails.
#[test]
fn a_generation_carries_its_emission_mark_and_omits_an_empty_one() {
    use weaver_types::{InvalidUtf8, TokenAnswer};
    let mut generation = generation_with(vec![]);
    let plain = serde_json::to_value(TokenAnswer::Generated(generation.clone())).unwrap();
    assert!(
        !plain.to_string().contains("invalid_utf8"),
        "a UTF-8 emission carries no mark: {plain}"
    );
    generation.emission = "hi\u{fffd}".into();
    generation.invalid_utf8 = vec![InvalidUtf8 {
        at: 2,
        bytes: "ff".into(),
    }];
    let wire = serde_json::to_string(&TokenAnswer::Generated(generation)).unwrap();
    assert!(
        wire.contains(r#""invalid_utf8":[{"at":2,"bytes":"ff"}]"#),
        "the mark crosses: {wire}"
    );
    let TokenAnswer::Generated(read) = serde_json::from_str(&wire).unwrap() else {
        panic!("a generation reads back as one");
    };
    assert_eq!(read.invalid_utf8[0].at, 2);
    let TokenAnswer::Generated(old) = serde_json::from_value(plain).unwrap() else {
        panic!("a generation reads back as one");
    };
    assert!(
        old.invalid_utf8.is_empty(),
        "an earlier answer reads with none"
    );
}

/// A generation with the given unrecovered report and nothing else of note,
/// for the report's own tests.
fn generation_with(unrecovered: Vec<weaver_types::UnrecoveredCall>) -> weaver_types::Generation {
    let raw = |s: &str| serde_json::value::RawValue::from_string(s.to_string()).expect("JSON");
    weaver_types::Generation {
        invalid_utf8: Vec::new(),
        content: vec![],
        unrecovered,
        emission: "hi".to_string(),
        finish: weaver_types::Finish::Completed,
        request: raw("{}"),
        measurement: raw("{}"),
        resident: 1,
        capacity: 2,
        scale: None,
        difference: None,
    }
}

/// **Two generations at different scales are not equal**, nor two whose
/// accounts of their invalid bytes or of their first difference differ, and a
/// scale of 0 equals one of -0 (SCL-2). Perturbation: leave `scale`,
/// `invalid_utf8` or `difference` out of `Generation`'s equality and the
/// unequal pairs compare equal.
#[test]
fn a_generations_equality_reads_its_scale_and_its_bytes() {
    let at = |scale| weaver_types::Generation {
        scale,
        ..generation_with(vec![])
    };
    assert_eq!(at(Some(0.5)), at(Some(0.5)));
    assert_ne!(at(Some(0.5)), at(Some(1.0)));
    assert_ne!(at(Some(0.5)), at(None));
    assert_eq!(at(Some(0.0)), at(Some(-0.0)));
    let replaced = weaver_types::Generation {
        invalid_utf8: vec![weaver_types::InvalidUtf8 {
            at: 0,
            bytes: "ff".into(),
        }],
        ..generation_with(vec![])
    };
    assert_ne!(replaced, generation_with(vec![]));
    let differing = weaver_types::Generation {
        difference: Some(weaver_types::DifferenceText {
            recorded: Some("a".into()),
            recomputed: Some("b".into()),
        }),
        ..generation_with(vec![])
    };
    assert_ne!(differing, generation_with(vec![]));
}

#[test]
fn decode_raw_answers_preserve_body_first_spelling_and_unit_answers() {
    use weaver_types::{FaultCase, FaultReport, TokenAnswer};
    let raw = |s: &str| serde_json::value::RawValue::from_string(s.to_owned()).unwrap();
    let mut generation = generation_with(vec![]);
    generation.request = raw(r#"{ "rendered" : "\u00e9\n" }"#);
    generation.measurement = raw(r#"{ "tokens" : [7, 3] }"#);
    for answer in [
        TokenAnswer::Generated(generation.clone()),
        TokenAnswer::ReFed(generation),
        TokenAnswer::Fault(FaultReport {
            case: FaultCase::DeviceFaultDuringGeneration,
            account: raw(r#"{ "detail" : "\u00e9" }"#),
        }),
    ] {
        let emitted = serde_json::to_string(&answer).unwrap();
        let (kind, body) = emitted
            .strip_prefix("{\"kind\":")
            .unwrap()
            .strip_suffix('}')
            .unwrap()
            .split_once(",\"body\":")
            .unwrap();
        let reordered = format!("{{\"body\":{body},\"kind\":{kind}}}");
        let parsed: TokenAnswer = serde_json::from_str(&reordered).unwrap();
        assert_eq!(parsed, answer);
        assert_eq!(serde_json::to_string(&parsed).unwrap(), emitted);
    }
    assert_eq!(
        serde_json::to_string(&TokenAnswer::AtRest).unwrap(),
        r#"{"kind":"at_rest"}"#
    );
    assert_eq!(
        serde_json::from_str::<TokenAnswer>(r#"{"kind":"at_rest"}"#).unwrap(),
        TokenAnswer::AtRest
    );
    for malformed in [
        r#"{"kind":"at_rest","extra":null}"#,
        r#"{"kind":"at_rest","kind":"at_rest"}"#,
        r#"{"body":null,"body":null,"kind":"at_rest"}"#,
        r#"["at_rest",null]"#,
    ] {
        assert!(
            serde_json::from_str::<TokenAnswer>(malformed).is_err(),
            "{malformed}"
        );
    }
}

/// **The report is absent where empty and round-trips where present**, per
/// `weaver-types-Spec` sections 4.4 and 5.
///
/// Perturbation: drop `skip_serializing_if` from `Generation.unrecovered` and
/// `"unrecovered":[]` appears on the empty answer.
#[test]
fn generation_unrecovered_is_absent_when_empty_and_round_trips_when_present() {
    let empty = generation_with(vec![]);
    let line = serde_json::to_string(&empty).expect("serializes");
    assert!(!line.contains("unrecovered"), "{line}");

    let one = generation_with(vec![weaver_types::UnrecoveredCall {
        fragment: "<tool_call>{\"nam".to_string(),
        reason: weaver_types::UnrecoveredReason::Unclosed,
        grammar: weaver_types::CallGrammar {
            family: "qwen2".to_string(),
            open: "<tool_call>".to_string(),
            close: Some("</tool_call>".to_string()),
        },
    }]);
    let line = serde_json::to_string(&one).expect("serializes");
    let back: weaver_types::Generation = serde_json::from_str(&line).expect("parses");
    assert_eq!(back, one, "{line}");
}

/// **An answer written before the member existed parses with it empty**, so
/// a mixed-version pair does not fail the turn.
///
/// Perturbation: drop `default` from `Generation.unrecovered` and the older
/// answer refuses.
#[test]
fn an_answer_written_before_the_member_parses_with_it_empty() {
    // `scale` is required (the adapter scale amendment SCL-2), so the older
    // answer here is one written before `unrecovered` alone.
    let older = r#"{"emission":"hi","finish":"completed","content":[],"request":{},"measurement":{},"resident":1,"capacity":2,"scale":null}"#;
    let parsed: weaver_types::Generation =
        serde_json::from_str(older).expect("an older answer parses");
    assert!(parsed.unrecovered.is_empty());
}

/// **The reason is internally tagged on `case`**, per section 4.4.
///
/// Perturbation: drop `tag = "case"` and `Unclosed` renders as a bare string.
#[test]
fn unrecovered_reason_is_internally_tagged_on_case() {
    assert_eq!(
        serde_json::to_string(&weaver_types::UnrecoveredReason::Unclosed).expect("renders"),
        r#"{"case":"unclosed"}"#
    );
    assert_eq!(
        serde_json::to_string(&weaver_types::UnrecoveredReason::Unparsed {
            detail: "eof".to_string()
        })
        .expect("renders"),
        r#"{"case":"unparsed","detail":"eof"}"#
    );
}

/// **The twelfth case crosses as its charter names it** (`weaver-coordinator-PRD`
/// section 5; `weaver-admin-Spec` 6.1, the unwind's undelivered sweep):
/// `tools_containment_undelivered`, snake_case as every case is, and it
/// returns. Perturbation: rename the variant's wire form, and the bytes
/// differ.
#[test]
fn the_tools_containment_case_crosses_snake_case() {
    let case = weaver_types::FaultCase::ToolsContainmentUndelivered;
    let bytes = serde_json::to_string(&case).expect("serializes");
    assert_eq!(bytes, r#""tools_containment_undelivered""#);
    let back: weaver_types::FaultCase = serde_json::from_str(&bytes).expect("returns");
    assert_eq!(back, case);
}

/// The cause is required on the coordinated gate wire. A legacy unit frame
/// must never silently become an unload, and a flow failure stays distinct.
#[test]
fn typed_tool_interrupt_pins_both_causes_and_refuses_missing_cause() {
    for (by, name) in [
        (weaver_types::KillCause::Unload, "unload"),
        (weaver_types::KillCause::FlowFailure, "flow_failure"),
    ] {
        let payload = Payload::ToolInterrupt { by };
        let json = serde_json::to_string(&payload).unwrap();
        assert_eq!(
            json,
            format!(r#"{{"kind":"tool_interrupt","body":{{"by":"{name}"}}}}"#)
        );
        assert_eq!(serde_json::from_str::<Payload>(&json).unwrap(), payload);
    }
    for json in [
        r#"{"kind":"tool_interrupt"}"#,
        r#"{"kind":"tool_interrupt","body":{}}"#,
        r#"{"kind":"tool_interrupt","body":{"by":"unknown"}}"#,
    ] {
        assert!(serde_json::from_str::<Payload>(json).is_err(), "{json}");
    }
}

/// **Absence is omission, not `null`** (ADP-1, ADP-6): a base-only binding
/// serializes with no `adapter` key, an adapted one carries the table whole
/// and reads back equal, and a reader meeting `"adapter": null` refuses.
///
/// Perturbation: drop `skip_serializing_if` and the base-only binding writes
/// `"adapter":null`; drop `deserialize_with` and the `null` reads as `None`.
/// Watched to fail under each.
#[test]
fn an_absent_adapter_is_an_omitted_key_and_null_refuses() {
    let base = weaver_types::ModelBinding {
        artifact: weaver_types::ArtifactRef("/models/a.gguf".into()),
        devices: vec![weaver_types::DeviceOrdinal(0)],
        sha256: None,
        file_type: None,
        adapter: None,
    };
    let text = serde_json::to_string(&base).unwrap();
    assert_eq!(text, r#"{"artifact":"/models/a.gguf","devices":[0]}"#);
    assert_eq!(
        serde_json::from_str::<weaver_types::ModelBinding>(&text).unwrap(),
        base
    );

    let adapted = weaver_types::ModelBinding {
        sha256: None,
        file_type: None,
        adapter: Some(Box::new(weaver_types::AdapterBinding {
            artifact: weaver_types::ArtifactRef("/models/adapter.gguf".into()),
            sha256: "a".repeat(64),
            base_blake3: "b".repeat(64),
            scale: 0.7,
        })),
        ..base.clone()
    };
    let text = serde_json::to_string(&adapted).unwrap();
    assert!(
        text.contains(r#""scale":0.7}"#),
        "the scale renders as the f32: {text}"
    );
    assert_eq!(
        serde_json::from_str::<weaver_types::ModelBinding>(&text).unwrap(),
        adapted
    );

    let null = r#"{"artifact":"/models/a.gguf","devices":[0],"adapter":null}"#;
    assert!(
        serde_json::from_str::<weaver_types::ModelBinding>(null).is_err(),
        "a binding's adapter is omitted when absent, never null"
    );
}

/// The loop seam's two bounds are the contract's numbers
/// (`weaver-coordinator-loop-contract` sections 3 and 5): ten seconds of the
/// loop's own time in a pass, and sixty-four asks.
#[test]
fn the_loop_pass_bounds_are_the_contracts() {
    assert_eq!(weaver_types::LOOP_PASS_BOUND_MS, 10_000);
    assert_eq!(weaver_types::LOOP_STOP_BOUND_MS, 250);
    assert_eq!(weaver_types::LOOP_PASS_ASKS, 64);
    assert_eq!(weaver_types::LOOP_EXIT_BOUND_MS, 2_000);
}

/// **A `Seeding` enter carries its prompt and no SPU instruction**, per
/// `weaver-types-Spec` section 4.2 and `weaver-admin-coordinator-contract` section
/// 3 (the operator's ruling of 2026-12-02): the binding spells
/// `{"kind":"seeding","prompt":...}`, the instruction is absent from the wire
/// and reads back absent, and `well_formed` holds only where the instruction
/// is absent under `Seeding` alone.
///
/// Perturbations: serialize an absent instruction as `null`, and the first
/// assertion fails; make `well_formed` true for every pairing, and the last
/// two fail.
#[test]
fn a_seeding_enter_carries_its_prompt_and_no_instruction() {
    let mut seeding = sample_enter_payload();
    let instruction = seeding.spu_instruction.take();
    seeding.binding = weaver_types::EnterBinding::Seeding {
        prompt: Some("You are Ada.".into()),
        entries: None,
    };
    let json = serde_json::to_value(&seeding).unwrap();
    assert!(
        json.get("spu-instruction").is_none(),
        "an absent instruction is absent on the wire: {json}"
    );
    assert_eq!(
        json["binding"],
        serde_json::json!({"kind": "seeding", "prompt": "You are Ada."})
    );
    let back: weaver_types::EnterPayload = serde_json::from_value(json).unwrap();
    assert_eq!(back, seeding);
    assert!(seeding.well_formed(), "Seeding without an instruction");
    let serving = sample_enter_payload();
    assert!(serving.well_formed(), "Serving with an instruction");
    let mut carrying = seeding.clone();
    carrying.spu_instruction = instruction;
    assert!(!carrying.well_formed(), "Seeding with an instruction");
    let mut bare = sample_enter_payload();
    bare.spu_instruction = None;
    assert!(!bare.well_formed(), "Serving without an instruction");
}

/// **A replay's stream rides a diagnostic enter alone**
/// (`weaver-types-Spec` section 4.2), and is absent on the wire where there is
/// none.
///
/// Perturbation: let `well_formed` read no `replay`, and the serving enter
/// carries one.
#[test]
fn a_replay_rides_a_diagnostic_enter_alone() {
    let bare = serde_json::to_value(sample_enter_payload()).unwrap();
    assert!(bare.get("replay").is_none(), "{bare}");
    let mut enter = sample_enter_payload();
    enter.replay = Some(weaver_types::replay_stream::EnterReplay {
        source: weaver_types::replay_stream::ReplaySource {
            session: "s-1".into(),
            run: "r-1".into(),
            through: 3,
        },
        turns: 3,
        bytes: 334,
        sha256: "ab".repeat(32),
        go_on: None,
    });
    assert!(!enter.well_formed(), "a serving enter carries no replay");
    enter.binding = weaver_types::EnterBinding::Diagnostic;
    assert!(enter.well_formed());
    let json = serde_json::to_value(&enter).unwrap();
    assert_eq!(
        json["replay"],
        serde_json::json!({
            "source": {"session": "s-1", "run": "r-1", "through": 3},
            "turns": 3, "bytes": 334, "sha256": "ab".repeat(32),
        })
    );
    let back: weaver_types::EnterPayload = serde_json::from_value(json).unwrap();
    assert_eq!(back, enter);
}

/// **One that plays on rides a serving enter over a save point**, and lands no
/// changes file (`weaver-types-Spec` section 4.2). The memfd it names holds
/// both streams.
///
/// Perturbation: drop any of the three from `well_formed`, and its row is
/// admitted.
#[test]
fn a_playing_on_rides_a_serving_enter_over_a_save_point() {
    use weaver_types::replay_stream::{
        EnterGoOn, EnterReplay, EnterState, ReplayChange, ReplaySource,
    };
    let replay = EnterReplay {
        source: ReplaySource {
            session: "s-1".into(),
            run: "r-1".into(),
            through: 3,
        },
        turns: 3,
        bytes: 334,
        sha256: "ab".repeat(32),
        go_on: Some(EnterGoOn {
            change: ReplayChange {
                at: 4,
                what: "message".into(),
                from_sha256: None,
            },
            state: Some(EnterState {
                bytes: 100,
                lines: 4,
                sequence: 69,
            }),
        }),
    };
    assert_eq!(replay.handed_bytes(), 434);
    let mut enter = sample_enter_payload();
    enter.replay = Some(replay);
    enter.land_changes = false;
    enter.restore = Some(weaver_types::Lineage {
        save_point: "ab".repeat(32),
        run: weaver_types::RunId("r-0".into()),
        sequence: 5,
        turn: 1,
        named_at_restore: true,
        built_from: None,
    });
    assert!(enter.well_formed());
    let json = serde_json::to_value(&enter).unwrap();
    assert_eq!(
        json["replay"]["go_on"],
        serde_json::json!({"change": {"at": 4, "what": "message", "from_sha256": null}, "state": {"bytes": 100, "lines": 4, "sequence": 69}})
    );
    let back: weaver_types::EnterPayload = serde_json::from_value(json).unwrap();
    assert_eq!(back, enter);

    let mut landing = enter.clone();
    landing.land_changes = true;
    assert!(!landing.well_formed(), "a changes file lands under none");
    let mut empty = enter.clone();
    empty.restore = None;
    assert!(!empty.well_formed(), "it stands over a save point");
    enter.binding = weaver_types::EnterBinding::Diagnostic;
    assert!(!enter.well_formed(), "it is no diagnostic run");
}

/// **The laid loops ride a serving enter alone, of their shape**
/// (`weaver-types-Spec` section 4, the enter's `loops`): a serving enter
/// carrying two in name order is well formed, and one carrying them out of
/// order, or a `Seeding` or diagnostic enter carrying any, is not, so the
/// harness refuses it `Malformed` before anything is taken. Perturbation: let
/// `well_formed` read no loop, and every row but the first is admitted.
#[test]
fn the_laid_loops_ride_a_serving_enter_alone() {
    let laid = |name: &str| weaver_types::laid_loop::LaidLoop {
        name: name.into(),
        file: format!("/etc/weaver/a1/loop/{name}.py"),
        sha256: "ab".repeat(32),
        max_decodes: 8,
    };
    let mut serving = sample_enter_payload();
    serving.loops = vec![laid("default"), laid("triage")];
    assert!(serving.well_formed(), "a serving enter carrying two");
    let mut reversed = serving.clone();
    reversed.loops.reverse();
    assert!(!reversed.well_formed(), "out of name order");
    let mut seeding = serving.clone();
    seeding.spu_instruction = None;
    seeding.binding = weaver_types::EnterBinding::Seeding {
        prompt: Some("You are Ada.".into()),
        entries: None,
    };
    assert!(!seeding.well_formed(), "a Seeding enter carrying loops");
    seeding.loops.clear();
    assert!(seeding.well_formed(), "a Seeding enter carrying none");
    let mut diagnostic = serving.clone();
    diagnostic.binding = weaver_types::EnterBinding::Diagnostic;
    assert!(
        !diagnostic.well_formed(),
        "a diagnostic enter carrying loops"
    );
}

/// **A state-form seed's enter names its entries by digest and count**
/// (`weaver-types-Spec` section 4, the widened seed): the member reads back as
/// written, a count of zero still crosses, and the prompt-form enter above
/// keeps its earlier bytes, with no `entries` member.
///
/// Perturbation: drop `skip_serializing_if` from `Seeding`'s `entries`, and
/// the prompt-form test above fails on its pinned bytes.
#[test]
fn a_state_form_seeding_enter_names_its_entries() {
    let digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    for count in [0, 2] {
        let mut seeding = sample_enter_payload();
        seeding.spu_instruction = None;
        seeding.binding = weaver_types::EnterBinding::Seeding {
            prompt: Some("You are Ada.".into()),
            entries: Some(weaver_types::SeedEntries {
                sha256: digest.into(),
                count,
            }),
        };
        let json = serde_json::to_value(&seeding).unwrap();
        assert_eq!(
            json["binding"],
            serde_json::json!({"kind": "seeding", "prompt": "You are Ada.", "entries": {"sha256": digest, "count": count}})
        );
        let back: weaver_types::EnterPayload = serde_json::from_value(json).unwrap();
        assert_eq!(back, seeding);
        assert!(seeding.well_formed());
    }
}

/// **A tables-form `Seeding` enter carries no prompt** (`weaver-types-Spec`
/// section 4.2, `weaver-admin-coordinator-contract` section 3): the binding spells
/// `{"kind":"seeding","entries":...}` with no `prompt` member, reads back as
/// written, and is well formed with no instruction.
///
/// Perturbation: drop `skip_serializing_if` from `Seeding`'s `prompt`, and the
/// binding gains `"prompt":null`.
#[test]
fn a_tables_form_seeding_enter_carries_no_prompt() {
    let digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let mut tables = sample_enter_payload();
    tables.spu_instruction = None;
    tables.binding = weaver_types::EnterBinding::Seeding {
        prompt: None,
        entries: Some(weaver_types::SeedEntries {
            sha256: digest.into(),
            count: 9,
        }),
    };
    let json = serde_json::to_value(&tables).unwrap();
    assert_eq!(
        json["binding"],
        serde_json::json!({"kind": "seeding", "entries": {"sha256": digest, "count": 9}})
    );
    let back: weaver_types::EnterPayload = serde_json::from_value(json).unwrap();
    assert_eq!(back, tables);
    assert!(tables.well_formed());
}

/// **An enter names the act records it hands by digest and count**
/// (`weaver-types-Spec` section 4.2, on the operator's word of 2026-12-11):
/// the member reads back as written, and an enter that hands none carries no
/// `acts` member, so it keeps its earlier bytes.
///
/// Perturbation: drop `skip_serializing_if` from `EnterPayload`'s `acts`, and
/// the enter that hands none carries `"acts":null`.
#[test]
fn an_enter_names_the_act_records_it_hands() {
    let none = serde_json::to_value(sample_enter_payload()).unwrap();
    assert!(none.get("acts").is_none(), "{none}");
    let digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let mut handing = sample_enter_payload();
    handing.acts = Some(weaver_types::HandedActs {
        sha256: digest.into(),
        count: 3,
    });
    let json = serde_json::to_value(&handing).unwrap();
    assert_eq!(
        json["acts"],
        serde_json::json!({"sha256": digest, "count": 3})
    );
    let back: weaver_types::EnterPayload = serde_json::from_value(json).unwrap();
    assert_eq!(back, handing);
}

/// **An enter names the laid schema it carries** (`weaver-types-Spec` section
/// 4.2, on the operator's rulings of 2026-12-11): the member reads back as
/// written, an enter that carries none has no `schema` member, and an
/// unknown member of it refuses.
///
/// Perturbations: drop `skip_serializing_if` from `EnterPayload`'s `schema`,
/// and the enter that carries none carries `"schema":null`; drop
/// `deny_unknown_fields` from `EnterSchema`, and the extra member reads.
#[test]
fn an_enter_names_the_laid_schema_it_carries() {
    let none = serde_json::to_value(sample_enter_payload()).unwrap();
    assert!(none.get("schema").is_none(), "{none}");
    let digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let mut carrying = sample_enter_payload();
    carrying.schema = Some(weaver_types::EnterSchema {
        sha256: digest.into(),
        bytes: 412,
        version: 3,
        origin: "template-1".into(),
    });
    let json = serde_json::to_value(&carrying).unwrap();
    assert_eq!(
        json["schema"],
        serde_json::json!({"sha256": digest, "bytes": 412, "version": 3, "origin": "template-1"})
    );
    let back: weaver_types::EnterPayload = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(back, carrying);
    let mut extra = json;
    extra["schema"]["file"] = serde_json::json!("schema.toml");
    assert!(serde_json::from_value::<weaver_types::EnterPayload>(extra).is_err());
}

/// **`check-model`'s answer and refusals keep the shapes the operator
/// contract's section 8.13 and Weaver Web's side read**, byte for byte, and
/// decode back to themselves. The lines are the ones Weaver Web's version 5
/// tests expect of the root program's object (`model_checked`, and
/// `model_mismatch` and `model_unread` at exit 1). Perturbation: rename a
/// member, or drop `rename = "file-type"` from `ModelCheck`, and its line
/// differs.
#[test]
fn check_model_answers_keep_their_wire_shapes() {
    use weaver_types::{FileType, LifecycleAnswer, LifecycleRefusal, ModelCheck};
    let path = "/mnt/weaver/models/base.gguf";
    let checked = LifecycleAnswer::ModelChecked {
        file_type: FileType::Bf16,
        files: 1,
        artifact: path.to_owned(),
    };
    let line = serde_json::to_string(&checked).unwrap();
    assert_eq!(
        line,
        r#"{"kind":"model_checked","file_type":"bf16","files":1,"artifact":"/mnt/weaver/models/base.gguf"}"#
    );
    assert_eq!(
        serde_json::from_str::<LifecycleAnswer>(&line).unwrap(),
        checked
    );
    let refusals = [
        (
            LifecycleRefusal::ModelMismatch {
                check: ModelCheck::FileType,
                declared: "bf16".to_owned(),
                found: "1".to_owned(),
                path: path.to_owned(),
            },
            r#"{"kind":"model_mismatch","check":"file-type","declared":"bf16","found":"1","path":"/mnt/weaver/models/base.gguf"}"#,
        ),
        (
            LifecycleRefusal::ModelMismatch {
                check: ModelCheck::BaseSha256,
                declared: "a".repeat(64),
                found: "b".repeat(64),
                path: path.to_owned(),
            },
            concat!(
                r#"{"kind":"model_mismatch","check":"base-sha256","declared":"#,
                r#""aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","#,
                r#""found":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","#,
                r#""path":"/mnt/weaver/models/base.gguf"}"#
            ),
        ),
        (
            LifecycleRefusal::ModelUnread {
                path: path.to_owned(),
                reason: "off-mount".to_owned(),
            },
            r#"{"kind":"model_unread","path":"/mnt/weaver/models/base.gguf","reason":"off-mount"}"#,
        ),
    ];
    for (refusal, expected) in refusals {
        let line = serde_json::to_string(&refusal).unwrap();
        assert_eq!(line, expected);
        assert_eq!(
            serde_json::from_str::<LifecycleRefusal>(&line).unwrap(),
            refusal
        );
    }
}

/// **`lay-schema`'s answer and refusal keep their wire shapes**, byte for
/// byte, and decode back to themselves. `schema_laid` is the line
/// `weaver-admin-operator-contract` section 8 writes. `schema_refused` is
/// flat (`weaver-types-Spec` section 4.2): `cause` a unit name, and `field` a sibling beside `grammar` alone,
/// absent where the parse names no member. Perturbation: drop
/// `skip_serializing_if` from `field` and every line but the first grammar
/// row gains a `null`.
#[test]
fn lay_schema_answers_keep_their_wire_shapes() {
    use weaver_types::{FieldName, LifecycleAnswer, LifecycleRefusal, SchemaInput};
    let laid = LifecycleAnswer::SchemaLaid {
        sha256: "<64 hex>".to_owned(),
        bytes: 4210,
        version: 3,
        origin: "sv-0123456789abcdef".to_owned(),
        again: false,
    };
    let line = serde_json::to_string(&laid).unwrap();
    assert_eq!(
        line,
        r#"{"kind":"schema_laid","sha256":"<64 hex>","bytes":4210,"version":3,"origin":"sv-0123456789abcdef","again":false}"#
    );
    assert_eq!(
        serde_json::from_str::<LifecycleAnswer>(&line).unwrap(),
        laid
    );
    let refusals = [
        (
            SchemaInput::Frame,
            None,
            r#"{"kind":"schema_refused","cause":"frame"}"#,
        ),
        (
            SchemaInput::Digest,
            None,
            r#"{"kind":"schema_refused","cause":"digest"}"#,
        ),
        (
            SchemaInput::Encoding,
            None,
            r#"{"kind":"schema_refused","cause":"encoding"}"#,
        ),
        (
            SchemaInput::Laid,
            None,
            r#"{"kind":"schema_refused","cause":"laid"}"#,
        ),
        (
            SchemaInput::Grammar,
            Some(FieldName("table.0.name".to_owned())),
            r#"{"kind":"schema_refused","cause":"grammar","field":"table.0.name"}"#,
        ),
        (
            SchemaInput::Grammar,
            None,
            r#"{"kind":"schema_refused","cause":"grammar"}"#,
        ),
        (
            SchemaInput::Routes,
            None,
            r#"{"kind":"schema_refused","cause":"routes"}"#,
        ),
    ];
    for (cause, field, expected) in refusals {
        let refusal = LifecycleRefusal::SchemaRefused { cause, field };
        let line = serde_json::to_string(&refusal).unwrap();
        assert_eq!(line, expected);
        assert_eq!(
            serde_json::from_str::<LifecycleRefusal>(&line).unwrap(),
            refusal
        );
    }
}

/// **The gate does not choose the scale** (the adapter scale amendment,
/// SCL-1): a turn line naming `scale` refuses as any unknown member does,
/// whatever its value, and the same line without it parses.
///
/// Perturbation: drop `deny_unknown_fields` from the decode in
/// `TurnRequest::parse`, and the lines naming a scale parse and this fails.
#[test]
fn a_turn_line_naming_a_scale_refuses() {
    for scale in ["0.5", "null", "0", "\"1\""] {
        let line = format!(r#"{{"text":"hi","scale":{scale}}}"#);
        assert!(
            weaver_types::TurnRequest::parse(line.as_bytes()).is_err(),
            "{line}"
        );
    }
    assert!(weaver_types::TurnRequest::parse(br#"{"text":"hi"}"#).is_ok());
}

/// **`install-state`'s refusal of the nine tables' rows keeps its wire
/// shape** (`weaver-admin-operator-contract` section 8.16, the planning
/// seat's answer of 2026-12-17): flat, `cause` `check`, then `table`, `row`,
/// `check` and `column`, each absent where it does not apply, and each line
/// decodes back to itself. Perturbation: drop `skip_serializing_if` from any
/// member and a line gains a `null`.
#[test]
fn tables_refused_keeps_its_wire_shape() {
    use weaver_types::{LifecycleRefusal, TablesInput};
    let refusal = |table: &str, row: Option<u64>, check: &str, column: Option<&str>| {
        LifecycleRefusal::TablesRefused {
            cause: TablesInput::Check,
            table: Some(table.into()),
            row,
            check: Some(check.into()),
            column: column.map(Into::into),
        }
    };
    for (refused, expected) in [
        (
            refusal("gate_input", Some(0), "action_fits", None),
            r#"{"kind":"tables_refused","cause":"check","table":"gate_input","row":0,"check":"action_fits"}"#,
        ),
        (
            refusal("routes", Some(2), "spelling", Some("caller_kind")),
            r#"{"kind":"tables_refused","cause":"check","table":"routes","row":2,"check":"spelling","column":"caller_kind"}"#,
        ),
        (
            refusal("routes", None, "routes_empty", None),
            r#"{"kind":"tables_refused","cause":"check","table":"routes","check":"routes_empty"}"#,
        ),
        (
            refusal("ledger", Some(1), "origin", Some("origin")),
            r#"{"kind":"tables_refused","cause":"check","table":"ledger","row":1,"check":"origin","column":"origin"}"#,
        ),
    ] {
        let line = serde_json::to_string(&refused).unwrap();
        assert_eq!(line, expected);
        assert_eq!(
            serde_json::from_str::<LifecycleRefusal>(&line).unwrap(),
            refused
        );
    }
}

/// **`install-tables`' answer and refusals keep their wire shape**
/// (`weaver-admin-operator-contract` section 8.18, and the planning seat's
/// answer of 2026-12-17): `TablesInstalled` names the sha256, the
/// byte count and the save point; `NoSavePoint` is its kind alone; and
/// `TablesRefused` names `frame`, `digest`, `encoding` or `entries` as its
/// cause, `table` beside `entries` where the entry is one of the nine's and
/// absent otherwise. Each line decodes back to itself.
///
/// Perturbation: rename a cause, and its line differs.
#[test]
fn install_tables_answer_and_refusals_keep_their_wire_shape() {
    use weaver_types::{LifecycleAnswer, LifecycleRefusal, TablesInput};
    let digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let installed = LifecycleAnswer::TablesInstalled {
        sha256: digest.into(),
        bytes: 5120,
        save_point: "n1.save-point".into(),
    };
    let line = serde_json::to_string(&installed).unwrap();
    assert_eq!(
        line,
        format!(
            r#"{{"kind":"tables_installed","sha256":"{digest}","bytes":5120,"save_point":"n1.save-point"}}"#
        )
    );
    assert_eq!(
        serde_json::from_str::<LifecycleAnswer>(&line).unwrap(),
        installed
    );
    let refusal = |cause: TablesInput, table: Option<&str>| LifecycleRefusal::TablesRefused {
        cause,
        table: table.map(Into::into),
        row: None,
        check: None,
        column: None,
    };
    for (refused, expected) in [
        (LifecycleRefusal::NoSavePoint, r#"{"kind":"no_save_point"}"#),
        (
            refusal(TablesInput::Frame, None),
            r#"{"kind":"tables_refused","cause":"frame"}"#,
        ),
        (
            refusal(TablesInput::Digest, None),
            r#"{"kind":"tables_refused","cause":"digest"}"#,
        ),
        (
            refusal(TablesInput::Encoding, None),
            r#"{"kind":"tables_refused","cause":"encoding"}"#,
        ),
        (
            refusal(TablesInput::Entries, Some("tools")),
            r#"{"kind":"tables_refused","cause":"entries","table":"tools"}"#,
        ),
        (
            refusal(TablesInput::Entries, None),
            r#"{"kind":"tables_refused","cause":"entries"}"#,
        ),
    ] {
        let line = serde_json::to_string(&refused).unwrap();
        assert_eq!(line, expected);
        assert_eq!(
            serde_json::from_str::<LifecycleRefusal>(&line).unwrap(),
            refused
        );
    }
}

/// **A line is a report or a request, and never both** (`weaver-gate-world-contract`
/// section 2): an object that holds `delivered` is read as a report alone, so
/// a member beside it, a member missing from it or a repeated one refuses.
/// Perturbation: let the report take unknown members, and the mixed line
/// reads as a report with its text dropped.
#[test]
fn a_world_line_is_a_report_or_a_request() {
    use weaver_types::{DeliveryReport, ExchangeId, Opener, RunId, WorldLine};
    let parse = |line: &str| WorldLine::parse(line.as_bytes());
    let whole = r#"{"run":"r-1","exchange":{"opener":"gate","ordinal":5}}"#;
    assert_eq!(
        parse(&format!(r#"{{"delivered":{whole}}}"#)),
        Ok(WorldLine::Report(DeliveryReport {
            run: RunId("r-1".into()),
            exchange: ExchangeId {
                opener: Opener::Gate,
                ordinal: 5,
            },
        }))
    );
    assert!(matches!(
        parse(r#"{"text":"delivered"}"#),
        Ok(WorldLine::Request(request)) if request.text == "delivered"
    ));
    for line in [
        format!(r#"{{"delivered":{whole},"text":"hi"}}"#),
        format!(r#"{{"delivered":{whole},"delivered":{whole}}}"#),
        r#"{"delivered":null}"#.into(),
        r#"{"delivered":{"run":"r-1"}}"#.into(),
        r#"{"delivered":{"run":"r-1","exchange":{"opener":"gate","ordinal":-1}}}"#.into(),
        r#"{"delivered":{"run":"r-1","exchange":{"opener":"gate","ordinal":5,"more":1}}}"#.into(),
        r#"{"delivered":{"run":"r-1","exchange":{"opener":"gate","ordinal":5},"text":"hi"}}"#
            .into(),
    ] {
        let refused = parse(&line).expect_err(&line);
        assert!(refused.starts_with("a report is"), "{line}: {refused}");
    }
}

/// **`conversation` and `person` are names or the line refuses**, per
/// `weaver-gate-world-contract` section 2: 1 to 64 bytes of ASCII letters,
/// digits, `.`, `_` and `-`, and any other value, `null` included, refuses
/// naming the member. An absent member reads as none, and a repeated one
/// refuses. Perturbations: admit any string and the space case parses; decode
/// a member with serde's own `Option` and its `null` reads as absent.
#[test]
fn a_request_line_names_its_conversation_and_person_by_one_rule() {
    let parse = |line: &str| weaver_types::TurnRequest::parse(line.as_bytes());
    let bare = parse(r#"{"text":"hi"}"#).expect("a bare line");
    assert_eq!((bare.conversation, bare.person), (None, None));
    let named = parse(r#"{"person":"pe-1","text":"hi","conversation":"garden"}"#).expect("both");
    assert_eq!(named.conversation.as_deref(), Some("garden"));
    assert_eq!(named.person.as_deref(), Some("pe-1"));

    let longest = "a".repeat(64);
    let admitted = ["a", "Az09._-", longest.as_str()];
    let too_long = format!("\"{}\"", "a".repeat(65));
    let refused = [
        too_long.as_str(),
        r#""""#,
        "null",
        "5",
        "true",
        r#"["a"]"#,
        r#"{}"#,
        r#""a b""#,
        r#""a/b""#,
        "\"\u{e9}\"",
        r#""a\n""#,
    ];
    for member in ["conversation", "person"] {
        for value in admitted {
            let line = format!(r#"{{"text":"hi","{member}":"{value}"}}"#);
            let request = parse(&line).expect("admitted");
            let got = if member == "person" {
                request.person
            } else {
                request.conversation
            };
            assert_eq!(got.as_deref(), Some(value), "{line}");
        }
        for value in refused {
            let line = format!(r#"{{"text":"hi","{member}":{value}}}"#);
            let reason = parse(&line).expect_err(&line);
            assert!(
                reason.starts_with(&format!("a request's {member} member is ")),
                "{line}: {reason}"
            );
        }
        let line = format!(r#"{{"text":"hi","{member}":"a","{member}":"b"}}"#);
        let reason = parse(&line).expect_err("a repeated member");
        assert!(reason.contains("duplicate field"), "{reason}");
    }
}

/// A sha256 as a list of files is named by.
const FILES_LIST: &str = "5555555555555555555555555555555555555555555555555555555555555555";

/// **The raise names the list to lay, and nothing where there is none**
/// (`weaver-shell-con-Spec` section 12.1). Perturbation: write an absent
/// list as null.
#[test]
fn a_raise_carries_the_list_to_lay_only_where_there_is_one() {
    let raise = |files: Option<&str>| LifecycleDirective::Raise {
        instruction: weaver_types::GateInstruction {
            access_rule: weaver_types::AccessRule {
                allowed_uids: Default::default(),
                allowed_gids: Default::default(),
                denied_uids: Default::default(),
            },
        },
        socket: "/run/gate.sock".into(),
        shell: None,
        shell_con: None,
        files: files.map(str::to_string),
    };
    let without = serde_json::to_value(raise(None)).unwrap();
    assert!(without.get("files").is_none(), "{without}");
    let with = serde_json::to_value(raise(Some(FILES_LIST))).unwrap();
    assert_eq!(with["files"], FILES_LIST);
    for value in [without, with] {
        let read: LifecycleDirective = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), value);
    }
}

/// **The save of the agent's files crosses as two payloads**, the ask
/// carrying nothing and the answer told apart by `outcome`.
#[test]
fn the_files_save_and_its_answers_are_the_stated_shapes() {
    use weaver_types::{FilesOutcome, FilesWord};
    for (payload, octets) in [
        (Payload::FilesSave, r#"{"kind":"files_save"}"#.to_string()),
        (
            Payload::FilesSaved(FilesOutcome::Saved {
                list: FILES_LIST.into(),
                files: 2,
                bytes: 9,
                skipped: 1,
            }),
            format!(
                r#"{{"kind":"files_saved","body":{{"outcome":"saved","list":"{FILES_LIST}","files":2,"bytes":9,"skipped":1}}}}"#
            ),
        ),
        (
            Payload::FilesSaved(FilesOutcome::Failed {
                word: FilesWord::StoreFull,
                detail: "full".into(),
            }),
            r#"{"kind":"files_saved","body":{"outcome":"failed","word":"store_full","detail":"full"}}"#
                .to_string(),
        ),
    ] {
        assert_eq!(serde_json::to_string(&payload).unwrap(), octets);
        assert_eq!(serde_json::from_str::<Payload>(&octets).unwrap(), payload);
    }
}

/// **The leg of the agent's files names its word, and the other legs keep
/// their bytes**, in the leg and in the refusal that carries it.
/// Perturbation: rename a leg, or write `files` as a bare string.
#[test]
fn the_save_point_legs_are_the_stated_bytes() {
    use weaver_types::{FilesWord, SavePointLeg};
    for (leg, octets) in [
        (SavePointLeg::Answer, r#""answer""#),
        (SavePointLeg::Finished, r#""finished""#),
        (SavePointLeg::MemberDead, r#""member_dead""#),
        (SavePointLeg::Published, r#""published""#),
        (
            SavePointLeg::Files {
                word: FilesWord::StoreFull,
            },
            r#"{"files":{"word":"store_full"}}"#,
        ),
        (
            SavePointLeg::Files {
                word: FilesWord::StoreFailed,
            },
            r#"{"files":{"word":"store_failed"}}"#,
        ),
        (
            SavePointLeg::Files {
                word: FilesWord::TimeOut,
            },
            r#"{"files":{"word":"time_out"}}"#,
        ),
        (
            SavePointLeg::Files {
                word: FilesWord::ShellConLost,
            },
            r#"{"files":{"word":"shell_con_lost"}}"#,
        ),
    ] {
        assert_eq!(serde_json::to_string(&leg).unwrap(), octets);
        assert_eq!(serde_json::from_str::<SavePointLeg>(octets).unwrap(), leg);
        assert_eq!(
            serde_json::to_string(&LifecycleRefusal::SavePointNotTaken { missed: leg }).unwrap(),
            format!(r#"{{"kind":"save_point_not_taken","missed":{octets}}}"#)
        );
    }
}

/// **The leave bound is 120 seconds longer for an agent with shell-con's
/// tools**, the time its save at the leave has.
#[test]
fn the_leave_bound_grows_by_the_files_bound() {
    assert_eq!(weaver_types::FILES_BOUND_MS, 120_000);
    assert_eq!(weaver_types::leave_bound_ms(false), 150_000);
    assert_eq!(weaver_types::leave_bound_ms(true), 270_000);
}

/// **A request line may name the run it is meant for**, per
/// `weaver-gate-world-contract` section 2: 1 to 128 bytes, and any other value,
/// `null` included, refuses naming the member. Perturbations: read a `null` as
/// absent, and its line parses as one for whichever run stands; drop the
/// bound, and the name one byte too long parses.
#[test]
fn a_request_line_names_the_run_it_is_meant_for() {
    let parse = |line: &str| weaver_types::TurnRequest::parse(line.as_bytes());
    assert_eq!(parse(r#"{"text":"hi"}"#).expect("a bare line").run, None);
    let longest = "r".repeat(weaver_types::LINE_RUN_BOUND);
    for run in ["r-1", "2026-12-31T10:00:00Z-play-on", longest.as_str()] {
        let request = parse(&format!(r#"{{"run":"{run}","text":"hi"}}"#)).expect("admitted");
        assert_eq!(request.run, Some(weaver_types::RunId(run.into())));
    }
    let too_long = format!("\"{longest}r\"");
    for value in [
        too_long.as_str(),
        "\"\"",
        "null",
        "5",
        "true",
        r#"["r"]"#,
        "{}",
    ] {
        let line = format!(r#"{{"text":"hi","run":{value}}}"#);
        let reason = parse(&line).expect_err(&line);
        assert!(
            reason.starts_with("a request's run member is "),
            "{line}: {reason}"
        );
    }
    let twice = parse(r#"{"text":"hi","run":"a","run":"b"}"#).expect_err("a repeated member");
    assert!(twice.contains("duplicate field"), "{twice}");
}

/// **`not_ready` names what is missing**, and the counts of cards stand only
/// where they are given. Perturbation: drop `skip_serializing_if` and the disk
/// rows carry two nulls.
#[test]
fn a_not_ready_refusal_names_the_missing_part() {
    use weaver_types::NotReadyPart;
    let rows = [
        (
            NotReadyPart::ModelsDisk,
            None,
            r#"{"kind":"not_ready","missing":"models_disk"}"#,
        ),
        (
            NotReadyPart::StateDisk,
            None,
            r#"{"kind":"not_ready","missing":"state_disk"}"#,
        ),
        (
            NotReadyPart::Driver,
            None,
            r#"{"kind":"not_ready","missing":"driver"}"#,
        ),
        (
            NotReadyPart::Card,
            Some((2, 1)),
            r#"{"kind":"not_ready","missing":"card","needed":2,"found":1}"#,
        ),
    ];
    for (missing, counts, wire) in rows {
        let refusal = LifecycleRefusal::NotReady {
            missing,
            needed: counts.map(|(needed, _)| needed),
            found: counts.map(|(_, found)| found),
        };
        assert_eq!(serde_json::to_string(&refusal).unwrap(), wire);
        assert_eq!(
            serde_json::from_str::<LifecycleRefusal>(wire).unwrap(),
            refusal
        );
    }
}

/// **`consult_refused` names the further model and carries the decoder's
/// reason.** Perturbation: rename the case or a member and the line differs.
#[test]
fn a_consult_refusal_names_the_further_model_and_its_reason() {
    let refusal = LifecycleRefusal::ConsultRefused {
        name: "second".into(),
        reason: Box::new(LifecycleRefusal::DeviceCannotAdmit),
    };
    let wire =
        r#"{"kind":"consult_refused","name":"second","reason":{"kind":"device_cannot_admit"}}"#;
    assert_eq!(serde_json::to_string(&refusal).unwrap(), wire);
    assert_eq!(
        serde_json::from_str::<LifecycleRefusal>(wire).unwrap(),
        refusal
    );
}
