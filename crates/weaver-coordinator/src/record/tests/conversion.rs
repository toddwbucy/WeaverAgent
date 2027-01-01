//! Actual diagnostic submissions, with conversion and writer custody checked separately.
use super::*;
use std::fs::File;
use std::os::unix::fs::FileExt;
use weaver_trace as t;

const RAW: &str = r#"{ "held":"line\n\u00e9", "number":1.00 }"#;
fn raw() -> Box<serde_json::value::RawValue> {
    serde_json::value::RawValue::from_string(RAW.into()).unwrap()
}

struct Diagnostic {
    record: Record,
    sink: File,
}
impl Diagnostic {
    fn new() -> Self {
        let sink = scratch_file("diagnostic-conversion");
        let record = Record::from(
            weaver_diagnostic::Recorder::receive(
                sink.try_clone().unwrap().into(),
                weaver_diagnostic::RunRef("diagnostic-run".into()),
                weaver_diagnostic::SessionRef("diagnostic-session".into()),
            )
            .unwrap(),
        );
        Self { record, sink }
    }
    fn bytes(&self) -> String {
        let mut bytes = vec![0; self.sink.metadata().unwrap().len() as usize];
        self.sink.read_exact_at(&mut bytes, 0).unwrap();
        String::from_utf8(bytes).unwrap()
    }
    fn assert_refused(&mut self, event: Event) {
        let before = self.bytes();
        let refused = self.record.submit(event);
        assert!(
            matches!(refused, Err(RecordFailure::OutsideDiagnosticVocabulary)),
            "{refused:?}"
        );
        assert!(self.record.failed(), "the refusal must remain latched");
        assert_eq!(self.bytes(), before, "conversion refusal wrote to the sink");
    }
    fn assert_writer_sound_without_clearing_the_record_latch(&mut self) {
        assert!(self.record.failed());
        // This is a writer-mechanism probe, not permission to resume a failed
        // run. Record intentionally exposes the sticky latch to its caller.
        // No latch field or arm is changed to make the writer accept the probe.
        let sequence = self
            .record
            .submit(legacy(Kind::Fault, Some(t::Payload::Fault(raw()))))
            .unwrap();
        assert_eq!(
            sequence,
            Sequence(0),
            "a refused conversion consumed a sequence"
        );
        assert!(
            self.record.failed(),
            "a sound write cannot repair the failed run"
        );
        assert_eq!(self.bytes().lines().count(), 1);
    }
}

fn legacy(kind: Kind, payload: Option<t::Payload>) -> Event {
    Event {
        envelope: t::Envelope {
            session: t::SessionRef("source-session".into()),
            run: t::RunRef("source-run".into()),
            turn: Some(t::TurnRef("source-turn".into())),
            sequence: Sequence(71),
            kind,
            subsystem: Subsystem::Coordinator,
            causal_parent: Some(Sequence(17)),
            wall_ms: 12345,
            monotonic_ns: t::MonotonicNs(67890),
        },
        payload,
    }
}
fn compatible() -> Vec<Event> {
    let mut cases = vec![legacy(Kind::TurnStarted, None)];
    macro_rules! case {
        ($kind:ident, $payload:ident, $value:expr) => {{
            cases.push(legacy(Kind::$kind, Some(t::Payload::$payload($value))));
        }};
    }
    case!(
        TurnClosed,
        TurnClosed,
        t::TurnClose::Clean {
            reply: None,
            reply_text: None,
        }
        .into()
    );
    case!(MessageSystem, Message, raw());
    case!(MessageUser, Message, raw());
    case!(MessageAssistant, Message, raw());
    case!(MessageToolResult, Message, raw());
    case!(ModelRequest, ModelRequest, raw());
    case!(
        ModelOutput,
        ModelOutput,
        t::ModelOutput {
            invalid_utf8: Vec::new(),
            emission: "original output\n\u{e9}".into(),
            finish: t::Finish::Length,
            resident: 33,
            capacity: 4096,
        }
    );
    case!(ModelMeasurement, ModelMeasurement, raw());
    case!(
        ModelField,
        ModelField,
        t::ModelField {
            position: 9,
            ranked: vec![t::Candidate {
                token: 42,
                probability: 0.75
            }],
            realized: 0,
        }
    );
    case!(
        Flush,
        Flush,
        t::FlushCounts {
            keep: 7,
            resident_before: 31,
            resident_after: 7,
            scale: None,
        }
    );
    case!(Refusal, Refusal, raw());
    case!(Fault, Fault, raw());
    case!(
        Elision,
        Elision,
        t::ElisionSpan {
            from: 3,
            to: 8,
            resident_before: 31,
            resident_after: 26,
            scale: None,
        }
    );
    case!(ModelUnrecoveredCall, UnrecoveredCall, raw());
    for event in &mut cases {
        if matches!(event.envelope.kind, Kind::Flush | Kind::Elision) {
            event.envelope.turn = None;
        }
    }
    cases
}

#[test]
fn diagnostic_conversion_preserves_every_member_and_canonical_payload() {
    let cases = compatible();
    assert_eq!(cases.len(), 15);
    for event in cases {
        // Conversion preserves input identities/sequence. The real diagnostic
        // writer then binds its own run/session and allocates its own sequence.
        let mut expected = serde_json::to_value(&event).unwrap();
        diagnostic_spelling(&mut expected);
        assert_eq!(
            serde_json::to_value(convert(event.clone()).unwrap()).unwrap(),
            expected
        );
        let mut sink = Diagnostic::new();
        assert_eq!(sink.record.submit(event).unwrap(), Sequence(0));
        assert!(!sink.record.failed());
        expected["session"] = "diagnostic-session".into();
        expected["run"] = "diagnostic-run".into();
        expected["sequence"] = "0".into();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&sink.bytes()).unwrap(),
            expected
        );
    }
}

/// The diagnostic record's own spellings of the two payloads version 2 of
/// the loop seam widened on the serving record: a clean close without its
/// `reply`, and a flush without its `keep`.
fn diagnostic_spelling(event: &mut serde_json::Value) {
    match event["kind"].as_str() {
        Some("turn.closed") if event["payload"]["close"] == "clean" => {
            event["payload"].as_object_mut().unwrap().remove("reply");
        }
        Some("flush") => {
            let payload = event["payload"].as_object_mut().unwrap();
            payload.remove("keep");
            payload.remove("scale");
        }
        Some("elision") => {
            event["payload"].as_object_mut().unwrap().remove("scale");
        }
        _ => {}
    }
}

/// **The diagnostic record keeps its own shapes**, per `weaver-diagnostic-Spec`
/// section 3.2, which version 2 of the loop seam does not move: a
/// `turn.started` carrying its request crosses payload-free, a clean close
/// naming a reply crosses as `{"close":"clean"}`, a flush crosses without its
/// `keep`, and a `loop.ask` is outside the vocabulary, as is a `state.write`
/// (version 3: a diagnostic run composes no loop).
///
/// Perturbations: let `convert` splice the structured payloads as they stand
/// and the three spellings fail; drop `Kind::LoopAsk` or `Kind::StateWrite`
/// from its refused arm and the build fails on the non-exhaustive match.
#[test]
fn diagnostic_record_keeps_its_shapes_under_loop_v2() {
    let mut fixture = Diagnostic::new();
    let started = legacy(
        Kind::TurnStarted,
        Some(t::Payload::TurnStarted(t::TurnStarted {
            request: "the request".into(),
            source: None,
            loop_name: None,
            conversation: None,
            person: None,
            exchange: None,
        })),
    );
    let closed = legacy(
        Kind::TurnClosed,
        Some(t::Payload::TurnClosed(
            t::TurnClose::Clean {
                reply: Some(t::Reply::Decode(1)),
                reply_text: None,
            }
            .into(),
        )),
    );
    let mut flushed = legacy(
        Kind::Flush,
        Some(t::Payload::Flush(t::FlushCounts {
            keep: 7,
            resident_before: 31,
            resident_after: 7,
            scale: None,
        })),
    );
    flushed.envelope.turn = None;
    for event in [started, closed, flushed] {
        fixture.record.submit(event).unwrap();
    }
    let lines: Vec<serde_json::Value> = fixture
        .bytes()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].get("payload").is_none(), "{}", lines[0]);
    assert_eq!(lines[1]["payload"], serde_json::json!({"close": "clean"}));
    assert_eq!(
        lines[2]["payload"],
        serde_json::json!({"resident_before": 31, "resident_after": 7})
    );
    assert!(!fixture.record.failed());

    let asked = legacy(
        Kind::LoopAsk,
        Some(t::Payload::LoopAsk(t::LoopAsk {
            ask: "seated".into(),
            tag: 0,
            arguments: Some(serde_json::value::RawValue::from_string("{}".into()).unwrap()),
            arguments_sha256: None,
            arguments_bytes: None,
            value: Some(serde_json::value::RawValue::from_string("true".into()).unwrap()),
            value_sha256: None,
            value_bytes: None,
            written: None,
            translate_ns: None,
            script_ns: None,
            origin: None,
        })),
    );
    assert!(matches!(
        convert(asked),
        Err(RecordFailure::OutsideDiagnosticVocabulary)
    ));

    let written = legacy(
        Kind::StateWrite,
        Some(t::Payload::StateWrite(t::StateWrite {
            key: "k".into(),
            value: serde_json::value::RawValue::from_string("1".into()).unwrap(),
            origin: None,
            derived_from: Vec::new(),
        })),
    );
    assert!(matches!(
        convert(written),
        Err(RecordFailure::OutsideDiagnosticVocabulary)
    ));
}

#[test]
fn diagnostic_mapping_keeps_the_envelope_and_the_raw_spelling() {
    let mut fixture = Diagnostic::new();
    let mut event = legacy(Kind::MessageUser, Some(t::Payload::Message(raw())));
    fixture.record.submit(event.clone()).unwrap();
    assert_eq!(
        fixture.bytes(),
        concat!(
            "{\"session\":\"diagnostic-session\",\"run\":\"diagnostic-run\",\"turn\":\"source-turn\",",
            "\"sequence\":\"0\",\"kind\":\"message.user\",\"subsystem\":\"coordinator\",",
            "\"causal_parent\":\"17\",\"wall_ms\":12345,\"monotonic_ns\":\"67890\",",
            "\"payload\":{ \"held\":\"line\\n\\u00e9\", \"number\":1.00 }}\n"
        )
    );
    event.envelope.causal_parent = None;
    event.envelope.turn = None;
    event.envelope.kind = Kind::MessageSystem;
    fixture.record.submit(event).unwrap();
    let lines = fixture.bytes();
    let line: serde_json::Value = serde_json::from_str(lines.lines().nth(1).unwrap()).unwrap();
    assert!(line.get("causal_parent").is_none());
    assert!(line.get("turn").is_none());
    assert_eq!(line["sequence"], "1");
    assert!(lines.lines().nth(1).unwrap().contains(RAW));
}

#[test]
fn diagnostic_legacy_recall_keeps_its_own_payload_and_spelling() {
    let mut fixture = Diagnostic::new();
    let mut event = legacy(
        Kind::Recall,
        Some(t::Payload::Recall(t::RecallAccount {
            ask: t::RecallAsk {
                verb: t::RecallVerb::Replay,
                last_turns: Some(3),
            },
            returned: vec![t::RecalledIdentity {
                run: "held-run".into(),
                turn: Some("held-turn".into()),
                sequence: "19".into(),
                kind: "message.user".into(),
            }],
            count: Some(1),
            seated: None,
            omitted: None,
        })),
    );
    event.envelope.turn = None;
    let expected = serde_json::to_string(event.payload.as_ref().unwrap()).unwrap();
    fixture.record.submit(event).unwrap();
    assert!(fixture.bytes().contains(&expected));
    assert!(
        fixture
            .bytes()
            .contains(r#""ask":{"verb":"replay","last_turns":3}"#)
    );
    assert!(!fixture.record.failed());
}

/// Conversion's own judgment of a payload, apart from the diagnostic writer's,
/// which would mask it.
fn mismatch<T: std::fmt::Debug>(result: Result<T, RecordFailure>) {
    assert!(
        matches!(
            result,
            Err(RecordFailure::Diagnostic(
                weaver_diagnostic::Failure::SubmitRefused {
                    refusal: weaver_diagnostic::SubmitRefusal::PayloadKindMismatch
                }
            ))
        ),
        "{result:?}"
    );
}

#[test]
fn diagnostic_rejects_a_mismatched_payload_before_writing() {
    for mut event in compatible() {
        event.payload = Some(t::Payload::Deferred(raw()));
        mismatch(convert(event.clone()));
        let mut fixture = Diagnostic::new();
        mismatch(fixture.record.submit(event));
        assert!(fixture.record.failed());
        assert!(fixture.bytes().is_empty());
        fixture.assert_writer_sound_without_clearing_the_record_latch();
    }
}

#[test]
fn diagnostic_turn_started_rejects_a_licensed_other_payload_before_the_writer() {
    let mut event = legacy(Kind::Fault, Some(t::Payload::Fault(raw())));
    assert!(convert(event.clone()).is_ok());
    event.envelope.kind = Kind::TurnStarted;
    mismatch(convert(event.clone()));
    let mut fixture = Diagnostic::new();
    mismatch(fixture.record.submit(event.clone()));
    assert!(fixture.record.failed());
    assert!(fixture.bytes().is_empty());

    // A mechanism probe keeps the failed-run latch. Correcting only the
    // payload admits the same bracket without a sequence gap.
    event.payload = None;
    assert_eq!(fixture.record.submit(event).unwrap(), Sequence(0));
    assert!(fixture.record.failed());
    let bytes = fixture.bytes();
    assert_eq!(bytes.lines().count(), 1);
    let written: serde_json::Value = serde_json::from_str(&bytes).unwrap();
    assert_eq!(written["kind"], "turn.started");
    assert_eq!(written["sequence"], "0");
    assert!(written.get("payload").is_none());
}

#[test]
fn diagnostic_payload_required_refuses_before_the_writer() {
    let mut checked = 0;
    for mut event in compatible() {
        if event.envelope.kind == Kind::TurnStarted {
            continue;
        }
        event.payload = None;
        let missing_payload = |result| match result {
            Err(RecordFailure::Diagnostic(weaver_diagnostic::Failure::SubmitRefused {
                refusal: weaver_diagnostic::SubmitRefusal::RequiredFieldAbsent { field },
            })) => assert_eq!(field.0, "payload"),
            other => panic!("missing payload was not refused: {other:?}"),
        };
        // This assertion pins conversion's own boundary, even though the
        // diagnostic writer independently refuses a missing required payload.
        missing_payload(convert(event.clone()).map(|_| ()));
        let mut fixture = Diagnostic::new();
        missing_payload(fixture.record.submit(event).map(|_| ()));
        assert!(fixture.record.failed());
        assert!(fixture.bytes().is_empty());
        fixture.assert_writer_sound_without_clearing_the_record_latch();
        checked += 1;
    }
    assert_eq!(checked, 14);
}

#[test]
fn diagnostic_writer_replaces_converted_source_identity_and_sequence_on_each_submit() {
    let mut fixture = Diagnostic::new();
    for (written, source) in [71, 5].into_iter().enumerate() {
        let mut event = legacy(Kind::Fault, Some(t::Payload::Fault(raw())));
        event.envelope.sequence = Sequence(source);
        let converted = convert(event.clone()).unwrap();
        assert_eq!(converted.envelope.session.0, "source-session");
        assert_eq!(converted.envelope.run.0, "source-run");
        assert_eq!(converted.envelope.sequence.0, source);
        assert_eq!(converted.envelope.causal_parent.unwrap().0, 17);
        assert_eq!(
            fixture.record.submit(event).unwrap(),
            Sequence(written as u64)
        );
    }
    let bytes = fixture.bytes();
    let events: Vec<serde_json::Value> = bytes
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(events.len(), 2);
    for (written, event) in events.iter().enumerate() {
        assert_eq!(event["session"], "diagnostic-session");
        assert_eq!(event["run"], "diagnostic-run");
        assert_eq!(event["sequence"], written.to_string());
        assert_eq!(event["causal_parent"], "17");
        assert_eq!(event["turn"], "source-turn");
        assert_eq!(event["wall_ms"], 12345);
        assert_eq!(event["monotonic_ns"], "67890");
    }
    assert!(!fixture.record.failed());
}

/// **Every kind outside the diagnostic vocabulary refuses before the writer**,
/// whatever its payload: a payload that a shared kind would carry does not
/// carry it across.
///
/// Perturbation: map one of these kinds in `convert`, and its case crosses or
/// refuses for another reason.
#[test]
fn diagnostic_rejects_every_kind_outside_its_vocabulary_before_a_splice() {
    let outside = [
        Kind::Load,
        Kind::Unload,
        Kind::SessionClosed,
        Kind::ToolCallStarted,
        Kind::ToolCallCompleted,
        Kind::ClassifyRequest,
        Kind::ClassifyOutput,
        Kind::MessageRestored,
        Kind::Score,
        Kind::SavePoint,
        Kind::LoopAsk,
        Kind::StateWrite,
        Kind::AdminAct,
        Kind::ModelContext,
        Kind::TurnPath,
        Kind::Match,
        Kind::StateClear,
        Kind::StateAppend,
        Kind::ConversationSet,
        Kind::StateFiltered,
        Kind::StateChange,
        Kind::StateRemove,
        Kind::ReplyEnded,
        Kind::ReplayFed,
        Kind::ReplayChanged,
        Kind::ToolFiles,
        Kind::ConsultRequest,
        Kind::ConsultOutput,
    ];
    // The recall crosses too, and its own case stands above.
    assert_eq!(outside.len() + compatible().len() + 1, 44);
    for kind in outside {
        let mut fixture = Diagnostic::new();
        fixture.assert_refused(legacy(kind, Some(t::Payload::Message(raw()))));
        fixture.assert_writer_sound_without_clearing_the_record_latch();
    }
}

#[test]
fn diagnostic_conversion_keeps_supported_subsystems_and_refuses_foreign_ones() {
    for subsystem in [
        Subsystem::Coordinator,
        Subsystem::Spu,
        Subsystem::SpuDecoder,
    ] {
        let mut fixture = Diagnostic::new();
        let mut event = legacy(Kind::Fault, Some(t::Payload::Fault(raw())));
        event.envelope.subsystem = subsystem;
        fixture.record.submit(event).unwrap();
        let line: serde_json::Value = serde_json::from_str(&fixture.bytes()).unwrap();
        assert_eq!(line["subsystem"], serde_json::to_value(subsystem).unwrap());
    }
    let mut fixture = Diagnostic::new();
    let mut event = legacy(Kind::Fault, Some(t::Payload::Fault(raw())));
    event.envelope.subsystem = Subsystem::Gate;
    fixture.assert_refused(event);
    fixture.assert_writer_sound_without_clearing_the_record_latch();
}

#[test]
fn the_diagnostic_door_cannot_submit_to_the_serving_arm() {
    let mut record = Record::from(
        t::Recorder::receive(
            scratch_sink("new-diagnostic-door"),
            t::RunRef("r-1".into()),
            t::SessionRef("s-1".into()),
            t::TurnlessWrites::Refused,
        )
        .unwrap(),
    );
    let event = legacy(Kind::Fault, Some(t::Payload::Fault(raw())));
    let refused = record.submit_diagnostic(convert(event).unwrap());
    assert!(matches!(
        refused,
        Err(RecordFailure::DiagnosticDoorOnServingRecord)
    ));
    assert!(record.failed());
    assert_eq!(record.structure().unwrap().by_kind(Kind::Fault).count(), 0);
    // The serving path still uses its own recorder, the run's failed latch
    // retained.
    assert_eq!(fault(&author(), &mut record).unwrap(), Sequence(0));
    record.drain().unwrap();
    assert_eq!(record.structure().unwrap().by_kind(Kind::Fault).count(), 1);
    assert!(record.failed());
}

/// **A cut crosses into the diagnostic record in its own shape, the scale
/// dropped** until `weaver-diagnostic-Spec` section 3.2 names one (SCL-4):
/// an adapted load's cut answers the declared number, and the interim
/// replay's record takes it as it takes a base-only load's.
///
/// Perturbation: let the converter refuse a cut whose scale is a number,
/// or splice the legacy payload whole, and this fails.
#[test]
fn an_adapted_loads_cut_crosses_without_its_scale() {
    let flush = legacy(
        Kind::Flush,
        Some(t::Payload::Flush(t::FlushCounts {
            keep: 0,
            resident_before: 9,
            resident_after: 3,
            scale: Some(1.0),
        })),
    );
    let crossed = serde_json::to_value(convert(flush).expect("the flush crosses")).unwrap();
    assert_eq!(
        crossed["payload"],
        serde_json::json!({"resident_before": 9, "resident_after": 3})
    );
    let elision = legacy(
        Kind::Elision,
        Some(t::Payload::Elision(t::ElisionSpan {
            from: 1,
            to: 2,
            resident_before: 9,
            resident_after: 8,
            scale: Some(0.5),
        })),
    );
    let crossed = serde_json::to_value(convert(elision).expect("the elision crosses")).unwrap();
    assert_eq!(
        crossed["payload"],
        serde_json::json!({"from": 1, "to": 2, "resident_before": 9, "resident_after": 8})
    );
}
