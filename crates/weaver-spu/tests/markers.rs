//! conforms: spu-marker-promotion
//!
//! The inbound direction of `weaver-spu-Spec` section 5, bought as section 10
//! asks: every control marker a family renders tokenizes to exactly one token.
//!
//! **A marker that degrades to sub-word text is structure the model reads as
//! prose.** The renderer emits its markers as literal text, and that rendering
//! is faithful only where the tokenizer promotes each literal back to the one
//! control token it stands for. `str_to_token` calls `llama_tokenize` with
//! `parse_special` set, which promotes a literal **iff** the GGUF's tokenizer
//! marks that string special, so the property is a fact about the pairing of a
//! family's renderer with a family's tokenizer and not about either alone.
//!
//! **The load is vocab-only and reaches no device.** `with_vocab_only` reads
//! the header and the tokenizer and stops, so this needs the `gguf` feature and
//! no GPU, which is what the feature comment in `Cargo.toml` says that build
//! exists for. The archived tree's version of this test loaded full weights
//! onto `gpu_id: 0`; nothing here needs weights, and the salvage improves on
//! that rather than carrying it across.
//!
//! **Only the rendered set is asserted.** Promotion is the inbound claim, and a
//! family's parsed markers are matched as text against an emission this crate
//! never tokenizes. Where a parsed marker does not promote, the family module
//! says so at its declaration rather than this test asserting a property the
//! corpus does not claim.
//!
//! **The file also holds the flush declaration's check**, per Spec section 4.4,
//! because it is the other claim a family makes that only an artifact can
//! settle and the probe table is where the artifacts are named. Both tests ask
//! the same question in the same way: the family declares, the artifact
//! answers, and the two must agree.
//!
//! **It also holds the outside-text checks**, per SPU-RENDER, because which
//! texts a vocabulary promotes is the same question asked of the other side: a
//! marker the renderer writes must promote, and the same marker spelled in a
//! tool result, a user's turn or a loop's message must not.
//!
//! **It also holds granite's scale-metadata check**, an explicit instrument
//! that reads the same probe table's granite vocabulary: the four scales the
//! architecture reads must be present and nonzero, per the LoRA loading
//! amendment's family-facts cell.
#![cfg(feature = "gguf")]

use std::path::{Path, PathBuf};

use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::token::LlamaToken;
use llama_cpp_2::token_type::LlamaTokenAttr;
use llama_cpp_2::vocab::LlamaVocab;

use weaver_spu::decoder::backend::TokenId;
use weaver_spu::decoder::gguf::{marker_texts, tokenize_recorded, tokenize_rendered};
use weaver_spu::family::{
    Declaration, FamilyName, REGISTRY, Rendered, gemma4, gpt_oss, granite, llama, mistral3, phi,
    qwen2, render_generation, same_key,
};
use weaver_traits::{ContentBlock, Message, Role, ToolCall, ToolResultBlock};

/// A family, its rendered markers, and where a tokenizer for it is found.
///
/// The paths are defaults an operator overrides with `WEAVER_VOCAB_<FAMILY>`,
/// because a workshop's model layout is not a fact this crate should hold.
struct Probe {
    family: &'static str,
    env: &'static str,
    default_path: &'static str,
    rendered: &'static [&'static str],
}

const PROBES: &[Probe] = &[
    Probe {
        family: "llama",
        env: "WEAVER_VOCAB_LLAMA",
        default_path: "/fastpool/scratch/llama.cpp/models/ggml-vocab-llama-bpe.gguf",
        rendered: llama::RENDERED_MARKERS,
    },
    Probe {
        family: "qwen2",
        env: "WEAVER_VOCAB_QWEN2",
        default_path: "/opt/weaver/models/qwen2.5-0.5b-instruct-q6_k.gguf",
        rendered: qwen2::RENDERED_MARKERS,
    },
    Probe {
        // **Qwen3 is a separate registry key served by the qwen2 module**, so
        // its tokenizer is probed separately. Two keys citing one module is a
        // claim about their markers agreeing, and a claim is worth measuring.
        family: "qwen3",
        env: "WEAVER_VOCAB_QWEN3",
        default_path: "/opt/weaver/models/h-dist/Qwen3-8B-Q5_K_M.gguf",
        rendered: qwen2::RENDERED_MARKERS,
    },
    Probe {
        // **Qwen3's sparse sibling is its own architecture key**, carried for
        // the reason the dense one is and probed against its own tokenizer.
        // Its rendered set is qwen2's exactly, with not even the vision
        // markers the qwen35 artifacts carry.
        family: "qwen3moe",
        env: "WEAVER_VOCAB_QWEN3MOE",
        default_path: "/opt/weaver/models/h-dist/Qwen3-30B-A3B-Q5_K_M.gguf",
        rendered: qwen2::RENDERED_MARKERS,
    },
    Probe {
        // **Qwen3.5 declares its own architecture and renders the same ChatML
        // scaffolding**, so it is probed separately for the reason qwen3 is:
        // two keys citing one module is a claim about their markers agreeing,
        // and a claim is worth measuring. The artifacts on this workshop are
        // community quantizations of Qwen3.6, which declare `qwen35`.
        family: "qwen35",
        env: "WEAVER_VOCAB_QWEN35",
        default_path: "/bulk-store/models/DavidAU--Qwen3.6-40B-Claude-4.6-Opus-Deckard-Heretic-Uncensored-Thinking-NEO-CODE-Di-IMatrix-MAX-GGUF/Qwen3.6-40B-Deck-Opus-NEO-CODE-HERE-2T-OT-IQ2_M.gguf",
        rendered: qwen2::RENDERED_MARKERS,
    },
    Probe {
        // The sparse sibling declares its own architecture again, so the same
        // claim is measured against its own tokenizer rather than assumed from
        // the dense one.
        family: "qwen35moe",
        env: "WEAVER_VOCAB_QWEN35MOE",
        default_path: "/bulk-store/books/models/unsloth--Qwen3.6-35B-A3B-GGUF/Qwen3.6-35B-A3B-UD-IQ1_M.gguf",
        rendered: qwen2::RENDERED_MARKERS,
    },
    Probe {
        family: "gpt-oss",
        env: "WEAVER_VOCAB_GPT_OSS",
        default_path: "/opt/weaver/models/h-dist/gpt-oss-20b-mxfp4.gguf",
        rendered: gpt_oss::RENDERED_MARKERS,
    },
    Probe {
        // **The first family whose rendered set is not only turn markers.** Its
        // generation opener carries a channel pair and its identity prefix
        // carries a BOS, so five strings reach a prompt and all five are
        // measured. Two of them, the channel pair, are `USER_DEFINED` rather
        // than `CONTROL` in this artifact's token table, which is exactly the
        // kind of difference a probe settles and a reading of the template
        // does not.
        //
        // **The measurement was taken on a workshop that does not lay its
        // models out this way**, through the override, against
        // `unsloth--gemma-4-26B-A4B-it-qat-GGUF/` under a home directory. The
        // default follows this table's `/opt/weaver/models` convention rather
        // than naming that box, a default being a convenience and the override
        // being what a run actually rests on:
        //
        //     WEAVER_VOCAB_GEMMA4=<artifact> cargo test -p weaver-spu \
        //       --features gguf --test markers
        //
        // A workshop holding none of these artifacts fails the `probed > 0`
        // guard below rather than reporting a green run over nothing, so the
        // absence is loud wherever it lands.
        family: "gemma4",
        env: "WEAVER_VOCAB_GEMMA4",
        default_path: "/opt/weaver/models/gemma-4-26B-A4B-it-qat-UD-Q4_K_XL.gguf",
        rendered: gemma4::RENDERED_MARKERS,
    },
    Probe {
        // **The census's warning made concrete.** Most Mistral artifacts
        // declare `llama` rather than this architecture: Mistral-Small 3.1,
        // Mistral-Small 3.2 and Magistral-Small all do, and their headers were
        // read before this one was chosen. Devstral-Small-2 declares
        // `mistral3`, so it is what this family can be measured against.
        family: "mistral3",
        env: "WEAVER_VOCAB_MISTRAL3",
        default_path: "/opt/weaver/models/Devstral-Small-2-24B-Instruct-2512-Q4_K_M.gguf",
        rendered: mistral3::RENDERED_MARKERS,
    },
    Probe {
        // **The tag half of the contested phi3 pair**, serving Phi-3.5-mini
        // and Phi-4-mini artifacts. The role tag is built by substitution, so
        // what promotes is the built marker, and the mini's vocabulary holds
        // all three as single CONTROL tokens - and holds no `<|im_start|>` at
        // all, which is what makes the pair unambiguous.
        family: "phi3",
        env: "WEAVER_VOCAB_PHI3_TAG",
        default_path: "/opt/weaver/models/microsoft_Phi-4-mini-instruct-Q4_K_M.gguf",
        rendered: phi::TAG_RENDERED_MARKERS,
    },
    Probe {
        // The separator half, serving Phi-4 14B artifacts. Same architecture
        // string, disjoint markers.
        family: "phi3",
        env: "WEAVER_VOCAB_PHI3_SEP",
        default_path: "/opt/weaver/models/phi-4-Q4_K_S.gguf",
        rendered: phi::SEP_RENDERED_MARKERS,
    },
    Probe {
        // **A hybrid family rendering ChatML.** Its template is
        // `<|im_start|>role\n ... <|im_end|>\n`, qwen2's scaffolding exactly,
        // so it is another key citing that module and the claim that their
        // markers agree is measured here rather than inherited.
        //
        // Its `<think>` pair is `USER_DEFINED` rather than `CONTROL`, as
        // gemma4's channel pair is, but it is outbound: the model emits it and
        // this crate matches it as text, so it is not in the rendered set.
        family: "nemotron_h_moe",
        env: "WEAVER_VOCAB_NEMOTRON_H_MOE",
        default_path: "/opt/weaver/models/NVIDIA-Nemotron-3-Nano-30B-A3B-BF16-heretic.i1-IQ4_XS.gguf",
        rendered: qwen2::RENDERED_MARKERS,
    },
    Probe {
        // **ChatML turn markers and a thought pair the opener renders.** The
        // generation opener ends in `<think></think>`, so the pair is inbound
        // here, unlike the outbound pairs of qwen3 and nemotron_h_moe. Both
        // are `USER_DEFINED` in the artifact's token table and must still
        // promote to one token each.
        family: "granite",
        env: "WEAVER_VOCAB_GRANITE",
        default_path: "/opt/weaver/models/granite-4.2-30b-bf16.gguf",
        rendered: granite::RENDERED_MARKERS,
    },
];

impl Probe {
    /// The vocab to probe, and whether an operator named it.
    ///
    /// **The two are not the same absence.** A default path that is not there
    /// is a workshop without that family's artifact, which leaves the family
    /// unverified and is reported. An overridden path that is not there is an
    /// operator who asked for a vocabulary and got no measurement, which must
    /// not pass quietly.
    fn path(&self) -> (PathBuf, bool) {
        match std::env::var_os(self.env) {
            Some(value) => (PathBuf::from(value), true),
            None => (PathBuf::from(self.default_path), false),
        }
    }
}

/// A string shaped like a marker that no family declares.
///
/// **The control that keeps the assertion from being vacuous.** A tokenizer
/// that returned one token for every input would satisfy the promotion check
/// without promoting anything, so each vocab is also asked for a lookalike it
/// cannot know, and that must come back as more than one token. Without this
/// the test would pass against a tokenizer that had lost its special set
/// entirely.
const LOOKALIKE: &str = "<|not_a_marker_any_family_declares|>";

/// **The backend is a process-global and is initialized once for this binary.**
///
/// `LlamaBackend::init` is a compare-exchange on a static and answers
/// `BackendAlreadyInitialized` to the second caller, so two tests in one binary
/// each initializing their own would make the later one panic on whichever
/// order the harness happened to run them in. The type is a zero-sized proof of
/// initialization, so sharing one costs nothing and both tests take a reference.
fn backend() -> &'static LlamaBackend {
    static BACKEND: std::sync::OnceLock<LlamaBackend> = std::sync::OnceLock::new();
    BACKEND.get_or_init(|| LlamaBackend::init().expect("the llama backend initialises"))
}

fn vocab_only(backend: &LlamaBackend, path: &Path) -> Result<LlamaModel, String> {
    let params = LlamaModelParams::default()
        .with_vocab_only(true)
        .with_n_gpu_layers(0);
    LlamaModel::load_from_file(backend, path, &params).map_err(|error| error.to_string())
}

/// **Every marker a family renders promotes to exactly one token.**
///
/// The failures are collected across every family before the assertion fires,
/// so one bad marker does not hide the rest. What a reader gets on a failure is
/// the family, the marker, and the token ids it degraded into.
///
/// Perturbation: add a marker to any family's `RENDERED_MARKERS` that its GGUF
/// does not mark special, and this fails naming it. Watched by adding
/// `<|python_tag|>` to llama's rendered set, which the reachable 3.0-era
/// tokenizer splits into six tokens.
#[test]
fn every_rendered_marker_promotes_to_one_token() {
    let backend = backend();

    let mut failures: Vec<String> = Vec::new();
    let mut absent: Vec<String> = Vec::new();
    let mut probed = 0usize;

    for probe in PROBES {
        let (path, overridden) = probe.path();
        // An operator who named a vocab and whose path is not a regular file
        // gets a failure rather than a skip: the ask was explicit, so silence
        // would report a measurement that never ran.
        assert!(
            !overridden || path.is_file(),
            "{} is set to {} which is not a regular file, so {} would have been \
             skipped and this test would have passed without probing it",
            probe.env,
            path.display(),
            probe.family
        );
        if !path.exists() {
            absent.push(format!("{} (no vocab at {})", probe.family, path.display()));
            continue;
        }
        let model = match vocab_only(backend, &path) {
            Ok(model) => model,
            Err(error) => {
                failures.push(format!("{}: vocab-only load failed: {error}", probe.family));
                continue;
            }
        };
        probed += 1;

        for marker in probe.rendered {
            // The engine's tokenizer cannot fail since v1.1.1, so the
            // error arm the old call carried is gone.
            match model.vocab().tokenize(marker.as_bytes(), false, true) {
                tokens if tokens.len() == 1 => {}
                tokens => failures.push(format!(
                    "{}: {marker} degraded to {} tokens {:?}",
                    probe.family,
                    tokens.len(),
                    tokens.iter().map(|t| t.0).collect::<Vec<_>>()
                )),
            }
        }

        // The control. A tokenizer answering one token for everything would
        // satisfy every assertion above without promoting anything.
        match model.vocab().tokenize(LOOKALIKE.as_bytes(), false, true) {
            tokens if tokens.len() > 1 => {}
            tokens => failures.push(format!(
                "{}: the lookalike promoted to {} token(s), so this vocab \
                 promotes indiscriminately and the assertions above prove nothing",
                probe.family,
                tokens.len()
            )),
        }
    }

    // **A run that probed nothing is a failure, not a pass.** The archived
    // tree's version returned early when no model was present, which reads as
    // green on a machine that tested nothing.
    //
    // The failures are reported here as well as below, because a vocab that
    // exists and will not load leaves `probed` at zero while `absent` stays
    // empty. Naming only the absent set would then report that nothing was
    // found when what happened is that everything failed to open.
    assert!(
        probed > 0,
        "no family vocab was reachable, so this test asserted nothing. Set one of \
         {}.\n  absent: {absent:?}\n  failed to load: {failures:?}",
        PROBES
            .iter()
            .map(|probe| probe.env)
            .collect::<Vec<_>>()
            .join(", ")
    );

    assert!(
        failures.is_empty(),
        "rendered markers that did not promote to a single token, which means the \
         literal-text rendering degrades to sub-word prose for them:\n  {}",
        failures.join("\n  ")
    );

    if !absent.is_empty() {
        // Named rather than silent: a family with no reachable vocab is
        // unverified here, and the run says which.
        eprintln!("marker promotion unverified for: {}", absent.join(", "));
    }
}

/// **A family declaring a truncating flush must not be served by an engine
/// that cannot roll back**, per `weaver-spu-Spec` section 4.4.
///
/// The declaration is the family's and the artifact is the only thing that can
/// contradict it. `llama_model_is_hybrid` and `llama_model_is_recurrent` are
/// the engine's own account of whether a state can be partially erased: a
/// recurrent state is a running summary rather than a per-position cache, and a
/// hybrid carries recurrent layers beside its attention, so `seq_rm` refuses a
/// partial erase on both. A family declaring `TruncateToPosition` against
/// either is asking for a rollback the engine will not perform.
///
/// **This is the test that was missing when qwen35 and qwen35moe were
/// carried.** Both took `TruncateToPosition` from the qwen2 entry along with
/// the template they legitimately share, and nothing read the two facts
/// together. A marker vocabulary says nothing about how state rolls back.
///
/// Perturbation: set either qwen35 entry's `flush` back to
/// `TruncateToPosition` and this fails naming it. Watched under exactly that.
///
/// **The guard counts declarations read, not vocabularies loaded.** A reachable
/// artifact for a family the registry does not carry yet leaves this test with
/// nothing to contradict, so counting the load would let a run pass having
/// checked no declaration at all - which is exactly what happened while
/// `mistral3` was probed and not yet carried. `verified` is what the assertion
/// reads, and `probed` stays only to tell the two absences apart in the
/// message.
#[test]
fn a_truncating_family_is_not_served_by_an_engine_that_cannot_roll_back() {
    let backend = backend();

    let mut failures: Vec<String> = Vec::new();
    let mut absent: Vec<String> = Vec::new();
    let mut probed = 0usize;
    let mut verified = 0usize;

    for probe in PROBES {
        let (path, overridden) = probe.path();
        assert!(
            !overridden || path.is_file(),
            "{} is set to {} which is not a regular file, so {} would have been \
             skipped and this test would have passed without probing it",
            probe.env,
            path.display(),
            probe.family
        );
        if !path.exists() {
            absent.push(format!("{} (no vocab)", probe.family));
            continue;
        }
        let model = match vocab_only(backend, &path) {
            Ok(model) => model,
            Err(error) => {
                failures.push(format!("{}: vocab-only load failed: {error}", probe.family));
                continue;
            }
        };
        probed += 1;

        // **Resolved the way admission resolves: the artifact's own header,
        // through `select`.** A by-name lookup stopped being enough when
        // architectures became contestable, because a contested name refuses
        // by design and this test would have skipped `llama` and `phi3`
        // forever while their flush claims went unchecked. The header carries
        // both facts selection needs, the architecture and the template, and
        // reading them here is what admission does, so the row this test
        // judges is the row a load would get.
        //
        // **A probe entry for a family the registry does not carry yet is not
        // a failure**, the ordinary mid-act state of probe-before-entry. A
        // contested architecture whose resolution refuses is also unverified
        // rather than failed, because admission would refuse that artifact
        // before any flush ran, and it is named with the refusal so a
        // detector gap reads as what it is.
        let header = {
            let mut pinned = weaver_spu::artifact::pin(&path).expect("a probed artifact pins");
            weaver_spu::artifact::read_header(&mut pinned).expect("a probed header reads")
        };
        assert_eq!(
            header.family,
            FamilyName(probe.family.to_string()),
            "the probe table says {} and the artifact declares {}, so this row \
             names the wrong family",
            probe.family,
            header.family.0,
        );
        let declaration =
            match weaver_spu::family::select(&header.family, header.chat_template.as_deref()) {
                Ok(declaration) => declaration,
                Err(weaver_spu::family::FamilyRefusal::UnknownFamily(_)) => {
                    absent.push(format!("{} (probed, not carried yet)", probe.family));
                    continue;
                }
                Err(refusal) => {
                    absent.push(format!(
                        "{} (carried, unresolvable here: {refusal:?})",
                        probe.family
                    ));
                    continue;
                }
            };

        verified += 1;
        let cannot_roll_back = model.is_hybrid() || model.is_recurrent();
        if declaration.permits_truncation() && cannot_roll_back {
            failures.push(format!(
                "{}: declares a truncating flush, but this artifact is {} and its \
                 engine refuses a partial erase, so the flush would report an \
                 outcome it did not reach",
                probe.family,
                if model.is_recurrent() {
                    "recurrent"
                } else {
                    "hybrid"
                },
            ));
        }
    }

    assert!(
        verified > 0,
        "no carried family's declaration was read against an artifact, so this test \
         asserted nothing. {probed} vocab(s) loaded and none belonged to a carried \
         family. Set one of {}.\n  absent: {absent:?}",
        PROBES
            .iter()
            .map(|probe| probe.env)
            .collect::<Vec<_>>()
            .join(", ")
    );

    assert!(
        failures.is_empty(),
        "flush declarations the artifact contradicts:\n  {}",
        failures.join("\n  ")
    );

    if !absent.is_empty() {
        eprintln!("flush declaration unverified for: {}", absent.join(", "));
    }
}

/// **The granite artifact carries the four scales its architecture reads,
/// each present and nonzero**, per the LoRA loading amendment's family-facts
/// cell.
///
/// The pinned engine reads the residual, embedding and attention scales as
/// optional keys. An absent or zero attention scale falls back to
/// 1/sqrt(head dimension) without a word (`models/granite.cpp`), so a
/// conversion that dropped the key would load and decode under the wrong
/// scale. The logit scale is a required key and is read here beside them.
///
/// What it proves is presence and a nonzero value as llama.cpp prints it, to
/// six decimals: a scale below 5e-7 would read as zero, and a wrong nonzero
/// value passes. Granite 4.2's attention scale, 0.0078125, prints 0.007812.
///
/// An explicit instrument: it reads the probe table's granite vocabulary and
/// fails by name when that file is not there, rather than passing having read
/// nothing. Run it with `WEAVER_VOCAB_GRANITE` set and `--ignored`.
///
/// Perturbation: name a key the artifact does not carry, such as
/// `granite.attention.scale_missing`, and this fails naming it.
#[test]
#[ignore = "needs the granite GGUF; set WEAVER_VOCAB_GRANITE"]
fn granite_carries_its_scale_metadata_present_and_nonzero() {
    let probe = PROBES
        .iter()
        .find(|probe| probe.family == "granite")
        .expect("the probe table carries granite");
    let (path, _) = probe.path();
    assert!(
        path.is_file(),
        "{} names no regular file at {}, so no scale was read",
        probe.env,
        path.display()
    );
    let model = vocab_only(backend(), &path).expect("the granite vocabulary loads");
    let mut failures: Vec<String> = Vec::new();
    for key in [
        "granite.attention.scale",
        "granite.embedding_scale",
        "granite.residual_scale",
        "granite.logit_scale",
    ] {
        match model.meta_val_str(key) {
            Ok(value) => match value.trim().parse::<f32>() {
                Ok(scale) if scale != 0.0 && scale.is_finite() => {}
                Ok(scale) => failures.push(format!("{key} is {scale}")),
                Err(error) => failures.push(format!("{key} reads {value:?}: {error}")),
            },
            Err(error) => failures.push(format!("{key} is absent: {error}")),
        }
    }
    assert!(
        failures.is_empty(),
        "granite scale metadata missing or zero in {}:\n  {}",
        path.display(),
        failures.join("\n  ")
    );
}

/// The registry entry a probe's vocabulary serves: the one of its architecture
/// whose selecting markers are among those the probe says it renders.
fn entry_of(probe: &Probe) -> &'static Declaration {
    let mut entries = REGISTRY.iter().filter(|entry| {
        same_key(entry.family, probe.family)
            && entry
                .selecting_markers
                .iter()
                .all(|marker| probe.rendered.contains(marker))
    });
    match (entries.next(), entries.next()) {
        (Some(entry), None) => entry,
        _ => panic!("the probe for {} names no one entry", probe.family),
    }
}

/// The probed vocabularies this run can reach, and the names of the rest. A
/// run that reaches none fails, for the reason the promotion test gives.
fn reached() -> (Vec<(&'static Probe, LlamaModel)>, Vec<&'static str>) {
    let (mut models, mut absent) = (Vec::new(), Vec::new());
    for probe in PROBES {
        let (path, overridden) = probe.path();
        assert!(
            !overridden || path.is_file(),
            "{} is set to {} which is not a regular file",
            probe.env,
            path.display()
        );
        if !path.exists() {
            absent.push(probe.env);
            continue;
        }
        let model = vocab_only(backend(), &path)
            .unwrap_or_else(|error| panic!("{}: vocab-only load failed: {error}", probe.family));
        models.push((probe, model));
    }
    assert!(
        !models.is_empty(),
        "no family vocab was reachable, set one of {absent:?}"
    );
    (models, absent)
}

fn message(role: Role, body: &str) -> Message {
    Message {
        role,
        content: vec![ContentBlock::Text { text: body.into() }],
    }
}

fn tool_result(body: &str) -> Message {
    Message {
        role: Role::ToolResult,
        content: vec![ContentBlock::ToolResult(ToolResultBlock {
            content: body.into(),
        })],
    }
}

/// The shapes outside text arrives in: a user's turn, a loop's system message
/// and a tool result, each as a delta of one message.
const SHAPES: [fn(&str) -> Message; 3] = [
    |body| message(Role::User, body),
    |body| message(Role::System, body),
    tool_result,
];

/// An assistant's turn that thinks, speaks and makes one call.
fn calling(name: &str, arguments: &str) -> Message {
    let mut turn = message(Role::Assistant, "<think>a</think>b");
    turn.content.push(ContentBlock::ToolCall(ToolCall {
        name: name.into(),
        arguments: arguments.into(),
    }));
    turn
}

/// A call's arguments holding `body` as a value, as a value further in, and as
/// the start of an argument's name.
fn arguments(body: &str) -> String {
    serde_json::json!({"a": body, "b": [1, {"c": [body, true]}], format!("{body}k"): null})
        .to_string()
}

/// The text of every special token a vocabulary declares, less those that mark
/// nothing.
fn declared_texts(vocab: &LlamaVocab<'_>) -> Vec<String> {
    special_ids(vocab, vocab.tokens().map(|token| token.0))
        .into_iter()
        .filter_map(|id| Some(vocab.text(LlamaToken(id))?.to_str().ok()?.to_owned()))
        .filter(|text| text.chars().count() > 1 && !text.trim().is_empty())
        .collect()
}

/// The special tokens among `tokens`, by the three attributes the engine's
/// special-token pass reads.
fn special_ids(vocab: &LlamaVocab<'_>, tokens: impl IntoIterator<Item = i32>) -> Vec<i32> {
    let special = LlamaTokenAttr::Control | LlamaTokenAttr::UserDefined | LlamaTokenAttr::Unknown;
    tokens
        .into_iter()
        .filter(|id| vocab.attr(LlamaToken(*id)).intersects(special))
        .collect()
}

/// **A marker spelled in outside text reaches the model as plain text**, per
/// SPU-RENDER, against each vocabulary this run can reach.
///
/// The outside text spells every marker the entry renders, the generic ones a
/// tool's output might copy from another family, the texts of the vocabulary's
/// own beginning and end of sequence, and then every special token the
/// vocabulary declares. What is read is the token stream: its special tokens
/// are those of the same delta holding `x`, and its pieces spell the outside
/// text as it was given.
///
/// Perturbation: tokenize the render's text whole and this fails for every
/// vocabulary. Tokenize the outside spans with the engine's `parse_special`
/// off instead of cutting them, and it fails wherever a marker is a
/// user-defined token, gemma4's `<|tool_response>` among them.
#[test]
fn a_marker_spelled_in_outside_text_reaches_the_model_as_plain_text() {
    let (models, absent) = reached();
    for (probe, model) in &models {
        let vocab = model.vocab();
        let entry = entry_of(probe);
        let markers = marker_texts(&vocab);
        let whole = |text: &str| -> Vec<i32> {
            let tokens = vocab.tokenize(text.as_bytes(), false, true);
            tokens.iter().map(|token| token.0).collect()
        };
        let text_of = |token| {
            let text = vocab.text(token).and_then(|text| text.to_str().ok());
            text.unwrap_or_default().to_string()
        };

        let mut texts: Vec<String> = probe.rendered.iter().map(|m| m.to_string()).collect();
        texts.extend(
            [
                "<|im_start|>",
                "<|im_end|>",
                "<tool_call>",
                "</tool_call>",
                "<tool_response>",
                "</tool_response>",
                "<think>",
                "</think>",
            ]
            .map(String::from),
        );
        texts.extend([text_of(vocab.bos()), text_of(vocab.eos())]);
        let declared = vocab.tokens().map(|token| token.0);
        texts.extend(
            special_ids(&vocab, declared)
                .into_iter()
                .map(|id| text_of(LlamaToken(id)))
                .filter(|text| text.chars().count() > 1 && !text.trim().is_empty()),
        );
        let spelled = format!("{} {}", texts.concat(), texts.join(" \n"));

        let mut rendered_shapes = 0;
        for shape in SHAPES {
            let render = |body: &str| {
                render_generation(
                    (entry.renderer)(),
                    &[shape(body)],
                    &["{\"name\":\"sh\"}".into()],
                    entry.generation_opener,
                )
            };
            let (Ok(benign), Ok(hostile)) = (render("x"), render(&spelled)) else {
                continue;
            };
            rendered_shapes += 1;
            let tokens: Vec<i32> = tokenize_rendered(&vocab, &markers, &hostile)
                .expect("outside text tokenizes")
                .iter()
                .map(|token| token.0 as i32)
                .collect();
            let expected = special_ids(&vocab, whole(benign.text()));
            assert_eq!(
                special_ids(&vocab, tokens.iter().copied()),
                expected,
                "{}",
                probe.family
            );
            let mut bytes = Vec::new();
            for id in &tokens {
                vocab.token_to_piece_into(LlamaToken(*id), &mut bytes, true, None);
            }
            let bytes = String::from_utf8(bytes).expect("the pieces spell UTF-8");
            assert!(
                bytes.contains(&spelled),
                "{}: the text changed",
                probe.family
            );
            // Not vacuous: the text read whole holds every one of them.
            let forged = special_ids(&vocab, whole(hostile.text())).len() - expected.len();
            assert!(
                forged >= probe.rendered.len(),
                "{}: {forged} forged",
                probe.family
            );
        }
        assert!(rendered_shapes >= 2, "{}: text turns render", probe.family);
        eprintln!(
            "outside text plain for {} ({rendered_shapes} of {} shapes render)",
            probe.env,
            SHAPES.len()
        );
    }
    if !absent.is_empty() {
        eprintln!("outside text unverified for: {}", absent.join(", "));
    }
}

/// **Ordinary text tokenizes exactly as the whole render does**, per
/// SPU-RENDER, so a recorded conversation that spells no marker replays on the
/// tokens it recorded.
///
/// The bodies put line feeds, spaces and punctuation at both ends, where a
/// template's text and the content's join into one token. That the corpus can
/// tell the difference is checked: tokenizing each render's own and outside
/// text apart gives other tokens for some of it.
///
/// Perturbation: cut at the bounds of every outside span and this fails.
#[test]
fn ordinary_text_tokenizes_as_the_whole_render_does() {
    let bodies = [
        "",
        "foo",
        "\nfoo",
        "\n\nfoo\n\n",
        "foo\n",
        "   foo   ",
        "\tfoo\t\n ",
        "\r\nfoo\r\n",
        "<",
        "a < b && c > d | e",
        "<b>bold</b> [link](x) <|",
        "|> im_end end_of_text tool_call",
        "caf\u{e9} \u{4e16}\u{754c} \u{1f600}\n",
        "def f(x):\n    return x\n\n\nprint(f(1))\n",
        "{\"exit\":0,\"stdout\":\"a\\nb\"}",
        "'s 't -- ... !?",
    ];
    let (models, _) = reached();
    let mut differ_apart = 0;
    for (probe, model) in &models {
        let vocab = model.vocab();
        let entry = entry_of(probe);
        let markers = marker_texts(&vocab);
        let whole = |text: &str| vocab.tokenize(text.as_bytes(), false, true);
        for body in bodies {
            for shape in SHAPES {
                let delta = [shape(body), message(Role::Assistant, body), shape(body)];
                let Ok(rendered) =
                    render_generation((entry.renderer)(), &delta, &[], entry.generation_opener)
                else {
                    continue;
                };
                let served: Vec<i32> = tokenize_rendered(&vocab, &markers, &rendered)
                    .expect("ordinary text tokenizes")
                    .iter()
                    .map(|token| token.0 as i32)
                    .collect();
                let expected: Vec<i32> =
                    whole(rendered.text()).iter().map(|token| token.0).collect();
                assert_eq!(served, expected, "{}: {body:?}", probe.family);

                let (mut apart, mut from) = (Vec::new(), 0);
                for span in rendered.outside_spans() {
                    apart.extend(whole(&rendered.text()[from..span.start]));
                    apart.extend(whole(&rendered.text()[span.clone()]));
                    from = span.end;
                }
                apart.extend(whole(&rendered.text()[from..]));
                let apart: Vec<i32> = apart.iter().map(|token| token.0).collect();
                differ_apart += usize::from(apart != expected);
            }
        }
    }
    assert!(differ_apart > 0, "no body here would show a cut at a join");
}

/// **A recorded render gives its recorded tokens again**, per
/// `weaver-spu-Spec` section 4.6, against each vocabulary this run can reach:
/// the string and the identifiers a record holds are enough, where the outside
/// text spells every special token the vocabulary declares and where it spells
/// none. Each shape puts the same markers in the framing, and an assistant's
/// turn holds the model's own copies.
///
/// **Identifiers no reading gives answer the whole text's tokens**, which is
/// what the harness's comparison then reports. One past the vocabulary's end
/// aborts the engine where it is looked up, so that this test ends is the
/// claim that none is.
///
/// Perturbation: answer the whole text's tokens always and the first claim
/// fails for every vocabulary.
#[test]
fn a_recorded_render_gives_its_recorded_tokens_again() {
    let (models, _) = reached();
    for (probe, model) in &models {
        let vocab = model.vocab();
        let entry = entry_of(probe);
        let markers = marker_texts(&vocab);
        let whole = |text: &str| -> Vec<TokenId> {
            let tokens = vocab.tokenize(text.as_bytes(), false, true);
            tokens.iter().map(|token| TokenId(token.0 as u32)).collect()
        };
        let texts = declared_texts(&vocab);
        let rendered = probe.rendered.concat();
        let bodies = [
            texts.concat(),
            texts.join(" \n\n"),
            rendered.repeat(40),
            format!("a{rendered}b  {rendered}\n"),
            "foo \u{2581} cafe\u{301}\n\n".to_string(),
        ];
        let mut plain = 0;
        for body in &bodies {
            for shape in SHAPES {
                let delta = [shape(body), message(Role::Assistant, body), shape(body)];
                let Ok(render) =
                    render_generation((entry.renderer)(), &delta, &[], entry.generation_opener)
                else {
                    continue;
                };
                let recorded = tokenize_rendered(&vocab, &markers, &render).expect("tokenizes");
                let again = |recorded: &[TokenId]| {
                    tokenize_recorded(&vocab, &markers, render.text(), recorded).expect("tokenizes")
                };
                let read_whole = whole(render.text());
                plain += usize::from(recorded != read_whole);
                assert_eq!(again(&recorded), recorded, "{}", probe.family);
                for id in [vocab.n_tokens() as u32, u32::MAX] {
                    let mut foreign = recorded.clone();
                    let middle = foreign.len() / 2;
                    foreign[middle] = TokenId(id);
                    assert_eq!(again(&foreign), read_whole, "{}", probe.family);
                }
                assert_eq!(again(&[]), read_whole, "{}", probe.family);
            }
        }
        assert!(plain >= 8, "{}: {plain} renders held one", probe.family);
        // Many markers read as markers are tokenized in stretches, which
        // changes no token.
        let many = format!("{rendered} x\n").repeat(3000);
        assert_eq!(
            tokenize_recorded(&vocab, &markers, &many, &[]).expect("tokenizes"),
            whole(&many),
            "{}",
            probe.family
        );
    }
}

/// **A marker spelled in a rebuilt call reaches the model as plain text**, per
/// `weaver-spu-Spec` section 5: in a value, in an argument's name and in the
/// call's name, while the wrapper and the thought around it keep the special
/// tokens they had.
///
/// qwen2's form is read against every vocabulary this run can reach, since a
/// ChatML artifact may carry any tokenizer, and so is the form of the entry
/// the vocabulary serves where its renderer builds one of its own. A form that
/// cannot carry a name or a value refuses it, and qwen2's carries them all.
///
/// Perturbation: push a call's strings as the renderer's own and this fails
/// for every vocabulary.
#[test]
fn a_marker_spelled_in_a_rebuilt_call_reaches_the_model_as_plain_text() {
    let (models, _) = reached();
    for (probe, model) in &models {
        let vocab = model.vocab();
        let markers = marker_texts(&vocab);
        let whole = |text: &str| -> Vec<i32> {
            let tokens = vocab.tokenize(text.as_bytes(), false, true);
            tokens.iter().map(|token| token.0).collect()
        };
        let texts = declared_texts(&vocab);
        let spelled = format!("{} {}", texts.concat(), texts.join(" \n"));
        for (own, family) in [
            (false, qwen2::renderer()),
            (true, (entry_of(probe).renderer)()),
        ] {
            let render = |name: &str, arguments: &str| {
                let rendered = render_generation(family, &[calling(name, arguments)], &[], "");
                assert!(own || rendered.is_ok(), "qwen2's form carries any call");
                rendered.ok()
            };
            let Some(benign) = render("sh", &arguments("x")) else {
                continue;
            };
            let expected = special_ids(&vocab, whole(benign.text()));
            let hostile = [
                render("sh", &arguments(&spelled)),
                render(&spelled, &arguments("x")),
                render("sh", &spelled),
            ];
            for hostile in hostile.into_iter().flatten() {
                let tokens: Vec<i32> = tokenize_rendered(&vocab, &markers, &hostile)
                    .expect("the call tokenizes")
                    .iter()
                    .map(|token| token.0 as i32)
                    .collect();
                let held = special_ids(&vocab, tokens.iter().copied());
                assert_eq!(held, expected, "{}", probe.family);
                let mut bytes = Vec::new();
                for id in &tokens {
                    vocab.token_to_piece_into(LlamaToken(*id), &mut bytes, true, None);
                }
                let bytes = String::from_utf8(bytes).expect("the pieces spell UTF-8");
                assert!(bytes.contains(hostile.text()), "{}", probe.family);
                // Not vacuous: the text read whole holds more of them.
                let forged = special_ids(&vocab, whole(hostile.text())).len() - expected.len();
                assert!(forged > 0, "{}: nothing was spelled", probe.family);
            }
        }
    }
}

/// **A rebuilt call that spells no marker tokenizes exactly as the whole
/// render does**, per `weaver-spu-Spec` section 5, over the values real calls
/// hold: code, quotes, line feeds, escapes and characters outside ASCII.
///
/// Perturbation: cut at the bounds of every outside span and this fails.
#[test]
fn an_ordinary_call_tokenizes_as_the_whole_render_does() {
    let bodies = [
        "",
        "ls -la /tmp | grep 'a b' && echo \"done\" > out.txt 2>&1",
        "\n\ndef f(x):\n    return x[\"k\"] if x else None\n\n\nprint(f({'k': 1}))\n",
        "fn main() {\r\n\tprintln!(\"{}\", a < b && c > d);\r\n}",
        "<html><b class=\"x\">bold</b></html> <| |> im_end tool_call",
        "C:\\dir\\n \\\" \u{1}\u{7f}\u{2028}",
        "caf\u{e9} cafe\u{301} \u{4e16}\u{754c} \u{1f600}\u{1f469}\u{200d}\u{1f52c}",
        "   spaced   \t",
        "{\"nested\": \"{\\\"json\\\": [1, 2.50]}\"}",
    ];
    let (models, _) = reached();
    let (mut read, mut differ_apart) = (0, 0);
    for (probe, model) in &models {
        let vocab = model.vocab();
        let markers = marker_texts(&vocab);
        let whole = |text: &str| -> Vec<u32> {
            let tokens = vocab.tokenize(text.as_bytes(), false, true);
            tokens.iter().map(|token| token.0 as u32).collect()
        };
        for body in bodies {
            for (name, arguments) in [("read_file", arguments(body)), ("sh", body.into())] {
                let delta = [
                    message(Role::User, body),
                    calling(name, &arguments),
                    tool_result(body),
                ];
                let rendered =
                    render_generation(qwen2::renderer(), &delta, &[], qwen2::GENERATION_OPENER)
                        .expect("the call renders");
                let served: Vec<u32> = tokenize_rendered(&vocab, &markers, &rendered)
                    .expect("the call tokenizes")
                    .iter()
                    .map(|token| token.0)
                    .collect();
                let expected = whole(rendered.text());
                assert_eq!(served, expected, "{}: {body:?}", probe.family);
                read += 1;

                let (mut apart, mut from) = (Vec::new(), 0);
                for span in rendered.outside_spans() {
                    apart.extend(whole(&rendered.text()[from..span.start]));
                    apart.extend(whole(&rendered.text()[span.clone()]));
                    from = span.end;
                }
                apart.extend(whole(&rendered.text()[from..]));
                differ_apart += usize::from(apart != expected);
            }
        }
    }
    assert!(differ_apart > 0, "no body here would show a cut at a join");
    eprintln!("{read} ordinary calls over {} vocabularies", models.len());
}

/// **A record holding a rebuilt call replays whichever way its text was
/// read**, per `weaver-spu-Spec` section 4.6. One string has three sets of
/// tokens: every marker the marker, from before section 5's rule; the tool's
/// words plain and the call's the marker, from before the rule reached a call;
/// and both plain. The re-feed gives back the one the record holds.
///
/// Perturbation: answer the whole text's tokens always and this fails for
/// every vocabulary.
#[test]
fn a_record_of_a_rebuilt_call_replays_from_before_and_after_the_rule_reached_it() {
    let (models, _) = reached();
    for (probe, model) in &models {
        let vocab = model.vocab();
        let markers = marker_texts(&vocab);
        let texts = declared_texts(&vocab);
        for body in [texts.concat(), format!("a{} b", texts.join(" \n\n"))] {
            let part = |message: Message| {
                render_generation(qwen2::renderer(), &[message], &[], "").expect("renders")
            };
            let (asked, called, answered) = (
                part(message(Role::User, &body)),
                part(calling("sh", &arguments(&body))),
                part(tool_result(&body)),
            );
            let joined = |called: &Rendered| {
                let mut render = asked.clone();
                render.append(called);
                render.append(&answered);
                render
            };
            let after = joined(&called);
            let between = joined(&Rendered::own(called.text()));
            let before = Rendered::own(after.text());
            assert_eq!(between.text(), after.text());
            let mut readings = Vec::new();
            for render in [&before, &between, &after] {
                let recorded = tokenize_rendered(&vocab, &markers, render).expect("tokenizes");
                assert_eq!(
                    tokenize_recorded(&vocab, &markers, render.text(), &recorded)
                        .expect("tokenizes"),
                    recorded,
                    "{}",
                    probe.family
                );
                readings.push(recorded);
            }
            readings.dedup();
            assert_eq!(readings.len(), 3, "{}: three readings", probe.family);
        }
    }
}
