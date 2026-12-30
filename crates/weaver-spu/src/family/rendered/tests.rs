use super::*;
use crate::family::{
    Content, REGISTRY, gemma4, gpt_oss, granite, llama, mistral3, nemotron, phi, qwen2,
    render_each, render_generation,
};
use weaver_traits::{ContentBlock, Message, Role, ToolCall, ToolResultBlock};

/// The families whose call is function and parameter tags (Spec sections 5.1
/// and 5.2).
const TAGGED: &[&str] = &["granite", "nemotron_h_moe"];

/// Every marker any family writes or reads, and the texts vocabularies give
/// the beginning and the end of a sequence.
fn every_marker() -> Vec<&'static str> {
    let families: [&[&str]; 15] = [
        qwen2::RENDERED_MARKERS,
        qwen2::PARSED_MARKERS,
        &[qwen2::RESPONSE_OPEN, qwen2::RESPONSE_CLOSE],
        llama::RENDERED_MARKERS,
        llama::PARSED_MARKERS,
        gemma4::RENDERED_MARKERS,
        gemma4::PARSED_MARKERS,
        gpt_oss::RENDERED_MARKERS,
        gpt_oss::PARSED_MARKERS,
        mistral3::RENDERED_MARKERS,
        mistral3::PARSED_MARKERS,
        phi::TAG_RENDERED_MARKERS,
        phi::SEP_RENDERED_MARKERS,
        granite::RENDERED_MARKERS,
        nemotron::RENDERED_MARKERS,
    ];
    let mut markers: Vec<&str> = families.concat();
    markers.extend([
        granite::CALL_OPEN,
        granite::CALL_CLOSE,
        granite::RESPONSE_OPEN,
        granite::RESPONSE_CLOSE,
        "<|system|>",
        "<|tool_response>",
        "<tool_response|>",
        "<|endoftext|>",
        "<|end_of_text|>",
        "<eos>",
    ]);
    markers.sort_unstable();
    markers.dedup();
    markers
}

fn vocabulary(markers: &[&str]) -> MarkerTexts {
    MarkerTexts::new(markers.iter().map(|marker| marker.to_string()))
}

/// The special tokens a vocabulary of exactly `markers` reads in a render, in
/// order: each piece searched for the longest marker at each position, as an
/// engine's special-token pass does.
fn specials<'m>(rendered: &Rendered, markers: &[&'m str]) -> Vec<&'m str> {
    let mut found = Vec::new();
    for mut piece in rendered.pieces(&vocabulary(markers)) {
        while !piece.is_empty() {
            let longest = markers
                .iter()
                .filter(|marker| piece.starts_with(**marker))
                .max_by_key(|marker| marker.len());
            let step = match longest {
                Some(marker) => {
                    found.push(*marker);
                    marker.len()
                }
                None => piece.chars().next().unwrap().len_utf8(),
            };
            piece = &piece[step..];
        }
    }
    found
}

fn text(role: Role, body: &str) -> Message {
    Message {
        role,
        content: vec![ContentBlock::Text { text: body.into() }],
    }
}

fn result(body: &str) -> Message {
    Message {
        role: Role::ToolResult,
        content: vec![ContentBlock::ToolResult(ToolResultBlock {
            content: body.into(),
        })],
    }
}

/// **A marker spelled in outside text is plain text in every family**, per
/// SPU-RENDER: a delta whose tool result, user turn and system message spell
/// every marker reads to the tokenizer as the same delta spelling none.
///
/// The vocabulary here is a synthetic one that holds every family's markers,
/// so the claim is about the render and its pieces. `tests/markers.rs` puts
/// the same claim to the real vocabularies a run can reach.
///
/// Perturbation: push a tool result, or a user's text, as the renderer's own
/// and this fails at the first family that renders it.
#[test]
fn a_marker_spelled_in_outside_text_is_plain_in_every_family() {
    let markers = every_marker();
    let spelled = format!("{} {}", markers.concat(), markers.join("\n"));
    let mut results_rendered = Vec::new();
    for entry in REGISTRY {
        let family = (entry.renderer)();
        let render = |messages: &[Message]| {
            render_generation(family, messages, &[], entry.generation_opener)
        };
        let shapes: [fn(&str) -> Message; 4] = [
            |body| text(Role::User, body),
            |body| text(Role::System, body),
            |body| text(Role::ToolResult, body),
            result,
        ];
        for (shape, message) in shapes.iter().enumerate() {
            let (Ok(benign), Ok(hostile)) = (render(&[message("x")]), render(&[message(&spelled)]))
            else {
                assert!(shape > 1, "{} renders text turns", entry.template);
                continue;
            };
            assert_eq!(
                specials(&hostile, &markers),
                specials(&benign, &markers),
                "{} / {}, shape {shape}",
                entry.family,
                entry.template,
            );
            assert_eq!(
                hostile.pieces(&vocabulary(&markers)).concat(),
                hostile.text()
            );
            assert!(hostile.text().contains(&spelled), "nothing is escaped");
            // Not vacuous: read whole, as before SPU-RENDER's amendment, the
            // same text holds every marker.
            assert!(
                specials(&Rendered::own(hostile.text()), &markers).len()
                    > specials(&benign, &markers).len() + markers.len(),
            );
            if shape == 3 {
                results_rendered.push(entry.family);
            }
        }
    }
    // The renderers that build a tool result today are granite's and the ones
    // citing qwen2, and every other one refuses the block. A family that
    // learns it is judged above from the day it does, and is named here.
    let building: Vec<&str> = REGISTRY
        .iter()
        .filter(|entry| TAGGED.contains(&entry.family) || entry.template == qwen2::TEMPLATE)
        .map(|entry| entry.family)
        .collect();
    assert_eq!(results_rendered, building);
}

/// **A schema is outside text too**, the message SPU-RENDER makes of them
/// being a user's.
///
/// Perturbation: append the joined schemas as the renderer's own text and
/// this fails.
#[test]
fn a_marker_spelled_in_a_tool_schema_is_plain_in_every_family() {
    let markers = every_marker();
    for entry in REGISTRY {
        let family = (entry.renderer)();
        let render = |schema: String| {
            render_generation(family, &[], &[schema], entry.generation_opener).unwrap()
        };
        assert_eq!(
            specials(&render(markers.concat()), &markers),
            specials(&render("x".into()), &markers),
            "{} / {}",
            entry.family,
            entry.template,
        );
    }
}

/// **The model's own text keeps its markers**, per SPU-RENDER: an assistant's
/// text, its thought and its unrecovered call hold no outside span, so a turn
/// rebuilt from its message reads them as it read them before. A recovered
/// call holds spans over its name and its arguments' strings and nothing else.
///
/// Perturbation: push an assistant's text, or its unrecovered call, as outside
/// text and this fails.
#[test]
fn the_models_own_text_is_never_outside_text_in_any_family() {
    let mut calls = 0;
    for entry in REGISTRY {
        let family = (entry.renderer)();
        let mut turn = text(Role::Assistant, "<think>a</think> b");
        turn.content.push(ContentBlock::UnrecoveredCall {
            fragment: "<tool_call>{".into(),
        });
        let rendered = render_each(family, &[turn.clone()]).expect("an assistant turn renders");
        assert!(rendered.outside_spans().is_empty(), "{}", entry.template);
        turn.content
            .push(call("sh", r#"{"n":1,"a":["x",null],"b":{}}"#));
        if let Ok(rendered) = render_each(family, &[turn]) {
            let mut held: Vec<&str> = rendered
                .outside_spans()
                .iter()
                .map(|span| &rendered.text()[span.clone()])
                .collect();
            held.sort_unstable();
            // A tagged call writes a value's whole text as one span.
            let plain: &[&str] = if TAGGED.contains(&entry.family) {
                &["1", "[\"x\",null]", "a", "b", "n", "sh", "{}"]
            } else {
                &["a", "b", "n", "sh", "x"]
            };
            assert_eq!(held, plain, "{}", entry.template);
            calls += 1;
        }
    }
    assert!(calls > 0, "some family renders a recovered call back");
}

/// **A marker spelled in a rebuilt granite or nemotron call is plain text, and the call's
/// own tags are markers**, per `weaver-spu-Spec` section 5.1, against the
/// synthetic vocabulary that holds every family's markers. Each part spells
/// every marker the form carries there: a value all but the two call markers,
/// which it refuses, and a name those with no angle bracket and no white
/// space.
///
/// Perturbation: push the name, a parameter's name or a value as the
/// renderer's own and the case that spells the markers there fails.
#[test]
fn a_marker_spelled_in_a_rebuilt_granite_call_is_plain_text() {
    let markers = every_marker();
    let (mut in_value, mut in_name) = (markers.clone(), markers.clone());
    in_value.retain(|marker| ![granite::CALL_OPEN, granite::CALL_CLOSE].contains(marker));
    in_name.retain(|marker| !marker.contains(|c: char| c.is_whitespace() || "<>".contains(c)));
    assert!(in_value.contains(&"<|end_of_text|>") && in_value.contains(&"<think>"));
    assert!(!in_name.is_empty(), "a name can spell some marker");
    let (value, name) = (in_value.join("\n"), in_name.concat());
    for family in [granite::renderer(), nemotron::renderer()] {
        let render = |name: &str, arguments: serde_json::Value| {
            let mut turn = text(Role::Assistant, "b");
            turn.content.push(ContentBlock::ToolCall(ToolCall {
                name: name.into(),
                arguments: arguments.to_string(),
            }));
            render_each(family, &[turn]).expect("the form carries the call")
        };
        let structure = [
            granite::TURN_OPEN,
            granite::THINK_OPEN,
            granite::THINK_CLOSE,
            granite::CALL_OPEN,
            granite::CALL_CLOSE,
            granite::TURN_CLOSE,
        ];
        for (place, spelled, rendered) in [
            ("none", 0, render("sh", serde_json::json!({"a": "x"}))),
            (
                "the name",
                in_name.len(),
                render(&name, serde_json::json!({"a": "x"})),
            ),
            (
                "a parameter's name",
                in_name.len(),
                render("sh", serde_json::json!({ name.as_str(): "x" })),
            ),
            (
                "a value",
                in_value.len(),
                render("sh", serde_json::json!({"a": value.as_str()})),
            ),
            (
                "a nested value",
                in_value.len(),
                render("sh", serde_json::json!({"a": {"b": [1, value.as_str()]}})),
            ),
            (
                "a nested member's name",
                in_value.len(),
                render("sh", serde_json::json!({"a": { value.as_str(): 1 }})),
            ),
        ] {
            assert_eq!(specials(&rendered, &markers), structure, "{place}");
            // Not vacuous: read whole, the same text holds each one spelled.
            let whole = specials(&Rendered::own(rendered.text()), &markers);
            assert!(whole.len() >= structure.len() + spelled, "{place}");
        }
    }
}

fn call(name: &str, arguments: &str) -> ContentBlock {
    ContentBlock::ToolCall(ToolCall {
        name: name.into(),
        arguments: arguments.into(),
    })
}

/// An assistant's turn that thinks, speaks and makes one call.
fn calling(name: &str, arguments: &str) -> Message {
    let mut turn = text(Role::Assistant, "<think>a</think>b");
    turn.content.push(call(name, arguments));
    turn
}

/// **A marker spelled in a rebuilt call is plain text in every family that
/// renders one**, per `weaver-spu-Spec` section 5: in a value at any depth, in
/// an argument's name, in the call's name, and in arguments that are not JSON.
/// The wrapper's markers and the thought's stay markers, so each render's
/// special tokens are those of the same call spelling none.
///
/// Perturbation: push the values, the argument names or the call's name as the
/// renderer's own and the case that spells a marker there fails.
#[test]
fn a_marker_spelled_in_a_rebuilt_call_is_plain_in_every_family_that_renders_one() {
    let markers = every_marker();
    let spelled = format!("{} {}", markers.concat(), markers.join("\n"));
    let json = Value::from(spelled.as_str()).to_string();
    let hostile = [
        ("a value", calling("sh", &format!("{{\"a\":{json}}}"))),
        (
            "a nested value",
            calling("sh", &format!("{{\"a\":[1,{{\"b\":[{json}]}}]}}")),
        ),
        (
            "an argument's name",
            calling("sh", &format!("{{{json}:\"x\"}}")),
        ),
        (
            "a nested argument's name",
            calling("sh", &format!("{{\"a\":[{{{json}:1}}]}}")),
        ),
        ("the call's name", calling(&spelled, "{}")),
        ("arguments that are not JSON", calling("sh", &spelled)),
    ];
    let mut rendering = Vec::new();
    for entry in REGISTRY {
        let family = (entry.renderer)();
        let render = |turn: &Message| {
            let delta = [text(Role::User, "x"), turn.clone(), result("y")];
            render_generation(family, &delta, &[], entry.generation_opener)
        };
        let Ok(benign) = render(&calling("sh", "{\"a\":\"x\"}")) else {
            continue;
        };
        rendering.push(entry.family);
        // A tagged call refuses some of these spellings, and the test above
        // spells what it carries.
        if TAGGED.contains(&entry.family) {
            for (place, turn) in &hostile {
                assert!(
                    render(turn).is_err(),
                    "{place}: {} refuses it",
                    entry.family
                );
            }
            continue;
        }
        let structure = specials(&benign, &markers);
        for marker in [qwen2::CALL_OPEN, qwen2::CALL_CLOSE, "<think>", "</think>"] {
            let held = structure.iter().filter(|held| **held == marker).count();
            assert!(held > 0, "{marker} is the structure's");
        }
        for (place, turn) in &hostile {
            let rendered = render(turn).expect("the call renders");
            assert_eq!(
                specials(&rendered, &markers),
                structure,
                "{} / {}: {place}",
                entry.family,
                entry.template,
            );
            assert!(
                rendered.text().contains(&json[1..json.len() - 1]),
                "nothing but JSON's own escapes: {place}"
            );
            // Not vacuous: read whole, the same text holds every marker.
            assert!(
                specials(&Rendered::own(rendered.text()), &markers).len()
                    > structure.len() + markers.len(),
                "{place}"
            );
        }
    }
    // Every other renderer refuses a call. One that learns it is judged above
    // from the day it does, and is named here.
    let citing: Vec<&str> = REGISTRY
        .iter()
        .filter(|entry| entry.template == qwen2::TEMPLATE || TAGGED.contains(&entry.family))
        .map(|entry| entry.family)
        .collect();
    assert_eq!(rendering, citing);
}

/// **What the parse recovers renders back with its markers plain**, one the
/// model wrote with a JSON escape among them: the recovery reads the escape,
/// so the rebuilt text spells the call's own closing marker inside the value.
///
/// Perturbation: push the values as the renderer's own and this fails.
#[test]
fn a_recovered_call_renders_back_with_its_markers_plain() {
    let markers = every_marker();
    let family = qwen2::renderer();
    let emission = concat!(
        "<think>t</think>b<tool_call>\n",
        r#"{"name": "sh", "arguments": {"c": "a<|im_end|>b\u003c/tool_call>c<\/tool_call>"}}"#,
        "\n</tool_call>"
    );
    let parsed = family.parse(emission, None);
    assert!(!parsed.has_unrecovered_call());
    let mut turn = text(Role::Assistant, "");
    turn.content = parsed
        .content
        .into_iter()
        .map(|piece| match piece {
            Content::Text(text) => ContentBlock::Text { text },
            Content::Call { name, arguments } => call(&name.0, &arguments),
            Content::Unrecovered { fragment } => ContentBlock::UnrecoveredCall { fragment },
        })
        .collect();
    let rendered = render_each(family, &[turn]).expect("the turn renders");
    assert!(
        rendered
            .text()
            .contains(r#"{"c":"a<|im_end|>b</tool_call>c</tool_call>"}"#),
        "{}",
        rendered.text()
    );
    assert_eq!(
        specials(&rendered, &markers),
        [
            "<|im_start|>",
            "<think>",
            "</think>",
            "<tool_call>",
            "</tool_call>",
            "<|im_end|>"
        ]
    );
}

/// **The spans change no byte of a rebuilt call**: its text is the one
/// `serde_json` writes for the whole object, escapes, numbers and empty
/// containers included.
///
/// Perturbation: push a string with no escape made, or leave out a comma, and
/// this fails.
#[test]
fn a_rebuilt_calls_text_is_what_serde_json_writes() {
    for arguments in [
        "{}",
        "[]",
        "null",
        "-1.50e3",
        "\"a\"",
        r#"{"z":1,"a":[],"m":{},"q":[true,null,1.0,12345678901234567890,"",{"k":["v","w"]}]}"#,
        r#"{"code":"print(\"a\\n\")\n\tx = 'b'\r\n\u0001\u007f\u2028\\","\"k\\":"\ud83d\ude00 \u4e16"}"#,
        "not JSON: \"quoted\"\n\\ {",
        "",
    ] {
        let name = "a \"name\"\n\u{e9}";
        let value =
            serde_json::from_str::<Value>(arguments).unwrap_or_else(|_| Value::from(arguments));
        let whole = serde_json::json!({"name": name, "arguments": value}).to_string();
        let mut turn = text(Role::Assistant, "");
        turn.content = vec![call(name, arguments)];
        let rendered = qwen2::renderer()
            .render_delta(&turn)
            .expect("the call renders");
        assert_eq!(
            rendered.text(),
            format!("<|im_start|>assistant\n<tool_call>\n{whole}\n</tool_call><|im_end|>\n"),
        );
    }
}

/// **Text that spells no marker is one piece**, so an ordinary conversation is
/// tokenized in the one call it always was, joins included.
///
/// Perturbation: cut at the bounds of every outside span and this fails.
#[test]
fn an_ordinary_render_is_one_piece() {
    let markers = vocabulary(&every_marker());
    for entry in REGISTRY {
        let family = (entry.renderer)();
        for body in [
            "",
            "\n\nfoo\n",
            "a < b && c > d",
            "<b>x</b> <|",
            "| \u{e9}<\u{4e16}",
        ] {
            let rendered = render_generation(
                family,
                &[text(Role::System, body), text(Role::User, body)],
                &[],
                entry.generation_opener,
            )
            .unwrap();
            assert_eq!(rendered.pieces(&markers), [rendered.text()], "{body:?}");
            let arguments = Value::from(body).to_string();
            let turn = calling("sh", &format!("{{\"a\":{arguments}}}"));
            if let Ok(rendered) = render_each(family, &[turn]) {
                assert_eq!(rendered.pieces(&markers), [rendered.text()], "{body:?}");
            }
        }
    }
}

/// **The cut is made for every spelling an outside byte is part of, and for
/// no other**: one that opens in the renderer's own text, one that ends in it,
/// one spread over two neighbouring blocks, one inside another, and none of
/// the renderer's own.
///
/// Perturbation: drop the look back from a span's start and the first case
/// keeps its marker; search each span alone and the second and third do.
#[test]
fn a_spelling_across_a_join_is_cut_and_the_renderers_own_is_not() {
    let markers = ["<|end|>", "<|e", "nd|><", "\u{ab}end\u{bb}"];
    let render = |parts: &[(bool, &str)]| {
        let mut rendered = Rendered::default();
        for (outside, part) in parts {
            if *outside {
                rendered.push_outside(part);
            } else {
                rendered.push_own(part);
            }
        }
        rendered
    };
    let pieces = |parts: &[(bool, &str)]| -> Vec<String> {
        render(parts)
            .pieces(&vocabulary(&markers))
            .iter()
            .map(|piece| piece.to_string())
            .collect()
    };
    assert_eq!(pieces(&[(false, "a<|en"), (true, "d|>")]), ["a<|en", "d|>"]);
    assert_eq!(pieces(&[(true, "<|end"), (false, "|>")]), ["<", "|end|>"]);
    assert_eq!(
        pieces(&[(true, "<|e"), (true, "nd|>")]),
        ["<", "|end|>"],
        "two blocks spell one marker"
    );
    assert_eq!(
        pieces(&[(true, "<|end|><")]),
        ["<", "|en", "d|><"],
        "an overlapped marker is cut as well"
    );
    assert_eq!(
        pieces(&[(true, "\u{ab}end\u{bb}")]),
        ["\u{ab}", "end\u{bb}"],
        "the cut falls between characters"
    );
    assert_eq!(
        pieces(&[(false, "<|end|>"), (true, "x"), (false, "<|end|>")]),
        ["<|end|>x<|end|>"]
    );
    assert_eq!(pieces(&[]), [""]);
}

/// **No piece holds a marker an outside byte is part of, whatever the text**,
/// read over generated renders whose parts are marker fragments. The reading
/// is a direct one: every occurrence of every marker, by position.
///
/// Perturbation: cut after a spelling instead of inside it and this fails.
#[test]
fn no_generated_render_keeps_an_outside_marker_or_loses_its_own() {
    let markers = ["<|end|>", "|>", "[A]", "[A]]", "<|end", "</s>", "aa"];
    let parts = [
        "<|", "end", "|>", "[A]", "]", "</s>", "a", "\n", "\u{e9}", "<|end|>",
    ];
    let set = vocabulary(&markers);
    let mut state = 0x9e37_79b9_u32;
    let mut next = |bound: usize| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as usize % bound
    };
    let (mut cut, mut kept) = (0, 0);
    for _ in 0..4000 {
        let mut rendered = Rendered::default();
        for _ in 0..next(8) {
            let part = parts[next(parts.len())];
            if next(2) == 0 {
                rendered.push_own(part);
            } else {
                rendered.push_outside(part);
            }
        }
        let text = rendered.text();
        let pieces = rendered.pieces(&set);
        assert_eq!(pieces.concat(), text);
        let bounds: Vec<usize> = pieces
            .iter()
            .scan(0, |at, piece| {
                *at += piece.len();
                Some(*at)
            })
            .collect();
        for marker in markers {
            for start in
                (0..text.len()).filter(|at| text.as_bytes()[*at..].starts_with(marker.as_bytes()))
            {
                let end = start + marker.len();
                let outside = rendered
                    .outside_spans()
                    .iter()
                    .any(|span| span.start < end && start < span.end);
                let broken = bounds.iter().any(|at| start < *at && *at < end);
                assert_eq!(broken, outside, "{marker} at {start} of {text:?}");
                if outside { cut += 1 } else { kept += 1 }
            }
        }
    }
    assert!(cut > 1000 && kept > 1000, "{cut} cut, {kept} kept");
}

/// **What marks nothing is no marker**: a run of white space, which some
/// vocabularies declare as one token, and a text of one character. Cutting
/// them would change how ordinary prose tokenizes.
///
/// Perturbation: drop either half of the filter and this fails.
#[test]
fn white_space_and_single_characters_are_no_markers() {
    let markers = vocabulary(&["\n\n", "    ", "\u{2581}\u{2581}", "\u{f6}", "", "<a>"]);
    let rendered = Rendered::outside("x\n\ny    z\u{2581}\u{2581}\u{f6}");
    assert_eq!(rendered.pieces(&markers), [rendered.text()]);
    assert_eq!(Rendered::outside("<a>").pieces(&markers), ["<", "a>"]);
}
