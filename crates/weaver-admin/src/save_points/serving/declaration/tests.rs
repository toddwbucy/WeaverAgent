use sha2::{Digest as _, Sha256};
use weaver_types::state_flow::Digest;
use weaver_types::{parse_serving_declaration, parse_serving_draft};

use super::*;

const GOLDEN: &str = r#"session = "fixture-session"
spu-instruction.decoder.model-binding.artifact = "/models/decoder.gguf"
spu-instruction.decoder.model-binding.devices = [0]
spu-instruction.decoder.model-binding.sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
spu-instruction.decoder.model-binding.file-type = "bf16"
spu-instruction.decoder.residual-readout-election = false
spu-instruction.decoder.surprisal-election = false
spu-instruction.decoder.refeed-permission = false
spu-instruction.decoder.column-permission = false
spu-instruction.decoder.tunable-values = {}
tool-set = []
state-management.flow.version = 1
state-management.flow.partition = []
state-management.flow.gate-wait.elapsed-ns = "11"
state-management.flow.gate-wait.measurement-ref = "fixture-gate"
state-management.flow.cut-wait.elapsed-ns = "12"
state-management.flow.cut-wait.measurement-ref = "fixture-cut"
state-management.flow.observation-interval.elapsed-ns = "13"
state-management.flow.observation-interval.measurement-ref = "fixture-observation"
state-management.flow.backlog.max-pending-blocks = "14"
state-management.flow.backlog.max-pending-bytes = "15"
state-management.flow.backlog.lag-alarm-turns = "16"
state-management.flow.backlog.measurement-ref = "fixture-backlog"
state-management.flow.scheme.scheme-id = "ste100:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
state-management.flow.scheme.artifact-sha256 = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
state-management.flow.scheme.verbs = ["hold", "recall"]
state-management.start.dump-sha256 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
state-management.persistence.save-wait.elapsed-ns = "17"
state-management.persistence.save-wait.measurement-ref = "fixture-save"
state-management.persistence.snapshot-wait.elapsed-ns = "120000000000"
state-management.persistence.snapshot-wait.measurement-ref = "fixture-snapshot"
state-management.reads.max-result-bytes = "18"
state-management.reads.measurement-ref = "fixture-read"
state-management.ste100.model-binding.artifact = "/models/checker.json"
state-management.ste100.model-binding.devices = [1]
state-management.ste100.model-artifact-sha256 = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
state-management.ste100.instances = 2
state-management.ste100.max-wire-bytes = "19"
state-management.ste100.measurement-ref = "fixture-checker"
state-management.ste100.repair-cap.attempts = 3
state-management.ste100.repair-cap.measurement-ref = "fixture-repair"
state-management.ste100.decision-wait.elapsed-ns = "20"
state-management.ste100.decision-wait.measurement-ref = "fixture-decision"
state-management.tools = {}
state-management.placement.c-head = 21
state-management.placement.c-tail = 22
state-management.placement.measurement-ref = "fixture-placement"
"#;

pub(in crate::save_points::serving) fn fixture() -> ServingDeclaration {
    parse_serving_declaration(GOLDEN).unwrap()
}

fn round_trip(source: &str) -> (ServingDeclaration, String) {
    let bound = parse_serving_declaration(source).unwrap();
    let rendered = render(&bound).unwrap();
    let parsed = parse_serving_declaration(&rendered).unwrap();
    assert_eq!(parsed, bound, "rendered:\n{rendered}");
    assert_eq!(render(&parsed).unwrap(), rendered);
    (parsed, rendered)
}

#[test]
fn canonical_bytes_follow_parser_order_and_have_one_hash() {
    // Authoring layout, comments and field order do not reach the bound bytes.
    let source = GOLDEN
        .lines()
        .filter(|line| !line.starts_with("state-management.start."))
        .rev()
        .map(|line| format!("  {line}  # authoring comment\n"))
        .collect::<String>();
    let draft = parse_serving_draft(&source).unwrap();
    assert!(draft.state_management().start.is_none());
    let bound = draft.bind_start(Digest::new("a".repeat(64)).unwrap());
    assert_eq!(bound, fixture());
    let rendered = render(&bound).unwrap();
    assert_eq!(rendered, GOLDEN);
    assert_eq!(rendered.matches("dump-sha256").count(), 1);
    assert!(!rendered.contains('#'));
    assert_eq!(parse_serving_declaration(&rendered).unwrap(), bound);
    assert_eq!(
        render(&parse_serving_declaration(GOLDEN).unwrap()).unwrap(),
        rendered
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(rendered.as_bytes())),
        "53bdd88595aa173599784aa60ad22b412fbfc57c9b249a6f6f203cf8f2eb8398"
    );
}

#[test]
fn absent_classifier_stays_absent_in_canonical_declarations_and_rebinding() {
    let source = GOLDEN
        .lines()
        .filter(|line| !line.starts_with("state-management.ste100."))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let (bound, rendered) = round_trip(&source);
    assert_eq!(rendered, source);
    assert!(bound.state_management().ste100.is_none());
    let rebound = bound.with_start(Digest::new("d".repeat(64)).unwrap());
    let bytes = render(&rebound).unwrap();
    assert!(!bytes.contains("state-management.ste100"));
    assert_eq!(parse_serving_declaration(&bytes).unwrap(), rebound);
}

#[test]
fn rebinding_changes_only_start_and_canonical_hash() {
    let original = fixture();
    let replaced = original.with_start(Digest::new("d".repeat(64)).unwrap());
    assert_eq!(replaced.agent(), original.agent());
    let before = render(&original).unwrap();
    let after = render(&replaced).unwrap();
    assert_eq!(after, before.replace(&"a".repeat(64), &"d".repeat(64)));
    assert_ne!(
        Sha256::digest(before.as_bytes()),
        Sha256::digest(after.as_bytes())
    );
    assert_eq!(parse_serving_declaration(&after).unwrap(), replaced);
    assert_eq!(render(&original).unwrap(), before);
}

#[test]
fn every_operational_field_survives_with_ordered_arrays_and_empty_options() {
    let source = GOLDEN
        .replace("devices = [0]", "devices = [4294967295, 0, 3]")
        .replace("residual-readout-election = false", "residual-readout-election = true")
        .replace("surprisal-election = false", "surprisal-election = true")
        .replace("refeed-permission = false", "refeed-permission = true")
        .replace("column-permission = false", "column-permission = true")
        .replace(
            "tool-set = []",
            "tool-set = [\"sh\"]\n\
             binding-kind = \"serving\"\n\
             gate-instruction.access-rule.allowed-uids = [23, 1]\n\
             gate-instruction.access-rule.allowed-gids = [24, 2]\n\
             gate-instruction.access-rule.denied-uids = [25, 3]\n\
             state-store.engine = \"sqlite\"\n\
             lifecycle.drain-bound = 9223372036854775807\n\
             lifecycle.wind-down-bound = 26\n\
             spu-instruction.decoder.field-election.depth = 4294967295\n\
             spu-instruction.classify.model-binding.artifact = \"/models/scorer\"\n\
             spu-instruction.classify.model-binding.devices = [4, 2]",
        )
        .replace(
            "state-management.flow.partition = []",
            r#"state-management.flow.partition = [{id="user",kind="message.user",channels=["input"],origins=["external","operator"],blocks=["content.text[2]","content.text[0]"]}, {id="instruction",kind="loop.instruction",channels=["internal"],origins=["loop"],blocks=["message.content.text[*]"],context="context"}]"#,
        )
        .replace(
            "state-management.tools = {}",
            "state-management.tools.sh.clock-ms = 60000\n\
             state-management.tools.sh.measurement-ref = \"fixture-shell\"",
        );
    let (bound, rendered) = round_trip(&source);
    let agent = bound.agent();
    assert_eq!(agent.binding_kind, Some(BindingKind::Serving));
    assert_eq!(
        agent.state_store.as_ref().unwrap().engine,
        StoreEngine::Sqlite
    );
    assert_eq!(
        agent
            .spu_instruction
            .decoder
            .field_election
            .as_ref()
            .unwrap()
            .depth,
        u32::MAX
    );
    assert_eq!(
        agent.lifecycle.as_ref().unwrap().drain_bound,
        Some(i64::MAX as u64)
    );
    assert!(rendered.contains("devices = [4294967295, 0, 3]"));
    assert!(rendered.contains("allowed-uids = [1, 23]"));
    assert!(rendered.contains("origins = [\"external\", \"operator\"]"));
    assert!(rendered.contains("blocks = [\"content.text[2]\", \"content.text[0]\"]"));
    assert!(rendered.contains("context = \"context\""));
    assert_eq!(rendered.matches("context =").count(), 1);
    assert!(
        rendered.find("spu-instruction.classify").unwrap() < rendered.find("tool-set").unwrap()
    );
    assert!(rendered.find("state-store").unwrap() < rendered.find("lifecycle").unwrap());
    assert!(rendered.find("lifecycle").unwrap() < rendered.find("state-management").unwrap());

    for lifecycle in [
        "lifecycle = {}",
        "lifecycle.drain-bound = 1",
        "lifecycle.wind-down-bound = 2",
    ] {
        let (_, rendered) = round_trip(&format!("{GOLDEN}{lifecycle}\n"));
        assert!(rendered.contains(lifecycle));
    }
}

#[test]
fn optional_absences_stay_absent() {
    let (_, rendered) = round_trip(GOLDEN);
    for absent in [
        "binding-kind",
        "gate-instruction",
        "state-store",
        "lifecycle",
        "spu-instruction.classify",
        "field-election",
        "state-election",
        "restore",
        "turn-context",
        "trace-sink",
    ] {
        assert!(!rendered.contains(absent), "{absent}");
    }
}

#[test]
fn toml_strings_escape_every_control_and_retain_unicode_and_parameter_keys() {
    assert_eq!(
        quote("\0\u{8}\t\n\u{c}\r\u{1f}\u{7f}\"\\").unwrap(),
        r#""\u0000\b\t\n\f\r\u001f\u007f\"\\""#
    );
    let text = "\"\\\n\r\t\u{8}\u{c}\0\u{1f}\u{7f}\u{85}\u{2028}\u{e9}\u{1f680}";
    let key = format!("a.quoted-{text}");
    let source = GOLDEN
        .replace("\"fixture-session\"", &quote(text).unwrap())
        .replace("\"fixture-gate\"", &quote(text).unwrap())
        .replace(
            "spu-instruction.decoder.tunable-values = {}",
            &format!(
                "spu-instruction.decoder.tunable-values.{} = -0.0",
                quote(&key).unwrap()
            ),
        );
    let (bound, rendered) = round_trip(&source);
    assert_eq!(bound.agent().session.0, text);
    assert_eq!(
        bound.state_management().flow.gate_wait.measurement_ref,
        text
    );
    assert_eq!(
        bound.agent().spu_instruction.decoder.tunable_values[&key].to_bits(),
        (-0.0f64).to_bits()
    );
    assert!(!rendered.contains('\u{7f}'));
    assert!(!rendered.contains('\0'));
    assert!(rendered.contains("\\u007f"));
    assert!(rendered.contains('\u{e9}'));
    assert!(rendered.contains('\u{1f680}'));
}

#[test]
fn finite_float_extremes_and_full_width_decimal_strings_keep_their_types() {
    let values = [
        0.0f64,
        -0.0,
        f64::MIN_POSITIVE,
        f64::MAX,
        f64::MIN,
        f64::from_bits(1),
    ];
    let tunables = values
        .iter()
        .enumerate()
        .map(|(at, value)| {
            format!(
                "spu-instruction.decoder.tunable-values.v{at} = {}\n",
                finite_float(*value).unwrap()
            )
        })
        .collect::<String>();
    let source = GOLDEN
        .replace("spu-instruction.decoder.tunable-values = {}\n", &tunables)
        .replace(
            "elapsed-ns = \"11\"",
            "elapsed-ns = \"18446744073709551615\"",
        )
        .replace(
            "lag-alarm-turns = \"16\"",
            "lag-alarm-turns = \"18446744073709551615\"",
        );
    let (bound, rendered) = round_trip(&source);
    for (at, value) in values.into_iter().enumerate() {
        assert_eq!(
            bound.agent().spu_instruction.decoder.tunable_values[&format!("v{at}")].to_bits(),
            value.to_bits()
        );
    }
    assert_eq!(
        bound.state_management().flow.gate_wait.elapsed_ns.0,
        u64::MAX
    );
    assert!(rendered.contains("elapsed-ns = \"18446744073709551615\""));
}

#[test]
fn impossible_native_values_refuse_without_reinterpreting_their_type() {
    assert_eq!(
        native_integer(i64::MAX as u64).unwrap(),
        i64::MAX.to_string()
    );
    assert!(matches!(
        native_integer(i64::MAX as u64 + 1),
        Err(RenderError::Unsupported(_))
    ));
    assert!(matches!(
        native_integer(u64::MAX),
        Err(RenderError::Unsupported(_))
    ));
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(matches!(
            finite_float(value),
            Err(RenderError::Unsupported("tunable-values"))
        ));
    }
    assert!(
        parse_serving_declaration(&GOLDEN.replace("c-head = 21", "c-head = 18446744073709551615"))
            .is_err()
    );
    assert!(
        parse_serving_declaration(
            &GOLDEN.replace("tunable-values = {}", "tunable-values = { bad = nan }")
        )
        .is_err()
    );
}

/// **A published save point keeps the declared adapter** (adapter binding
/// amendment ADP-1): an adapted declaration renders the table member for
/// member and parses back equal, the scale as the same f32 (0.7 written
/// `0.7`, never its f64 widening, and an integral scale with its decimal
/// point so TOML reads it as a float), and a base-only declaration writes no
/// `adapter` key. A non-finite scale, which the parse never admits, refuses
/// rather than rendering.
///
/// Perturbation: skip the adapter arm in `Writer::model` and the round trip
/// loses the table; render the scale through `finite_float(f64::from(scale))`
/// and `0.699999988079071` is written. Watched to fail under each.
#[test]
fn a_declared_adapter_survives_the_published_declaration() {
    let adapted = |scale: &str| {
        GOLDEN.replace(
            "spu-instruction.decoder.model-binding.file-type = \"bf16\"\n",
            &format!(
                "spu-instruction.decoder.model-binding.file-type = \"bf16\"\n\
                 spu-instruction.decoder.model-binding.adapter.artifact = \"/models/adapter.gguf\"\n\
                 spu-instruction.decoder.model-binding.adapter.sha256 = \"{}\"\n\
                 spu-instruction.decoder.model-binding.adapter.base-blake3 = \"{}\"\n\
                 spu-instruction.decoder.model-binding.adapter.scale = {scale}\n",
                "d".repeat(64),
                "e".repeat(64)
            ),
        )
    };
    for (declared, written, value) in [("0.7", "0.7", 0.7_f32), ("1", "1.0", 1.0_f32)] {
        let (parsed, rendered) = round_trip(&adapted(declared));
        let adapter = parsed
            .agent()
            .spu_instruction
            .decoder
            .model_binding
            .adapter
            .clone()
            .expect("the adapter is carried");
        assert_eq!(adapter.artifact.0, "/models/adapter.gguf");
        assert_eq!(adapter.sha256, "d".repeat(64));
        assert_eq!(adapter.base_blake3, "e".repeat(64));
        assert_eq!(adapter.scale.to_bits(), value.to_bits(), "{declared}");
        let line = format!("spu-instruction.decoder.model-binding.adapter.scale = {written}\n");
        assert!(rendered.contains(&line), "{rendered}");
    }

    let (_, base_only) = round_trip(GOLDEN);
    assert!(!base_only.contains("adapter"), "{base_only}");

    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(matches!(
            finite_scale(value),
            Err(RenderError::Unsupported("model-binding.adapter.scale"))
        ));
    }
}

/// **shell-con's table and its tools' policies survive the published
/// declaration** (`weaver-types-Spec` section 2, option 1 of 2026-12-20): each
/// declared `[shell-con]` key renders by its dotted name, a silent key stays
/// silent, an empty table renders as `shell-con = {}`, and each shell-con tool's
/// policy renders beside the shell's.
///
/// Perturbation: drop the `shell_con` arm from `Writer::agent`, or a shell-con tool
/// from the policies, and the round trip loses it.
#[test]
fn the_shell_con_table_and_its_policies_survive_the_published_declaration() {
    let electing = GOLDEN
        .replace(
            "tool-set = []",
            "tool-set = [\"run_python\", \"write_file\"]",
        )
        .replace(
            "state-management.tools = {}",
            "state-management.tools.run_python.clock-ms = 240000\n\
             state-management.tools.run_python.measurement-ref = \"fixture-python\"\n\
             state-management.tools.write_file.clock-ms = 1000\n\
             state-management.tools.write_file.measurement-ref = \"fixture-write\"",
        );
    let lines = "shell-con.tmp-bytes = 67108864\nshell-con.memory-bytes = 9663676416\n\
                 shell-con.python.open-files = 2048\n";
    let (parsed, rendered) = round_trip(&format!("{electing}{lines}"));
    let table = parsed
        .agent()
        .shell_con
        .as_ref()
        .expect("the table is kept");
    let python = table.python.as_ref().expect("its table is kept");
    assert_eq!(
        (python.open_files, table.tmp_bytes),
        (Some(2048), Some(67_108_864))
    );
    assert_eq!(table.memory_bytes, Some(9_663_676_416));
    assert_eq!(python.processes, None, "a silent key stays silent");
    for line in [
        "shell-con.python.open-files = 2048",
        "shell-con.tmp-bytes = 67108864",
        "shell-con.memory-bytes = 9663676416",
        "state-management.tools.run_python.clock-ms = 240000",
        "state-management.tools.write_file.measurement-ref = \"fixture-write\"",
    ] {
        assert!(rendered.contains(line), "{line}:\n{rendered}");
    }
    assert!(
        !rendered.contains("shell-con.python.processes"),
        "{rendered}"
    );
    assert!(!rendered.contains("shell-con = {}"), "{rendered}");
    // Each table empty stays a table, and `python`'s alone writes no `{}` for
    // its parent, which would name the parent twice.
    let (parsed, rendered) = round_trip(&format!("{electing}shell-con.python = {{}}\n"));
    let table = parsed.agent().shell_con.as_ref().expect("the parent");
    assert_eq!(table.python, Some(Default::default()));
    assert!(rendered.contains("shell-con.python = {}"), "{rendered}");
    let (parsed, rendered) = round_trip(&format!("{electing}shell-con = {{}}\n"));
    assert_eq!(parsed.agent().shell_con, Some(Default::default()));
    assert!(rendered.contains("shell-con = {}"), "{rendered}");
}

/// **A declared `tool-answer-bytes` or `turn-tool-seconds` survives the
/// published declaration, and a silent one stays silent** (`weaver-types-Spec`
/// section 2), so a load of the published copy bounds an answer and a turn as
/// the declaration did.
///
/// Perturbation: drop either key's arm from `Writer::agent`, and the round
/// trip loses the declared number.
#[test]
fn the_declared_tool_bounds_survive_the_published_declaration() {
    let electing = GOLDEN
        .replace("tool-set = []", "tool-set = [\"write_file\"]")
        .replace(
            "state-management.tools = {}",
            "state-management.tools.write_file.clock-ms = 1000\n\
             state-management.tools.write_file.measurement-ref = \"fixture-write\"",
        );
    let line = "tool-answer-bytes = 61440\nturn-tool-seconds = 3600\n";
    let (parsed, rendered) = round_trip(&format!("{line}{electing}"));
    assert_eq!(parsed.agent().tool_answer_bytes, Some(61_440));
    assert_eq!(parsed.agent().turn_tool_seconds, Some(3_600));
    assert!(rendered.contains(line), "{rendered}");
    let (parsed, rendered) = round_trip(&electing);
    assert_eq!(parsed.agent().tool_answer_bytes, None);
    assert_eq!(parsed.agent().turn_tool_seconds, None);
    assert!(!rendered.contains("tool-answer-bytes"), "{rendered}");
    assert!(!rendered.contains("turn-tool-seconds"), "{rendered}");
}

/// **A declared turn-context survives the published declaration** (#423):
/// each value renders by its declaration spelling and the round trip reads it
/// back, while a silent declaration stays silent (the absence test above).
/// The foundation's path checks the value and honors nothing until its
/// cutover, and the published copy still carries what the operator declared.
///
/// Perturbation: drop the `turn_context` arm from `Writer::agent` and the
/// round trip loses the key. Watched to fail under exactly that removal.
#[test]
fn a_declared_turn_context_survives_the_published_declaration() {
    for (value, elected) in [
        ("continuous", weaver_types::TurnContext::Continuous),
        ("independent", weaver_types::TurnContext::Independent),
    ] {
        let line = format!("turn-context = \"{value}\"\n");
        let (parsed, rendered) = round_trip(&format!("{GOLDEN}{line}"));
        assert_eq!(parsed.agent().turn_context, Some(elected), "{value}");
        assert!(rendered.contains(&line), "{rendered}");
    }
}

/// **`bash`'s table and policy survive the published declaration**
/// (`weaver-types-Spec` section 2), so a load of the published copy reads what
/// the operator wrote, and both configs' tables stand together.
///
/// Perturbation: drop `bash` from the tables `Writer::shell_con` writes, or
/// from the policies, and the round trip loses it.
#[test]
fn bashs_table_and_policy_survive_the_published_declaration() {
    let electing = GOLDEN
        .replace("tool-set = []", "tool-set = [\"bash\", \"run_python\"]")
        .replace(
            "state-management.tools = {}",
            "state-management.tools.bash.clock-ms = 240000\n\
             state-management.tools.bash.measurement-ref = \"fixture-bash\"\n\
             state-management.tools.run_python.clock-ms = 1000\n\
             state-management.tools.run_python.measurement-ref = \"fixture-python\"",
        );
    let lines = "shell-con.bash.processes = 17\nshell-con.python.processes = 18\n";
    let (parsed, rendered) = round_trip(&format!("{electing}{lines}"));
    let table = parsed
        .agent()
        .shell_con
        .as_ref()
        .expect("the table is kept");
    assert_eq!(table.bash.as_ref().unwrap().processes, Some(17));
    assert_eq!(table.python.as_ref().unwrap().processes, Some(18));
    for line in [
        "shell-con.bash.processes = 17",
        "shell-con.python.processes = 18",
        "state-management.tools.bash.clock-ms = 240000",
        "state-management.tools.bash.measurement-ref = \"fixture-bash\"",
    ] {
        assert!(rendered.contains(line), "{line}:\n{rendered}");
    }
    assert!(!rendered.contains("shell-con = {}"), "{rendered}");
    let (parsed, rendered) = round_trip(&format!("{electing}shell-con.bash = {{}}\n"));
    let table = parsed.agent().shell_con.as_ref().expect("the parent");
    assert_eq!(table.bash, Some(Default::default()));
    assert!(rendered.contains("shell-con.bash = {}"), "{rendered}");
    assert!(!rendered.contains("shell-con = {}"), "{rendered}");
}
