use super::*;
use crate::family::{
    REGISTRY, gemma4, gpt_oss, granite, llama, mistral3, phi, qwen2, render_each, render_generation,
};
use weaver_traits::{ContentBlock, Message, Role, ToolCall, ToolResultBlock};

/// Every marker any family writes or reads, and the texts vocabularies give
/// the beginning and the end of a sequence.
fn every_marker() -> Vec<&'static str> {
    let families: [&[&str]; 14] = [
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
        .filter(|entry| entry.family == "granite" || entry.template == qwen2::TEMPLATE)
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

/// **The model's own turn keeps its markers**, per SPU-RENDER: an assistant's
/// text, its recovered call and its unrecovered one hold no outside span, so
/// a turn rebuilt from its message reads as it read before.
///
/// Perturbation: push an assistant's text, or its unrecovered call, as outside
/// text and this fails.
#[test]
fn an_assistant_turn_holds_no_outside_text_in_any_family() {
    let mut calls = 0;
    for entry in REGISTRY {
        let family = (entry.renderer)();
        let mut turn = text(Role::Assistant, "<think>a</think> b");
        turn.content.push(ContentBlock::UnrecoveredCall {
            fragment: "<tool_call>{".into(),
        });
        let rendered = render_each(family, &[turn.clone()]).expect("an assistant turn renders");
        assert!(rendered.outside_spans().is_empty(), "{}", entry.template);
        turn.content.push(ContentBlock::ToolCall(ToolCall {
            name: "sh".into(),
            arguments: "{}".into(),
        }));
        if let Ok(rendered) = render_each(family, &[turn]) {
            assert!(rendered.outside_spans().is_empty(), "{}", entry.template);
            calls += 1;
        }
    }
    assert!(calls > 0, "some family renders a recovered call back");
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
