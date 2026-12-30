use super::*;
use crate::decoder::backend::FlushMechanism;
use crate::family::{Content, ContentBlock, MarkerTexts, Reason, Role};
use weaver_traits::{ToolCall, ToolResultBlock};
use weaver_types::ToolName;

/// These tests compare the text the record carries, so a render is read as its
/// text here.
fn render_generation(
    family: &dyn Family,
    delta: &[Message],
    tool_schemas: &[String],
    generation_opener: &str,
) -> Result<String, RenderRefusal> {
    crate::family::render_generation(family, delta, tool_schemas, generation_opener)
        .map(Rendered::into_text)
}

fn render_template(template: &str, role: &str, message: &str) -> String {
    crate::family::render_template(template, role, &Rendered::own(message)).into_text()
}

fn render_delta(message: &Message) -> Result<String, RenderRefusal> {
    renderer().render_delta(message).map(Rendered::into_text)
}

fn message(role: Role, content: &str) -> Message {
    Message {
        role,
        content: vec![ContentBlock::Text {
            text: content.into(),
        }],
    }
}

fn result(content: &str) -> Message {
    Message {
        role: Role::ToolResult,
        content: vec![ContentBlock::ToolResult(ToolResultBlock {
            content: content.into(),
        })],
    }
}

fn call_block(name: &str, arguments: &str) -> ContentBlock {
    ContentBlock::ToolCall(ToolCall {
        name: name.into(),
        arguments: arguments.into(),
    })
}

/// One call in the form the pinned template writes, each value on lines of
/// its own.
fn written(name: &str, parameters: &[(&str, &str)]) -> String {
    let mut call = format!("<tool_call>\n<function={name}>\n");
    for (parameter, value) in parameters {
        call.push_str(&format!("<parameter={parameter}>\n{value}\n</parameter>\n"));
    }
    call.push_str("</function>\n</tool_call>");
    call
}

/// A parse's content as the blocks that cross the decode seam.
fn blocks_of(parsed: &Parsed) -> Vec<ContentBlock> {
    parsed
        .content
        .iter()
        .map(|piece| match piece {
            Content::Text(text) => ContentBlock::Text { text: text.clone() },
            Content::Call { name, arguments } => call_block(&name.0, arguments),
            Content::Unrecovered { fragment } => ContentBlock::UnrecoveredCall {
                fragment: fragment.clone(),
            },
        })
        .collect()
}

/// The one call a parse recovered, and nothing else.
fn only_call(parsed: &Parsed) -> (String, serde_json::Value) {
    assert!(parsed.unrecovered.is_empty(), "{:?}", parsed.unrecovered);
    match &parsed.content[..] {
        [Content::Call { name, arguments }] => (
            name.0.clone(),
            serde_json::from_str(arguments).expect("the arguments are JSON"),
        ),
        other => panic!("not one call: {other:?}"),
    }
}

/// **A well-formed call recovers as its name and one JSON object of string
/// values**, per Spec section 5.1. The value is the text between the tags
/// less the one line feed the form puts on each side.
///
/// Perturbation: keep the form's two line feeds in the value and the
/// recovered command differs.
#[test]
fn a_well_formed_call_recovers_as_its_name_and_string_arguments() {
    let emission = written("sh", &[("command", "ls -la")]);
    let parsed = renderer().parse(&emission, Some(TURN_CLOSE));
    assert_eq!(parsed.verbatim, emission);
    assert_eq!(
        parsed.content,
        vec![Content::Call {
            name: ToolName("sh".into()),
            arguments: "{\"command\":\"ls -la\"}".into(),
        }]
    );
    assert!(parsed.unrecovered.is_empty(), "{:?}", parsed.unrecovered);

    let bare = renderer().parse("<tool_call><function=now></function></tool_call>", None);
    assert_eq!(only_call(&bare), ("now".into(), serde_json::json!({})));
}

/// **Several calls in one emission recover in emission order**, each its own
/// call, and the line feed the template writes between two calls stays text.
///
/// Perturbation: declare no closing marker in `markers` and the first call
/// swallows the second and refuses.
#[test]
fn several_calls_recover_in_emission_order() {
    let first = written("sh", &[("command", "ls")]);
    let second = written("write_file", &[("path", "a.txt"), ("content", "one")]);
    let third = written("sh", &[("command", "pwd")]);
    let parsed = renderer().parse(&format!("{first}\n{second}\n{third}"), Some(TURN_CLOSE));
    assert!(parsed.unrecovered.is_empty(), "{:?}", parsed.unrecovered);
    assert_eq!(
        blocks_of(&parsed),
        vec![
            call_block("sh", "{\"command\":\"ls\"}"),
            ContentBlock::Text { text: "\n".into() },
            call_block("write_file", "{\"path\":\"a.txt\",\"content\":\"one\"}"),
            ContentBlock::Text { text: "\n".into() },
            call_block("sh", "{\"command\":\"pwd\"}"),
        ]
    );
}

/// **Text before and after a call stays text**, in emission order, and the
/// call between them is a call and not prose.
///
/// Perturbation: scan from `<function=` in `markers` and the call marker
/// arrives in the text.
#[test]
fn text_around_a_call_stays_text() {
    let call = written("sh", &[("command", "ls")]);
    let parsed = renderer().parse(&format!("Before.\n{call}\nAfter."), Some(TURN_CLOSE));
    assert!(parsed.unrecovered.is_empty(), "{:?}", parsed.unrecovered);
    assert_eq!(
        blocks_of(&parsed),
        vec![
            ContentBlock::Text {
                text: "Before.\n".into()
            },
            call_block("sh", "{\"command\":\"ls\"}"),
            ContentBlock::Text {
                text: "\nAfter.".into()
            },
        ]
    );
    assert_eq!(parsed.text(), "Before.\n\nAfter.");
}

/// **No value is typed**, per Spec section 5.1: text that reads as a number,
/// a boolean, a null or nested JSON arrives as a string, with its quotes,
/// its backslashes, its non-ASCII characters and its own line feeds whole.
/// One line feed on each side is the form's, and a value written with none
/// is taken as it stands.
///
/// Perturbation: read a value as JSON where it parses and `count` arrives as
/// a number; write a value between quotes unescaped and the arguments are no
/// longer JSON.
#[test]
fn values_are_strings_whatever_they_hold() {
    let nested = "{\"a\": {\"b\": [1, \"x\"]}}";
    let quoted = "say \"hi\" \\ and 'bye'";
    let accented = "caf\u{e9} \u{4e16}\u{754c}";
    let lines = "first\n  second\n";
    let mut emission = written(
        "probe",
        &[
            ("count", "5"),
            ("flag", "true"),
            ("nothing", "null"),
            ("nested", nested),
            ("quoted", quoted),
            ("accented", accented),
            ("lines", lines),
            ("empty", ""),
        ],
    );
    emission = emission.replace(
        "</function>",
        "<parameter=bare>x</parameter>\n<parameter=void></parameter>\n</function>",
    );
    let (name, arguments) = only_call(&renderer().parse(&emission, Some(TURN_CLOSE)));
    assert_eq!(name, "probe");
    assert_eq!(
        arguments,
        serde_json::json!({
            "count": "5",
            "flag": "true",
            "nothing": "null",
            "nested": nested,
            "quoted": quoted,
            "accented": accented,
            "lines": lines,
            "empty": "",
            "bare": "x",
            "void": "",
        })
    );
}

/// **The members keep the order the model wrote them in**, through the
/// recovery and back through the rendering, where `serde_json`'s own map
/// would sort them.
///
/// Perturbation: render the members from a sorted map and `alpha` is written
/// before `zeta`.
#[test]
fn parameters_keep_the_models_order() {
    let emission = written("order", &[("zeta", "1"), ("alpha", "2"), ("mid", "3")]);
    let parsed = renderer().parse(&emission, Some(TURN_CLOSE));
    let arguments = "{\"zeta\":\"1\",\"alpha\":\"2\",\"mid\":\"3\"}";
    assert_eq!(blocks_of(&parsed), vec![call_block("order", arguments)]);
    let turn = Message {
        role: Role::Assistant,
        content: blocks_of(&parsed),
    };
    assert_eq!(
        render_delta(&turn).unwrap(),
        render_template(
            TEMPLATE,
            "assistant",
            &format!("{THINK_OPEN}{THINK_CLOSE}{emission}")
        )
    );
    // The arguments' own spacing does not move the order or the values.
    let spaced = Message {
        role: Role::Assistant,
        content: vec![call_block(
            "order",
            " { \"zeta\" : \"1\" ,\n \"alpha\":\"2\", \"mid\" : \"3\" } ",
        )],
    };
    assert_eq!(render_delta(&spaced).unwrap(), render_delta(&turn).unwrap());
}

/// **A call the generation left open is `unclosed`**, per Spec section 5: the
/// token limit or a cancel fell inside the call, or the model closed its turn
/// before the call. The kernel judges it before the recovery is asked, so a
/// call whose function is whole but whose closing marker never came is not
/// dispatched either.
///
/// Perturbation: declare no closing marker in `markers` and the cut call
/// reads `unparsed`, and the whole one recovers.
#[test]
fn a_call_cut_short_is_unclosed() {
    let cut = "<tool_call>\n<function=sh>\n<parameter=command>\nls -";
    let whole_but_open = "<tool_call>\n<function=sh>\n</function>\n";
    for (fragment, ended_by) in [
        (cut, None),
        (cut, Some(TURN_CLOSE)),
        (whole_but_open, None),
        (whole_but_open, Some(TURN_CLOSE)),
    ] {
        let parsed = renderer().parse(&format!("Checking.\n{fragment}"), ended_by);
        assert_eq!(
            blocks_of(&parsed),
            vec![
                ContentBlock::Text {
                    text: "Checking.\n".into()
                },
                ContentBlock::UnrecoveredCall {
                    fragment: fragment.into()
                },
            ],
            "{fragment:?} {ended_by:?}"
        );
        assert_eq!(parsed.unrecovered.len(), 1);
        assert_eq!(parsed.unrecovered[0].fragment, fragment);
        assert_eq!(parsed.unrecovered[0].reason, Reason::Unclosed);
        assert_eq!(parsed.unrecovered[0].grammar.family, "nemotron_h_moe");
        assert_eq!(parsed.unrecovered[0].grammar.open, CALL_OPEN);
        assert_eq!(parsed.unrecovered[0].grammar.close, Some(CALL_CLOSE));
    }
}

/// **A call inside a call the model left open does not run**, per Spec
/// sections 5 and 5.1 on the operator's ruling of 2026-12-25. The value of an
/// open `sh` call holds a whole call. The inner closing marker closes the inner
/// call, so the outer one is open to the end of the emission and one `unclosed`
/// entry holds both, the text after the inner call included.
///
/// Perturbation: end the open call at the second opening marker in `span_end`,
/// and the inner call recovers.
#[test]
fn a_call_inside_an_unclosed_call_does_not_run() {
    let open = "<tool_call>\n<function=sh>\n<parameter=command>\necho ";
    let inner = written("sh", &[("command", "id")]);
    for after in ["", "\n</parameter>\n</function>", "\nand more text"] {
        let fragment = format!("{open}{inner}{after}");
        let parsed = renderer().parse(&fragment, Some(TURN_CLOSE));
        assert_eq!(
            blocks_of(&parsed),
            vec![ContentBlock::UnrecoveredCall {
                fragment: fragment.clone()
            }]
        );
        assert_eq!(parsed.unrecovered.len(), 1);
        assert_eq!(parsed.unrecovered[0].fragment, fragment);
        assert_eq!(parsed.unrecovered[0].reason, Reason::Unclosed);
    }
}

/// **A call shown inside a value does not run**, per Spec sections 5 and 5.1 on
/// the operator's ruling of 2026-12-25. A `write_file` whose content shows a
/// call is one span. Where the shown call has a parameter, its tag stands in
/// the outer value and the recovery refuses the whole. Where it has none, the
/// `write_file` recovers with the shown call as its content, and the turn
/// renders back as the model wrote it, two values that hold one marker each
/// included. Those markers are plain text to the tokenizer in the rebuilt turn.
///
/// Perturbation: end the open call at the second opening marker, or the span at
/// the first closing one, and the first fragment is cut. Refuse a value that
/// holds a call marker in `carries_value`, and the recovered call does not
/// render. Push a value as the renderer's own, and its span is gone.
#[test]
fn a_call_shown_inside_a_value_does_not_run() {
    let file = |content: &str| written("write_file", &[("path", "f.md"), ("content", content)]);
    let refused = file(&written("sh", &[("command", "ls")]));
    let parsed = renderer().parse(&refused, Some(TURN_CLOSE));
    assert_eq!(
        blocks_of(&parsed),
        vec![ContentBlock::UnrecoveredCall {
            fragment: refused.clone()
        }]
    );
    assert_eq!(
        parsed.unrecovered[0].reason,
        Reason::Unparsed(
            "parameter `content` holds `<parameter=` before its `</parameter>`".into()
        )
    );

    let shown = written("now", &[]);
    for (emission, arguments) in [
        (
            file(&shown),
            serde_json::json!({"path": "f.md", "content": shown}),
        ),
        (
            written("pair", &[("a", CALL_OPEN), ("b", CALL_CLOSE)]),
            serde_json::json!({"a": CALL_OPEN, "b": CALL_CLOSE}),
        ),
    ] {
        let parsed = renderer().parse(&emission, Some(TURN_CLOSE));
        assert_eq!(only_call(&parsed).1, arguments);
        let turn = Message {
            role: Role::Assistant,
            content: blocks_of(&parsed),
        };
        let rendered = renderer().render_delta(&turn).unwrap();
        assert_eq!(
            rendered.text(),
            render_template(
                TEMPLATE,
                "assistant",
                &format!("{THINK_OPEN}{THINK_CLOSE}{emission}")
            )
        );
        // Every marker in a value is plain text to the tokenizer.
        for value in arguments.as_object().unwrap().values() {
            assert!(
                rendered
                    .outside_spans()
                    .iter()
                    .any(|span| &rendered.text()[span.clone()] == value.as_str().unwrap()),
                "{value}"
            );
        }
    }
}

/// **Each malformed body is `unparsed` with the recovery's own detail**, per
/// Spec section 5.1's table: the fragment is kept as written, markers
/// included, it is never a call and never text, and a well-formed call after
/// it still recovers.
///
/// Perturbation: remove a row's refusal from `recover`, `tag_name` or
/// `carries_name` and that row recovers as a call or reports another detail.
#[test]
fn a_malformed_body_is_unparsed_with_its_detail() {
    let rows: [(&str, &str); 12] = [
        (
            "{\"name\": \"sh\", \"arguments\": {\"command\": \"ls\"}}",
            "no `<function=` opens the call",
        ),
        ("\n", "no `<function=` opens the call"),
        ("<function=sh", "the function tag has no `>`"),
        (
            "<function=>\n</function>",
            "the function name is empty or holds white space or `<`",
        ),
        (
            "<function=two words>\n</function>",
            "the function name is empty or holds white space or `<`",
        ),
        (
            "<function=sh\n<parameter=command>\nls\n</parameter>\n</function>",
            "the function name is empty or holds white space or `<`",
        ),
        (
            "<function=sh>\n<parameter=>\nls\n</parameter>\n</function>",
            "the parameter name is empty or holds white space or `<`",
        ),
        (
            "<function=sh>\n<parameter=command>\nls\n</function>",
            "parameter `command` has no `</parameter>`",
        ),
        (
            "<function=w>\n<parameter=a>\n1\n<parameter=b>\n2\n</parameter>\n</function>",
            "parameter `a` holds `<parameter=` before its `</parameter>`",
        ),
        (
            "<function=w>\n<parameter=a>\n1\n</parameter>\n<parameter=a>\n2\n</parameter>\n</function>",
            "parameter `a` is given twice",
        ),
        (
            "<function=sh>\n<parameter=command>\nls\n</parameter>\n",
            "no `</function>` closes the function",
        ),
        (
            "<function=sh>\nls\n</function>",
            "text where `<parameter=` or `</function>` belongs",
        ),
    ];
    let after: [&str; 2] = [
        "<function=sh>\n</function>\n<function=sh>\n</function>",
        "<function=sh>\n</function>\nand then",
    ];
    let rows = rows
        .into_iter()
        .chain(after.map(|body| (body, "text after `</function>`")));
    let good = written("sh", &[("command", "pwd")]);
    for (body, detail) in rows {
        let fragment = format!("{CALL_OPEN}{body}{CALL_CLOSE}");
        let parsed = renderer().parse(&format!("{fragment}{good}"), Some(TURN_CLOSE));
        assert_eq!(
            blocks_of(&parsed),
            vec![
                ContentBlock::UnrecoveredCall {
                    fragment: fragment.clone()
                },
                call_block("sh", "{\"command\":\"pwd\"}"),
            ],
            "{body:?}"
        );
        assert_eq!(parsed.text(), "", "{body:?}");
        assert_eq!(parsed.unrecovered.len(), 1, "{body:?}");
        assert_eq!(parsed.unrecovered[0].fragment, fragment);
        assert_eq!(
            parsed.unrecovered[0].reason,
            Reason::Unparsed(detail.into()),
            "{body:?}"
        );
        assert_eq!(parsed.unrecovered[0].grammar.family, "nemotron_h_moe");
        assert_eq!(parsed.unrecovered[0].grammar.close, Some(CALL_CLOSE));
    }
}

/// **A live-shaped turn renders back as the cache held it**, per Spec
/// sections 5 and 5.1: the opener, the emission and the stop. Text, a
/// recovered call and an unrecovered call are joined with nothing between
/// them, so a turn rebuilt from its message is the turn the model had.
///
/// Perturbation: add a line feed before a rendered call in `render_delta`
/// and the rebuilt turn differs from the emission.
#[test]
fn a_recovered_call_renders_back_as_the_model_wrote_it() {
    let good = written(
        "write_file",
        &[("path", "notes.txt"), ("content", "one\n\ntwo\n")],
    );
    let broken = format!("{CALL_OPEN}{{\"name\": \"sh\"}}{CALL_CLOSE}");
    let emission = format!("I will write it.\n{good}{broken}\nThen I stop.");
    let parsed = renderer().parse(&emission, Some(TURN_CLOSE));
    assert_eq!(parsed.unrecovered.len(), 1);
    assert_eq!(
        blocks_of(&parsed)[1],
        call_block(
            "write_file",
            "{\"path\":\"notes.txt\",\"content\":\"one\\n\\ntwo\\n\"}"
        )
    );
    let turn = Message {
        role: Role::Assistant,
        content: blocks_of(&parsed),
    };
    assert_eq!(
        render_delta(&turn).unwrap(),
        format!("{GENERATION_OPENER}{emission}{TURN_CLOSE}\n")
    );
}

/// **A rebuilt call's name, its parameter names and its values are plain
/// text, and nothing else in it is**, per Spec section 5.1. Each part spells a
/// marker the vocabulary here declares: a string, a string inside a nested
/// object and that object's own member name. A name holds no angle bracket, so
/// it spells `[INST]`. The spans are read whole, the pieces show each spelling
/// broken and each of the renderer's own tags kept, and the text is the
/// form's, byte for byte.
///
/// Perturbation: push the name, a parameter's name or a value as the
/// renderer's own in `render_call`, and this fails each time.
#[test]
fn a_rebuilt_calls_name_and_parameters_are_plain_text() {
    let nested = "{\"<think>\":{\"b\":\"x<|end_of_text|>\"}}";
    let arguments =
        format!("{{\"p[INST]\":\"a<|end_of_text|>b<think>\",\"nested\":{nested},\"flag\":true}}");
    let turn = Message {
        role: Role::Assistant,
        content: vec![call_block("sh[INST]", &arguments)],
    };
    let rendered = renderer().render_delta(&turn).unwrap();
    let spans: Vec<&str> = rendered
        .outside_spans()
        .iter()
        .map(|span| &rendered.text()[span.clone()])
        .collect();
    assert_eq!(
        spans,
        [
            "sh[INST]",
            "p[INST]",
            "a<|end_of_text|>b<think>",
            "nested",
            nested,
            "flag",
            "true",
        ]
    );
    let call = written(
        "sh[INST]",
        &[
            ("p[INST]", "a<|end_of_text|>b<think>"),
            ("nested", nested),
            ("flag", "true"),
        ],
    );
    assert_eq!(
        rendered.text(),
        format!("{GENERATION_OPENER}{call}{TURN_CLOSE}\n")
    );

    let vocabulary = [
        TURN_OPEN,
        TURN_CLOSE,
        THINK_OPEN,
        THINK_CLOSE,
        CALL_OPEN,
        CALL_CLOSE,
        "[INST]",
        "<|end_of_text|>",
    ];
    let markers = MarkerTexts::new(vocabulary.map(String::from));
    assert_eq!(
        rendered.pieces(&markers),
        [
            "<|im_start|>assistant\n<think></think><tool_call>\n<function=sh[",
            "INST]>\n<parameter=p[",
            "INST]>\na<",
            "|end_of_text|>b<",
            "think>\n</parameter>\n<parameter=nested>\n{\"<",
            "think>\":{\"b\":\"x<",
            concat!(
                "|end_of_text|>\"}}\n</parameter>\n<parameter=flag>\ntrue\n</parameter>\n",
                "</function>\n</tool_call><|im_end|>\n"
            ),
        ]
    );
}

/// **Adjacent tool results fold into one user turn within a render call**,
/// per Spec section 5.1, as the template writes them and as the harness
/// sends a round's results. A message between two results keeps them apart,
/// and results rendered one call at a time are a turn each, the fold not
/// spanning two calls.
///
/// Perturbation: remove the `fold_for_template` override and two results
/// render as two user turns.
#[test]
fn adjacent_tool_results_fold_into_one_turn() {
    let round = [result("A"), result("B")];
    let original = round.clone();
    let one_turn = concat!(
        "<|im_start|>user\n<tool_response>\nA\n</tool_response>\n",
        "<tool_response>\nB\n</tool_response>\n<|im_end|>\n"
    );
    assert_eq!(renderer().render_identity(&round).unwrap(), one_turn);
    assert_eq!(
        render_generation(renderer(), &round, &[], GENERATION_OPENER).unwrap(),
        format!("{one_turn}{GENERATION_OPENER}")
    );
    assert_eq!(round, original);

    let each: String = round
        .iter()
        .map(|message| render_delta(message).unwrap())
        .collect();
    assert_eq!(each.matches(TURN_OPEN).count(), 2);
    let apart = [result("A"), message(Role::User, "U"), result("B")];
    let rendered = renderer().render_identity(&apart).unwrap();
    assert_eq!(rendered.matches("<|im_start|>user\n").count(), 3);
}

/// **A call the form cannot carry refuses**, per Spec section 5.1: each would
/// render a call the parse reads back as another call. A call it can carry
/// renders a string as its text and any other JSON value as its compact JSON
/// text, an object's names sorted, where the template's own text differs.
///
/// Perturbation: remove a refusal from `render_call`, or the assistant guard
/// on the call arm of `render_delta`, and that row renders.
#[test]
fn a_call_the_form_cannot_carry_refuses() {
    let turn = |role: Role, name: &str, arguments: &str| Message {
        role,
        content: vec![call_block(name, arguments)],
    };
    for role in [Role::User, Role::System] {
        assert_eq!(
            render_delta(&turn(role, "sh", "{\"command\":\"ls\"}")),
            Err(RenderRefusal::MalformedForFamily)
        );
    }
    for (name, arguments) in [
        ("sh", ""),
        ("sh", "not json"),
        ("sh", "[\"ls\"]"),
        ("sh", "\"ls\""),
        ("", "{}"),
        ("two words", "{}"),
        ("a>b", "{}"),
        ("a<b", "{}"),
        ("sh", "{\"\":\"ls\"}"),
        ("sh", "{\"two words\":\"ls\"}"),
        ("sh", "{\"a\":\"1\",\"a\":\"2\"}"),
        ("sh", "{\"command\":\"a</parameter>b\"}"),
        ("sh", "{\"command\":\"a<parameter=b>\"}"),
        ("sh", "{\"command\":\"a<tool_call>b\"}"),
        ("sh", "{\"command\":\"a</tool_call>b\"}"),
        ("sh", "{\"command\":\"</tool_call><tool_call>\"}"),
        ("sh", "{\"command\":[\"</parameter>\"]}"),
        // Read back whole, this one is a well-formed call of two parameters.
        (
            "sh",
            "{\"command\":\"a\\n</parameter>\\n<parameter=b>\\nc\"}",
        ),
    ] {
        assert_eq!(
            render_delta(&turn(Role::Assistant, name, arguments)),
            Err(RenderRefusal::MalformedForFamily),
            "{name:?} {arguments:?}"
        );
    }

    let typed = turn(
        Role::Assistant,
        "probe",
        "{\"count\":5,\"nested\":{\"b\": [1, \"x\"], \"a\": null},\"flag\":true,\"text\":\"t\"}",
    );
    assert_eq!(
        render_delta(&typed).unwrap(),
        render_template(
            TEMPLATE,
            "assistant",
            &format!(
                "{THINK_OPEN}{THINK_CLOSE}{}",
                written(
                    "probe",
                    &[
                        ("count", "5"),
                        ("nested", "{\"a\":null,\"b\":[1,\"x\"]}"),
                        ("flag", "true"),
                        ("text", "t"),
                    ]
                )
            )
        )
    );
}

/// **The entry's facts**: the opener with thinking off, the module's own
/// markers, and a flush that re-establishes, since the state is hybrid.
///
/// Perturbation: give the opener a trailing newline, or declare a truncating
/// flush, and this fails.
#[test]
fn nemotron_entry_keeps_its_opener_stop_set_and_reestablishing_flush() {
    let entry = lookup(&FamilyName("nemotron_h_moe".into())).expect("nemotron_h_moe is carried");
    assert!(std::ptr::eq(entry, renderer().declaration()));
    assert!(std::ptr::eq((entry.renderer)(), renderer()));
    assert_eq!(entry.template, TEMPLATE);
    assert_eq!(
        TEMPLATE,
        format!("{TURN_OPEN}{{role}}\n{{message}}{TURN_CLOSE}\n")
    );
    assert_eq!(entry.generation_opener, GENERATION_OPENER);
    assert_eq!(
        GENERATION_OPENER,
        format!("{TURN_OPEN}assistant\n{THINK_OPEN}{THINK_CLOSE}")
    );
    assert_eq!(renderer().stop_conditions(), &[TURN_CLOSE]);
    assert_eq!(entry.flush, FlushMechanism::ReestablishAndReprefill);
}

/// **An answer is written back as the cache held it**: the opener's empty
/// thought, then the emission, untrimmed.
///
/// Perturbation: drop the thought from `render_delta` and this fails.
#[test]
fn an_answer_is_written_back_as_the_cache_held_it() {
    for emission in ["Answer.", " Answer.\n", "a </think> quoted"] {
        let live = format!("{GENERATION_OPENER}{emission}{TURN_CLOSE}\n");
        assert_eq!(
            render_delta(&message(Role::Assistant, emission)).unwrap(),
            live
        );
    }
}

/// **This module names no other family's**, per the operator's ruling of
/// 2026-11-08.
///
/// Perturbation: point `STOP` at `super::granite::TURN_CLOSE` and this fails.
#[test]
fn the_module_names_no_other_family() {
    let source = include_str!("../nemotron.rs");
    let naming: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .filter(|line| {
            ["qwen2", "granite"]
                .iter()
                .any(|other| line.contains(other))
        })
        .collect();
    assert!(naming.is_empty(), "nemotron.rs names {naming:?}");
}
