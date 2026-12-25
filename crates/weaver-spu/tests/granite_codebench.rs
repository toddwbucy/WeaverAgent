//! **The granite renderer writes the prompts a stock server rendered for the coding
//! baseline, byte for byte.**
//!
//! The bare harness baseline sends a coding benchmark's prompts through the agent and
//! compares the replies with a stock llama-server's on the same model. That server
//! rendered each prompt with the GGUF's own chat template, from one `user` message and
//! no system message, and the template wrote an empty system turn itself. The agent
//! sends the same text with nothing seated, through a loop that leads it with an empty
//! `system` message, since the SPU's renderer writes only the turns a delta carries.
//! This file checks that the granite renderer turns that delta, with its generation
//! opener, into the server's prompt.
//!
//! - `the_granite_renderer_writes_the_baseline_s_first_prompt` runs in the gate on the
//!   first task, HumanEval/0, pinned by the sha256 the server's run recorded.
//! - `the_granite_renderer_writes_every_baseline_prompt` is an explicit instrument, run
//!   with `--ignored`. `WEAVER_CODEBENCH_PROMPTS` names the prompts file: one JSON line per
//!   configuration and task, with the `messages` sent, the rendered `prompt`, its
//!   `prompt_sha256` and `n_prompt`. `n_prompt` is the server's `/tokenize` count of the
//!   whole rendered prompt, with `add_special` and `parse_special` true, so no prompt
//!   cache bears on it; it is null on a line the server has not yet answered. Where
//!   `WEAVER_VOCAB_GRANITE` names the granite GGUF, the instrument tokenizes each prompt
//!   as the SPU does and compares the count with `n_prompt`, and names how many lines
//!   carried none. A missing input fails by name.
//!
//! **Thinking on is not served.** The SPU has one granite opener, thinking off. For a
//! line rendered with thinking on, the instrument checks that the prompt is our turns
//! followed by the template's thinking-on opener, so the opener is the one difference.
#![cfg(feature = "gguf")]

use std::path::PathBuf;

use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use sha2::{Digest as _, Sha256};
use weaver_traits::{ContentBlock, Message, Role};

use weaver_spu::decoder::gguf::{marker_texts, tokenize_rendered};
use weaver_spu::family::{Declaration, FamilyName, Rendered, lookup, render_generation};

/// The template's generation opener with `enable_thinking` true. The SPU serves no
/// such opener; the instrument uses it only to show that the opener is all that differs.
const THINKING_ON_OPENER: &str = "<|im_start|>assistant\n<think>\n";

/// The prompts file the baseline's server run wrote: its sha256 and its line count, so
/// a different or truncated file fails rather than passes.
const PROMPTS_SHA256: &str = "2ad2c92cb7600756f0c630d145e60ad0c5a517b80d91a66b01ad11cf7b8b0f1c";
const PROMPTS_LINES: usize = 2842;

/// The id the granite vocabulary gives `<|im_start|>`, where every prompt begins: the
/// vocabulary adds no BOS.
const IM_START: u32 = 100256;

/// HumanEval/0's `prompt` field after `str.strip()` (openai/human-eval, MIT licence).
const HUMANEVAL_0: &str = r#"from typing import List


def has_close_elements(numbers: List[float], threshold: float) -> bool:
    """ Check if in given list of numbers, are any two numbers closer to each other than
    given threshold.
    >>> has_close_elements([1.0, 2.0, 3.0], 0.5)
    False
    >>> has_close_elements([1.0, 2.8, 3.0, 4.0, 5.0, 2.0], 0.3)
    True
    """"#;

fn text(role: Role, text: &str) -> Message {
    Message {
        role,
        content: vec![ContentBlock::Text {
            text: text.to_string(),
        }],
    }
}

/// The bare loop's delta where nothing is seated: an empty system message, then the
/// request.
fn bare_delta(request: &str) -> Vec<Message> {
    vec![text(Role::System, ""), text(Role::User, request)]
}

/// The granite entry, read from the registry as the runtime reads a resident's: its
/// renderer and its generation opener are the entry's, so a change to either in the
/// registry is a change this file sees.
fn granite() -> &'static Declaration {
    lookup(&FamilyName("granite".into())).expect("the registry carries granite")
}

fn rendered(request: &str, opener: &str) -> Rendered {
    render_generation((granite().renderer)(), &bare_delta(request), &[], opener)
        .expect("the delta renders")
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// The baseline's user text: EvalPlus 0.3.1's instruction for chat models, then the
/// task's prompt between two fences, with one newline after the closing fence.
fn user_text(prompt: &str) -> String {
    format!(
        "Please provide a self-contained Python script that solves the following problem in a markdown code block:\n```\n{prompt}\n```\n"
    )
}

/// Perturbations: the bare loop's delta without the empty system message, and the
/// opener without its thought pair. Each fails here.
#[test]
fn the_granite_renderer_writes_the_baseline_s_first_prompt() {
    let request = user_text(HUMANEVAL_0);
    let off = rendered(&request, granite().generation_opener).into_text();
    assert_eq!(off.len(), 557, "the thinking-off prompt's length");
    assert_eq!(
        sha256(off.as_bytes()),
        "cf353d601a8455b7c1aa3616ab1f0f40b88c87da37314e57ab5db50707d4d25d",
        "the thinking-off prompt the server rendered"
    );
    assert!(off.starts_with("<|im_start|>system\n<|im_end|>\n<|im_start|>user\n"));
    let on = rendered(&request, THINKING_ON_OPENER).into_text();
    assert_eq!(
        sha256(on.as_bytes()),
        "533f54d71daa39eae1a0f18acd3683c42cf23ee6aa360393ae6f5b1baf7f6076",
        "the thinking-on prompt differs by its opener alone"
    );
}

fn required(variable: &str) -> PathBuf {
    let value = std::env::var_os(variable)
        .unwrap_or_else(|| panic!("{variable} is not set, so nothing was compared"));
    PathBuf::from(value)
}

/// Perturbation: the empty system message dropped from `bare_delta`, and every line
/// fails.
#[test]
#[ignore = "needs the baseline's prompts file, and the granite GGUF for token counts"]
fn the_granite_renderer_writes_every_baseline_prompt() {
    let path = required("WEAVER_CODEBENCH_PROMPTS");
    let bytes = std::fs::read(&path)
        .unwrap_or_else(|error| panic!("{} is unreadable: {error}", path.display()));
    assert_eq!(sha256(&bytes), PROMPTS_SHA256, "the prompts file");
    let lines: Vec<serde_json::Value> = String::from_utf8(bytes)
        .expect("the prompts file is UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line of the prompts file"))
        .collect();
    assert_eq!(lines.len(), PROMPTS_LINES, "the prompts file's lines");

    let vocabulary = std::env::var_os("WEAVER_VOCAB_GRANITE").map(PathBuf::from);
    let backend;
    let model = match &vocabulary {
        Some(path) => {
            assert!(path.is_file(), "WEAVER_VOCAB_GRANITE names no regular file");
            backend = LlamaBackend::init().expect("the llama backend initialises");
            let params = LlamaModelParams::default()
                .with_vocab_only(true)
                .with_n_gpu_layers(0);
            Some(
                LlamaModel::load_from_file(&backend, path, &params)
                    .expect("the granite vocabulary loads"),
            )
        }
        None => None,
    };

    let mut differ: Vec<String> = Vec::new();
    let (mut off, mut on, mut counted, mut uncounted) = (0usize, 0usize, 0usize, 0usize);
    for line in &lines {
        let name = format!(
            "configuration {} {}",
            line["config"],
            line["task_id"].as_str().expect("a task id")
        );
        let messages = line["messages"].as_array().expect("messages");
        assert_eq!(messages.len(), 1, "{name}: one message was sent");
        assert_eq!(
            messages[0]["role"], "user",
            "{name}: the message is the user's"
        );
        let request = messages[0]["content"].as_str().expect("the user's text");
        let prompt = line["prompt"].as_str().expect("the rendered prompt");
        assert_eq!(
            sha256(prompt.as_bytes()),
            line["prompt_sha256"].as_str().expect("prompt_sha256"),
            "{name}: the file's own hash"
        );
        let thinking = line["thinking"].as_bool().expect("thinking");
        let opener = if thinking {
            on += 1;
            THINKING_ON_OPENER
        } else {
            off += 1;
            granite().generation_opener
        };
        let turn = rendered(request, opener);
        let ours = turn.text();
        if ours != prompt {
            let at = ours
                .bytes()
                .zip(prompt.bytes())
                .position(|(left, right)| left != right)
                .unwrap_or(ours.len().min(prompt.len()));
            differ.push(format!(
                "{name}: first difference at byte {at} of {} (ours) and {} (the server's)",
                ours.len(),
                prompt.len()
            ));
            continue;
        }
        let Some(model) = &model else {
            continue;
        };
        let Some(expected) = line["n_prompt"].as_u64() else {
            assert!(
                line["n_prompt"].is_null(),
                "{name}: n_prompt is neither a count nor null"
            );
            uncounted += 1;
            continue;
        };
        // As the SPU tokenizes a delta: the request as plain text.
        let vocab = model.vocab();
        let ids = tokenize_rendered(&vocab, &marker_texts(&vocab), &turn)
            .unwrap_or_else(|fault| panic!("{name}: {fault:?}"));
        if ids.first().map(|id| id.0) != Some(IM_START) {
            differ.push(format!("{name}: the first token is not <|im_start|>"));
        } else if ids.len() as u64 != expected {
            differ.push(format!(
                "{name}: {} tokens (ours) and {expected} (the server's)",
                ids.len()
            ));
        }
        counted += 1;
    }
    eprintln!(
        "{} prompts: {off} thinking off and {on} thinking on rendered; {}",
        lines.len(),
        if model.is_none() {
            "no token count compared (no WEAVER_VOCAB_GRANITE)".to_string()
        } else {
            format!("{counted} token counts compared, {uncounted} lines carrying no n_prompt")
        }
    );
    if model.is_some() {
        assert!(
            counted > 0,
            "a vocabulary was given and no token count was compared"
        );
    }
    assert!(
        differ.is_empty(),
        "{} of {} prompts differ:\n  {}",
        differ.len(),
        lines.len(),
        differ.join("\n  ")
    );
}
