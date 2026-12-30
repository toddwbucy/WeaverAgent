use super::*;

// Synthetic parser inputs, not production measurement or model qualification.
const COMMON: &str = r#"
session = "session-a"
tool-set = ["sh"]
binding-kind = "serving"
spu-instruction.decoder.residual-readout-election = true
spu-instruction.decoder.field-election.depth = 8
spu-instruction.decoder.surprisal-election = true
spu-instruction.decoder.refeed-permission = false
spu-instruction.decoder.column-permission = false
spu-instruction.decoder.tunable-values = { temperature = 0.5, top-k = 20.0 }
spu-instruction.decoder.model-binding.artifact = "decoder-fixture"
spu-instruction.decoder.model-binding.devices = [1, 0]
spu-instruction.decoder.model-binding.sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
spu-instruction.decoder.model-binding.file-type = "bf16"
spu-instruction.classify.model-binding.artifact = "label-fixture"
spu-instruction.classify.model-binding.devices = [2]
gate-instruction.access-rule.allowed-uids = [1000]
gate-instruction.access-rule.allowed-gids = [1001]
gate-instruction.access-rule.denied-uids = [1701]
state-store.engine = "sqlite"
lifecycle.drain-bound = 5
lifecycle.wind-down-bound = 6
"#;

const STATE: &str = r#"
state-management.flow.version = 1
state-management.flow.partition = [{ id = "user", kind = "message.user", channels = ["input"], origins = ["operator", "external"], blocks = ["content.text[*]"] }]
state-management.flow.gate-wait.elapsed-ns = "11"
state-management.flow.gate-wait.measurement-ref = "fixture-gate"
state-management.flow.cut-wait.elapsed-ns = "12"
state-management.flow.cut-wait.measurement-ref = "fixture-cut"
state-management.flow.observation-interval.elapsed-ns = "13"
state-management.flow.observation-interval.measurement-ref = "fixture-cadence"
state-management.flow.backlog.max-pending-blocks = "14"
state-management.flow.backlog.max-pending-bytes = "15"
state-management.flow.backlog.lag-alarm-turns = "16"
state-management.flow.backlog.measurement-ref = "fixture-backlog"
state-management.flow.scheme.scheme-id = "ste100:@A@"
state-management.flow.scheme.artifact-sha256 = "@A@"
state-management.flow.scheme.verbs = ["read", "hold"]
state-management.start.dump-sha256 = "@B@"
state-management.persistence.save-wait.elapsed-ns = "17"
state-management.persistence.save-wait.measurement-ref = "fixture-save"
state-management.persistence.snapshot-wait.elapsed-ns = "120000000000"
state-management.persistence.snapshot-wait.measurement-ref = "initial-merged-120s"
state-management.reads.max-result-bytes = "18"
state-management.reads.measurement-ref = "fixture-read"
state-management.ste100.model-binding.artifact = "/synthetic/ste100-manifest.json"
state-management.ste100.model-binding.devices = [3, 4]
state-management.ste100.model-artifact-sha256 = "@C@"
state-management.ste100.instances = 2
state-management.ste100.max-wire-bytes = "19"
state-management.ste100.measurement-ref = "fixture-ste100"
state-management.ste100.repair-cap.attempts = 3
state-management.ste100.repair-cap.measurement-ref = "fixture-repair"
state-management.ste100.decision-wait.elapsed-ns = "20"
state-management.ste100.decision-wait.measurement-ref = "fixture-decision"
state-management.tools.sh.clock-ms = 60000
state-management.tools.sh.measurement-ref = "fixture-shell"
state-management.placement.c-head = 21
state-management.placement.c-tail = 22
state-management.placement.measurement-ref = "fixture-placement"
"#;

fn full() -> String {
    format!("{COMMON}{STATE}")
        .replace("@A@", &"a".repeat(64))
        .replace("@B@", &"b".repeat(64))
        .replace("@C@", &"c".repeat(64))
}

fn without(source: &str, key: &str) -> String {
    let prefix = format!("{key} =");
    assert!(
        source.lines().any(|line| line.starts_with(&prefix)),
        "{key}"
    );
    source
        .lines()
        .filter(|line| !line.starts_with(&prefix))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn replace(source: &str, key: &str, value: &str) -> String {
    let prefix = format!("{key} =");
    assert!(
        source.lines().any(|line| line.starts_with(&prefix)),
        "{key}"
    );
    source
        .lines()
        .map(|line| {
            if line.starts_with(&prefix) {
                format!("{key} = {value}")
            } else {
                line.into()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn assert_bad(source: &str, field: &str) {
    let error = parse_serving_draft(source).expect_err(field);
    assert_eq!(error.kind, ConfigErrorKind::BadValue, "{field}: {error}");
    assert_eq!(error.field, Some(FieldName(field.into())));
}

fn without_classifier() -> String {
    full()
        .lines()
        .filter(|line| {
            !line.starts_with("state-management.ste100.")
                && !line.starts_with("state-management.tools.sh.")
        })
        .collect::<Vec<_>>()
        .join("\n")
        .replace("tool-set = [\"sh\"]", "tool-set = []")
        + "\nstate-management.tools = {}\n"
}

#[test]
fn absent_classifier_survives_draft_binding_and_wire_round_trip() {
    let source = without_classifier();
    let bound = parse_serving_declaration(&source).unwrap();
    let draft =
        parse_serving_draft(&without(&source, "state-management.start.dump-sha256")).unwrap();
    assert_eq!(
        draft.bind_start(Digest::new("b".repeat(64)).unwrap()),
        bound
    );
    let state = bound.state_management();
    state.validate(&[]).unwrap();
    let wire = serde_json::to_value(state).unwrap();
    assert!(wire.get("ste100").is_none());
    let decoded: StateManagementConfig = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(&decoded, state);
    let mut explicit_null = wire;
    explicit_null["ste100"] = serde_json::Value::Null;
    assert!(serde_json::from_value::<StateManagementConfig>(explicit_null).is_err());
}

/// **A tool needs no classifier** (the operator's ruling of 2026-12-20): the
/// shell, or a shell-con tool, elected with its policy and no
/// `[state-management.ste100]` validates, and the policy is still judged.
///
/// Perturbation: restore "tools require an elected STE100 classifier" in
/// `StateManagementConfig::validate` and the first case refuses.
#[test]
fn a_tool_needs_no_classifier() {
    let bound = parse_serving_declaration(&without_classifier()).unwrap();
    let policy = |clock_ms| {
        Some(crate::state_flow::ToolPolicy {
            clock_ms,
            measurement_ref: "fixture".into(),
        })
    };
    let mut state = bound.state_management().clone();
    assert!(state.ste100.is_none());
    state.tools.sh = policy(1);
    state.validate(&["sh".into()]).unwrap();
    let mut state = bound.state_management().clone();
    state.tools.run_python = policy(240_000);
    state.tools.write_file = policy(1);
    state
        .validate(&["run_python".into(), "write_file".into()])
        .unwrap();
    state.tools.write_file = policy(0);
    assert!(
        state
            .validate(&["run_python".into(), "write_file".into()])
            .is_err(),
        "the policy is still judged"
    );
}

#[test]
fn an_elected_classifier_cannot_be_empty_partial_or_the_wrong_shape() {
    let source = without_classifier();
    for value in ["{}", "{ instances = 1 }"] {
        let error = parse_serving_draft(&format!("{source}\nstate-management.ste100 = {value}\n"))
            .unwrap_err();
        assert_eq!(error.kind, ConfigErrorKind::MissingField);
        assert_eq!(
            error.field,
            Some(FieldName("state-management.ste100.model-binding".into()))
        );
    }
    for value in ["1", "[]", "\"\""] {
        assert_bad(
            &format!("{source}\nstate-management.ste100 = {value}\n"),
            "state-management.ste100",
        );
    }
}

#[test]
fn complete_serving_grammar_retains_every_common_and_new_setting() {
    let parsed = parse_serving_declaration(&full()).unwrap();
    assert_eq!(parsed.agent(), &super::super::parse(COMMON).unwrap());
    let state = parsed.state_management();
    assert_eq!(state.flow.version, 1);
    assert_eq!(state.flow.partition[0].origins, ["operator", "external"]);
    assert_eq!(state.flow.gate_wait.elapsed_ns.0, 11);
    assert_eq!(state.flow.cut_wait.elapsed_ns.0, 12);
    assert_eq!(state.flow.observation_interval.elapsed_ns.0, 13);
    assert_eq!(state.flow.backlog.max_pending_blocks.0, 14);
    assert_eq!(state.flow.backlog.max_pending_bytes.0, 15);
    assert_eq!(state.flow.backlog.lag_alarm_turns.0, 16);
    assert_eq!(state.flow.scheme.verbs, ["read", "hold"]);
    assert_eq!(state.start.dump_sha256.as_str(), "b".repeat(64));
    assert_eq!(state.persistence.save_wait.elapsed_ns.0, 17);
    assert_eq!(
        state.persistence.snapshot_wait.elapsed_ns.0,
        120_000_000_000
    );
    assert_eq!(state.reads.max_result_bytes.0, 18);
    let instruction = state.ste100.as_ref().unwrap();
    assert_eq!(instruction.model_binding.devices[0].0, 3);
    assert_eq!(instruction.instances, 2);
    assert_eq!(instruction.max_wire_bytes.0, 19);
    assert_eq!(instruction.repair_cap.attempts, 3);
    assert_eq!(instruction.decision_wait.elapsed_ns.0, 20);
    assert_eq!(state.tools.sh.as_ref().unwrap().clock_ms, 60_000);
    assert_eq!(state.placement.c_head, 21);
    assert_eq!(state.placement.c_tail, 22);
    state.validate(&["sh".into()]).unwrap();
}

#[test]
fn draft_start_hash_absence_and_binding_preserve_operational_settings() {
    let source = without(&full(), "state-management.start.dump-sha256");
    let expected = parse_serving_declaration(&full()).unwrap();
    for source in [
        source.clone(),
        format!("{source}\n[state-management.start]\n"),
    ] {
        let draft = parse_serving_draft(&source).unwrap();
        assert!(draft.state_management().start.is_none());
        let error = parse_serving_declaration(&source).unwrap_err();
        assert_eq!(error.kind, ConfigErrorKind::MissingField);
        assert_eq!(
            error.field,
            Some(FieldName("state-management.start.dump-sha256".into()))
        );
        assert_eq!(
            draft.bind_start(Digest::new("b".repeat(64)).unwrap()),
            expected
        );
    }
    let changed = expected.with_start(Digest::new("d".repeat(64)).unwrap());
    let draft = parse_serving_draft(&full()).unwrap();
    assert_eq!(
        changed,
        draft.bind_start(Digest::new("d".repeat(64)).unwrap())
    );
    assert_eq!(changed.agent(), expected.agent());
    assert_eq!(
        expected.state_management().start.dump_sha256.as_str(),
        "b".repeat(64)
    );
    assert_eq!(
        changed.with_start(Digest::new("b".repeat(64)).unwrap()),
        expected
    );
    for invalid in ["\"\"", "\"abc\"", "0", "true", "[]", "{}"] {
        assert_bad(
            &replace(&full(), "state-management.start.dump-sha256", invalid),
            "state-management.start.dump-sha256",
        );
    }
}

#[test]
fn every_required_state_field_refuses_absence_even_in_authoring_mode() {
    for line in STATE.lines().filter(|line| !line.trim().is_empty()) {
        let key = line.split(" = ").next().unwrap();
        if key == "state-management.start.dump-sha256" {
            continue;
        }
        let error = parse_serving_draft(&without(&full(), key)).expect_err(key);
        assert_eq!(error.kind, ConfigErrorKind::MissingField, "{key}: {error}");
        assert!(error.field.is_some(), "{key}");
    }
    let error = parse_serving_draft(COMMON).unwrap_err();
    assert_eq!(error.field, Some(FieldName("state-management".into())));
}

#[test]
fn decimal_bounds_native_values_and_model_bindings_are_attributed() {
    for (key, value) in [
        ("state-management.flow.version", "2"),
        ("state-management.flow.gate-wait.elapsed-ns", "\"0\""),
        ("state-management.flow.gate-wait.elapsed-ns", "11"),
        ("state-management.flow.gate-wait.elapsed-ns", "\"01\""),
        ("state-management.flow.gate-wait.elapsed-ns", "\"+1\""),
        ("state-management.flow.gate-wait.elapsed-ns", r#""\u0661""#),
        ("state-management.flow.gate-wait.measurement-ref", "\"\""),
        (
            "state-management.flow.observation-interval.elapsed-ns",
            "\"0\"",
        ),
        ("state-management.flow.backlog.max-pending-blocks", "\"0\""),
        (
            "state-management.flow.backlog.max-pending-bytes",
            "\"18446744073709551616\"",
        ),
        ("state-management.flow.backlog.lag-alarm-turns", "\"0\""),
        (
            "state-management.flow.scheme.scheme-id",
            "\"another-scheme\"",
        ),
        ("state-management.flow.scheme.artifact-sha256", "\"BAD\""),
        ("state-management.flow.scheme.verbs", "[\"read\", \"read\"]"),
        (
            "state-management.persistence.snapshot-wait.elapsed-ns",
            "\"0\"",
        ),
        ("state-management.reads.max-result-bytes", "\"0\""),
        ("state-management.ste100.instances", "0"),
        ("state-management.ste100.max-wire-bytes", "\"0\""),
        ("state-management.ste100.model-binding.artifact", "\"\""),
        ("state-management.ste100.model-binding.devices", "[]"),
        ("state-management.ste100.model-binding.devices", "[0, 0]"),
        ("state-management.ste100.repair-cap.attempts", "0"),
        ("state-management.ste100.decision-wait.elapsed-ns", "\"0\""),
        ("state-management.tools.sh.clock-ms", "0"),
        ("state-management.tools.sh.clock-ms", "60001"),
        ("state-management.placement.c-head", "0"),
        ("state-management.placement.c-tail", "-1"),
    ] {
        assert_bad(&replace(&full(), key, value), key);
    }
    let maximum = replace(
        &full(),
        "state-management.flow.gate-wait.elapsed-ns",
        "\"18446744073709551615\"",
    );
    assert_eq!(
        parse_serving_draft(&maximum)
            .unwrap()
            .state_management()
            .flow
            .gate_wait
            .elapsed_ns
            .0,
        u64::MAX
    );
}

#[test]
fn ste100_manifest_locator_has_exact_field_attribution_and_preserves_legacy_bindings() {
    let key = "state-management.ste100.model-binding.artifact";
    for locator in [
        "",
        "checker.json",
        "./checker.json",
        "../checker.json",
        "~/checker.json",
        " /models/checker.json",
        "C:\\models\\checker.json",
        "/models/checker\0.json",
        "/",
        "/models/",
        "/models/.",
        "/models/x/..",
    ] {
        // JSON string escaping is also valid for these TOML basic strings.
        let value = serde_json::to_string(locator).unwrap();
        let source = replace(&full(), key, &value);
        assert_bad(&source, key);
        let error = parse_serving_declaration(&source).unwrap_err();
        assert_eq!(error.kind, ConfigErrorKind::BadValue, "{locator:?}");
        assert_eq!(error.field, Some(FieldName(key.into())), "{locator:?}");
    }
    for locator in [
        "/models/checker",
        "/models/checker-manifest.json",
        "/models/linked-parent/../checker.json",
        "/models/./checker.json",
        "/models//checker.json",
        "/models/a manifest.json",
    ] {
        let value = serde_json::to_string(locator).unwrap();
        let source = replace(&full(), key, &value);
        let parsed = parse_serving_declaration(&source).unwrap();
        assert_eq!(
            parsed
                .state_management()
                .ste100
                .as_ref()
                .unwrap()
                .model_binding
                .artifact
                .0,
            locator
        );
        // The exact legacy parser result retains its relative decoder and label
        // bindings; the new requirement belongs only to the STE100 instruction.
        assert_eq!(parsed.agent(), &super::super::parse(COMMON).unwrap());
    }
}

#[test]
fn retired_and_root_only_fields_never_enter_the_operational_copy() {
    for key in [
        "state-election",
        "state-schema",
        "state-flow",
        "restore",
        "restore-artifact",
        "identity",
        "identity-file",
        "system-prompt",
        "prompt-path",
        "binaries",
        "load-bound-seconds",
    ] {
        let error = parse_serving_draft(&format!("{key} = {{}}\n{}", full())).unwrap_err();
        assert_eq!(error.kind, ConfigErrorKind::UnknownField, "{key}: {error}");
        assert_eq!(error.field, Some(FieldName(key.into())));
    }
    assert_bad(
        &replace(&full(), "binding-kind", "\"diagnostic\""),
        "binding-kind",
    );
    assert_bad(
        &replace(&full(), "state-store.engine", "\"none\""),
        "state-store.engine",
    );
    assert_bad(
        &replace(&full(), "state-store.engine", "\"postgres\""),
        "state-store.engine",
    );
}

#[test]
fn every_table_is_closed_and_toml_aliases_do_not_change_wire_spelling() {
    for table in [
        "state-management",
        "state-management.flow",
        "state-management.flow.gate-wait",
        "state-management.flow.backlog",
        "state-management.flow.scheme",
        "state-management.start",
        "state-management.persistence",
        "state-management.reads",
        "state-management.ste100",
        "state-management.ste100.model-binding",
        "state-management.ste100.repair-cap",
        "state-management.tools",
        "state-management.placement",
    ] {
        let key = format!("{table}.unknown");
        let error = parse_serving_draft(&format!("{}\n{key} = true\n", full())).unwrap_err();
        assert_eq!(error.kind, ConfigErrorKind::UnknownField, "{key}: {error}");
        assert_eq!(error.field, Some(FieldName(key)));
    }
    for key in [
        "state-management",
        "gate-wait",
        "observation-interval",
        "max-pending-bytes",
        "dump-sha256",
        "max-result-bytes",
        "model-binding",
        "model-artifact-sha256",
        "repair-cap",
        "decision-wait",
        "clock-ms",
        "c-head",
    ] {
        let bad = full().replace(key, &key.replace('-', "_"));
        assert!(parse_serving_draft(&bad).is_err(), "{key}");
    }
    let parsed = parse_serving_declaration(&full()).unwrap();
    let json = serde_json::to_string(parsed.state_management()).unwrap();
    assert!(json.contains("\"gate_wait\""));
    assert!(!json.contains("\"gate-wait\""));
    assert!(
        serde_json::from_str::<StateManagementConfig>(&json.replace("gate_wait", "gate-wait"))
            .is_err()
    );
}

#[test]
fn duplicate_keys_and_wrong_table_shapes_refuse() {
    for extra in [
        "session = \"again\"",
        "state-management.flow.version = 1",
        "state-management.start.dump-sha256 = \"bad\"",
    ] {
        assert!(parse_serving_draft(&format!("{}\n{extra}\n", full())).is_err());
    }
    for line in [
        "state-management.flow.partition = [{ id = \"a\", id = \"b\" }]",
        "state-management.flow.partition = 1",
    ] {
        let source = without(&full(), "state-management.flow.partition");
        assert!(parse_serving_draft(&format!("{source}\n{line}\n")).is_err());
    }
    for key in ["flow", "start", "reads", "ste100", "tools", "placement"] {
        let prefix = format!("state-management.{key}.");
        let source = full()
            .lines()
            .filter(|line| !line.starts_with(&prefix))
            .collect::<Vec<_>>()
            .join("\n");
        let error =
            parse_serving_draft(&format!("{source}\nstate-management.{key} = 1\n")).unwrap_err();
        assert_eq!(
            error.field,
            Some(FieldName(format!("state-management.{key}")))
        );
    }
}

#[test]
fn partition_projection_is_whole_and_has_no_hidden_default() {
    let source = replace(&full(), "state-management.flow.partition", "[]");
    assert!(
        parse_serving_draft(&source)
            .unwrap()
            .state_management()
            .flow
            .partition
            .is_empty()
    );
    let rule = |blocks: &str, tail: &str| {
        format!(
            "[{{ id = \"one\", kind = \"unknown-to-floor\", channels = [\"input\"], origins = [\"operator\"], blocks = {blocks}{tail} }}]"
        )
    };
    for blocks in [
        "[\"content.text[0]\"]",
        "[\"message.content.text[*]\"]",
        "[\"pair\"]",
    ] {
        parse_serving_draft(&replace(
            &full(),
            "state-management.flow.partition",
            &rule(blocks, ""),
        ))
        .unwrap();
    }
    for blocks in [
        "[]",
        "[\"content.text[01]\"]",
        "[\"content.text[-1]\"]",
        "[\"content.text[18446744073709551616]\"]",
        "[\"content.tool_call[*]\"]",
        "[\"return\"]",
        "[\"content.text[0].text\"]",
        "[\"content.text[*]\", \"content.text[0]\"]",
        "[\"pair\", \"content.text[0]\"]",
    ] {
        assert_bad(
            &replace(
                &full(),
                "state-management.flow.partition",
                &rule(blocks, ""),
            ),
            "state-management.flow.partition.0.blocks",
        );
    }
    let context = rule("[\"message.content.text[*]\"]", ", context = \"context\"");
    assert_eq!(
        parse_serving_draft(&replace(
            &full(),
            "state-management.flow.partition",
            &context
        ))
        .unwrap()
        .state_management()
        .flow
        .partition[0]
            .context
            .as_deref(),
        Some("context")
    );
    assert_bad(
        &replace(
            &full(),
            "state-management.flow.partition",
            &rule("[\"pair\"]", ", context = \"context\""),
        ),
        "state-management.flow.partition.0.blocks",
    );
    let single = rule("[\"pair\"]", "");
    let duplicate = format!(
        "[{}, {}]",
        &single[1..single.len() - 1],
        &single[1..single.len() - 1]
    );
    assert_bad(
        &replace(&full(), "state-management.flow.partition", &duplicate),
        "state-management.flow.partition.1.id",
    );
}

#[test]
fn tool_policy_presence_matches_the_existing_tool_election() {
    assert_bad(
        &replace(&full(), "tool-set", "[]"),
        "state-management.tools",
    );
    // A name elected twice is refused at `tool-set` itself, before the
    // policies are read (`weaver-types-Spec` section 2); the policies' own
    // refusal of it stands for validation that reads no declaration.
    assert_bad(
        &replace(&full(), "tool-set", "[\"sh\", \"sh\"]"),
        "tool-set",
    );
    let no_policy = without(
        &without(&full(), "state-management.tools.sh.clock-ms"),
        "state-management.tools.sh.measurement-ref",
    ) + "state-management.tools = {}\n";
    assert_bad(&no_policy, "state-management.tools");
    let no_tools = replace(&no_policy, "tool-set", "[]");
    assert!(
        parse_serving_draft(&no_tools)
            .unwrap()
            .state_management()
            .tools
            .sh
            .is_none()
    );
}

#[test]
fn common_operational_checks_and_inventory_boundaries_are_unchanged() {
    for (key, value, field) in [
        (
            "spu-instruction.decoder.model-binding.devices",
            "[]",
            "model-binding",
        ),
        (
            "spu-instruction.decoder.tunable-values",
            "{ temperature = nan }",
            "tunable-values.temperature",
        ),
        ("lifecycle.drain-bound", "0", "lifecycle.drain-bound"),
        (
            "lifecycle.wind-down-bound",
            "0.5",
            "lifecycle.wind-down-bound",
        ),
        ("tool-set", "[\"unknown\"]", "tool-set"),
        (
            "spu-instruction.decoder.model-binding.artifact",
            r#""decoder-fixture\n""#,
            "spu-instruction.decoder.model-binding.artifact",
        ),
        (
            "spu-instruction.classify.model-binding.artifact",
            r#""label\u0007fixture""#,
            "spu-instruction.classify.model-binding.artifact",
        ),
    ] {
        assert_bad(&replace(&full(), key, value), field);
    }
    // The retired sink refuses by its name on the draft's path as on the
    // declaration's (`weaver-types-Spec` section 2).
    let source = format!(
        "{}\ntrace-sink.kind = \"file\"\ntrace-sink.path = \"/t\"\ntrace-sink.create = true\n",
        full()
    );
    let refused = parse_serving_draft(&source).unwrap_err();
    assert_eq!(refused.kind, ConfigErrorKind::UnknownField);
    assert_eq!(refused.field, Some(FieldName("trace-sink".into())));
    let source = without(&without(&full(), "binding-kind"), "state-store.engine");
    let source = without(
        &without(
            &without(&source, "gate-instruction.access-rule.allowed-uids"),
            "gate-instruction.access-rule.allowed-gids",
        ),
        "gate-instruction.access-rule.denied-uids",
    );
    let parsed = parse_serving_draft(&source).unwrap();
    assert!(parsed.agent().binding_kind.is_none());
    assert!(parsed.agent().state_store.is_none());
    assert!(parsed.agent().gate_instruction.is_none());
    assert!(super::super::parse(&full()).is_err());
    assert!(super::super::parse(COMMON).is_ok());
}

/// **The serving draft judges the adapter as the declaration parse does**
/// (ADP-1): a declared table parses whole, a malformed digest refuses naming
/// the member, and a table on the classify binding refuses.
///
/// Perturbation: drop `check_adapters` from `parse_serving_draft` and both
/// refusals parse. Watched to fail under exactly that removal.
#[test]
fn the_serving_draft_judges_the_declared_adapter() {
    let adapter = format!(
        "spu-instruction.decoder.model-binding.adapter.artifact = \"/models/adapter.gguf\"\n\
         spu-instruction.decoder.model-binding.adapter.sha256 = \"{}\"\n\
         spu-instruction.decoder.model-binding.adapter.base-blake3 = \"{}\"\n\
         spu-instruction.decoder.model-binding.adapter.scale = 0.7\n",
        "d".repeat(64),
        "e".repeat(64)
    );
    let source = format!("{adapter}{}", full());
    let draft = parse_serving_draft(&source).expect("an adapted draft parses");
    let parsed = draft
        .agent
        .spu_instruction
        .decoder
        .model_binding
        .adapter
        .expect("the table is present");
    assert_eq!(parsed.scale, 0.7_f32);
    assert_eq!(parsed.sha256, "d".repeat(64));

    let malformed = source.replace(&"d".repeat(64), &"d".repeat(63));
    assert_bad(&malformed, "model-binding.adapter.sha256");

    let classify = format!(
        "{}{}",
        adapter.replace("decoder.model-binding", "classify.model-binding"),
        full()
    );
    assert_bad(&classify, "classify.model-binding.adapter");
}

/// **The serving draft checks `turn-context`'s value as the declaration parse
/// does and honors nothing yet** (#423): both values parse into the agent's
/// half, and a third refuses naming the key. Nothing on the foundation's path
/// reads the election until its cutover.
///
/// Perturbation: drop `check_turn_context` from `parse_serving_draft` and the
/// refusal arrives unnamed. Watched to fail under exactly that removal.
#[test]
fn the_serving_draft_checks_the_turn_context_value() {
    let source = format!("turn-context = \"independent\"\n{}", full());
    let draft = parse_serving_draft(&source).expect("an elected draft parses");
    assert_eq!(
        draft.agent.turn_context,
        Some(super::super::TurnContext::Independent)
    );
    assert_bad(
        &format!("turn-context = \"fresh\"\n{}", full()),
        "turn-context",
    );
}

/// **The STE100 binding carries neither base member**, per
/// `weaver-types-Spec` section 2: its artifact is a manifest that
/// `model-artifact-sha256` digests, so either refuses `BadValue` naming
/// `state-management.ste100.model-binding.<member>`, not the closed list's
/// `UnknownField`. Perturbation: drop the loop over the two members in the
/// grammar and each refuses `UnknownField`.
#[test]
fn a_base_member_on_the_ste100_binding_refuses() {
    let devices = "state-management.ste100.model-binding.devices = [3, 4]";
    for (member, value) in [
        ("sha256", format!("\"{}\"", "a".repeat(64))),
        ("file-type", "\"bf16\"".to_owned()),
    ] {
        let field = format!("state-management.ste100.model-binding.{member}");
        let source = full().replace(devices, &format!("{devices}\n{field} = {value}"));
        assert_bad(&source, &field);
    }
}

/// **The serving draft judges the base's members as the declaration parse
/// does** (`weaver-types-Spec` section 2): a serving decode binding missing
/// either refuses `MissingField` naming it, one of another shape refuses
/// `BadValue`, and either on the classify binding refuses `BadValue`.
/// Perturbation: drop the members check from `parse_serving_draft` and each
/// case parses.
#[test]
fn the_serving_draft_judges_the_base_members() {
    for member in ["sha256", "file-type"] {
        let field = format!("spu-instruction.decoder.model-binding.{member}");
        let source: String = full()
            .lines()
            .filter(|line| !line.starts_with(&format!("{field} =")))
            .map(|line| format!("{line}\n"))
            .collect();
        let error = parse_serving_draft(&source).expect_err(&field);
        assert_eq!(
            error.kind,
            ConfigErrorKind::MissingField,
            "{field}: {error}"
        );
        assert_eq!(error.field, Some(FieldName(field.clone())));
    }
    let digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    assert_bad(
        &full().replace(&format!("\"{digest}\""), "\"nothex\""),
        "spu-instruction.decoder.model-binding.sha256",
    );
    assert_bad(
        &full().replace("file-type = \"bf16\"", "file-type = \"fp32\""),
        "spu-instruction.decoder.model-binding.file-type",
    );
    let classify = "spu-instruction.classify.model-binding.devices = [2]";
    assert_bad(
        &full().replace(
            classify,
            &format!("{classify}\nspu-instruction.classify.model-binding.file-type = \"bf16\""),
        ),
        "classify.model-binding.file-type",
    );
}

/// **The serving draft holds the gate's rule to 16 gids** (`weaver-types-Spec`
/// section 3, the planning seat's review of #829, found in review): the seed's
/// preparation and the serving load read the declaration through this parse,
/// so a rule of 17 gids refuses `BadValue` naming
/// `gate-instruction.access-rule.allowed-gids` here as on `parse`, and 16
/// parse. Perturbation: drop the check from the serving parse and 17 parse.
#[test]
fn the_serving_draft_holds_the_gate_rule_to_sixteen_gids() {
    let gids = |count: u32| {
        let list: Vec<String> = (2000..2000 + count).map(|gid| gid.to_string()).collect();
        replace(
            &full(),
            "gate-instruction.access-rule.allowed-gids",
            &format!("[{}]", list.join(", ")),
        )
    };
    let draft = parse_serving_draft(&gids(16)).expect("16 gids parse");
    assert_eq!(
        draft
            .agent()
            .gate_instruction
            .as_ref()
            .map(|gate| gate.access_rule.allowed_gids.len()),
        Some(16)
    );
    assert_bad(&gids(17), "gate-instruction.access-rule.allowed-gids");
    assert_eq!(
        parse_serving_declaration(&gids(17)).unwrap_err().field,
        Some(FieldName(
            "gate-instruction.access-rule.allowed-gids".into()
        ))
    );
}

/// **The serving draft judges `[shell-con]` as the declaration parse does**
/// (`weaver-types-Spec` section 2): a key out of range refuses naming
/// `shell-con.<key>`, a config's key by its own table, and a table where
/// `tool-set` does not elect its tool refuses naming it, all before the state
/// grammar is read.
///
/// Perturbation: drop `check_shell_con_bounds` from `parse_serving_draft` and the
/// first case answers `shell-con` rather than its key.
#[test]
fn the_serving_draft_judges_the_shell_con_table() {
    assert_bad(
        &format!("{}shell-con.python.processes = 1\n", full()),
        "shell-con.python.processes",
    );
    assert_bad(
        &format!("{}shell-con.python.processes = 2048\n", full()),
        "shell-con.python",
    );
    assert_bad(
        &format!("{}shell-con.folder-files = 2000\n", full()),
        "shell-con",
    );
    let moved = parse_serving_draft(&format!("{}shell-con.processes = 2048\n", full()))
        .expect_err("a config's key in shell-con's table");
    assert_eq!(moved.kind, ConfigErrorKind::UnknownField);
    assert_eq!(
        moved.field,
        Some(FieldName("shell-con.processes".into())),
        "{moved}"
    );
}

/// **The serving draft judges `tool-answer-bytes` and `turn-tool-seconds` as
/// the declaration parse does** (`weaver-types-Spec` section 2): out of range
/// refuses naming the key, and so does any value with no tool elected.
///
/// Perturbation: drop `check_tool_bounds` from `parse_serving_draft`,
/// and the first case is judged by another check or none.
#[test]
fn the_serving_draft_judges_the_tools_bounds() {
    let with = |value: &str| format!("tool-answer-bytes = {value}\n{}", full());
    let draft = parse_serving_draft(&with("61440")).expect("the shell is elected");
    assert_eq!(draft.agent.tool_answer_bytes, Some(61_440));
    assert_bad(&with("\"16384\""), "tool-answer-bytes");
    assert_bad(&with("1023"), "tool-answer-bytes");
    assert_bad(&with("61441"), "tool-answer-bytes");
    assert_bad(
        &replace(&with("16384"), "tool-set", "[]"),
        "tool-answer-bytes",
    );
    let with = |value: &str| format!("turn-tool-seconds = {value}\n{}", full());
    let draft = parse_serving_draft(&with("3600")).expect("the shell is elected");
    assert_eq!(draft.agent.turn_tool_seconds, Some(3_600));
    assert_bad(&with("\"180\""), "turn-tool-seconds");
    assert_bad(&with("0"), "turn-tool-seconds");
    assert_bad(&with("3601"), "turn-tool-seconds");
    assert_bad(
        &replace(&with("180"), "tool-set", "[]"),
        "turn-tool-seconds",
    );
}

/// **Each shell-con tool carries its own policy, bounded by `[shell-con]`** (option 1
/// of 2026-12-20): `run_python` and `write_file` each take `clock-ms` and
/// `measurement-ref`, required exactly where elected, the clock from 1 to
/// `clock-max-seconds` times 1000 (240 s at the default). Past it refuses
/// naming `state-management.tools.<tool>.clock-ms`. The shell keeps 60000.
///
/// Perturbation: bound a shell-con tool by the shell's 60000 and the 240000 case
/// refuses; ignore `[shell-con]` and the declared 3600 s case refuses.
#[test]
fn shell_con_tool_policies_are_bounded_by_the_shell_con_table() {
    let elect = |tools: &str, policies: &[(&str, u64)]| {
        let mut source = replace(&full(), "tool-set", tools);
        for (tool, clock) in policies {
            source += &format!(
                "state-management.tools.{tool}.clock-ms = {clock}\n\
                 state-management.tools.{tool}.measurement-ref = \"fixture-{tool}\"\n"
            );
        }
        source
    };
    let both = "[\"sh\", \"run_python\", \"write_file\"]";
    let draft = parse_serving_draft(&elect(both, &[("run_python", 240_000), ("write_file", 1)]))
        .expect("both shell-con tools at their bounds parse");
    let tools = &draft.state_management().tools;
    assert_eq!(tools.run_python.as_ref().unwrap().clock_ms, 240_000);
    assert_eq!(tools.write_file.as_ref().unwrap().clock_ms, 1);
    assert_eq!(tools.sh.as_ref().unwrap().clock_ms, 60_000);
    for tool in ["run_python", "write_file"] {
        let other = if tool == "run_python" {
            "write_file"
        } else {
            "run_python"
        };
        assert_bad(
            &elect(both, &[(tool, 240_001), (other, 1)]),
            &format!("state-management.tools.{tool}.clock-ms"),
        );
        assert_bad(
            &elect(both, &[(tool, 0), (other, 1)]),
            &format!("state-management.tools.{tool}.clock-ms"),
        );
        // Elected with no policy, or a policy with no election.
        assert_bad(&elect(both, &[(other, 1)]), "state-management.tools");
        assert_bad(&elect("[\"sh\"]", &[(tool, 1)]), "state-management.tools");
    }
    let declared = elect(both, &[("run_python", 3_600_000), ("write_file", 1)])
        + "shell-con.clock-max-seconds = 3600\n";
    parse_serving_draft(&declared).expect("the declared clock bounds the policy");
    let past = elect(both, &[("run_python", 3_600_001), ("write_file", 1)])
        + "shell-con.clock-max-seconds = 3600\n";
    assert_bad(&past, "state-management.tools.run_python.clock-ms");
    let narrowed = elect(both, &[("run_python", 10_001), ("write_file", 1)])
        + "shell-con.clock-max-seconds = 10\n";
    assert_bad(&narrowed, "state-management.tools.run_python.clock-ms");
}

/// **A shell-con tool's ceiling with no declaration is the table's top**
/// (the Planner's review of #870): `SHELL_CON_MAX_CLOCK_MS` is derived from
/// `SHELL_CON_BOUNDS` at compile time, so it reads the contract's 3600 s and
/// moves with the table.
///
/// Perturbation: write the constant back as a literal of 3_000_000 and the
/// first assertion fails; look a key up by its prefix alone and the
/// `clock-max` case answers another row.
#[test]
fn the_shell_con_clock_ceiling_is_derived_from_the_table() {
    assert_eq!(crate::state_flow::SHELL_CON_MAX_CLOCK_MS, 3_600_000);
    let (_, _, high) = crate::shell_con_bound("clock-max-seconds");
    assert_eq!(crate::state_flow::SHELL_CON_MAX_CLOCK_MS, high * 1000);
    for (key, default, low, high) in crate::SHELL_CON_BOUNDS {
        assert_eq!(crate::shell_con_bound(key), (default, low, high), "{key}");
    }
    assert!(std::panic::catch_unwind(|| crate::shell_con_bound("clock-max")).is_err());
}

/// **`bash` carries its own policy, bounded as shell-con's other tools are**
/// (`weaver-types-Spec` section 2): required exactly where `bash` is elected,
/// its clock from 1 to the declared maximum, and apart from the shell's 60000.
///
/// Perturbations: drop `bash` from the grammar's policies, and the first case
/// refuses; bound it by the shell's 60000, and 240000 refuses; leave it out of
/// `ToolPolicies::each`, and the policy with no election parses.
#[test]
fn bashs_policy_follows_its_election_and_the_shell_cons_clock() {
    // The base declaration's own policy is the shell's, which `bash` does not
    // stand beside.
    let shell_less = without(
        &without(&full(), "state-management.tools.sh.clock-ms"),
        "state-management.tools.sh.measurement-ref",
    );
    let elect = |tools: &str, clock: Option<u64>| {
        let mut source = replace(&shell_less, "tool-set", tools);
        if let Some(clock) = clock {
            source += &format!(
                "state-management.tools.bash.clock-ms = {clock}\n\
                 state-management.tools.bash.measurement-ref = \"fixture-bash\"\n"
            );
        } else {
            source += "state-management.tools = {}\n";
        }
        source
    };
    let draft = parse_serving_draft(&elect("[\"bash\"]", Some(240_000))).expect("parses");
    let tools = &draft.state_management().tools;
    assert_eq!(tools.bash.as_ref().unwrap().clock_ms, 240_000);
    assert!(tools.sh.is_none() && tools.run_python.is_none() && tools.write_file.is_none());
    for clock in [0, 240_001] {
        assert_bad(
            &elect("[\"bash\"]", Some(clock)),
            "state-management.tools.bash.clock-ms",
        );
    }
    assert_bad(&elect("[\"bash\"]", None), "state-management.tools");
    assert_bad(&elect("[\"sh\"]", Some(1)), "state-management.tools");
    let declared = elect("[\"bash\"]", Some(3_600_000)) + "shell-con.clock-max-seconds = 3600\n";
    parse_serving_draft(&declared).expect("the declared clock bounds the policy");
}
