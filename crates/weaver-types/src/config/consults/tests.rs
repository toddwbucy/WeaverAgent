//! The further models' judgments, over the declaration parse.

use crate::config::{CONSULTS_BOUND, ConfigError, ConfigErrorKind, parse};

const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

const SAMPLING: &str = "temperature = 0.5\ntop-k = 20\ntop-p = 0.9\n\
                        repetition-penalty = 1.1\nrepetition-window = 64\nseed = 7\n";

fn declaration(top: &str, decoder_artifact: &str, consults: &str) -> String {
    format!(
        "session = \"s-1\"\ntool-set = []\n{top}\n\
         [spu-instruction.decoder]\n\
         residual-readout-election = false\ntunable-values = {{}}\n\
         [spu-instruction.decoder.model-binding]\n\
         artifact = \"{decoder_artifact}\"\ndevices = [0]\n\
         sha256 = \"{DIGEST}\"\nfile-type = \"bf16\"\n\
         [gate-instruction.access-rule]\n\
         allowed-uids = [1000]\nallowed-gids = []\ndenied-uids = [1701]\n\
         {consults}"
    )
}

fn consult(name: &str, device: u32, artifact: &str) -> String {
    format!(
        "[spu-instruction.consults.{name}.model-binding]\n\
         artifact = \"{artifact}\"\ndevices = [{device}]\n\
         sha256 = \"{DIGEST}\"\nfile-type = \"q8_0\"\n\
         [spu-instruction.consults.{name}.tunable-values]\n\
         context-capacity = 8192\n{SAMPLING}"
    )
}

/// One consult named `second` on a card of its own.
fn one() -> String {
    consult("second", 1, "/models/x.gguf")
}

fn refusal(case: &str, source: &str) -> ConfigError {
    match parse(source) {
        Ok(_) => panic!("{case}: parsed"),
        Err(refusal) => refusal,
    }
}

fn assert_refused(case: &str, source: &str, kind: ConfigErrorKind, field: &str) {
    let refused = refusal(case, source);
    assert_eq!(
        (refused.kind, refused.field.map(|field| field.0)),
        (kind, Some(field.to_string())),
        "{case}"
    );
}

fn edited(from: &str, to: &str) -> String {
    let consults = one();
    assert_eq!(consults.matches(from).count(), 1, "{from}");
    declaration("", "/models/d.gguf", &consults.replace(from, to))
}

#[test]
fn a_named_consult_parses_under_its_name() {
    let config = parse(&declaration("", "/models/d.gguf", &one())).expect("parses");
    let consult = &config.spu_instruction.consults["second"];
    assert_eq!(consult.model_binding.artifact.0, "/models/x.gguf");
    assert_eq!(consult.tunable_values["context-capacity"], 8192.0);
    for name in ["a", "a-1", &"a".repeat(32)] {
        parse(&declaration("", "d", &consult_on_own_card(name))).expect(name);
    }
}

fn consult_on_own_card(name: &str) -> String {
    consult(name, 1, "/models/x.gguf")
}

/// Every line and declaration that stands today keeps its bytes.
#[test]
fn a_section_with_no_consult_writes_no_key() {
    let config = parse(&declaration("", "/models/d.gguf", "")).expect("parses");
    let wire = serde_json::to_string(&config.spu_instruction).unwrap();
    let standing = format!(
        "{{\"decoder\":{{\"model-binding\":{{\"artifact\":\"/models/d.gguf\",\
         \"devices\":[0],\"sha256\":\"{DIGEST}\",\"file-type\":\"bf16\"}},\
         \"residual-readout-election\":false,\"surprisal-election\":false,\
         \"refeed-permission\":false,\"column-permission\":false,\"tunable-values\":{{}}}}}}"
    );
    assert_eq!(wire, standing);
    let read: crate::config::SpuInstruction = serde_json::from_str(&standing).unwrap();
    assert_eq!(read, config.spu_instruction);
}

#[test]
fn a_name_out_of_its_shape_refuses_without_echoing_it() {
    let long = "a".repeat(33);
    for name in ["\"\"", "1a", "-a", "Second", "a_b", "\"a.b\"", &long] {
        // With no `sha256`, so a later judgment would carry the name.
        let consults = consult_on_own_card(name).replace("sha256", "# sha256");
        assert_refused(
            name,
            &declaration("", "/models/d.gguf", &consults),
            ConfigErrorKind::BadValue,
            "spu-instruction.consults",
        );
    }
}

#[test]
fn a_ninth_consult_refuses() {
    let named = |count: usize| -> String {
        let consults: String = (0..count)
            .map(|at| consult(&format!("m{at}"), at as u32 + 1, "/models/x.gguf"))
            .collect();
        declaration("", "/models/d.gguf", &consults)
    };
    assert_eq!(CONSULTS_BOUND, 8);
    parse(&named(8)).expect("eight");
    assert_refused(
        "nine",
        &named(9),
        ConfigErrorKind::BadValue,
        "spu-instruction.consults",
    );
}

#[test]
fn each_member_is_judged_and_named_in_full() {
    use ConfigErrorKind::{BadValue, MissingField};
    let sha256 = format!("sha256 = \"{DIGEST}\"\n");
    let cases: [(&str, &str, &str, ConfigErrorKind, &str); 12] = [
        (
            "no device",
            "devices = [1]",
            "devices = []",
            BadValue,
            "model-binding.devices",
        ),
        (
            "an adapter",
            "file-type = \"q8_0\"\n",
            "file-type = \"q8_0\"\nadapter = { artifact = \"/a.gguf\", sha256 = \"\", \
             base-blake3 = \"\", scale = 1.0 }\n",
            BadValue,
            "model-binding.adapter",
        ),
        (
            "no sha256",
            &sha256,
            "",
            MissingField,
            "model-binding.sha256",
        ),
        (
            "no file-type",
            "file-type = \"q8_0\"\n",
            "",
            MissingField,
            "model-binding.file-type",
        ),
        (
            "a short sha256",
            &sha256,
            "sha256 = \"0123\"\n",
            BadValue,
            "model-binding.sha256",
        ),
        (
            "an unlisted file-type",
            "\"q8_0\"",
            "\"q4_0\"",
            BadValue,
            "model-binding.file-type",
        ),
        (
            "an empty path",
            "\"/models/x.gguf\"",
            "\"\"",
            BadValue,
            "model-binding.artifact",
        ),
        (
            "a control character",
            "\"/models/x.gguf\"",
            "\"/models/x.gguf\\n\"",
            BadValue,
            "model-binding.artifact",
        ),
        (
            "a value not finite",
            "context-capacity = 8192",
            "context-capacity = inf",
            BadValue,
            "tunable-values.context-capacity",
        ),
        (
            "a sampling value missing",
            "seed = 7\n",
            "",
            BadValue,
            "tunable-values.seed",
        ),
        (
            "a sampling count not one",
            "top-k = 20",
            "top-k = 2.5",
            BadValue,
            "tunable-values.top-k",
        ),
        (
            "a sampling value out of range",
            "top-p = 0.9",
            "top-p = 1.5",
            BadValue,
            "tunable-values.top-p",
        ),
    ];
    for (case, from, to, kind, field) in cases {
        assert_refused(
            case,
            &edited(from, to),
            kind,
            &format!("spu-instruction.consults.second.{field}"),
        );
    }
}

#[test]
fn both_members_of_a_consult_are_required() {
    let consults = one();
    let (binding, values) = consults
        .split_once("[spu-instruction.consults.second.tunable-values]")
        .unwrap();
    for (case, source, field) in [
        ("no values", binding.to_string(), "tunable-values"),
        (
            "no binding",
            format!("[spu-instruction.consults.second.tunable-values]{values}"),
            "model-binding",
        ),
    ] {
        assert_refused(
            case,
            &declaration("", "/models/d.gguf", &source),
            ConfigErrorKind::MissingField,
            field,
        );
    }
    assert_eq!(
        refusal(
            "an unknown key",
            &edited(
                "[spu-instruction.consults.second.tunable-values]",
                "[spu-instruction.consults.second]\nrole = \"x\"\n\
                 [spu-instruction.consults.second.tunable-values]"
            )
        )
        .kind,
        ConfigErrorKind::UnknownField
    );
}

#[test]
fn a_diagnostic_binding_with_a_consult_refuses() {
    let top = "binding-kind = \"diagnostic\"";
    parse(&declaration(top, "/models/d.gguf", "")).expect("with none");
    assert_refused(
        "diagnostic",
        &declaration(top, "/models/d.gguf", &one()),
        ConfigErrorKind::BadValue,
        "spu-instruction.consults",
    );
}

#[test]
fn a_card_is_shared_only_after_a_gguf_with_no_adapter() {
    let devices = "spu-instruction.consults.second.model-binding.devices";
    let sharing = consult("second", 0, "/models/x.gguf");
    parse(&declaration("", "/models/d.gguf", &sharing)).expect("after a GGUF");
    // A card of its own asks nothing of the decoder.
    parse(&declaration("", "/models/folder", &one())).expect("another card");
    assert_refused(
        "a decoder that is no GGUF",
        &declaration("", "/models/folder", &sharing),
        ConfigErrorKind::BadValue,
        devices,
    );
    let adapter = format!(
        "[spu-instruction.decoder.model-binding.adapter]\nartifact = \"/a.gguf\"\n\
         sha256 = \"{DIGEST}\"\nbase-blake3 = \"{DIGEST}\"\nscale = 1.0\n"
    );
    assert_refused(
        "a decoder with an adapter",
        &declaration("", "/models/d.gguf", &format!("{adapter}{sharing}")),
        ConfigErrorKind::BadValue,
        devices,
    );

    // Between consults the order is the names', whatever the file's order.
    let pair = |first: &str, second: &str, device: u32| {
        let consults = consult("second", device, second) + &consult("first", 1, first);
        declaration("", "/models/d.gguf", &consults)
    };
    parse(&pair("/models/a.gguf", "/models/folder", 1)).expect("after a GGUF consult");
    parse(&pair("/models/folder", "/models/b.gguf", 2)).expect("two cards");
    assert_refused(
        "after a consult that is no GGUF",
        &pair("/models/folder", "/models/b.gguf", 1),
        ConfigErrorKind::BadValue,
        devices,
    );
}
