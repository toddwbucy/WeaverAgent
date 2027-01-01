use super::*;

#[test]
fn world_request_is_a_distinct_lifecycle_refusal_ask_and_never_a_directive() {
    let expected =
        r#"{"seam":"lifecycle","asked":{"ask":"world_request"},"refusal":{"kind":"no_residency"}}"#;
    let record = RefusalRecord::Lifecycle {
        asked: LifecycleAsk::WorldRequest,
        refusal: LifecycleRefusal::NoResidency,
        exchange: None,
    };
    assert_eq!(serde_json::to_string(&record).unwrap(), expected);
    assert_eq!(
        crate::state_flow::decode_strict::<RefusalRecord>(expected).unwrap(),
        record
    );
    for ask in [
        LifecycleAsk::Enter,
        LifecycleAsk::Admit,
        LifecycleAsk::Release,
    ] {
        assert_ne!(
            record,
            RefusalRecord::Lifecycle {
                asked: ask,
                refusal: LifecycleRefusal::NoResidency,
                exchange: None,
            }
        );
    }
    assert!(serde_json::from_str::<LifecycleDirective>(r#"{"kind":"world_request"}"#).is_err());
}

#[test]
fn kind_first_decode_answers_do_not_buffer_or_reparse_the_outer_values() {
    let bodies = [
        ("token", r#"{"token":17,"piece":"\u00e9\n"}"#),
        ("field", r#"{"position":2,"ranked":[],"realized":17}"#),
        ("column", r#"{"position":2,"layers":[[1.0,2.0]]}"#),
        (
            "delta_measured",
            r#"{"resident":2,"prefix_tokens":1,"keep":1,"input_tokens":1,"capacity":99,"scale":0.5}"#,
        ),
        (
            "flushed",
            r#"{"resident_before":7,"resident_after":3,"scale":null}"#,
        ),
        (
            "elided",
            r#"{"resident_before":7,"resident_after":3,"scale":1.0}"#,
        ),
        (
            "context",
            r#"{"scale":0.5,"prefix":[1,2],"placement":["line"]}"#,
        ),
        (
            "scale_opened",
            r#"{"scale":0.0,"prefix":[1],"placement":[]}"#,
        ),
        ("scale_closed", r#"{"scale":0.5}"#),
        (
            "opened",
            r#"{"session":"s","prefix_tokens":2,"capacity":99,"generation_limit":7,"terminal_tokens":1,"request":{ "x":"\u00e9" },"measurement":{ "n":1e0 }}"#,
        ),
        (
            "generated",
            r#"{"emission":"x","finish":"completed","content":[],"request":{ "x":"\u00e9" },"measurement":{ "n":1e0 },"resident":1,"capacity":99,"scale":null}"#,
        ),
        (
            "re_fed",
            r#"{"emission":"x","finish":"completed","content":[],"request":{ "x":"\u00e9" },"measurement":{ "n":1e0 },"resident":1,"capacity":99,"scale":null}"#,
        ),
        (
            "fault",
            r#"{"case":"device_fault_during_generation","account":{ "x":"\u00e9" }}"#,
        ),
    ];
    for (kind, body) in bodies {
        let canonical = format!("{{\"kind\":\"{kind}\",\"body\":{body}}}");
        DECODE_ANSWER_BUFFERED.with(|counts| counts.set((0, 0)));
        let expected: TokenAnswer = serde_json::from_str(&canonical).unwrap();
        assert_eq!(
            DECODE_ANSWER_BUFFERED.with(|counts| counts.get()),
            (0, 0),
            "{kind}"
        );
        let read: TokenAnswer = serde_json::from_reader(canonical.as_bytes()).unwrap();
        assert_eq!(read, expected);
        assert_eq!(
            DECODE_ANSWER_BUFFERED.with(|counts| counts.get()),
            (0, 0),
            "reader {kind}"
        );

        let body_first = format!("{{\"body\":{body},\"kind\":\"{kind}\"}}");
        let actual: TokenAnswer = serde_json::from_str(&body_first).unwrap();
        assert_eq!(actual, expected);
        assert_eq!(
            DECODE_ANSWER_BUFFERED.with(|counts| counts.get()),
            (2, body.len() + kind.len() + 2),
            "actual fallback buffers for {kind}"
        );
        let read: TokenAnswer = serde_json::from_reader(body_first.as_bytes()).unwrap();
        assert_eq!(
            read, expected,
            "reader retains exact raw evidence for {kind}"
        );
        assert_eq!(
            DECODE_ANSWER_BUFFERED.with(|counts| counts.get()),
            (4, 2 * (body.len() + kind.len() + 2)),
            "reader fallback buffers for {kind}"
        );
    }
    DECODE_ANSWER_BUFFERED.with(|counts| counts.set((0, 0)));
    assert_eq!(
        serde_json::from_str::<TokenAnswer>(r#"{"kind":"at_rest"}"#).unwrap(),
        TokenAnswer::AtRest
    );
    assert_eq!(DECODE_ANSWER_BUFFERED.with(|counts| counts.get()), (0, 0));
}

#[test]
fn kind_first_decode_fast_path_retains_closed_envelope_and_typed_body_checks() {
    for invalid in [
        r#"{"kind":"token","kind":"token","body":{"token":1,"piece":"a"}}"#,
        r#"{"kind":"token","body":{"token":1,"piece":"a"},"body":{"token":1,"piece":"a"}}"#,
        r#"{"kind":"token","extra":null,"body":{"token":1,"piece":"a"}}"#,
        r#"{"kind":"token","body":{"token":1,"piece":"a"},"extra":null}"#,
        r#"{"kind":"token"}"#,
        r#"{"kind":"token","body":{"token":4294967296,"piece":"a"}}"#,
        r#"{"kind":"token","body":{"token":1,"piece":"a","extra":null}}"#,
        r#"{"kind":"unknown","body":{}}"#,
        r#"{"kind":null,"body":{}}"#,
        r#"{"body":{"token":1,"piece":"a"}}"#,
        r#"{}"#,
        r#"["token",{"token":1,"piece":"a"}]"#,
    ] {
        assert!(
            serde_json::from_str::<TokenAnswer>(invalid).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn state_fault_cases_keep_component_and_conformance_results_distinct() {
    for (case, spelling) in [
        (FaultCase::StateFlowFailed, "state_flow_failed"),
        (FaultCase::StateTemplateRejected, "state_template_rejected"),
        (FaultCase::StateLost, "state_lost"),
        (FaultCase::StateAnswerPastBound, "state_answer_past_bound"),
    ] {
        let encoded = serde_json::to_value(case).unwrap();
        assert_eq!(encoded, spelling);
        assert_eq!(serde_json::from_value::<FaultCase>(encoded).unwrap(), case);
    }
    assert!(serde_json::from_str::<FaultCase>("\"state_rejected\"").is_err());
}

#[test]
fn input_refusal_keeps_exact_case_attribution_and_flat_seam_shape() {
    use crate::state_flow::InputRefusalCase;

    for (case, spelling) in [
        (InputRefusalCase::NonSte100, "non_ste100"),
        (InputRefusalCase::InvalidInputShape, "invalid_input_shape"),
    ] {
        let refusal = crate::InputRefusal {
            input_id: u64::MAX.into(),
            case,
            detail: "Read \"caf\u{e9}\".\n\\unchanged".into(),
        };
        let record = RefusalRecord::Input(refusal.clone());
        let expected = format!(
            "{{\"seam\":\"input\",\"input_id\":\"18446744073709551615\",\"case\":\"{spelling}\",\"detail\":\"Read \\\"caf\u{e9}\\\".\\n\\\\unchanged\"}}"
        );
        let encoded = serde_json::to_string(&record).unwrap();
        assert_eq!(encoded, expected);
        assert_eq!(
            serde_json::from_str::<RefusalRecord>(&encoded).unwrap(),
            record
        );
        assert_eq!(
            crate::state_flow::decode_strict::<RefusalRecord>(&encoded).unwrap(),
            record
        );
        let body = serde_json::to_string(&refusal).unwrap();
        assert_eq!(
            serde_json::from_str::<InputRefusal>(&body).unwrap(),
            refusal
        );
        assert!(!body.contains("seam"));
    }
}

#[test]
fn input_refusal_rejects_missing_extra_duplicate_and_noncanonical_members() {
    let valid = r#"{"seam":"input","input_id":"1","case":"non_ste100","detail":"Read file."}"#;
    assert!(serde_json::from_str::<RefusalRecord>(valid).is_ok());

    for rejected in [
        valid.replace("\"seam\":\"input\",", ""),
        valid.replace("\"input_id\":\"1\",", ""),
        valid.replace("\"case\":\"non_ste100\",", ""),
        valid.replace(",\"detail\":\"Read file.\"", ""),
        valid.replace("\"input_id\":\"1\"", "\"input_id\":null"),
        valid.replace("\"case\":\"non_ste100\"", "\"case\":null"),
        valid.replace("\"detail\":\"Read file.\"", "\"detail\":null"),
        valid.replace("\"input_id\":\"1\"", "\"input_id\":1"),
        valid.replace("\"input_id\":\"1\"", "\"input_id\":\"01\""),
        valid.replace("\"input_id\":\"1\"", "\"input_id\":\"-1\""),
        valid.replace(
            "\"input_id\":\"1\"",
            "\"input_id\":\"18446744073709551616\"",
        ),
        valid.replace("non_ste100", "component_failed"),
        valid.replace(
            "\"seam\":\"input\"",
            "\"seam\":\"input\",\"seam\":\"input\"",
        ),
        valid.replace(
            "\"input_id\":\"1\"",
            "\"input_id\":\"1\",\"input_id\":\"2\"",
        ),
        valid.replace(
            "\"case\":\"non_ste100\"",
            "\"case\":\"non_ste100\",\"case\":\"invalid_input_shape\"",
        ),
        valid.replace(
            "\"detail\":\"Read file.\"",
            "\"detail\":\"Read file.\",\"detail\":\"other\"",
        ),
        valid.replace("}", ",\"source_id\":null}"),
        valid.replace("}", ",\"refusal\":{}}"),
        r#"{"seam":"input","refusal":{"input_id":"1","case":"non_ste100","detail":"Read file."}}"#
            .into(),
    ] {
        assert!(
            serde_json::from_str::<RefusalRecord>(&rejected).is_err(),
            "accepted {rejected}"
        );
        assert!(crate::state_flow::decode_strict::<RefusalRecord>(&rejected).is_err());
    }
    assert!(
        serde_json::from_str::<InputRefusal>(
            r#"{"input_id":"1","case":"non_ste100","detail":"Read file.","extra":false}"#
        )
        .is_err()
    );
}

#[test]
fn input_refusal_does_not_change_existing_refusal_shapes() {
    let cases = [
        (
            RefusalRecord::Decode {
                asked: TokenAsk::Open,
                refusal: TokenRefusal::NotOpen,
            },
            r#"{"seam":"decode","asked":{"ask":"open"},"refusal":{"kind":"not_open"}}"#,
        ),
        (
            RefusalRecord::Lifecycle {
                asked: LifecycleAsk::Observe,
                refusal: LifecycleRefusal::OutOfOrder,
                exchange: None,
            },
            r#"{"seam":"lifecycle","asked":{"ask":"observe"},"refusal":{"kind":"out_of_order"}}"#,
        ),
        (
            RefusalRecord::Classify {
                refusal: LabelRefusal::NotReady,
            },
            r#"{"seam":"classify","refusal":{"kind":"not_ready"}}"#,
        ),
        (
            RefusalRecord::Consult {
                name: "second".into(),
                asked: TokenAsk::Open,
                refusal: TokenRefusal::NotOpen,
            },
            r#"{"seam":"consult","name":"second","asked":{"ask":"open"},"refusal":{"kind":"not_open"}}"#,
        ),
    ];
    for (record, expected) in cases {
        assert_eq!(serde_json::to_string(&record).unwrap(), expected);
        assert_eq!(
            serde_json::from_str::<RefusalRecord>(expected).unwrap(),
            record
        );
    }
}

#[test]
fn recall_request_refusal_is_exact_closed_and_keeps_independent_identities() {
    use crate::state_flow::{CallId, RecallRequestRefusal, SourceBlockId, StatementRef};
    let refusal = RecallRequestRefusal {
        call_id: CallId {
            run: "original".into(),
            sequence: 17.into(),
            call: 4.into(),
        },
        call_block: 8.into(),
        statement: StatementRef {
            block_id: SourceBlockId {
                run: "checked".into(),
                sequence: 29.into(),
                block: 2.into(),
            },
            binding: 3.into(),
        },
        noun_count: 2.into(),
        has_condition: false,
        detail: RecallRequestRefusal::DETAIL.into(),
    };
    let record = RefusalRecord::RecallRequest(refusal.clone());
    let expected = r#"{"seam":"recall_request","call_id":{"run":"original","sequence":"17","call":"4"},"call_block":"8","statement":{"block_id":{"run":"checked","sequence":"29","block":"2"},"binding":"3"},"noun_count":"2","has_condition":false,"detail":"recall requires exactly one noun and no governing condition"}"#;
    assert_eq!(serde_json::to_string(&record).unwrap(), expected);
    assert_eq!(
        crate::state_flow::decode_strict::<RefusalRecord>(expected).unwrap(),
        record
    );
    for (count, condition) in [(1, true), (2, true), (u64::MAX, false)] {
        let value = RecallRequestRefusal {
            noun_count: count.into(),
            has_condition: condition,
            ..refusal.clone()
        };
        let raw = serde_json::to_string(&RefusalRecord::RecallRequest(value.clone())).unwrap();
        assert_eq!(
            crate::state_flow::decode_strict::<RefusalRecord>(&raw).unwrap(),
            RefusalRecord::RecallRequest(value)
        );
    }
    for field in [
        "call_id",
        "call_block",
        "statement",
        "noun_count",
        "has_condition",
        "detail",
    ] {
        let mut value: serde_json::Value = serde_json::from_str(expected).unwrap();
        value.as_object_mut().unwrap().remove(field);
        assert_refusal_rejected(&value.to_string());
    }
    for path in ["call_id", "statement", "block_id"] {
        let mut value: serde_json::Value = serde_json::from_str(expected).unwrap();
        match path {
            "call_id" => value["call_id"] = serde_json::json!(["original", "17", "4"]),
            "statement" => {
                value["statement"] = serde_json::json!([value["statement"]["block_id"], "3"])
            }
            "block_id" => {
                value["statement"]["block_id"] = serde_json::json!(["checked", "29", "2"])
            }
            _ => unreachable!(),
        }
        assert_refusal_rejected(&value.to_string());
    }
    let positional = serde_json::json!([
        refusal.call_id,
        refusal.call_block,
        refusal.statement,
        refusal.noun_count,
        refusal.has_condition,
        refusal.detail,
    ])
    .to_string();
    assert!(serde_json::from_str::<RecallRequestRefusal>(&positional).is_err());
    assert!(crate::state_flow::decode_strict::<RecallRequestRefusal>(&positional).is_err());
    for (from, to) in [
        ("\"noun_count\":\"2\"", "\"noun_count\":\"0\""),
        ("\"noun_count\":\"2\"", "\"noun_count\":\"1\""),
        ("\"noun_count\":\"2\"", "\"noun_count\":2"),
        ("\"call_block\":\"8\"", "\"call_block\":\"08\""),
        ("\"call\":\"4\"", "\"call\":\"18446744073709551616\""),
        ("\"binding\":\"3\"", "\"binding\":\"-1\""),
        ("\"sequence\":\"17\"", "\"sequence\":\"0\""),
        ("\"sequence\":\"29\"", "\"sequence\":\"0\""),
        ("\"detail\":", "\"subject\":\"guessed\",\"detail\":"),
        ("\"detail\":", "\"detail\":\"duplicate\",\"detail\":"),
        ("\"noun_count\":", "\"noun_count\":\"3\",\"noun_count\":"),
        ("\"call\":", "\"call\":\"3\",\"call\":"),
        ("\"binding\":", "\"binding\":\"2\",\"binding\":"),
        (RecallRequestRefusal::DETAIL, "different detail"),
    ] {
        assert_refusal_rejected(&expected.replace(from, to));
    }
}

#[test]
fn protocol_repair_refusal_keeps_exact_source_case_and_flat_seam_shape() {
    use crate::state_flow::{ProtocolRepairCase, SourceBlockId};

    for (case, spelling) in [
        (ProtocolRepairCase::CorrectionCall, "correction_call"),
        (
            ProtocolRepairCase::MissingToolStatement,
            "missing_tool_statement",
        ),
        (
            ProtocolRepairCase::AmbiguousToolStatement,
            "ambiguous_tool_statement",
        ),
    ] {
        let record = RefusalRecord::ProtocolRepair {
            source_id: SourceBlockId {
                run: "run-7".into(),
                sequence: u64::MAX.into(),
                block: 42.into(),
            },
            case,
            detail: "Read \"caf\u{e9}\".\n\\unchanged".into(),
        };
        let expected = format!(
            "{{\"seam\":\"protocol_repair\",\"source_id\":{{\"run\":\"run-7\",\"sequence\":\"18446744073709551615\",\"block\":\"42\"}},\"case\":\"{spelling}\",\"detail\":\"Read \\\"caf\u{e9}\\\".\\n\\\\unchanged\"}}"
        );
        assert_eq!(serde_json::to_string(&record).unwrap(), expected);
        assert_eq!(
            serde_json::from_str::<RefusalRecord>(&expected).unwrap(),
            record
        );
        assert_eq!(
            crate::state_flow::decode_strict::<RefusalRecord>(&expected).unwrap(),
            record
        );
    }
}

#[test]
fn empty_correction_refusal_keeps_exact_original_source_and_detail() {
    use crate::state_flow::{ProtocolRepairCase, SourceBlockId};
    let record = RefusalRecord::ProtocolRepair {
        source_id: SourceBlockId {
            run: "run-7".into(),
            sequence: 17.into(),
            block: 2.into(),
        },
        case: ProtocolRepairCase::EmptyCorrection,
        detail: ProtocolRepairCase::EMPTY_CORRECTION_DETAIL.into(),
    };
    let expected = r#"{"seam":"protocol_repair","source_id":{"run":"run-7","sequence":"17","block":"2"},"case":"empty_correction","detail":"correction contains no Text block or attempted call"}"#;
    assert_eq!(serde_json::to_string(&record).unwrap(), expected);
    assert_eq!(
        crate::state_flow::decode_strict::<RefusalRecord>(expected).unwrap(),
        record
    );
    for bad in ["unknown_correction", "EmptyCorrection", "non_ste100"] {
        assert_refusal_rejected(&expected.replace("empty_correction", bad));
    }
    for field in ["source_id", "case", "detail"] {
        let mut value: serde_json::Value = serde_json::from_str(expected).unwrap();
        value.as_object_mut().unwrap().remove(field);
        assert_refusal_rejected(&value.to_string());
    }
    assert_refusal_rejected(
        &expected.replace("\"detail\":", "\"detail\":\"duplicate\",\"detail\":"),
    );
    assert_refusal_rejected(&expected.replace(
        "\"sequence\":\"17\"",
        "\"sequence\":\"17\",\"sequence\":\"18\"",
    ));
    assert_refusal_rejected(&expected.replace("\"detail\":", "\"extra\":true,\"detail\":"));
}

#[test]
fn instruction_refusal_keeps_exact_template_case_and_flat_seam_shape() {
    use crate::state_flow::InstructionRefusal;

    for (case, spelling) in [
        (InstructionRefusal::InvalidTemplate, "invalid_template"),
        (InstructionRefusal::InvalidContext, "invalid_context"),
        (InstructionRefusal::StaleSource, "stale_source"),
        (InstructionRefusal::WrongTurn, "wrong_turn"),
    ] {
        let record = RefusalRecord::Instruction {
            template_id: "loop.restatement".into(),
            case,
            detail: "Read \"caf\u{e9}\".\n\\unchanged".into(),
        };
        let expected = format!(
            "{{\"seam\":\"instruction\",\"template_id\":\"loop.restatement\",\"case\":\"{spelling}\",\"detail\":\"Read \\\"caf\u{e9}\\\".\\n\\\\unchanged\"}}"
        );
        assert_eq!(serde_json::to_string(&record).unwrap(), expected);
        assert_eq!(
            serde_json::from_str::<RefusalRecord>(&expected).unwrap(),
            record
        );
        assert_eq!(
            crate::state_flow::decode_strict::<RefusalRecord>(&expected).unwrap(),
            record
        );
    }
}

/// These are exact closed carriers. Removing the strict-key or case checks must
/// admit a foreign refusal family and fail this fixture.
#[test]
fn repair_and_instruction_refusals_reject_missing_null_and_foreign_members() {
    let repair = r#"{"seam":"protocol_repair","source_id":{"run":"run","sequence":"1","block":"0"},"case":"correction_call","detail":"refused"}"#;
    let instruction = r#"{"seam":"instruction","template_id":"loop.restatement","case":"invalid_template","detail":"refused"}"#;
    for (valid, required) in [
        (repair, ["seam", "source_id", "case", "detail"]),
        (instruction, ["seam", "template_id", "case", "detail"]),
    ] {
        let original: serde_json::Value = serde_json::from_str(valid).unwrap();
        assert!(crate::state_flow::decode_strict::<RefusalRecord>(valid).is_ok());
        for field in required {
            let mut missing = original.clone();
            missing.as_object_mut().unwrap().remove(field);
            assert_refusal_rejected(&missing.to_string());
            let mut null = original.clone();
            null[field] = serde_json::Value::Null;
            assert_refusal_rejected(&null.to_string());
        }
        for (field, value) in [
            ("refusal", serde_json::json!({})),
            ("asked", serde_json::json!({"ask":"open"})),
            ("input_id", serde_json::json!("1")),
            ("extra", serde_json::json!(true)),
        ] {
            let mut alien = original.clone();
            alien[field] = value;
            assert_refusal_rejected(&alien.to_string());
        }
        for case in [
            "non_ste100",
            "component_failed",
            "unknown_correction",
            "CorrectionCall",
        ] {
            let mut alien = original.clone();
            alien["case"] = serde_json::json!(case);
            assert_refusal_rejected(&alien.to_string());
        }
    }
    assert_refusal_rejected(&repair.replace("correction_call", "wrong_turn"));
    assert_refusal_rejected(&instruction.replace("invalid_template", "correction_call"));
    assert_refusal_rejected(
        &repair.replace("\"detail\":", "\"template_id\":\"foreign\",\"detail\":"),
    );
    assert_refusal_rejected(&instruction.replace("\"detail\":", "\"source_id\":null,\"detail\":"));
    for bad in ["1", "null", "\"01\"", "\"-1\"", "\"18446744073709551616\""] {
        assert_refusal_rejected(
            &repair.replace("\"sequence\":\"1\"", &format!("\"sequence\":{bad}")),
        );
    }
}

#[test]
fn repair_and_instruction_refusals_reject_duplicate_attribution_and_nested_aliases() {
    for valid in [
        r#"{"seam":"protocol_repair","source_id":{"run":"run","sequence":"1","block":"0"},"case":"correction_call","detail":"refused"}"#,
        r#"{"seam":"instruction","template_id":"loop.restatement","case":"invalid_template","detail":"refused"}"#,
    ] {
        let fields: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(valid).unwrap();
        for (key, value) in fields {
            let duplicated = format!("{},\"{key}\":{value}}}", valid.strip_suffix('}').unwrap());
            assert_refusal_rejected(&duplicated);
        }
    }
    let duplicate_nested = r#"{"seam":"protocol_repair","source_id":{"run":"run","sequence":"1","\u0073equence":"2","block":"0"},"case":"correction_call","detail":"refused"}"#;
    assert_refusal_rejected(duplicate_nested);
}

fn assert_refusal_rejected(json: &str) {
    assert!(
        serde_json::from_str::<RefusalRecord>(json).is_err(),
        "accepted {json}"
    );
    assert!(
        crate::state_flow::decode_strict::<RefusalRecord>(json).is_err(),
        "strict codec accepted {json}"
    );
}

/// **A save point report carries its eight members and no other** (#99,
/// K9): the report admin writes into a root-owned manifest round-trips,
/// and the same report with one field more fails to deserialize.
/// Perturbation: remove `deny_unknown_fields` from `SavePointReport` and
/// the extended report reads.
#[test]
fn a_save_point_report_with_an_extra_field_is_refused() {
    let report = report_holding(HeldPrompt::One(DIGEST.into()));
    let mut value = serde_json::to_value(&report).expect("serializes");
    assert_eq!(
        serde_json::from_value::<SavePointReport>(value.clone()).expect("round-trips"),
        report
    );
    value
        .as_object_mut()
        .expect("an object")
        .insert("extra".into(), serde_json::json!(1));
    assert!(
        serde_json::from_value::<SavePointReport>(value).is_err(),
        "a report with an extra field is refused"
    );
}

/// **A broken pass's fault spells `loop_broken`**, per `weaver-types-Spec`
/// section 4, the spelling every reader of the record matches on.
///
/// Perturbation: rename the variant under a `serde(rename)` of another
/// spelling and both directions fail.
#[test]
fn a_broken_pass_spells_loop_broken() {
    let encoded = serde_json::to_value(FaultCase::LoopBroken).unwrap();
    assert_eq!(encoded, "loop_broken");
    assert_eq!(
        serde_json::from_value::<FaultCase>(encoded).unwrap(),
        FaultCase::LoopBroken
    );
}

/// **A fresh copy that does not start spells `loop_not_started`**, per
/// `weaver-types-Spec` section 4. Perturbation: rename the variant and it fails.
#[test]
fn a_loop_that_did_not_start_spells_loop_not_started() {
    let encoded = serde_json::to_value(FaultCase::LoopNotStarted).unwrap();
    assert_eq!(encoded, "loop_not_started");
}

const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn report_holding(prompt: HeldPrompt) -> SavePointReport {
    SavePointReport {
        idle_since: None,
        save_point: "ab".into(),
        name: "ab.save-point".into(),
        run: RunId("r-0".into()),
        sequence: 5,
        turn: 1,
        event_run: RunId("r-1".into()),
        position: 7,
        prompt,
        entries: None,
        files: None,
    }
}

/// **A report's `entries` is present where the enter named entries and absent
/// otherwise** (`weaver-types-Spec` section 4, the widened seed): a count of
/// zero still crosses, an absent member reads back as `None`, so a
/// prompt-form seed's report keeps its earlier bytes, and a member past the
/// two the struct names is refused.
///
/// Perturbations: drop `skip_serializing_if` from `entries`, and the absent
/// case fails; drop `deny_unknown_fields` from `SeedEntries`, and the last
/// assertion fails.
#[test]
fn a_reports_entries_are_present_with_the_seed_and_absent_without() {
    let absent = serde_json::to_value(report_holding(HeldPrompt::None)).unwrap();
    assert_eq!(absent.get("entries"), None, "no entries, no member");
    assert_eq!(
        serde_json::from_value::<SavePointReport>(absent)
            .unwrap()
            .entries,
        None
    );
    for count in [0, 32] {
        let mut report = report_holding(HeldPrompt::One(DIGEST.into()));
        report.entries = Some(SeedEntries {
            sha256: DIGEST.into(),
            count,
        });
        let value = serde_json::to_value(&report).unwrap();
        assert_eq!(
            value["entries"],
            serde_json::json!({"sha256": DIGEST, "count": count})
        );
        assert_eq!(
            serde_json::from_value::<SavePointReport>(value).unwrap(),
            report
        );
    }
    let mut extra = serde_json::to_value(report_holding(HeldPrompt::None)).unwrap();
    extra["entries"] = serde_json::json!({"sha256": DIGEST, "count": 1, "keys": []});
    assert!(serde_json::from_value::<SavePointReport>(extra).is_err());
}

/// **A report's `prompt` has three states on the wire** (the act's one
/// exception, the planning seat's decision of 2026-12-04): a digest, `null`
/// where the save point holds no prompt, and the member absent where it holds
/// several. Each reads back as written, and a value that is no sha256 is
/// refused.
///
/// Perturbations: serialize `None` by leaving the member out, or read an
/// absent member as `None`; each fails here.
#[test]
fn a_reports_prompt_is_a_digest_null_or_absent() {
    let one = serde_json::to_value(report_holding(HeldPrompt::One(DIGEST.into()))).unwrap();
    assert_eq!(one["prompt"], serde_json::json!(DIGEST));
    let none = serde_json::to_value(report_holding(HeldPrompt::None)).unwrap();
    assert_eq!(none.get("prompt"), Some(&serde_json::Value::Null));
    let several = serde_json::to_value(report_holding(HeldPrompt::Several)).unwrap();
    assert_eq!(several.get("prompt"), None, "several leaves the member out");
    for (value, held) in [
        (one, HeldPrompt::One(DIGEST.into())),
        (none, HeldPrompt::None),
        (several, HeldPrompt::Several),
    ] {
        assert_eq!(
            serde_json::from_value::<SavePointReport>(value)
                .unwrap()
                .prompt,
            held
        );
    }
    for bad in [
        serde_json::json!("ab"),
        serde_json::json!(DIGEST.to_uppercase()),
        serde_json::json!(1),
    ] {
        let mut value = serde_json::to_value(report_holding(HeldPrompt::None)).unwrap();
        value["prompt"] = bad.clone();
        assert!(
            serde_json::from_value::<SavePointReport>(value).is_err(),
            "{bad} is no held prompt"
        );
    }
}

/// **A held prompt is read from the digests of the prefix**: none, one, or
/// several messages.
#[test]
fn a_held_prompt_counts_the_prefix_messages() {
    assert_eq!(HeldPrompt::of(&[]), HeldPrompt::None);
    assert_eq!(
        HeldPrompt::of(&[DIGEST.to_string()]),
        HeldPrompt::One(DIGEST.into())
    );
    assert_eq!(
        HeldPrompt::of(&[DIGEST.to_string(), DIGEST.to_string()]),
        HeldPrompt::Several
    );
}

/// **The prompt act's answers and refusals spell as Weaver Web reads them**
/// (`weaver-types-Spec` section 4, `weaver-admin-operator-contract` section
/// 8.12): each answer tagged by `kind` in snake case, `loadable` as `true` or
/// the reason, `cut` absent where nothing is cut, and each line's `prompt`
/// `null` rather than absent. Each reads back as written.
///
/// Perturbations: skip a line's `prompt` when it is `None`, or write
/// `loadable` as an object; each fails here.
#[test]
fn the_prompt_acts_answers_spell_as_written() {
    let cases: Vec<(LifecycleAnswer, serde_json::Value)> = vec![
        (
            LifecycleAnswer::PromptSeeded {
                sha256: DIGEST.into(),
                bytes: 12,
                save_point: "s.save-point".into(),
            },
            serde_json::json!({"kind": "prompt_seeded", "sha256": DIGEST, "bytes": 12, "save_point": "s.save-point"}),
        ),
        (
            LifecycleAnswer::StateSeeded {
                sha256: DIGEST.into(),
                bytes: 28,
                save_point: "s.save-point".into(),
                entries: vec![
                    SeededEntry {
                        key: "approved-verbs".into(),
                        sha256: DIGEST.into(),
                        bytes: 25,
                    },
                    SeededEntry {
                        key: "rules".into(),
                        sha256: DIGEST.into(),
                        bytes: 25,
                    },
                ],
            },
            serde_json::json!({"kind": "state_seeded", "sha256": DIGEST, "bytes": 28, "save_point": "s.save-point", "entries": [
                {"key": "approved-verbs", "sha256": DIGEST, "bytes": 25},
                {"key": "rules", "sha256": DIGEST, "bytes": 25}
            ]}),
        ),
        (
            LifecycleAnswer::PromptHeld {
                sha256: DIGEST.into(),
                bytes: 12,
                save_point: "s.save-point".into(),
            },
            serde_json::json!({"kind": "prompt_held", "sha256": DIGEST, "bytes": 12, "save_point": "s.save-point"}),
        ),
        (
            LifecycleAnswer::NoPrompt,
            serde_json::json!({"kind": "no_prompt"}),
        ),
        (
            LifecycleAnswer::PromptUnkept {
                sha256: DIGEST.into(),
                save_point: "s.save-point".into(),
            },
            serde_json::json!({"kind": "prompt_unkept", "sha256": DIGEST, "save_point": "s.save-point"}),
        ),
        (
            LifecycleAnswer::PromptUnknown {
                save_point: "s.save-point".into(),
            },
            serde_json::json!({"kind": "prompt_unknown", "save_point": "s.save-point"}),
        ),
        (
            LifecycleAnswer::SavePoints {
                keep: Some(10),
                lines: vec![
                    SavePointLine {
                        marks: Vec::new(),
                        name: "a.save-point".into(),
                        sha256: DIGEST.into(),
                        ordinal: 1,
                        taken: "2026-12-04T16:00:00Z".into(),
                        how: SavePointHow::Published,
                        prompt: None,
                        loadable: Loadable::No {
                            reason: "its file does not stand".into(),
                        },
                    },
                    SavePointLine {
                        marks: vec!["person".into(), "tp-0123456789abcdef".into()],
                        name: "b.save-point".into(),
                        sha256: DIGEST.into(),
                        ordinal: 2,
                        taken: "2026-12-04T16:01:00Z".into(),
                        how: SavePointHow::Named,
                        prompt: Some(DIGEST.into()),
                        loadable: Loadable::Yes,
                    },
                ],
                cut: None,
            },
            serde_json::json!({"kind": "save_points", "keep": 10, "lines": [
                {"name": "a.save-point", "sha256": DIGEST, "ordinal": 1, "taken": "2026-12-04T16:00:00Z",
                 "how": "published", "prompt": null, "loadable": "its file does not stand",
                 "marks": []},
                {"name": "b.save-point", "sha256": DIGEST, "ordinal": 2, "taken": "2026-12-04T16:01:00Z",
                 "how": "named", "prompt": DIGEST, "loadable": true,
                 "marks": ["person", "tp-0123456789abcdef"]}]}),
        ),
        (
            LifecycleAnswer::SavePoints {
                keep: None,
                lines: Vec::new(),
                cut: Some(3),
            },
            serde_json::json!({"kind": "save_points", "lines": [], "cut": 3}),
        ),
        (
            LifecycleAnswer::SavePointsKept {
                keep: 10,
                marks: vec![crate::kept::SavePointMark {
                    save_point: DIGEST.into(),
                    owner: "person".into(),
                }],
            },
            serde_json::json!({"kind": "save_points_kept", "keep": 10,
                "marks": [{"save_point": DIGEST, "owner": "person"}]}),
        ),
        (
            LifecycleAnswer::SavePointNotHere {
                save_point: DIGEST.into(),
            },
            serde_json::json!({"kind": "save_point_not_here", "save_point": DIGEST}),
        ),
    ];
    for (answer, wire) in cases {
        assert_eq!(serde_json::to_value(&answer).unwrap(), wire);
        assert_eq!(
            serde_json::from_value::<LifecycleAnswer>(wire).unwrap(),
            answer
        );
    }
    let refusals: Vec<(LifecycleRefusal, serde_json::Value)> = vec![
        (
            LifecycleRefusal::KeepRefused {
                cause: crate::KeepInput::Input,
            },
            serde_json::json!({"kind": "keep_refused", "cause": "input"}),
        ),
        (
            LifecycleRefusal::KeepRefused {
                cause: crate::KeepInput::Count,
            },
            serde_json::json!({"kind": "keep_refused", "cause": "count"}),
        ),
        (
            LifecycleRefusal::PromptRefused {
                cause: PromptInput::Identity,
            },
            serde_json::json!({"kind": "prompt_refused", "cause": "identity"}),
        ),
        (
            LifecycleRefusal::RestoreUnnamed,
            serde_json::json!({"kind": "restore_unnamed"}),
        ),
    ];
    for (refusal, wire) in refusals {
        assert_eq!(serde_json::to_value(&refusal).unwrap(), wire);
        assert_eq!(
            serde_json::from_value::<LifecycleRefusal>(wire).unwrap(),
            refusal
        );
    }
    assert!(
        serde_json::from_value::<Loadable>(serde_json::json!(false)).is_err(),
        "a save point that is not loadable names why"
    );
    // Perturbation: admit an empty reason, and this parses.
    assert!(
        serde_json::from_value::<Loadable>(serde_json::json!("")).is_err(),
        "and the reason is not empty"
    );
    // **A listing line's `prompt` is required, a sha256 or `null`**.
    // Perturbation: drop the line's `deserialize_with`, and the absent key
    // reads as `None`.
    let line = |prompt: Option<serde_json::Value>| {
        let mut value = serde_json::json!({"name": "n.save-point", "sha256": DIGEST,
            "ordinal": 1, "taken": "2026-12-04T00:00:00Z", "how": "published",
            "loadable": true});
        if let Some(prompt) = prompt {
            value["prompt"] = prompt;
        }
        serde_json::from_value::<SavePointLine>(value)
    };
    assert!(line(Some(serde_json::Value::Null)).is_ok());
    assert!(line(Some(serde_json::json!(DIGEST))).is_ok());
    assert!(line(None).is_err(), "a line without prompt refuses");
    assert!(
        line(Some(serde_json::json!("AB"))).is_err(),
        "a prompt that is no sha256 refuses"
    );
}

/// **A prompt's escaped length is its JSON string form's** (#743,
/// `weaver-admin-operator-contract` section 8.12), the quotes excluded, for
/// every character `serde_json` can render, and the contract's three worked
/// lengths are pinned as written. Perturbation: count a tab as one byte, or a
/// control character as two, and a row disagrees with the rendering.
#[test]
fn a_prompts_escaped_length_is_its_json_string_form() {
    for code in (0u32..=0x10_FFFF).filter(|c| !(0xD800..=0xDFFF).contains(c)) {
        let c = char::from_u32(code).expect("a scalar value");
        let text = c.to_string();
        let rendered = serde_json::to_string(&text).expect("renders").len() - 2;
        assert_eq!(prompt_escaped_length(&text), rendered, "U+{code:04X}");
    }
    let mixed = "a\"b\\c\td\ne\rf\u{7f}g\u{85}h\u{e9}i\u{1F600}j\u{1}k";
    assert_eq!(
        prompt_escaped_length(mixed),
        serde_json::to_string(mixed).unwrap().len() - 2
    );
    // The contract's three worked lengths.
    assert_eq!(prompt_escaped_length("You are a careful assistant."), 28);
    assert_eq!(prompt_escaped_length("Say \"yes\" or \"no\".\n"), 24);
    assert_eq!("caf\u{e9}\tok".len(), 8);
    assert_eq!(prompt_escaped_length("caf\u{e9}\tok"), 9);
    assert_eq!(PROMPT_ESCAPED_BOUND, 32_768);
}

/// **A prompt admits no control character but tab, line feed and carriage
/// return** (#743): the whole of Unicode Cc, U+0000 to U+001F and U+007F to
/// U+009F, is refused apart from those three, and nothing else is.
/// Perturbation: refuse below U+0020 alone, and U+007F and U+0085 pass.
#[test]
fn a_prompt_admits_no_control_character_but_tab_line_feed_and_return() {
    for code in (0u32..=0x10_FFFF).filter(|c| !(0xD800..=0xDFFF).contains(c)) {
        let c = char::from_u32(code).expect("a scalar value");
        let control = code < 0x20 || (0x7F..=0x9F).contains(&code);
        let admitted = !control || matches!(code, 0x09 | 0x0A | 0x0D);
        assert_eq!(prompt_admits(c), admitted, "U+{code:04X}");
    }
}

/// **The scale member is written finite or not at all** (SCL-2): `null`
/// for the declared scale, the f32 itself, `0.0` for a scale asked as `-0`,
/// and a negative finite scale as it is, so a refusal can echo it. An
/// infinity or a NaN is refused before it is written, since `serde_json`
/// would write it as `null`, which asks for the declared scale.
///
/// Perturbation: drop the serializer's finiteness check and the infinite
/// scale writes as `null`.
#[test]
fn a_scale_that_is_not_finite_is_never_written() {
    let flush = |scale| TokenDirective::Flush { keep: 1, scale };
    let text = |scale| serde_json::to_string(&flush(scale));
    assert!(text(None).expect("writes").ends_with(r#""scale":null}"#));
    assert!(
        text(Some(0.5))
            .expect("writes")
            .ends_with(r#""scale":0.5}"#)
    );
    assert!(
        text(Some(-0.0))
            .expect("writes")
            .ends_with(r#""scale":0.0}"#)
    );
    assert!(
        text(Some(-1.5))
            .expect("writes")
            .ends_with(r#""scale":-1.5}"#)
    );
    for scale in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        assert!(text(Some(scale)).is_err(), "{scale} is refused");
    }
}

/// A reader's type for a member whose absence and `null` are two values.
#[derive(Debug, serde::Deserialize)]
struct Keyed {
    #[serde(default, deserialize_with = "absent_or_null")]
    conversation: Option<Option<String>>,
}

/// **`absent_or_null` keeps absent and `null` apart**, per section 4.3:
/// absent reads `None`, `null` reads `Some(None)` and a name reads
/// `Some(Some(name))`, where a plain `Option` reads the first two alike.
///
/// Perturbation: return the plain `Option` (drop the `map(Some)` and the
/// outer layer) and `null` reads as absent.
#[test]
fn absent_or_null_keeps_the_two_apart() {
    let read = |text: &str| serde_json::from_str::<Keyed>(text).unwrap().conversation;
    assert_eq!(read("{}"), None);
    assert_eq!(read(r#"{"conversation":null}"#), Some(None));
    assert_eq!(
        read(r#"{"conversation":"billing"}"#),
        Some(Some("billing".to_string()))
    );
    assert!(serde_json::from_str::<Keyed>(r#"{"conversation":7}"#).is_err());
}

/// **A refused line of the world's is a refusal of its own seam**
/// (`weaver-types-Spec` section 4): the case and the exchange, each case in
/// its own word. A lifecycle refusal that answered a line carries that line's
/// exchange beside what it carried. Perturbation: respell a case, and its row
/// fails.
#[test]
fn a_refused_line_names_its_case_and_its_exchange() {
    let exchange = ExchangeId {
        opener: Opener::Gate,
        ordinal: 5,
    };
    for (case, word) in [
        (WorldRefusal::Unreadable, "unreadable"),
        (WorldRefusal::LoadRefused, "load_refused"),
        (WorldRefusal::NoModel, "no_model"),
        (WorldRefusal::NoLoop, "no_loop"),
        (WorldRefusal::PromptHole, "prompt_hole"),
        (WorldRefusal::OtherRun, "other_run"),
        (WorldRefusal::ReportOtherRun, "report_other_run"),
        (WorldRefusal::ReportUnknown, "report_unknown"),
        (WorldRefusal::More, "more"),
    ] {
        let record = RefusalRecord::World {
            case,
            exchange: exchange.clone(),
        };
        let expected = format!(
            r#"{{"seam":"world","case":"{word}","exchange":{{"opener":"gate","ordinal":5}}}}"#
        );
        assert_eq!(serde_json::to_string(&record).unwrap(), expected);
        assert_eq!(
            serde_json::from_str::<RefusalRecord>(&expected).unwrap(),
            record
        );
    }
    let waiting = RefusalRecord::Lifecycle {
        asked: LifecycleAsk::Leave,
        refusal: LifecycleRefusal::Unloading,
        exchange: Some(exchange),
    };
    assert_eq!(
        serde_json::to_string(&waiting).unwrap(),
        r#"{"seam":"lifecycle","asked":{"ask":"leave"},"refusal":{"kind":"unloading"},"exchange":{"opener":"gate","ordinal":5}}"#
    );
}

/// **The report names the list of the agent's files where the save point
/// does**, and no member where it names none, so such a report keeps its
/// earlier bytes. Perturbation: drop `skip_serializing_if` from `files`, or
/// skip the member whole.
#[test]
fn a_report_names_its_list_of_files_only_where_there_is_one() {
    let mut report = report_holding(HeldPrompt::None);
    let without = serde_json::to_value(&report).expect("serializes");
    assert!(without.get("files").is_none(), "{without}");
    report.files = Some("5".repeat(64));
    let with = serde_json::to_value(&report).expect("serializes");
    assert_eq!(with["files"], "5".repeat(64));
    assert_eq!(
        serde_json::from_value::<SavePointReport>(with).expect("reads back"),
        report
    );
}
