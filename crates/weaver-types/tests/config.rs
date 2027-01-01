//! conforms: types-required-field-refuses
//! conforms: types-unknown-key-refuses
//! conforms: types-config-names-kebab
//!
//! The config-parse tests of `weaver-types-Spec` sections 2 and 5, running only
//! with the `config` feature, which is the parser's whole surface.
#![cfg(feature = "config")]

use weaver_types::{
    BindingKind, ConfigErrorKind, FieldName, REGISTERED_TOOLS, ToolName, TurnContext, parse,
};

fn full_config() -> String {
    // Top-level keys first, then one table per section: TOML reads a bare key
    // after a table header as that table's, so a test adding a top-level key
    // prepends it and a test adding a section appends it.
    concat!(
        "session = \"s-1\"\n",
        "tool-set = []\n",
        "\n",
        "[spu-instruction.decoder]\n",
        "residual-readout-election = false\n",
        "tunable-values = {}\n",
        "\n",
        "[spu-instruction.decoder.model-binding]\n",
        "artifact = \"qwen3-4b-instruct\"\n",
        "devices = [0]\n",
        "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n",
        "file-type = \"bf16\"\n",
        "\n",
        "[gate-instruction.access-rule]\n",
        "allowed-uids = [1000]\n",
        "allowed-gids = []\n",
        "denied-uids = [1701]\n",
    )
    .to_string()
}

/// The operator's kebab-case document parses into the typed surface.
///
/// Perturbation: drop `rename_all = "kebab-case"` from `AgentConfig` and the
/// operator's spellings stop reaching the Rust field names, so
/// `deny_unknown_fields` refuses the first of them. Verified by removing that
/// attribute and watching this test fail at its `expect("parses")` with
/// `ConfigError { field: Some(FieldName("spu-instruction")), kind:
/// UnknownField }`. This target is behind the `config` feature, which is not
/// default, so the run that watches it is
/// `cargo test -p weaver-types --locked --features config --test config`.
#[test]
fn a_complete_config_parses() {
    let config = parse(&full_config()).expect("parses");
    let decoder = &config.spu_instruction.decoder;
    assert_eq!(decoder.model_binding.devices.len(), 1);
    assert!(config.tool_set.is_empty());
    assert!(!decoder.residual_readout_election);
}

/// ModelBinding is a closed object on the live operator TOML path too. The
/// positional form was accepted by the previous derived struct deserializer;
/// this pins the already-landed narrowing without changing parser policy.
#[test]
fn live_toml_model_binding_refuses_positional_array_as_bad_value() {
    let table = "[spu-instruction.decoder.model-binding]\nartifact = \"qwen3-4b-instruct\"\ndevices = [0]\nsha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\nfile-type = \"bf16\"\n";
    let source = full_config().replace(table, "").replace(
        "tunable-values = {}\n",
        "tunable-values = {}\nmodel-binding = [\"/m\", [0]]\n",
    );
    let error =
        parse(&source).expect_err("the live admin parser refuses a positional ModelBinding");
    assert_eq!(error.kind, ConfigErrorKind::BadValue);
    assert_eq!(
        error.field,
        Some(FieldName("spu-instruction.decoder.model-binding".into()))
    );
    // The public parser returns the typed error above. Pin the current lower
    // layer's wording separately; it names JSON even when invoked from TOML.
    let raw = toml::from_str::<weaver_types::AgentConfig>(&source).unwrap_err();
    assert!(raw.message().contains("expected a JSON object"), "{raw}");
}

#[test]
fn live_toml_model_binding_accepts_table_and_inline_object_controls() {
    let table = "[spu-instruction.decoder.model-binding]\nartifact = \"qwen3-4b-instruct\"\ndevices = [0]\nsha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\nfile-type = \"bf16\"\n";
    let inline = full_config().replace(table, "").replace(
        "tunable-values = {}\n",
        "tunable-values = {}\nmodel-binding = { artifact = \"qwen3-4b-instruct\", devices = [0], sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\", file-type = \"bf16\" }\n",
    );
    for source in [full_config(), inline] {
        let config = parse(&source).expect("both named object spellings remain admitted");
        assert_eq!(
            config.spu_instruction.decoder.model_binding.artifact.0,
            "qwen3-4b-instruct"
        );
        assert_eq!(
            config.spu_instruction.decoder.model_binding.devices,
            vec![weaver_types::DeviceOrdinal(0)]
        );
    }
}

/// **Both earlier forms of the identity refuse by name**, per
/// `weaver-types-Spec` section 2 on the operator's ruling of 2026-10-06 that
/// the system prompt is state: the inline `identity` table of before
/// 2026-10-02 and the `identity-file` key of #57 are each a key no organ
/// registers, so a declaration written under either fails its parse naming it
/// rather than seating a prefix state does not hold. Perturbation: register
/// either name on `DecoderInstruction` again and its case parses.
#[test]
fn both_earlier_identity_forms_refuse_by_name() {
    for (key, line) in [
        (
            "identity",
            "identity = [{ role = \"system\", content = [{ type = \"text\", text = \"old\" }] }]\n",
        ),
        ("identity-file", "identity-file = \"system-prompt.md\"\n"),
    ] {
        let source = full_config().replace(
            "residual-readout-election = false\n",
            &format!("residual-readout-election = false\n{line}"),
        );
        let err = parse(&source).expect_err("refuses");
        assert_eq!(err.kind, ConfigErrorKind::UnknownField, "{key}");
        assert_eq!(err.field, Some(FieldName(key.into())), "{key}");
    }
}

/// **A refusal names the field the parser met, never text the operator wrote.**
/// The parse sorts the error by its message, and the error's display also
/// quotes the offending lines of the declaration, so a text the operator
/// wrote that itself reads like a refusal would otherwise be read as one.
///
/// Perturbation: classify the error's display instead of its bare message and
/// the decoy in the artifact's name is named in place of the missing field.
/// Watched under exactly that change.
#[test]
fn a_refusal_names_the_parsers_field_and_not_the_operators_text() {
    // The missing field and the decoy share one line, so the display quotes
    // the decoy ahead of the message it sorts: the binding as an inline table
    // naming the decoy and omitting its devices.
    let source = full_config()
        .replace(
            "[spu-instruction.decoder.model-binding]\nartifact = \"qwen3-4b-instruct\"\ndevices = [0]\nsha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\nfile-type = \"bf16\"\n",
            "",
        )
        .replace(
            "tunable-values = {}\n",
            "tunable-values = {}\nmodel-binding = { artifact = \"missing field `decoy`\", sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\", file-type = \"bf16\" }\n",
        );
    let err = parse(&source).expect_err("refuses");
    assert_eq!(err.kind, ConfigErrorKind::MissingField);
    assert_eq!(err.field, Some(FieldName("devices".into())));
}

/// A missing required field refuses the parse, run separately for the
/// residual-readout election, since it is the one a builder is most likely to
/// make optional.
///
/// Perturbation: make the field `Option` with a default and this parse
/// succeeds - an operator who stated no readout has silently declined it.
/// Watched to fail under exactly that change.
#[test]
fn missing_residual_readout_election_refuses() {
    let source = full_config().replace("residual-readout-election = false\n", "");
    let err = parse(&source).expect_err("refuses");
    assert_eq!(err.kind, ConfigErrorKind::MissingField);
    assert_eq!(
        err.field,
        Some(FieldName("residual-readout-election".into()))
    );
}

/// Every field of the declared surface is required, not only the elected one.
#[test]
fn missing_model_binding_refuses() {
    let source = full_config().replace(
        "[spu-instruction.decoder.model-binding]\nartifact = \"qwen3-4b-instruct\"\ndevices = [0]\nsha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\nfile-type = \"bf16\"\n",
        "",
    );
    let err = parse(&source).expect_err("refuses");
    assert_eq!(err.kind, ConfigErrorKind::MissingField);
}

/// **The gate's rule names at most 16 gids** (`weaver-types-Spec` section 3,
/// the operator's ruling of 2026-12-17): sixteen parse, a seventeenth refuses
/// `BadValue` naming `gate-instruction.access-rule.allowed-gids`, so a frame's
/// groups never outgrow the line bound's derivation. Perturbation: let the
/// bound pass one more, or count nothing, and the seventeenth parses.
#[test]
fn the_gate_rule_names_at_most_sixteen_gids() {
    let with = |count: u32| {
        let gids: Vec<String> = (0..count).map(|at| (3000 + at).to_string()).collect();
        full_config().replace(
            "allowed-gids = []",
            &format!("allowed-gids = [{}]", gids.join(", ")),
        )
    };
    let config = parse(&with(16)).expect("sixteen gids parse");
    assert_eq!(
        config
            .gate_instruction
            .expect("a gate")
            .access_rule
            .allowed_gids
            .len(),
        16
    );
    let err = parse(&with(17)).expect_err("a seventeenth refuses");
    assert_eq!(err.kind, ConfigErrorKind::BadValue);
    assert_eq!(
        err.field,
        Some(FieldName(
            "gate-instruction.access-rule.allowed-gids".into()
        ))
    );
}

/// A field no organ registered refuses rather than being ignored: a mistyped
/// `tool-set` must not vanish.
///
/// Perturbation: remove `deny_unknown_fields` from `AgentConfig` and the
/// mistyped key parses as unknown and is discarded, while the real field,
/// optional since #29, silently reads as no tool - the exact failure the
/// rejection exists to prevent. Watched to fail under exactly that removal.
#[test]
fn unknown_key_refuses() {
    let source = full_config().replace("tool-set =", "tool-sets =");
    let err = parse(&source).expect_err("refuses");
    assert_eq!(
        err.kind,
        ConfigErrorKind::UnknownField,
        "the mistyped key itself must be the refusal, not the hole it left"
    );
    assert_eq!(err.field, Some(FieldName("tool-sets".into())));
}

/// **A name given twice refuses**, per `weaver-types-Spec` section 2, which takes
/// the document as TOML 1.0: at the top level, as a table's second header and
/// inside an inline table, each `Malformed`, so no value is chosen in silence.
/// Perturbation: drop a line whose key stood before, ahead of the read, and the
/// second session parses.
#[test]
fn a_name_given_twice_refuses() {
    let full = full_config();
    let inline = "tunable-values = { seed = 1, seed = 2 }";
    for (case, source) in [
        ("a key", format!("session = \"again\"\n{full}")),
        (
            "a table",
            format!("{full}\n[gate-instruction.access-rule]\n"),
        ),
        ("inline", full.replace("tunable-values = {}", inline)),
    ] {
        assert_ne!(source, full, "{case}");
        let err = parse(&source).expect_err(case);
        assert_eq!(err.kind, ConfigErrorKind::Malformed, "{case}");
    }
}

/// A declaration that holds every table of the grammar.
fn every_table() -> String {
    let digest = "a".repeat(64);
    let base = full_config()
        .replace("tool-set = []", "tool-set = [\"run_python\"]")
        .replace(
            "tunable-values = {}",
            "tunable-values = { temperature = 0.5 }\nfield-election = { depth = 2 }",
        );
    format!(
        "{base}{}\n\
         [spu-instruction.classify.model-binding]\n\
         artifact = \"labels\"\n\
         devices = [2]\n\n\
         [spu-instruction.consults.second.model-binding]\n\
         artifact = \"x.gguf\"\n\
         devices = [7]\n\
         sha256 = \"{digest}\"\n\
         file-type = \"q8_0\"\n\n\
         [spu-instruction.consults.second.tunable-values]\n\
         temperature = 0.5\n\
         top-k = 20\n\
         top-p = 0.9\n\
         repetition-penalty = 1.1\n\
         repetition-window = 64\n\
         seed = 7\n\n\
         [lifecycle]\n\
         drain-bound = 5\n\n\
         [state-store]\n\
         engine = \"sqlite\"\n\n\
         [state-schema]\n\
         sha256 = \"{digest}\"\n\
         version = 1\n\
         origin = \"here\"\n\n\
         [shell-con]\n\
         clock-max-seconds = 30\n\n\
         [shell-con.python]\n\
         open-files = 64\n",
        adapter_table("1.0"),
    )
}

/// A value of a declaration, written on one line.
fn written(value: &toml::Value) -> String {
    let members = |table: &toml::Table| -> Vec<String> {
        let member = |(key, value)| format!("{key} = {}", written(value));
        table.iter().map(member).collect()
    };
    match value {
        toml::Value::Table(table) => format!("{{ {} }}", members(table).join(", ")),
        toml::Value::Array(values) => {
            let values: Vec<String> = values.iter().map(written).collect();
            format!("[{}]", values.join(", "))
        }
        toml::Value::String(text) => format!("\"{text}\""),
        toml::Value::Integer(number) => number.to_string(),
        toml::Value::Float(number) => format!("{number:?}"),
        toml::Value::Boolean(said) => said.to_string(),
        toml::Value::Datetime(_) => unreachable!("a declaration holds no time"),
    }
}

/// The paths of every table under `table`, a parent before its children.
fn tables(table: &toml::Table, above: &str, found: &mut Vec<String>) {
    for (key, value) in table {
        if let Some(inner) = value.as_table() {
            let path = format!("{above}{key}");
            found.push(path.clone());
            tables(inner, &format!("{path}."), found);
        }
    }
}

/// **Only a table stands where a table belongs** (`weaver-types-Spec` section
/// 2): in the place of each table of the declaration, a number, an empty
/// array, an array of the table's own values and a table of an array each
/// refuse `BadValue` naming the table, a consult's as `spu-instruction.consults`.
/// The deserializer takes an array for a struct's members in their order, and
/// what reads the ranges by key would find no key in it.
///
/// Perturbations, each watched to fail: drop `check_declared_tables` from
/// `parse`; let an array through in it; drop a name from `DECLARED_TABLES`.
/// Three names may go unseen: the two of the consults, which the tables below
/// them name alike, and `state-schema`, which its own check names too.
#[test]
fn only_a_table_stands_where_a_table_belongs() {
    let source = every_table();
    parse(&source).expect("every table together parses");
    let document: toml::Table = source.parse().unwrap();
    let mut paths = Vec::new();
    tables(&document, "", &mut paths);
    assert_eq!(paths.len(), 19, "{paths:?}");
    for path in &paths {
        let (above, last) = path.rsplit_once('.').unwrap_or(("", path));
        let table = path
            .split('.')
            .fold(&document, |at, name| at[name].as_table().unwrap())
            .clone();
        let named = match path.starts_with("spu-instruction.consults") {
            true => "spu-instruction.consults",
            false => path,
        };
        for wrong in [
            toml::Value::Array(table.values().cloned().collect()),
            toml::Value::Array(Vec::new()),
            toml::Value::Integer(1),
            toml::Value::Array(vec![toml::Value::Table(table.clone())]),
        ] {
            let mut document = document.clone();
            let mut at = &mut document;
            for name in above.split('.').filter(|name| !name.is_empty()) {
                at = at.get_mut(name).unwrap().as_table_mut().unwrap();
            }
            at.insert(last.to_string(), wrong.clone());
            let source: String = document
                .iter()
                .map(|(key, value)| format!("{key} = {}\n", written(value)))
                .collect();
            let wrong = written(&wrong);
            let err = parse(&source).expect_err(&format!("{path} = {wrong}"));
            assert_eq!(err.kind, ConfigErrorKind::BadValue, "{path} = {wrong}");
            assert_eq!(err.field, Some(FieldName(named.into())), "{path} = {wrong}");
        }
    }
    // A consult and the classifier take no adapter, in an array as in a table.
    for under in ["consults.second", "classify"] {
        let header = format!("[spu-instruction.{under}.model-binding]\n");
        let source = source.replace(&header, &format!("{header}adapter = []\n"));
        let err = parse(&source).expect_err(under);
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{under}");
    }
}

/// **An engine this build does not provide refuses naming the field**, per
/// `weaver-types-Spec` section 2 and the ruling of 2026-10-05 (#86): every
/// unprovided name, postgres one case among them, refuses `BadValue` naming
/// `state-store.engine`, and so does `none`, retired on the operator's ruling
/// of 2026-12-02 that every agent has a state member; `sqlite` parses.
/// Perturbation: drop the provided-engine check and each refusal names no
/// field; admit `none` in it and its case parses.
#[test]
fn an_engine_this_build_does_not_provide_refuses_naming_the_field() {
    for engine in ["postgres", "mysql", "Sqlite", "", "none"] {
        let refused = parse(&format!(
            "{}\n[state-store]\nengine = \"{engine}\"\n",
            full_config()
        ))
        .unwrap_err();
        assert_eq!(refused.kind, ConfigErrorKind::BadValue, "{engine:?}");
        assert_eq!(
            refused.field,
            Some(weaver_types::FieldName("state-store.engine".to_string())),
            "{engine:?}"
        );
    }
    parse(&format!(
        "{}\n[state-store]\nengine = \"sqlite\"\n",
        full_config()
    ))
    .unwrap_or_else(|e| panic!("sqlite parses: {e:?}"));
}

/// An empty device set is a parse error rather than a default: a binding
/// assigning no device is a declaration the operator did not finish.

#[test]
fn empty_device_set_refuses() {
    let source = full_config().replace("devices = [0]", "devices = []");
    let err = parse(&source).expect_err("refuses");
    assert_eq!(err.kind, ConfigErrorKind::BadValue);
    assert_eq!(err.field, Some(FieldName("model-binding".into())));
}

/// **`permission-mode` is retired** (#29): a declaration still carrying it
/// refuses as an unknown field, by name, the ruling of 2026-10-08 carrying no
/// old layout forward.
///
/// Perturbation: put the field back on `AgentConfig` and this parses. Watched
/// to fail under exactly that restoration.
#[test]
fn retired_permission_mode_refuses() {
    let source = format!("permission-mode = \"ask\"\n{}", full_config());
    let err = parse(&source).expect_err("refuses");
    assert_eq!(err.kind, ConfigErrorKind::UnknownField);
    assert_eq!(err.field, Some(FieldName("permission-mode".into())));
}

/// **`tool-set` elects registered tools only** (#29): `sh` parses, and a name
/// outside `REGISTERED_TOOLS`, the earlier `bash` among them, refuses
/// `BadValue` naming `tool-set`.
///
/// Perturbation: remove the `check_tool_set` call from `parse` and the
/// unregistered names parse. Watched to fail under exactly that removal.
#[test]
fn tool_set_elects_registered_names_only() {
    let shell = parse(&full_config().replace("tool-set = []", "tool-set = [\"sh\"]"))
        .expect("the registered shell parses");
    assert_eq!(shell.tool_set, [weaver_types::ToolName("sh".into())]);
    for unknown in ["bash", "sh2", ""] {
        let source = full_config().replace("tool-set = []", &format!("tool-set = [\"{unknown}\"]"));
        let err = parse(&source).expect_err("refuses");
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{unknown:?}");
        assert_eq!(err.field, Some(FieldName("tool-set".into())), "{unknown:?}");
    }
}

/// **`tool-set` elects each tool once** (`weaver-types-Spec` section 2): a
/// registered name elected twice refuses `BadValue` naming `tool-set`, and
/// two different names parse.
///
/// Perturbation: drop the duplicate check, and the doubled names parse.
#[test]
fn tool_set_elects_each_tool_once() {
    for doubled in [
        r#"["sh", "sh"]"#,
        r#"["run_python", "write_file", "run_python"]"#,
    ] {
        let source = full_config().replace("tool-set = []", &format!("tool-set = {doubled}"));
        let err = parse(&source).expect_err("refuses");
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{doubled}");
        assert_eq!(err.field, Some(FieldName("tool-set".into())), "{doubled}");
    }
    let both = full_config().replace("tool-set = []", r#"tool-set = ["sh", "write_file"]"#);
    parse(&both).expect("two different tools parse");
}

/// **An absent `tool-set` is the empty list** (#29): nothing offered and
/// nothing run, the ruled meaning of the field's absence.
///
/// Perturbation: remove `#[serde(default)]` from `tool_set` and the absence
/// refuses as a missing field. Watched to fail under exactly that removal.
#[test]
fn absent_tool_set_is_empty() {
    let config = parse(&full_config().replace("tool-set = []\n", "")).expect("parses");
    assert!(config.tool_set.is_empty());
}

/// **A diagnostic binding electing `sh` refuses** (#29): it raises no gate,
/// so the shell elected there says nothing true. With the empty set it parses.
///
/// Perturbation: remove the diagnostic arm of `check_tool_set` and the
/// election parses. Watched to fail under exactly that removal.
#[test]
fn diagnostic_binding_electing_the_shell_refuses() {
    let source = format!(
        "binding-kind = \"diagnostic\"\n{}",
        full_config().replace("tool-set = []", "tool-set = [\"sh\"]")
    );
    let err = parse(&source).expect_err("refuses");
    assert_eq!(err.kind, ConfigErrorKind::BadValue);
    assert_eq!(err.field, Some(FieldName("tool-set".into())));
    parse(&format!("binding-kind = \"diagnostic\"\n{}", full_config()))
        .expect("the empty set parses under a diagnostic binding");
}

/// **`trace-sink` is retired and refuses by its name**, per
/// `weaver-types-Spec` section 2 on the operator's approval of 2026-12-17: the
/// trace streams to Weaver Web through the weaver-admin service, and no
/// declaration names where it lands. Each of the three kinds the sink once
/// took refuses `UnknownField` naming `trace-sink`, as a retired `[restore]`
/// does, which admin answers `ConfigInvalid` naming the key.
///
/// Perturbation: give `AgentConfig` back an optional `trace-sink` member and
/// every case parses.
#[test]
fn a_declaration_naming_the_retired_trace_sink_refuses_by_name() {
    for sink in [
        "kind = \"file\"\npath = \"/var/lib/weaver/alpha/trace.ndjson\"\ncreate = true\n",
        "kind = \"pipe\"\npath = \"/var/lib/weaver/alpha/trace.pipe\"\ncreate = false\n",
        "kind = \"socket\"\npath = \"/run/trace.sock\"\n",
    ] {
        let source = format!("{}\n[trace-sink]\n{sink}", full_config());
        let err = parse(&source).expect_err("refuses");
        assert_eq!(err.kind, ConfigErrorKind::UnknownField, "{sink}");
        assert_eq!(err.field, Some(FieldName("trace-sink".into())), "{sink}");
    }
    parse(&full_config()).expect("the declaration without it parses");
}

/// **A tunable value that is not finite refuses the load**, per Spec section 2.
/// The floor judges finiteness because it is true of any value regardless of
/// which parameter carried it, and leaves whether a value suits its parameter
/// to the SPU, which holds the dispositions that say which names are counts.
///
/// Perturbation: drop the `check_tunable_values` call from `parse` and this
/// test fails, `.nan` reaching a sampler through a config that parsed clean.
#[test]
fn a_non_finite_tunable_value_refuses() {
    for bad in ["nan", "inf", "-inf"] {
        let source = full_config().replace(
            "tunable-values = {}\n",
            &format!("tunable-values = {{ temperature = {bad} }}\n"),
        );
        let err = parse(&source).expect_err("refuses");
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{bad} must not parse");
        assert_eq!(
            err.field,
            Some(FieldName("tunable-values.temperature".into())),
            "and the refusal names the value it refused"
        );
    }
}

/// A finite value parses and reaches the declaration, so the check above is
/// refusing the bad case rather than the field.
#[test]
fn a_finite_tunable_value_parses() {
    let source = full_config().replace(
        "tunable-values = {}\n",
        "tunable-values = { temperature = 0.2 }\n",
    );
    let config = parse(&source).expect("parses");
    assert_eq!(
        config
            .spu_instruction
            .decoder
            .tunable_values
            .get("temperature"),
        Some(&0.2f64)
    );
}

/// The binding kind, absent, is None: admin resolves the absence to serving,
/// per `weaver-types-PRD` section 2.1, so every declaration written before
/// the member existed still parses and still means what it always meant -
/// which is the path every fixture in this file exercises.
#[test]
fn an_absent_binding_kind_is_none() {
    let config = parse(&full_config()).expect("parses");
    assert_eq!(config.binding_kind, None);
}

/// A diagnostic declaration parses without a gate instruction: the kind is
/// stated, the instruction is absent, and the parse accepts both because it
/// checks each field alone.
#[test]
fn a_diagnostic_declaration_parses_without_a_gate_instruction() {
    let source = format!(
        "binding-kind = \"diagnostic\"\n{}",
        full_config().replace(
            "[gate-instruction.access-rule]\nallowed-uids = [1000]\nallowed-gids = []\ndenied-uids = [1701]\n",
            "",
        )
    );
    let config = parse(&source).expect("parses");
    assert_eq!(
        config.binding_kind,
        Some(weaver_types::BindingKind::Diagnostic)
    );
    assert_eq!(config.gate_instruction, None);
}

/// A diagnostic declaration carrying a gate instruction still parses, because
/// the cross-field rule is admin's at inventory rather than the parse's, per
/// `weaver-types-Spec` section 2. The parse yielding the pair is what lets
/// admin refuse it with the field named, before any unit starts.
#[test]
fn the_kind_gate_disagreement_is_the_inventorys_not_the_parses() {
    let source = format!("binding-kind = \"diagnostic\"\n{}", full_config());
    let config = parse(&source).expect("parses");
    assert_eq!(
        config.binding_kind,
        Some(weaver_types::BindingKind::Diagnostic)
    );
    assert!(config.gate_instruction.is_some());
}

/// **The default election's spelling is the Spec's**: every kind, no
/// payload path, which a schema with no `[election]` and a diagnostic
/// binding resolve to (`weaver-admin-Spec` section 4).
#[test]
fn the_default_election_is_every_kind_and_no_path() {
    assert_eq!(
        weaver_types::StateElection::default(),
        weaver_types::StateElection {
            all_kinds: true,
            keys: Vec::new(),
            carried: Vec::new(),
        },
    );
}

/// The Python loop's declaration key retires with its worker (#180).
/// Both an ordinary path and an empty value refuse by name, rather than
/// silently selecting the compiled loop. Without the key the same input parses.
/// Perturbation: restore loop_file to AgentConfig and this fails.
#[test]
fn the_retired_loop_file_refuses_by_name() {
    parse(&full_config()).expect("the compiled loop needs no file election");
    for value in ["/etc/weaver/agents/alpha.loop.py", ""] {
        let source = format!("loop-file = {value:?}\n{}", full_config());
        let error = parse(&source).expect_err("the loop-file key is retired");
        assert_eq!(error.kind, ConfigErrorKind::UnknownField);
        assert_eq!(error.field, Some(FieldName("loop-file".into())));
    }
}

/// **`[restore]` retires from the declaration**, per `weaver-types-Spec`
/// section 2 on the operator's answer of 2026-12-02: a declaration carrying
/// the table, in its save-point form or the older record form, refuses
/// `UnknownField` naming `restore`, so a key left behind never names state.
/// The same declaration without it parses. Perturbation: put the field back
/// on `AgentConfig` and the save-point form parses.
#[test]
fn a_declaration_carrying_restore_refuses_by_name() {
    parse(&full_config()).expect("parses");
    for table in [
        "[restore]\nsave-point = \"20261006T221404Z-ab12cd.save-point\"\n",
        "[restore]\nrecord = \"/var/lib/weaver/s-1.ndjson\"\n",
        "[restore]\n",
    ] {
        let err = parse(&format!("{}\n{table}", full_config())).expect_err("refuses");
        assert_eq!(err.kind, ConfigErrorKind::UnknownField, "{table:?}");
        assert_eq!(err.field, Some(FieldName("restore".into())), "{table:?}");
    }
}

/// **`[runner]` is shell-con's table under its earlier name**, and a
/// declaration that carries it refuses `UnknownField` naming `runner`, in a
/// text that says `[shell-con]`. Perturbation: drop the arm in `ConfigError`'s
/// `Display` and the text names no table.
#[test]
fn a_declaration_carrying_the_runner_table_refuses_naming_shell_con() {
    parse(&full_config()).expect("parses");
    for table in ["[runner]\nclock-seconds = 60\n", "[runner]\n"] {
        let err = parse(&format!("{}\n{table}", full_config())).expect_err("refuses");
        assert_eq!(err.kind, ConfigErrorKind::UnknownField, "{table:?}");
        assert_eq!(err.field, Some(FieldName("runner".into())), "{table:?}");
        assert!(err.to_string().contains("[shell-con]"), "{err}");
    }
}

/// **`[state-election]` retires from the declaration**, per
/// `weaver-types-Spec` section 2 (#775): the election is the laid schema's
/// `[election]`, so a declaration carrying the table, whole, partial or
/// empty, refuses `UnknownField` naming `state-election`, as `[restore]`
/// does, and the same declaration without it parses. Perturbation: put the
/// field back on `AgentConfig` and the whole table parses.
#[test]
fn a_declaration_carrying_state_election_refuses_by_name() {
    parse(&full_config()).expect("parses");
    for table in [
        concat!(
            "[state-election]\nall-kinds = true\nkeys = [\n",
            "  { kind = \"message.user\", paths = [\"content\"] },\n]\n",
        ),
        "[state-election]\nall-kinds = true\n",
        "[state-election]\n",
    ] {
        let err = parse(&format!("{}\n{table}", full_config())).expect_err("refuses");
        assert_eq!(err.kind, ConfigErrorKind::UnknownField, "{table:?}");
        assert_eq!(
            err.field,
            Some(FieldName("state-election".into())),
            "{table:?}"
        );
    }
}

/// The classify role is optional by presence, per `weaver-types-Spec`
/// section 2 as of the classifier act: absence parses as the operator
/// declaring no classifier, presence requires the binding whole, and an
/// unknown key inside the section refuses like any other.
#[test]
fn the_classify_role_is_optional_by_presence() {
    let without = parse(&full_config()).expect("parses");
    assert!(without.spu_instruction.classify.is_none());

    let with = format!(
        concat!(
            "{}\n[spu-instruction.classify.model-binding]\n",
            "artifact = \"modernbert-base-zeroshot\"\n",
            "devices = [0]\n",
        ),
        full_config()
    );
    let config = parse(&with).expect("parses with the role");
    let classify = config.spu_instruction.classify.expect("present");
    assert_eq!(
        classify.model_binding.devices,
        vec![weaver_types::DeviceOrdinal(0)]
    );

    assert_eq!(classify.max_tokens, None);

    // The longest text it takes, which is the operator's to lower.
    let limited = |value: &str| {
        parse(&with.replace(
            "[spu-instruction.classify.model-binding]",
            &format!(
                "[spu-instruction.classify]\nmax-tokens = {value}\n\n\
                 [spu-instruction.classify.model-binding]"
            ),
        ))
    };
    let config = limited("2048").expect("parses with the limit");
    let classify = config.spu_instruction.classify.expect("present");
    assert_eq!(classify.max_tokens, Some(2048));
    let zero = limited("0").expect_err("a classifier that takes no text");
    assert!(matches!(zero.kind, ConfigErrorKind::BadValue), "{zero:?}");
    assert_eq!(zero.field.expect("named").0, "classify.max-tokens");
    for wrong in ["-1", "2048.5", "\"2048\""] {
        let error = limited(wrong).expect_err(wrong);
        assert!(matches!(error.kind, ConfigErrorKind::BadValue), "{error:?}");
    }

    let missing_binding = format!("{}\n[spu-instruction.classify]\n", full_config());
    let err = parse(&missing_binding).expect_err("a present section is whole");
    assert!(matches!(err.kind, ConfigErrorKind::MissingField), "{err:?}");

    let unknown_key = format!(
        concat!(
            "{}\n[spu-instruction.classify]\n",
            "threshold = 0.5\n",
            "\n[spu-instruction.classify.model-binding]\n",
            "artifact = \"modernbert-base-zeroshot\"\n",
            "devices = [0]\n",
        ),
        full_config()
    );
    let err = parse(&unknown_key).expect_err("an unknown key inside the section refuses");
    assert!(matches!(err.kind, ConfigErrorKind::UnknownField), "{err:?}");
}

/// **An absent field election renders no member**, per the act's own rule
/// that an absence is absent rather than null. The instruction is
/// serialized into the enter directive, so a null here would put an
/// explicit nothing on the seam where the shape means absence.
#[test]
fn an_absent_field_election_renders_nothing() {
    let config = parse(&full_config()).expect("parses");
    assert_eq!(
        config.spu_instruction.decoder.field_election, None,
        "the standing fixture declares none"
    );
    // The rendering half is the seam's: the instruction is serialized into
    // the enter directive, and `skip_serializing_if` is what keeps an
    // absence absent there rather than an explicit null.
    let rendered = serde_json::to_string(&config.spu_instruction).expect("renders");
    assert!(
        !rendered.contains("field-election") && !rendered.contains("field_election"),
        "no member for an absent election: {rendered}"
    );
}

/// A declared election parses whole and survives the round trip.
#[test]
fn a_declared_field_election_carries_its_depth() {
    let source = full_config().replace(
        "residual-readout-election = false\n",
        "residual-readout-election = false\nfield-election = { depth = 50 }\n",
    );
    let config = parse(&source).expect("parses");
    let election = config
        .spu_instruction
        .decoder
        .field_election
        .expect("present");
    assert_eq!(election.depth, 50);
}

/// **A declaration written before the surprisal election parses, and reads
/// as declining the vector.** The field takes `serde(default)` because the
/// election elects a reading out rather than in, per `weaver-spu-PRD`
/// section 13.12, so the absent member and an explicit `false` mean the
/// same thing to this crate. What keeps them distinguishable to a consumer
/// is the record rather than this struct: the `load` event carries the
/// election as a member serialized even when false.
#[test]
fn an_absent_surprisal_election_declines_the_vector() {
    let config = parse(&full_config()).expect("parses");
    assert!(
        !config.spu_instruction.decoder.surprisal_election,
        "the standing fixture predates the election and declines it"
    );
}

/// A declared election parses, and the kebab spelling is the file's.
#[test]
fn a_declared_surprisal_election_parses() {
    let source = full_config().replace(
        "residual-readout-election = false\n",
        "residual-readout-election = false\nsurprisal-election = true\n",
    );
    let config = parse(&source).expect("parses");
    assert!(
        config.spu_instruction.decoder.surprisal_election,
        "the operator elected the vector"
    );
}

/// **A misspelled election refuses rather than defaulting quietly.** The
/// instruction denies unknown fields, so an operator who writes
/// `surprisal-elections` is told, where a permissive parse would hand back
/// a declaration that reads as declining the vector it asked for.
#[test]
fn a_misspelled_surprisal_election_refuses() {
    let source = full_config().replace(
        "residual-readout-election = false\n",
        "residual-readout-election = false\nsurprisal-elections = true\n",
    );
    assert!(
        parse(&source).is_err(),
        "an unknown member refuses rather than being ignored"
    );
}

/// A diagnostic declaration, this tree's own data in the grammar of
/// `weaver-types-Spec` section 2 on the ruling of 2026-10-06: no identity at
/// all, the replay's identity being the preloaded record's own.
const DIAGNOSTIC_DECLARATION: &str = include_str!("fixtures/derived-surrogate.toml");

/// **A diagnostic declaration parses and carries no identity**, per
/// `weaver-types-Spec` section 2: the kind stated, no gate instruction, and
/// nothing of a prompt in it. The fixture is WeaverAgent's own and names no
/// WeaverAnalysis commit, on the operator's ruling of 2026-10-05 (#76) that
/// WeaverAnalysis conforms to the trace this repository produces.
#[test]
fn a_diagnostic_declaration_parses_and_carries_no_identity() {
    let config = parse(DIAGNOSTIC_DECLARATION).expect("the diagnostic declaration parses");
    assert_eq!(
        config.binding_kind,
        Some(weaver_types::BindingKind::Diagnostic)
    );
    assert!(config.gate_instruction.is_none());
    assert!(
        !DIAGNOSTIC_DECLARATION.contains("identity"),
        "the declaration says how the agent is built and nothing of who it is"
    );
}

/// **A path carrying a control character refuses, naming its field**, per
/// `weaver-types-Spec` section 2: every reader in the suite must agree on what
/// a path is, and a control character is where they part. A trailing newline
/// is the case that parted them, a shell dropping what this parse keeps. The
/// declaration's paths are the bindings' artifacts: the decoder's base and
/// adapter and the classifier's base.
///
/// Perturbation: remove the `check_declared_paths` call from `parse` and every
/// refusing case below parses.
#[test]
fn a_path_carrying_a_control_character_refuses_by_name() {
    let base = "artifact = \"qwen3-4b-instruct\"";
    let adapter = "artifact = \"/models/adapter.gguf\"";
    let classify = concat!(
        "\n[spu-instruction.classify.model-binding]\n",
        "artifact = \"modernbert-base-zeroshot\"\n",
        "devices = [0]\n",
    );
    let declared = format!("{}{}{classify}", full_config(), adapter_table("1.0"));
    assert_eq!(declared.matches(base).count(), 1);
    for control in ["\\n", "\\u0007", "\\t", "\\u007F"] {
        for (field, written, plain) in [
            ("decoder.model-binding.artifact", "qwen3-4b-instruct", base),
            (
                "decoder.model-binding.adapter.artifact",
                "/models/adapter.gguf",
                adapter,
            ),
            (
                "classify.model-binding.artifact",
                "modernbert-base-zeroshot",
                "artifact = \"modernbert-base-zeroshot\"",
            ),
        ] {
            let source = declared.replace(plain, &format!("artifact = \"{written}{control}\""));
            let err = parse(&source).expect_err("refuses");
            assert_eq!(err.kind, ConfigErrorKind::BadValue, "{field} {control}");
            assert_eq!(
                err.field,
                Some(FieldName(format!("spu-instruction.{field}"))),
                "{control}"
            );
        }
    }
    // A path with no control character parses as it did: a space, a quote and
    // a non-ASCII character are not control characters.
    let plain = declared.replace(adapter, "artifact = \"/models/a b \\\"c\\\" \u{e9}.gguf\"");
    parse(&plain).expect("a path without a control character parses");
}

/// **The `[lifecycle]` table bounds the graceful unload, and its absence leaves
/// it unbounded**, per `weaver-types-Spec` section 2 (the lifecycle act,
/// 2026-10-09): both bounds parse, each a whole number of seconds above zero.
#[test]
fn both_lifecycle_bounds_parse() {
    let source = full_config() + "\n[lifecycle]\ndrain-bound = 30\nwind-down-bound = 60\n";
    let config = parse(&source).expect("parses");
    // Named by its public path: the field's type is re-exported with the
    // rest of the declaration's (Codex on #112), a compile pin.
    let lifecycle: weaver_types::Lifecycle = config.lifecycle.expect("the table is present");
    assert_eq!(lifecycle.drain_bound, Some(30));
    assert_eq!(lifecycle.wind_down_bound, Some(60));
}

/// A declaration with no `[lifecycle]` table carries no bound at all.
#[test]
fn an_absent_lifecycle_table_is_none() {
    assert_eq!(parse(&full_config()).expect("parses").lifecycle, None);
}

/// **Each lone bound is held independently**: a drain bound alone leaves the
/// wind-down absent. Perturbation: copy the drain bound into the wind-down
/// field and this fails.
#[test]
fn a_lone_drain_bound_parses_with_the_other_absent() {
    let source = full_config() + "\n[lifecycle]\ndrain-bound = 30\n";
    let lifecycle = parse(&source).expect("parses").lifecycle.expect("present");
    assert_eq!(lifecycle.drain_bound, Some(30));
    assert_eq!(lifecycle.wind_down_bound, None);
}

/// A wind-down bound alone leaves the drain absent.
#[test]
fn a_lone_wind_down_bound_parses_with_the_other_absent() {
    let source = full_config() + "\n[lifecycle]\nwind-down-bound = 60\n";
    let lifecycle = parse(&source).expect("parses").lifecycle.expect("present");
    assert_eq!(lifecycle.drain_bound, None);
    assert_eq!(lifecycle.wind_down_bound, Some(60));
}

/// **A zero, a negative or a non-integer bound refuses `BadValue` naming the
/// key**, per `weaver-types-Spec` section 2. Perturbation: admit zero and the
/// first case parses.
#[test]
fn a_bound_that_is_not_whole_seconds_above_zero_refuses_naming_the_key() {
    for (key, value) in [
        ("drain-bound", "0"),
        ("wind-down-bound", "0"),
        ("drain-bound", "-5"),
        ("wind-down-bound", "1.5"),
        ("drain-bound", "\"30\""),
    ] {
        let source = full_config() + &format!("\n[lifecycle]\n{key} = {value}\n");
        let err = parse(&source).expect_err("refuses");
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{key} = {value}");
        assert_eq!(
            err.field,
            Some(FieldName(format!("lifecycle.{key}"))),
            "{key} = {value} is refused by its own name"
        );
    }
}

/// An unknown key in the table refuses as every table's does.
#[test]
fn an_unknown_lifecycle_key_refuses() {
    let source = full_config() + "\n[lifecycle]\ndrain-bounds = 30\n";
    let err = parse(&source).expect_err("refuses");
    assert_eq!(err.kind, ConfigErrorKind::UnknownField);
}

/// **`turn-context` elects whether a turn sees the turns before it**, per
/// `weaver-types-Spec` section 2 (#423): both values parse, and a silent
/// declaration parses to `None`, which admin resolves to `continuous` at the
/// enter.
///
/// Perturbation: map `independent` onto `Continuous` in the enum's serde
/// spelling and the second case fails; move `#[default]` onto `Independent`
/// and the resolution of the silent declaration fails. Watched to fail under
/// each.
#[test]
fn turn_context_parses_both_values_and_absence_is_none() {
    let silent = parse(&full_config()).expect("parses").turn_context;
    assert_eq!(silent, None);
    // Admin's resolution at the enter, `unwrap_or_default()`: the absence
    // means `continuous`, what every load did before the election.
    assert_eq!(silent.unwrap_or_default(), TurnContext::Continuous);
    for (value, elected) in [
        ("continuous", TurnContext::Continuous),
        ("independent", TurnContext::Independent),
    ] {
        // A top-level key is prepended, per `full_config`'s note.
        let source = format!("turn-context = \"{value}\"\n") + &full_config();
        assert_eq!(
            parse(&source).expect("parses").turn_context,
            Some(elected),
            "{value}"
        );
    }
}

/// **A value outside the two refuses `BadValue` naming `turn-context`**, per
/// `weaver-types-Spec` section 2, rather than the deserializer's unnamed
/// refusal.
///
/// Perturbation: drop `check_turn_context` from `parse` and every case still
/// refuses, but unnamed, so the name assertion fails; admit `"fresh"` in the
/// check and as a serde alias and the first case parses. Watched to fail
/// under both.
#[test]
fn a_third_turn_context_refuses_naming_the_key() {
    for value in ["\"fresh\"", "\"Independent\"", "\"\"", "true", "1"] {
        let source = format!("turn-context = {value}\n") + &full_config();
        let err = parse(&source).expect_err("refuses");
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{value}");
        assert_eq!(
            err.field,
            Some(FieldName("turn-context".to_string())),
            "{value} is refused by the key's own name"
        );
    }
}

/// The ADP-1 table, appended after the base binding's table.
fn adapter_table(scale: &str) -> String {
    format!(
        "\n[spu-instruction.decoder.model-binding.adapter]\n\
         artifact = \"/models/adapter.gguf\"\n\
         sha256 = \"{}\"\n\
         base-blake3 = \"{}\"\n\
         scale = {scale}\n",
        "a".repeat(64),
        "b".repeat(64),
    )
}

fn adapted(table: &str) -> String {
    format!("{}{table}", full_config())
}

/// **The adapter table parses** (ADP-1, ADP-6 "The table parses"): the four
/// members give `Some`, no table gives `None`, and an integer scale reads as
/// 1.0, stored as f32.
///
/// Perturbation: make the field required (drop its `default`) and the
/// base-only declaration refuses as a missing field. Watched to fail under it.
#[test]
fn the_adapter_table_parses_and_its_absence_is_none() {
    let base = parse(&full_config()).expect("base-only parses");
    assert_eq!(base.spu_instruction.decoder.model_binding.adapter, None);

    let config = parse(&adapted(&adapter_table("0.7"))).expect("adapted parses");
    let adapter = config
        .spu_instruction
        .decoder
        .model_binding
        .adapter
        .expect("the table is present");
    assert_eq!(adapter.artifact.0, "/models/adapter.gguf");
    assert_eq!(adapter.sha256, "a".repeat(64));
    assert_eq!(adapter.base_blake3, "b".repeat(64));
    assert_eq!(adapter.scale, 0.7_f32);

    let integer = parse(&adapted(&adapter_table("1"))).expect("an integer scale parses");
    let scale = integer
        .spu_instruction
        .decoder
        .model_binding
        .adapter
        .unwrap()
        .scale;
    assert_eq!(scale, 1.0_f32);
}

/// **Presence is all or nothing** (ADP-1, ADP-6): a table missing any one
/// member refuses naming it, a digest of the wrong shape or a scale that is
/// not finite or is below 0 refuses `BadValue` naming the member, and an
/// unknown key refuses.
///
/// Perturbation: default any member (`#[serde(default)]` on it) and its
/// missing case parses; drop `check_adapters` from `parse` and the shape
/// cases parse. Watched to fail under each.
#[test]
fn a_partial_or_malformed_adapter_table_refuses() {
    for member in ["artifact", "sha256", "base-blake3", "scale"] {
        let table: String = adapter_table("1.0")
            .lines()
            .filter(|line| !line.starts_with(&format!("{member} = ")))
            .map(|line| format!("{line}\n"))
            .collect();
        let err = parse(&adapted(&table)).expect_err(member);
        assert_eq!(err.kind, ConfigErrorKind::MissingField, "{member}");
        assert_eq!(err.field, Some(FieldName(member.into())), "{member}");
    }
    let bad = |from: &str, to: &str, member: &str| {
        let table = adapter_table("1.0").replace(from, to);
        let err = parse(&adapted(&table)).expect_err(member);
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{member}: {to}");
        assert_eq!(
            err.field,
            Some(FieldName(format!("model-binding.adapter.{member}"))),
            "{to}"
        );
    };
    let a64 = "a".repeat(64);
    let b64 = "b".repeat(64);
    bad(&a64, &"a".repeat(63), "sha256");
    bad(&a64, &"A".repeat(64), "sha256");
    bad(&b64, &"b".repeat(65), "base-blake3");
    bad(&b64, &"g".repeat(64), "base-blake3");
    bad("scale = 1.0", "scale = nan", "scale");
    bad("scale = 1.0", "scale = inf", "scale");
    bad("scale = 1.0", "scale = 1e39", "scale");
    // A negative declared scale refuses as a per-call one does (the adapter
    // scale amendment SCL-1), and 0 of either sign stands for the base model.
    bad("scale = 1.0", "scale = -0.5", "scale");
    bad("scale = 1.0", "scale = -1", "scale");
    for zero in ["0", "0.0", "-0.0"] {
        let table = adapter_table("1.0").replace("scale = 1.0", &format!("scale = {zero}"));
        parse(&adapted(&table)).unwrap_or_else(|err| panic!("scale = {zero}: {err:?}"));
    }

    let unknown = adapter_table("1.0") + "alpha = 16.0\n";
    let err = parse(&adapted(&unknown)).expect_err("unknown key");
    assert_eq!(err.kind, ConfigErrorKind::UnknownField);
    assert_eq!(err.field, Some(FieldName("alpha".into())));
}

/// **An adapter is the decoder's alone** (ADP-0): a table on the classify
/// binding refuses naming it rather than parsing into a load that ignores it.
///
/// Perturbation: drop the classify arm of `check_adapters` and this parses.
/// Watched to fail under exactly that removal.
#[test]
fn an_adapter_on_the_classify_binding_refuses() {
    let source = format!(
        "{}\n[spu-instruction.classify.model-binding]\nartifact = \"/models/scorer\"\ndevices = [0]\n{}",
        full_config(),
        adapter_table("1.0").replace("decoder.model-binding", "classify.model-binding")
    );
    let err = parse(&source).expect_err("refuses");
    assert_eq!(err.kind, ConfigErrorKind::BadValue);
    assert_eq!(
        err.field,
        Some(FieldName("classify.model-binding.adapter".into()))
    );
    // The control: the same classify binding without the table parses.
    let control = format!(
        "{}\n[spu-instruction.classify.model-binding]\nartifact = \"/models/scorer\"\ndevices = [0]\n",
        full_config()
    );
    parse(&control).expect("a classify binding without an adapter parses");
}

/// A declaration whose decoder carries `values` as its tunable values.
fn with_tunables(values: &str) -> weaver_types::DecoderInstruction {
    let text = full_config().replace(
        "tunable-values = {}\n",
        &format!("tunable-values = {{ {values} }}\n"),
    );
    parse(&text).expect("parses").spu_instruction.decoder
}

const SIX: &str = "temperature = 0.7, top-k = 40, top-p = 0.95, repetition-penalty = 1.1, \
                   repetition-window = 64, seed = 451234785645";

/// **The six defaults read whole, and each refuses by name**, per
/// `weaver-coordinator-Spec` section 6.1: a missing name, a count that is not
/// one, or a value outside its range in `weaver-spu-Spec` section 8 refuses
/// naming `tunable-values.<name>`, and nothing is defaulted. The parser itself
/// requires none of them, the harness being the reader that judges them.
///
/// Perturbation: default a missing name in `sampling_defaults`, cast a count
/// before judging it, or judge a real only after narrowing it, and the matching
/// case fails.
#[test]
fn the_sampling_defaults_read_whole_and_refuse_by_name() {
    let read = with_tunables(SIX)
        .sampling_defaults()
        .expect("the six read");
    assert_eq!(
        read,
        weaver_types::Sampling {
            temperature: 0.7,
            top_k: 40,
            top_p: 0.95,
            repetition_penalty: 1.1,
            repetition_window: 64,
            seed: 451_234_785_645,
        }
    );
    assert!(
        with_tunables("").sampling_defaults().is_err(),
        "the parser requires none, the reader all"
    );
    for name in weaver_types::SAMPLING_DEFAULT_NAMES {
        let without: Vec<&str> = SIX
            .split(", ")
            .filter(|pair| !pair.starts_with(&format!("{name} ")))
            .collect();
        assert_eq!(
            with_tunables(&without.join(", ")).sampling_defaults(),
            Err(FieldName(format!("tunable-values.{name}"))),
            "{name} missing"
        );
    }
    for (name, value) in [
        ("top-k", "40.5"),
        ("top-k", "-1"),
        ("top-k", "4294967296"),
        ("repetition-window", "2147483648"),
        ("seed", "0.5"),
        ("temperature", "-0.1"),
        ("top-p", "0"),
        ("top-p", "1.5"),
        ("repetition-penalty", "0"),
        // Judged as written, before the narrowing to `f32` rounds it in
        // range or to the greedy zero.
        ("top-p", "1.00000001"),
        ("temperature", "1e-50"),
        // A nonzero value narrowing to zero refuses for every real, the two
        // whose range excludes zero as well as `temperature`.
        ("top-p", "1e-50"),
        ("repetition-penalty", "1e-50"),
        // In range as written and narrowing past `f32`'s range to infinity:
        // the narrowed set's judgement refuses it.
        ("temperature", "1e39"),
        ("repetition-penalty", "1e39"),
    ] {
        let replaced: Vec<String> = SIX
            .split(", ")
            .map(|pair| {
                if pair.starts_with(&format!("{name} ")) {
                    format!("{name} = {value}")
                } else {
                    pair.to_string()
                }
            })
            .collect();
        assert_eq!(
            with_tunables(&replaced.join(", ")).sampling_defaults(),
            Err(FieldName(format!("tunable-values.{name}"))),
            "{name} = {value}"
        );
    }
}

/// **The admit forwards the session parameters and none of the six**, per
/// `weaver-coordinator-spu-contract` section 2.
///
/// Perturbation: retain every name in `without_sampling_defaults` and this
/// fails on the first sampling name.
#[test]
fn the_forwarded_instruction_holds_no_sampling_name() {
    let decoder = with_tunables(&format!(
        "{SIX}, context-capacity = 4096, max-tokens-per-turn = 512"
    ));
    let forwarded = decoder.without_sampling_defaults();
    assert_eq!(
        forwarded
            .tunable_values
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["context-capacity", "max-tokens-per-turn"]
    );
    assert_eq!(
        weaver_types::DecoderInstruction {
            tunable_values: decoder.tunable_values.clone(),
            ..forwarded.clone()
        },
        decoder,
        "nothing else moves"
    );
}

/// **`seeding` is no kind a declaration states** (`weaver-types-Spec` section
/// 4): the `Seeding` binding is the run admin's `install-state` stands, so
/// `binding-kind = "seeding"` refuses `BadValue`, as any kind outside the
/// two does, while `diagnostic` parses.
///
/// Perturbation: add a `Seeding` variant to `BindingKind`, and the parse
/// stands.
#[test]
fn a_declaration_stating_seeding_refuses() {
    let err =
        parse(&format!("binding-kind = \"seeding\"\n{}", full_config())).expect_err("refuses");
    assert_eq!(err.kind, ConfigErrorKind::BadValue);
    parse(&format!("binding-kind = \"diagnostic\"\n{}", full_config()))
        .expect("a stated kind of the two parses");
}

/// The base members' lines in [`full_config`], one at a time.
const SHA256_LINE: &str =
    "sha256 = \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n";
const FILE_TYPE_LINE: &str = "file-type = \"bf16\"\n";

/// **The serving decode binding requires both base members**, per
/// `weaver-types-Spec` section 2 on the operator's ruling of 2026-12-09: a
/// missing one refuses `MissingField` naming its whole path, and nothing
/// defaults. Perturbation: answer `None => {}` for the serving binding in
/// `check_base_members` and both cases parse.
#[test]
fn a_serving_decode_binding_missing_a_base_member_refuses() {
    for (line, member) in [(SHA256_LINE, "sha256"), (FILE_TYPE_LINE, "file-type")] {
        let source = full_config().replace(line, "");
        let err = parse(&source).expect_err("a serving binding declares its base");
        assert_eq!(err.kind, ConfigErrorKind::MissingField, "{member}");
        assert_eq!(
            err.field,
            Some(FieldName(format!(
                "spu-instruction.decoder.model-binding.{member}"
            ))),
            "{member}"
        );
    }
}

/// **The diagnostic binding takes neither member and parses**, per
/// `weaver-types-Spec` section 2: WeaverAnalysis derives it from a record that
/// carries no SHA-256. Perturbation: drop the `diagnostic` arm in
/// `check_base_members` and it refuses `MissingField`.
#[test]
fn a_diagnostic_binding_missing_both_base_members_parses() {
    let source = format!(
        "binding-kind = \"diagnostic\"\n{}",
        full_config()
            .replace(SHA256_LINE, "")
            .replace(FILE_TYPE_LINE, "")
    );
    let config = parse(&source).expect("a diagnostic binding needs neither member");
    let binding = &config.spu_instruction.decoder.model_binding;
    assert_eq!((&binding.sha256, &binding.file_type), (&None, &None));
}

/// **A base member of another shape refuses `BadValue` naming it**: a digest
/// of 63 characters, one in upper case, an empty list, and a name outside the
/// list. Perturbation: answer `true` from `base_member_shaped` and each
/// parses (the 63-character digest and the empty list) or refuses without a
/// field (the upper-case digest and the unlisted name, at serde).
#[test]
fn a_base_member_of_another_shape_refuses_naming_it() {
    let upper = SHA256_LINE.replace("abcdef", "ABCDEF");
    let short = SHA256_LINE.replacen('0', "", 1);
    for (line, replacement, member) in [
        (SHA256_LINE, short.as_str(), "sha256"),
        (SHA256_LINE, upper.as_str(), "sha256"),
        (SHA256_LINE, "sha256 = []\n", "sha256"),
        (FILE_TYPE_LINE, "file-type = \"fp32\"\n", "file-type"),
    ] {
        let source = full_config().replace(line, replacement);
        let err = parse(&source).expect_err("the member's shape is judged");
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{replacement}");
        assert_eq!(
            err.field,
            Some(FieldName(format!(
                "spu-instruction.decoder.model-binding.{member}"
            ))),
            "{replacement}"
        );
    }
}

/// **The digest is one string or a list, and every listed name parses**, per
/// `weaver-types-Spec` section 2. Perturbation: drop the list arm of
/// `base_member_shaped` and the list refuses.
#[test]
fn a_digest_list_and_every_listed_file_type_parse() {
    let digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let list = full_config().replace(
        SHA256_LINE,
        &format!("sha256 = [\"{digest}\", \"{digest}\"]\n"),
    );
    let config = parse(&list).expect("a list of digests parses");
    assert_eq!(
        config.spu_instruction.decoder.model_binding.sha256,
        Some(weaver_types::BaseDigest::Shards(vec![
            digest.to_owned(),
            digest.to_owned()
        ]))
    );
    for kind in weaver_types::FileType::ALL {
        let source = full_config().replace(
            FILE_TYPE_LINE,
            &format!("file-type = \"{}\"\n", kind.name()),
        );
        let config = parse(&source).expect("a listed name parses");
        assert_eq!(
            config.spu_instruction.decoder.model_binding.file_type,
            Some(kind)
        );
    }
}

/// **The classify binding carries neither member**, per `weaver-types-Spec`
/// section 2, until the classify act: either refuses `BadValue` naming
/// `classify.model-binding.<member>`. Perturbation: drop the classify arm of
/// `check_base_members` and both parse.
#[test]
fn a_base_member_on_the_classify_binding_refuses() {
    for (line, member) in [(SHA256_LINE, "sha256"), (FILE_TYPE_LINE, "file-type")] {
        let source = format!(
            "{}\n[spu-instruction.classify.model-binding]\nartifact = \"/models/scorer\"\ndevices = [0]\n{line}",
            full_config()
        );
        let err = parse(&source).expect_err("the classify binding carries neither");
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{member}");
        assert_eq!(
            err.field,
            Some(FieldName(format!("classify.model-binding.{member}"))),
            "{member}"
        );
    }
}

const SCHEMA_SHA: &str = "89abcdef0123456789abcdef0123456789abcdef0123456789abcdef01234567";

fn with_schema(table: &str) -> String {
    format!("{}\n[state-schema]\n{table}", full_config())
}

/// **`[state-schema]` may be absent and parses whole where present**, per
/// `weaver-types-Spec` section 2: a new agent's declaration names no schema
/// until admin lays one. Its version runs to the largest integer TOML holds.
#[test]
fn a_state_schema_is_absent_or_whole() {
    assert_eq!(parse(&full_config()).expect("parses").state_schema, None);
    let source = with_schema(&format!(
        "sha256 = \"{SCHEMA_SHA}\"\nversion = 9223372036854775807\norigin = \"sv-0123456789abcdef\"\n"
    ));
    let schema = parse(&source)
        .expect("parses")
        .state_schema
        .expect("present");
    assert_eq!(schema.sha256, SCHEMA_SHA);
    assert_eq!(schema.version, i64::MAX as u64);
    assert_eq!(schema.origin, "sv-0123456789abcdef");
}

/// **A diagnostic declaration carrying `[state-schema]` refuses `BadValue`
/// naming it**: a diagnostic enter names no schema. The same table on a
/// serving declaration parses. Perturbation: drop the kind's rule from
/// `check_state_schema` and the diagnostic source parses.
#[test]
fn a_diagnostic_declaration_carrying_a_state_schema_refuses() {
    let table = format!("sha256 = \"{SCHEMA_SHA}\"\nversion = 1\norigin = \"o\"\n");
    parse(&with_schema(&table)).expect("a serving declaration takes it");
    let source = format!("binding-kind = \"diagnostic\"\n{}", with_schema(&table));
    let error = parse(&source).expect_err("refuses");
    assert_eq!(error.kind, ConfigErrorKind::BadValue);
    assert_eq!(error.field, Some(FieldName("state-schema".into())));
}

/// **Each member refuses by its own name**, `state-schema.<member>`, outside
/// its rule, missing or unknown, so admin's `ConfigInvalid` names the member.
/// Perturbation: drop `check_state_schema` from `parse` and the out-of-rule
/// values parse, the deserializer refusing only the type mismatches and
/// those naming no field.
#[test]
fn a_state_schema_member_refuses_by_its_name() {
    let member = |sha: &str, version: &str, origin: &str| {
        with_schema(&format!(
            "sha256 = {sha}\nversion = {version}\norigin = {origin}\n"
        ))
    };
    let sha = format!("\"{SCHEMA_SHA}\"");
    let upper = format!("\"{}\"", SCHEMA_SHA.to_uppercase());
    let short = format!("\"{}\"", &SCHEMA_SHA[1..]);
    let long_origin = format!("\"{}\"", "o".repeat(256));
    for (source, field) in [
        (member(&upper, "1", "\"o\""), "state-schema.sha256"),
        (member(&short, "1", "\"o\""), "state-schema.sha256"),
        (member("1", "1", "\"o\""), "state-schema.sha256"),
        (member(&sha, "0", "\"o\""), "state-schema.version"),
        (member(&sha, "-1", "\"o\""), "state-schema.version"),
        (member(&sha, "\"1\"", "\"o\""), "state-schema.version"),
        (member(&sha, "1", "\"\""), "state-schema.origin"),
        (member(&sha, "1", &long_origin), "state-schema.origin"),
        (member(&sha, "1", "\"a\\tb\""), "state-schema.origin"),
        (member(&sha, "1", "\"\u{e9}\""), "state-schema.origin"),
    ] {
        let error = parse(&source).expect_err("refuses");
        assert_eq!(error.kind, ConfigErrorKind::BadValue, "{source}");
        assert_eq!(error.field, Some(FieldName(field.into())), "{source}");
    }
    let error =
        parse(&with_schema(&format!("sha256 = {sha}\nversion = 1\n"))).expect_err("refuses");
    assert_eq!(error.kind, ConfigErrorKind::MissingField);
    assert_eq!(error.field, Some(FieldName("state-schema.origin".into())));
    let error = parse(&with_schema(&format!(
        "sha256 = {sha}\nversion = 1\norigin = \"o\"\nname = \"x\"\n"
    )))
    .expect_err("refuses");
    assert_eq!(error.kind, ConfigErrorKind::UnknownField);
    assert_eq!(error.field, Some(FieldName("state-schema.name".into())));
    let error = parse(&format!("state-schema = 1\n{}", full_config())).expect_err("refuses");
    assert_eq!(error.kind, ConfigErrorKind::BadValue);
    assert_eq!(error.field, Some(FieldName("state-schema".into())));
}

/// **shell-con's two tools are registered** (`weaver-types-Spec` section 2):
/// `run_python` and `write_file` parse alone and beside the shell.
///
/// Perturbation: drop either name from `REGISTERED_TOOLS` and its election
/// refuses naming `tool-set`.
#[test]
fn the_shell_con_tools_are_registered() {
    for set in [
        "[\"run_python\"]",
        "[\"write_file\"]",
        "[\"sh\", \"run_python\", \"write_file\"]",
    ] {
        let config = parse(&full_config().replace("tool-set = []", &format!("tool-set = {set}")))
            .unwrap_or_else(|err| panic!("{set} parses: {err:?}"));
        assert!(!config.tool_set.is_empty(), "{set}");
    }
}

/// The declaration `deploy/create-agent.sh` writes, made with every tool.
/// `deploy/test_plans.py` holds the script's written text to this file, so a
/// change to either without the other fails there.
const CREATED_AGENT: &str = include_str!("fixtures/created-agent.toml");

/// **A made agent's declaration parses with every set of the registered
/// tools** (`weaver-types-Spec` section 2), the empty one included, each as
/// the script writes it: the elected names in the registered order.
///
/// Perturbations: drop a name from `REGISTERED_TOOLS`, or write the fixture's
/// line after a table header, and this fails.
#[test]
fn a_created_agents_declaration_parses_with_every_tool_set() {
    let every = r#"tool-set = ["sh", "run_python", "write_file"]"#;
    assert_eq!(format!("tool-set = {REGISTERED_TOOLS:?}"), every);
    assert_eq!(CREATED_AGENT.matches(every).count(), 1);
    for mask in 0..1u32 << REGISTERED_TOOLS.len() {
        let set: Vec<&str> = REGISTERED_TOOLS
            .iter()
            .enumerate()
            .filter(|(at, _)| mask & (1 << at) != 0)
            .map(|(_, name)| *name)
            .collect();
        let line = format!("tool-set = {set:?}");
        let config = parse(&CREATED_AGENT.replace(every, &line))
            .unwrap_or_else(|err| panic!("{line} parses: {err:?}"));
        let elected: Vec<&str> = config
            .tool_set
            .iter()
            .map(|ToolName(name)| name.as_str())
            .collect();
        assert_eq!(elected, set, "{line}");
        assert!(matches!(config.binding_kind, Some(BindingKind::Serving)));
        assert!(
            config.shell_con.is_none(),
            "the script writes no [shell-con]"
        );
        assert_eq!(
            (config.tool_answer_bytes, config.turn_tool_seconds),
            (None, None),
            "the script leaves tool-answer-bytes and turn-tool-seconds to their defaults"
        );
    }
}

/// **A diagnostic binding electing a shell-con tool refuses** naming `tool-set`
/// (`weaver-types-Spec` section 2): it raises no gate, so nothing would offer
/// the tool.
///
/// Perturbation: remove the diagnostic arm of `check_tool_set` and both
/// elections parse.
#[test]
fn a_diagnostic_binding_electing_a_shell_con_tool_refuses() {
    for tool in ["run_python", "write_file"] {
        let source = format!(
            "binding-kind = \"diagnostic\"\n{}",
            full_config().replace("tool-set = []", &format!("tool-set = [\"{tool}\"]"))
        );
        let err = parse(&source).expect_err("refuses");
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{tool}");
        assert_eq!(err.field, Some(FieldName("tool-set".into())), "{tool}");
    }
}

/// The `[shell-con]` table's keys, defaults and ranges as `weaver-types-Spec`
/// section 2 states them, written out here rather than read from
/// `SHELL_CON_BOUNDS`, so a slip in that table is caught.
const SHELL_CON_KEYS: [(&str, u64, u64, u64); 7] = [
    ("clock-max-seconds", 240, 1, 3600),
    ("tmp-bytes", 1073741824, 67108864, 34359738368),
    ("shm-bytes", 1073741824, 67108864, 34359738368),
    ("folder-bytes", 4294967296, 67108864, 68719476736),
    ("folder-files", 100000, 1000, 1000000),
    ("store-bytes", 17179869184, 67108864, 1099511627776),
    ("memory-bytes", 8589934592, 1073741824, 137438953472),
];

/// The `[shell-con.python]` table's, written out in the same way.
const PYTHON_KEYS: [(&str, u64, u64, u64); 4] = [
    ("address-space-bytes", 4294967296, 268435456, 68719476736),
    ("processes", 1024, 16, 4096),
    ("open-files", 1024, 64, 65536),
    ("file-size-bytes", 1073741824, 1048576, 17179869184),
];

/// A declaration electing `run_python`, with `[shell-con.python]` appended as
/// given.
fn python_config(table: &str) -> String {
    full_config().replace("tool-set = []", "tool-set = [\"run_python\"]")
        + "\n[shell-con.python]\n"
        + table
}

/// The `python` key's value in force, read by its spelling.
fn resolved_python(bounds: &weaver_types::ResolvedPythonBounds, key: &str) -> u64 {
    match key {
        "address-space-bytes" => bounds.address_space_bytes,
        "processes" => bounds.processes,
        "open-files" => bounds.open_files,
        "file-size-bytes" => bounds.file_size_bytes,
        other => panic!("no key {other}"),
    }
}

/// A declaration electing `run_python`, with `[shell-con]` appended as given.
fn shell_con_config(table: &str) -> String {
    full_config().replace("tool-set = []", "tool-set = [\"run_python\"]")
        + "\n[shell-con]\n"
        + table
}

/// The key's value in force, read by its spelling.
fn resolved(bounds: &weaver_types::ResolvedShellConBounds, key: &str) -> u64 {
    match key {
        "clock-max-seconds" => bounds.clock_max_seconds,
        "tmp-bytes" => bounds.tmp_bytes,
        "shm-bytes" => bounds.shm_bytes,
        "folder-bytes" => bounds.folder_bytes,
        "folder-files" => bounds.folder_files,
        "store-bytes" => bounds.store_bytes,
        "memory-bytes" => bounds.memory_bytes,
        other => panic!("no key {other}"),
    }
}

/// **An absent `[shell-con]` table, and an empty one, resolve to the contract's
/// defaults** (`weaver-types-Spec` section 2).
///
/// Perturbation: change any default in `SHELL_CON_BOUNDS` and its key's
/// assertion fails.
#[test]
fn an_absent_or_empty_shell_con_table_resolves_to_the_defaults() {
    let absent = parse(&full_config().replace("tool-set = []", "tool-set = [\"run_python\"]"))
        .expect("parses");
    assert_eq!(absent.shell_con, None);
    let empty = parse(&shell_con_config("")).expect("an empty table parses");
    assert_eq!(
        empty.shell_con,
        Some(weaver_types::ShellConBounds::default())
    );
    for config in [&absent, &empty] {
        let bounds = weaver_types::ShellConBounds::resolve(config.shell_con.as_ref());
        for (key, default, ..) in SHELL_CON_KEYS {
            assert_eq!(resolved(&bounds, key), default, "{key}");
        }
    }
}

/// **Each key parses at both ends of its range and resolves to the value
/// declared, the other keys keeping their defaults** (`weaver-types-Spec`
/// section 2).
///
/// Perturbation: map a key to the wrong field in `ShellConBounds::resolve`, or
/// narrow a range in `SHELL_CON_BOUNDS`, and that key's case fails.
#[test]
fn each_shell_con_key_parses_at_both_ends_of_its_range() {
    for (key, _, low, high) in SHELL_CON_KEYS {
        for value in [low, high] {
            // The folder and the store are judged together, so the top of
            // the one and the bottom of the other take the second with them.
            // The limit on memory holds the folder and both temporaries, so a
            // large one of those takes it along, and its own low end is under
            // what the three at their least need: the sum's own test has it.
            if (key, value) == ("memory-bytes", low) {
                continue;
            }
            let other_key = match (key, value) {
                ("folder-bytes", v) if v == high => Some(("store-bytes", v)),
                ("store-bytes", v) if v == low => Some(("folder-bytes", v)),
                _ => None,
            };
            let mut table = format!("{key} = {value}\n");
            if let Some((other, v)) = other_key {
                table.push_str(&format!("{other} = {v}\n"));
            }
            let held = |name: &str, default: u64| if key == name { value } else { default };
            let needed = 1073741824
                + held("folder-bytes", 4294967296)
                + held("tmp-bytes", 1073741824)
                + held("shm-bytes", 1073741824);
            let raised = (key != "memory-bytes" && needed > 8589934592).then_some(needed);
            if let Some(needed) = raised {
                table.push_str(&format!("memory-bytes = {needed}\n"));
            }
            let config = parse(&shell_con_config(&table))
                .unwrap_or_else(|err| panic!("{key} = {value} parses: {err:?}"));
            let bounds = weaver_types::ShellConBounds::resolve(config.shell_con.as_ref());
            for (other, default, ..) in SHELL_CON_KEYS {
                let moved = other == key || other_key.is_some_and(|(k, _)| k == other);
                let expected = match raised {
                    Some(needed) if other == "memory-bytes" => needed,
                    _ if moved => value,
                    _ => default,
                };
                assert_eq!(
                    resolved(&bounds, other),
                    expected,
                    "{key} = {value}: {other}"
                );
            }
        }
    }
}

/// **A value outside its key's range, or not a non-negative integer, refuses
/// `BadValue` naming `shell-con.<key>`** (`weaver-types-Spec` section 2).
///
/// Perturbation: remove the `check_shell_con_bounds` call from `parse` and the
/// out-of-range values parse, the others refusing unnamed.
#[test]
fn a_shell_con_value_out_of_range_refuses_naming_its_key() {
    for (key, _, low, high) in SHELL_CON_KEYS {
        for value in [
            (low - 1).to_string(),
            (high + 1).to_string(),
            "-1".to_string(),
            "1.5".to_string(),
            "\"1024\"".to_string(),
        ] {
            let err = parse(&shell_con_config(&format!("{key} = {value}\n")))
                .expect_err(&format!("{key} = {value} refuses"));
            assert_eq!(err.kind, ConfigErrorKind::BadValue, "{key} = {value}");
            assert_eq!(
                err.field,
                Some(FieldName(format!("shell-con.{key}"))),
                "{key} = {value}"
            );
        }
    }
}

/// **A `store-bytes` below `folder-bytes` refuses naming `store-bytes`, each
/// as resolved** (`weaver-types-Spec` section 2), the defaults included.
///
/// Perturbation: drop the comparison in `check_shell_con_bounds` and every
/// refused case parses.
#[test]
fn a_store_smaller_than_the_folder_refuses_naming_the_store() {
    for table in [
        "folder-bytes = 134217728\nstore-bytes = 134217727\n",
        "folder-bytes = 17179869185\n",
        "store-bytes = 4294967295\n",
    ] {
        let err = parse(&shell_con_config(table)).expect_err(table);
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{table}");
        assert_eq!(
            err.field,
            Some(FieldName("shell-con.store-bytes".into())),
            "{table}"
        );
    }
    for table in [
        "folder-bytes = 134217728\nstore-bytes = 134217728\n",
        "folder-bytes = 17179869184\nmemory-bytes = 20401094656\n",
        "store-bytes = 4294967296\n",
    ] {
        parse(&shell_con_config(table)).expect(table);
    }
}

/// **A `memory-bytes` below `folder-bytes`, `tmp-bytes`, `shm-bytes` and 1 GiB
/// together refuses naming it** (`weaver-types-Spec` section 2), each as
/// resolved: the defaults pass, the sum itself passes and one byte under it
/// refuses, at the low end of the key's range too.
///
/// Perturbations: drop the comparison in `check_shell_con_bounds`, or leave
/// the 1 GiB or one of the three out of its sum, and a refused case parses.
#[test]
fn a_memory_limit_below_what_it_holds_refuses_naming_it() {
    parse(&shell_con_config("")).expect("the defaults pass");
    // The three at their least, and then each at its default in turn.
    let least = "folder-bytes = 67108864\ntmp-bytes = 67108864\nshm-bytes = 67108864\n";
    for (table, needed) in [
        (String::new(), 7_u64 << 30),
        ("folder-bytes = 8589934592\n".to_string(), 11 << 30),
        ("tmp-bytes = 4294967296\n".to_string(), 10 << 30),
        ("shm-bytes = 4294967296\n".to_string(), 10 << 30),
        (least.to_string(), (1 << 30) + 3 * 67108864),
    ] {
        parse(&shell_con_config(&format!(
            "{table}memory-bytes = {needed}\n"
        )))
        .unwrap_or_else(|err| panic!("{table}{needed} parses: {err:?}"));
        for short in [needed - 1, 1 << 30] {
            let table = format!("{table}memory-bytes = {short}\n");
            let err = parse(&shell_con_config(&table)).expect_err(&table);
            assert_eq!(err.kind, ConfigErrorKind::BadValue, "{table}");
            assert_eq!(
                err.field,
                Some(FieldName("shell-con.memory-bytes".into())),
                "{table}"
            );
        }
    }
    // The default is judged too: a folder it cannot hold refuses.
    let err =
        parse(&shell_con_config("folder-bytes = 8589934592\n")).expect_err("over the default");
    assert_eq!(err.field, Some(FieldName("shell-con.memory-bytes".into())));
}

/// **Each `[shell-con.python]` key resolves to its default where the table is
/// absent or empty, parses at both ends of its range keeping the others', and
/// refuses past them naming `shell-con.python.<key>`** (`weaver-types-Spec`
/// section 2).
///
/// Perturbations: map a key to the wrong field in `resolve_python`, drop the
/// `python` row from `check_shell_con_bounds`, or change a row of
/// `SHELL_CON_PYTHON_BOUNDS`, and a case fails.
#[test]
fn each_python_key_holds_its_default_and_its_range() {
    let absent = parse(&full_config().replace("tool-set = []", "tool-set = [\"run_python\"]"))
        .expect("parses");
    let empty = parse(&python_config("")).expect("an empty table parses");
    assert!(empty.shell_con.as_ref().unwrap().python.is_some());
    for config in [&absent, &empty] {
        let bounds = weaver_types::ShellConBounds::resolve_python(config.shell_con.as_ref());
        for (key, default, ..) in PYTHON_KEYS {
            assert_eq!(resolved_python(&bounds, key), default, "{key}");
        }
    }
    for (key, _, low, high) in PYTHON_KEYS {
        for value in [low, high] {
            let config = parse(&python_config(&format!("{key} = {value}\n")))
                .unwrap_or_else(|err| panic!("{key} = {value} parses: {err:?}"));
            let bounds = weaver_types::ShellConBounds::resolve_python(config.shell_con.as_ref());
            for (other, default, ..) in PYTHON_KEYS {
                let expected = if other == key { value } else { default };
                assert_eq!(resolved_python(&bounds, other), expected, "{key}: {other}");
            }
        }
        for value in [
            (low - 1).to_string(),
            (high + 1).to_string(),
            "-1".to_string(),
            "1.5".to_string(),
            "\"1024\"".to_string(),
        ] {
            let err = parse(&python_config(&format!("{key} = {value}\n")))
                .expect_err(&format!("{key} = {value} refuses"));
            assert_eq!(err.kind, ConfigErrorKind::BadValue, "{key} = {value}");
            assert_eq!(
                err.field,
                Some(FieldName(format!("shell-con.python.{key}")))
            );
        }
    }
    let err = parse(&python_config("clock-max-seconds = 1\n")).expect_err("refuses");
    assert_eq!(err.kind, ConfigErrorKind::UnknownField);
}

/// **A config's limit in `[shell-con]` refuses as an unknown key does, and the
/// text says where it stands now** (`weaver-types-Spec` section 2), whatever
/// its value.
///
/// Perturbations: drop the moved keys' arm of `check_shell_con_bounds`, and
/// the field is the bare key with no word of the table; drop the arm of
/// `Display`, and the text is the unknown key's alone.
#[test]
fn a_python_limit_in_the_shell_con_table_says_where_it_stands() {
    for (key, default, ..) in PYTHON_KEYS {
        for value in [default.to_string(), "-1".to_string()] {
            let err = parse(&shell_con_config(&format!("{key} = {value}\n"))).expect_err("refuses");
            assert_eq!(err.kind, ConfigErrorKind::UnknownField, "{key}");
            assert_eq!(err.field, Some(FieldName(format!("shell-con.{key}"))));
            assert_eq!(
                err.to_string(),
                format!("unknown field: shell-con.{key}, the key stands in [shell-con.python] now")
            );
        }
    }
}

/// **`[shell-con.python]` without `run_python` refuses `BadValue` naming the
/// table** (`weaver-types-Spec` section 2), and `[shell-con]` with `write_file`
/// alone is right.
///
/// Perturbation: drop the arm from `check_tool_set`, and `write_file`'s case
/// parses.
#[test]
fn a_python_table_without_run_python_refuses() {
    for set in ["[]", "[\"sh\"]", "[\"write_file\"]"] {
        for table in ["", "processes = 2048\n"] {
            let source = full_config().replace("tool-set = []", &format!("tool-set = {set}"))
                + "\n[shell-con.python]\n"
                + table;
            let err = parse(&source).expect_err("refuses");
            assert_eq!(err.kind, ConfigErrorKind::BadValue, "{set}");
            assert_eq!(
                err.field,
                Some(FieldName("shell-con.python".into())),
                "{set}"
            );
        }
    }
    let source = full_config().replace("tool-set = []", "tool-set = [\"write_file\"]")
        + "\n[shell-con]\nclock-max-seconds = 60\n";
    parse(&source).expect("shell-con's own table stands with write_file alone");
}

/// **A key the `[shell-con]` table does not name refuses as an unknown field**
/// (`weaver-types-Spec` section 2), the contract's fixed bounds among them.
///
/// Perturbation: drop `deny_unknown_fields` from `ShellConBounds` and the keys
/// parse.
#[test]
fn an_unknown_shell_con_key_refuses() {
    for key in [
        "process",
        "request-bytes",
        "answer-bytes",
        "code-bytes",
        "file-bytes",
        "capture-bytes",
    ] {
        let err = parse(&shell_con_config(&format!("{key} = 1024\n"))).expect_err("refuses");
        assert_eq!(err.kind, ConfigErrorKind::UnknownField, "{key}");
        assert_eq!(err.field, Some(FieldName(key.into())), "{key}");
    }
}

/// **A `[shell-con]` table where `tool-set` elects neither shell-con tool refuses
/// `BadValue` naming `shell-con`** (`weaver-types-Spec` section 2), the shell
/// alone included; electing either tool admits it.
///
/// Perturbation: remove shell-con arm of `check_tool_set` and the two
/// refusals parse.
#[test]
fn a_shell_con_table_without_a_shell_con_tool_refuses() {
    for set in ["[]", "[\"sh\"]"] {
        let source = full_config().replace("tool-set = []", &format!("tool-set = {set}"))
            + "\n[shell-con]\nfolder-files = 2000\n";
        let err = parse(&source).expect_err("refuses");
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{set}");
        assert_eq!(err.field, Some(FieldName("shell-con".into())), "{set}");
    }
    for tool in ["run_python", "write_file"] {
        let source = full_config().replace("tool-set = []", &format!("tool-set = [\"{tool}\"]"))
            + "\n[shell-con]\nfolder-files = 2000\n";
        let config = parse(&source).unwrap_or_else(|err| panic!("{tool}: {err:?}"));
        assert_eq!(
            config.shell_con.and_then(|table| table.folder_files),
            Some(2000)
        );
    }
}

/// A declaration electing `tools`, with `tool-answer-bytes` as given.
fn answering(tools: &str, value: &str) -> String {
    full_config().replace(
        "tool-set = []",
        &format!("tool-set = {tools}\ntool-answer-bytes = {value}"),
    )
}

/// **`tool-answer-bytes` is one number for every elected tool**
/// (`weaver-types-Spec` section 2, the operator's approval of 2026-12-25):
/// absent it resolves to 16384, and it parses at both ends of its range and
/// between, whichever tool is elected alone. The numbers here are the Spec's,
/// written out, so a slip in `TOOL_ANSWER_BYTES` is caught.
///
/// Perturbations: change the default, and the absent case fails; exclude
/// either end of the range, and that end's case refuses; refuse the key where
/// no shell-con tool is elected, and the shell's cases refuse.
#[test]
fn the_answer_bound_parses_across_its_range_for_any_tool() {
    for tools in [
        "[\"sh\"]",
        "[\"run_python\"]",
        "[\"write_file\"]",
        "[\"sh\", \"run_python\", \"write_file\"]",
    ] {
        let absent = parse(&full_config().replace("tool-set = []", &format!("tool-set = {tools}")))
            .expect("parses");
        assert_eq!(absent.tool_answer_bytes, None, "{tools}");
        assert_eq!(absent.resolved_tool_answer_bytes(), 16_384, "{tools}");
        for value in [1_024, 1_025, 16_384, 61_439, 61_440] {
            let config = parse(&answering(tools, &value.to_string()))
                .unwrap_or_else(|err| panic!("{tools} at {value}: {err:?}"));
            assert_eq!(config.tool_answer_bytes, Some(value), "{tools}");
            assert_eq!(config.resolved_tool_answer_bytes(), value, "{tools}");
        }
    }
}

/// **A value outside the range, or not an integer, refuses `BadValue` naming
/// the key, and so does any value where no tool is elected**
/// (`weaver-types-Spec` section 2).
///
/// Perturbations: drop the range check from `parse`, and the numbers out of
/// range parse; drop the no-tool arm of `check_tool_set`, and the last cases
/// parse.
#[test]
fn an_answer_bound_out_of_range_or_with_no_tool_refuses() {
    let refused = |source: &str, case: &str| {
        let err = parse(source).expect_err(case);
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{case}");
        assert_eq!(
            err.field,
            Some(FieldName("tool-answer-bytes".into())),
            "{case}"
        );
    };
    for tools in ["[\"sh\"]", "[\"run_python\"]"] {
        for value in ["1023", "61441", "0", "-1", "16384.0", "\"16384\"", "true"] {
            refused(&answering(tools, value), &format!("{tools} at {value}"));
        }
    }
    for value in ["1024", "16384", "61440"] {
        refused(&answering("[]", value), &format!("no tool at {value}"));
        let unset = answering("[]", value).replace("tool-set = []\n", "");
        refused(&unset, &format!("no tool-set at {value}"));
    }
}

/// A declaration electing `tools`, with `turn-tool-seconds` as given.
fn timing(tools: &str, value: &str) -> String {
    full_config().replace(
        "tool-set = []",
        &format!("tool-set = {tools}\nturn-tool-seconds = {value}"),
    )
}

/// **`turn-tool-seconds` is one number for a turn, whatever is elected**
/// (`weaver-types-Spec` section 2, the operator's approval of 2026-12-25):
/// absent it resolves to 180, and it parses at both ends of its range and
/// between. It may be under shell-con's `clock-max-seconds`, declared or
/// silent, and nothing refuses. The numbers here are the Spec's, written out,
/// so a slip in `TURN_TOOL_SECONDS` is caught.
///
/// Perturbations: change the default, and the absent case fails; exclude
/// either end of the range, and that end's case refuses.
#[test]
fn the_turns_tool_time_parses_across_its_range_for_any_tool() {
    for tools in [
        "[\"sh\"]",
        "[\"run_python\"]",
        "[\"write_file\"]",
        "[\"sh\", \"run_python\", \"write_file\"]",
    ] {
        let absent = parse(&full_config().replace("tool-set = []", &format!("tool-set = {tools}")))
            .expect("parses");
        assert_eq!(absent.turn_tool_seconds, None, "{tools}");
        assert_eq!(absent.resolved_turn_tool_seconds(), 180, "{tools}");
        for value in [1, 2, 180, 240, 3_599, 3_600] {
            let config = parse(&timing(tools, &value.to_string()))
                .unwrap_or_else(|err| panic!("{tools} at {value}: {err:?}"));
            assert_eq!(config.turn_tool_seconds, Some(value), "{tools}");
            assert_eq!(config.resolved_turn_tool_seconds(), value, "{tools}");
        }
    }
    let under = timing("[\"run_python\"]", "10") + "\n[shell-con]\nclock-max-seconds = 3600\n";
    let config = parse(&under).expect("a turn's time may be under a call's clock");
    assert_eq!(config.resolved_turn_tool_seconds(), 10);
}

/// **A value outside the range, or not an integer, refuses `BadValue` naming
/// the key, and so does any value where no tool is elected**
/// (`weaver-types-Spec` section 2).
///
/// Perturbations: drop the key from `check_tool_bounds`, and the numbers out
/// of range parse; drop it from `check_tool_set`, and the last cases parse.
#[test]
fn a_turns_tool_time_out_of_range_or_with_no_tool_refuses() {
    let refused = |source: &str, case: &str| {
        let err = parse(source).expect_err(case);
        assert_eq!(err.kind, ConfigErrorKind::BadValue, "{case}");
        assert_eq!(
            err.field,
            Some(FieldName("turn-tool-seconds".into())),
            "{case}"
        );
    };
    for tools in ["[\"sh\"]", "[\"run_python\"]"] {
        for value in ["0", "3601", "-1", "180.0", "\"180\"", "true"] {
            refused(&timing(tools, value), &format!("{tools} at {value}"));
        }
    }
    for value in ["1", "180", "3600"] {
        refused(&timing("[]", value), &format!("no tool at {value}"));
        let unset = timing("[]", value).replace("tool-set = []\n", "");
        refused(&unset, &format!("no tool-set at {value}"));
    }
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
    assert_eq!(weaver_types::SHELL_CON_MAX_CLOCK_MS, 3_600_000);
    let (_, _, high) = weaver_types::shell_con_bound("clock-max-seconds");
    assert_eq!(weaver_types::SHELL_CON_MAX_CLOCK_MS, high * 1000);
    for (key, default, low, high) in weaver_types::SHELL_CON_BOUNDS {
        assert_eq!(
            weaver_types::shell_con_bound(key),
            (default, low, high),
            "{key}"
        );
    }
    assert!(std::panic::catch_unwind(|| weaver_types::shell_con_bound("clock-max")).is_err());
}
