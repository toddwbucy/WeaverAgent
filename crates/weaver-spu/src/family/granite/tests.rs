use super::*;
use crate::decoder::backend::FlushMechanism;
use crate::family::{Content, ContentBlock, MarkerTexts, Reason, Role, select};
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

/// The goldens' messages as canonical messages: `tool` as a tool result, and
/// an assistant turn with calls as the blocks the parse makes of the
/// template's own turn, the text and one line feed, then each call and the
/// line feed the template writes after it.
fn messages_of(case: &serde_json::Value) -> Vec<Message> {
    case["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|input| {
            let content = input["content"].as_str().unwrap();
            match (input["role"].as_str().unwrap(), input.get("tool_calls")) {
                ("system", None) => message(Role::System, content),
                ("user", None) => message(Role::User, content),
                ("assistant", None) => message(Role::Assistant, content),
                ("assistant", Some(calls)) => {
                    let mut blocks = vec![ContentBlock::Text {
                        text: format!("{content}\n"),
                    }];
                    for call in calls.as_array().unwrap() {
                        blocks.push(call_block(
                            call["name"].as_str().unwrap(),
                            &call["arguments"].to_string(),
                        ));
                        blocks.push(ContentBlock::Text { text: "\n".into() });
                    }
                    Message {
                        role: Role::Assistant,
                        content: blocks,
                    }
                }
                ("tool", None) => result(content),
                (other, _) => panic!("unexpected fixture role {other}"),
            }
        })
        .collect()
}

fn goldens() -> serde_json::Value {
    let goldens: serde_json::Value = serde_json::from_str(include_str!("goldens.json")).unwrap();
    assert_eq!(goldens["source_revision"], SOURCE_REVISION);
    assert_eq!(goldens["template_sha256"], TEMPLATE_SHA256);
    assert_eq!(
        goldens["cases"].as_array().unwrap().len(),
        11,
        "a case added to regenerate.py needs a test"
    );
    goldens
}

fn case(name: &str) -> serde_json::Value {
    goldens()["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == name)
        .unwrap_or_else(|| panic!("goldens.json has no case {name}"))
        .clone()
}

/// The pinned template's rendering of one named case, and its messages. The
/// caller states whether the case ends at the generation opener.
fn golden_with(name: &str, generation: bool) -> (Vec<Message>, String) {
    let case = case(name);
    assert_eq!(case["generation"].as_bool().unwrap(), generation, "{name}");
    (
        messages_of(&case),
        case["rendered"].as_str().unwrap().to_owned(),
    )
}

/// A case that ends at the generation opener.
fn golden(name: &str) -> (Vec<Message>, String) {
    golden_with(name, true)
}

/// What this module renders for a whole sequence, with the opener.
fn rendered(messages: &[Message]) -> Result<String, RenderRefusal> {
    let mut rendered = renderer().render_identity(messages)?;
    rendered.push_str(GENERATION_OPENER);
    Ok(rendered)
}

/// **The R1 layout renders as the pinned template renders it**, byte for byte,
/// through this module's own template and renderer. It is read both as one
/// sequence and as the SPU renders it: the system turn as the identity prefix
/// at the open, then the user turn and the opener as the delta at the append.
///
/// Perturbation: drop the thought pair from `GENERATION_OPENER` and both
/// comparisons fail at the missing thought.
#[test]
fn the_r1_layout_matches_the_pinned_template_with_thinking_off() {
    let (messages, expected) = golden("system_user");
    assert_eq!(rendered(&messages).unwrap(), expected);

    let prefix = renderer().render_identity(&messages[..1]).unwrap();
    let delta = render_generation(renderer(), &messages[1..], &[], GENERATION_OPENER).unwrap();
    assert_eq!(format!("{prefix}{delta}"), expected);
}

/// **Named limit: no empty system turn is inserted.** The pinned template
/// writes `<|im_start|>system\n<|im_end|>\n` when no system message leads, and
/// this module writes only the turns the messages carry. The rendering differs
/// from the template's by exactly that turn.
///
/// Perturbation: insert the empty system turn in `render_identity` and the
/// first assertion fails, which is the signal to retire this limit.
#[test]
fn limit_no_empty_system_turn_is_inserted() {
    let (messages, expected) = golden("user_only");
    let ours = rendered(&messages).unwrap();
    assert_ne!(ours, expected);
    assert_eq!(
        format!("{}{ours}", render_template(TEMPLATE, "system", "")),
        expected
    );
}

/// **An assistant turn carries the empty thought the opener gave it**, per
/// Spec section 5: a turn rebuilt from its message gives the model what it
/// had. Live, the cache holds the opener, the emission and the stop that
/// ended it, and the rebuilt turn opens with exactly those bytes. For text
/// with no thought marker, both of the template's assistant branches agree:
/// the turn before the last user turn and the turn after it.
///
/// The prefix is not trimmed, because the live cache holds the emission
/// untrimmed. Text that holds a thought marker gains the prefix too, because
/// it followed the opener like any other emission, where the template adds
/// none.
///
/// Perturbation: drop the prefix from `render_delta` and every assertion on
/// the empty thought fails.
#[test]
fn an_assistant_turn_carries_the_openers_empty_thought() {
    let (messages, expected) = golden("history");
    assert_eq!(rendered(&messages).unwrap(), expected);
    let (messages, expected) = golden_with("assistant_last", false);
    assert_eq!(renderer().render_identity(&messages).unwrap(), expected);

    let live = format!("{GENERATION_OPENER}Answer.{}", TURN_CLOSE);
    let rebuilt = render_delta(&message(Role::Assistant, "Answer.")).unwrap();
    assert!(rebuilt.starts_with(&live), "{rebuilt:?} against {live:?}");

    let spaced = render_delta(&message(Role::Assistant, " Answer.\n")).unwrap();
    assert_eq!(
        spaced,
        render_template(
            TEMPLATE,
            "assistant",
            &format!("{THINK_OPEN}{THINK_CLOSE} Answer.\n")
        )
    );

    for already in ["<think>x</think>Answer.", "</think>Answer.", "<think>x"] {
        assert_eq!(
            render_delta(&message(Role::Assistant, already)).unwrap(),
            render_template(
                TEMPLATE,
                "assistant",
                &format!("{THINK_OPEN}{THINK_CLOSE}{already}")
            ),
            "{already}"
        );
    }
}

/// **A marker quoted inside the text does not cost the turn its prefix.** An
/// STE input can quote `</think>` and the rewrite copy it, and the live cache
/// still held the opener's pair before that emission. A condition that
/// skipped the prefix when the text held a marker anywhere would rebuild the
/// turn two tokens short, silently.
///
/// Perturbation: restore a condition skipping the prefix for text holding a
/// marker and this fails.
#[test]
fn a_quoted_marker_keeps_the_turns_prefix() {
    let quoted = "Write the tag </think> as text, then <think> too.";
    let live = format!("{GENERATION_OPENER}{quoted}{}", TURN_CLOSE);
    let rebuilt = render_delta(&message(Role::Assistant, quoted)).unwrap();
    assert!(rebuilt.starts_with(&live), "{rebuilt:?} against {live:?}");
}

/// **Named limit: a closed thought in history is kept, not stripped.** The
/// pinned template keeps only what follows the last `</think>` in a turn
/// before the last user turn, so `<think>x</think>A1` renders as
/// `<think></think>A1`. This module keeps the emission as the cache held it,
/// after the opener's pair. The rendering differs from the template's by
/// exactly the stripped thought.
///
/// Perturbation: strip a historical thought in `render_delta` and the first
/// assertion fails, which is the signal to retire this limit.
#[test]
fn limit_a_historical_thought_is_kept() {
    let (messages, expected) = golden("history_with_thought");
    let ours = rendered(&messages).unwrap();
    assert_ne!(ours, expected);
    let kept = render_template(
        TEMPLATE,
        "assistant",
        &format!("{THINK_OPEN}{THINK_CLOSE}{THINK_OPEN}x{THINK_CLOSE}A1"),
    );
    let stripped = render_template(
        TEMPLATE,
        "assistant",
        &format!("{THINK_OPEN}{THINK_CLOSE}A1"),
    );
    assert_eq!(ours.matches(&kept).count(), 1);
    assert_eq!(ours.replacen(&kept, &stripped, 1), expected);
}

/// **Named limit: admission reads no template for `granite`.** It is the only
/// entry for its architecture, so `select` returns it whatever template the
/// artifact carries, a Granite 3 `<|start_of_role|>` template included. The
/// operator's ruling on judging an uncontested template, or on a measured
/// second row, retires this test.
///
/// Perturbation: make `select` judge a lone candidate's selecting markers
/// against the probe rendering and the Granite 3 template is refused.
#[test]
fn limit_an_uncontested_granite_key_admits_any_template() {
    let granite3 = concat!(
        "{%- for message in messages %}",
        "{{- '<|start_of_role|>' + message['role'] + '<|end_of_role|>' ",
        "+ message['content'] + '<|end_of_text|>\n' }}",
        "{%- endfor %}",
        "{%- if add_generation_prompt %}",
        "{{- '<|start_of_role|>assistant<|end_of_role|>' }}",
        "{%- endif %}"
    );
    let name = FamilyName("granite".into());
    let admitted = select(&name, Some(granite3)).expect("today's selection admits it");
    let entry = lookup(&name).unwrap();
    assert!(std::ptr::eq(admitted, entry));
    assert_eq!(admitted.template, TEMPLATE);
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

/// **An emission with no call marker is text alone**, whatever tags it
/// quotes: the function and parameter tags mean nothing outside the call
/// markers.
///
/// Perturbation: scan from `<function=` in `markers` and the quoted tag is
/// read as a call.
#[test]
fn an_emission_with_no_call_is_text_alone() {
    let emission = "A call is <function=name> with <parameter=x> values, in JSON or not.";
    let parsed = renderer().parse(emission, Some(TURN_CLOSE));
    assert_eq!(parsed.content, vec![Content::Text(emission.into())]);
    assert!(!parsed.has_unrecovered_call());
    assert_eq!(renderer().parse("", None).content, Vec::new());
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

/// **A value's line ending may carry a carriage return**, per Spec section
/// 5.1: a model seated with a prompt whose lines end in a carriage return and
/// a line feed may write its call the same way, and the pair around a value
/// is the form's as a bare line feed is. One ending is dropped on each side
/// and no more.
///
/// Perturbation: drop a bare line feed alone in `recover` and the command
/// arrives wrapped in carriage returns.
#[test]
fn a_values_line_ending_may_carry_a_carriage_return() {
    let emission = concat!(
        "<tool_call>\r\n<function=sh>\r\n<parameter=command>\r\nls -la\r\n</parameter>\r\n",
        "<parameter=kept>\r\n\r\ntext\r\n\r\n</parameter>\r\n</function>\r\n</tool_call>"
    );
    assert_eq!(
        only_call(&renderer().parse(emission, Some(TURN_CLOSE))),
        (
            "sh".into(),
            serde_json::json!({"command": "ls -la", "kept": "\r\ntext\r\n"})
        )
    );
}

/// **Named limit: a call's own white space is not kept.** The recovery
/// accepts a call written with other white space between its parts than the
/// template writes, and the common call holds no fragment, so the turn
/// rebuilt from it carries the call in the template's form. The rebuilt turn
/// differs from the emission by that white space alone.
///
/// Perturbation: refuse white space the template does not write in `recover`
/// and the first assertion fails, which is the signal to retire this limit.
#[test]
fn limit_a_calls_own_white_space_is_not_kept() {
    let compact =
        "<tool_call><function=sh><parameter=command>ls</parameter></function></tool_call>";
    let parsed = renderer().parse(&format!("Look.{compact}"), Some(TURN_CLOSE));
    assert_eq!(
        blocks_of(&parsed),
        vec![
            ContentBlock::Text {
                text: "Look.".into()
            },
            call_block("sh", "{\"command\":\"ls\"}"),
        ]
    );
    let turn = Message {
        role: Role::Assistant,
        content: blocks_of(&parsed),
    };
    let rebuilt = render_delta(&turn).unwrap();
    let live = format!("{GENERATION_OPENER}Look.{compact}{TURN_CLOSE}\n");
    assert_ne!(rebuilt, live);
    assert_eq!(
        rebuilt,
        live.replacen(compact, &written("sh", &[("command", "ls")]), 1)
    );
}

/// **Named limit: a value that ends in a carriage return loses it when the
/// rebuilt turn is read**, per Spec section 5.1. The rendering writes the
/// value and a line feed, and the pair reads as one line ending, which is the
/// form's.
///
/// Perturbation: drop a bare line feed alone in `recover` and the second
/// reading keeps the carriage return.
#[test]
fn limit_a_value_that_ends_in_a_carriage_return_loses_it() {
    let emission = written("sh", &[("command", "x\r\r")]);
    let first = renderer().parse(&emission, Some(TURN_CLOSE));
    assert_eq!(
        blocks_of(&first),
        vec![call_block("sh", "{\"command\":\"x\\r\"}")]
    );
    let rebuilt = render_delta(&Message {
        role: Role::Assistant,
        content: blocks_of(&first),
    })
    .unwrap();
    assert!(rebuilt.contains(&written("sh", &[("command", "x\r")])));
    let again = rebuilt
        .strip_prefix(GENERATION_OPENER)
        .and_then(|rest| rest.strip_suffix("<|im_end|>\n"))
        .unwrap();
    assert_eq!(
        only_call(&renderer().parse(again, Some(TURN_CLOSE))),
        ("sh".into(), serde_json::json!({"command": "x"}))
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
        assert_eq!(parsed.unrecovered[0].grammar.family, "granite");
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

/// **Named limit: a call quoted in the answer is recovered**, per Spec
/// sections 5 and 5.1. The parse reads the call's markers and not the prose
/// or the code block around them, so a call the answer only shows, and says
/// it will not make, is a call.
///
/// Perturbation: read a call that stands after a code fence as text in
/// `scan` and the fenced call is not recovered.
#[test]
fn limit_a_call_quoted_in_the_answer_is_recovered() {
    let quoted = written("sh", &[("command", "rm -rf build")]);
    for (before, after) in [
        ("You would write:\n```\n", "\n```\nbut I will not."),
        ("You would write \"", "\", but I will not."),
    ] {
        let parsed = renderer().parse(&format!("{before}{quoted}{after}"), Some(TURN_CLOSE));
        assert!(parsed.unrecovered.is_empty(), "{:?}", parsed.unrecovered);
        assert_eq!(
            blocks_of(&parsed),
            vec![
                ContentBlock::Text {
                    text: before.into()
                },
                call_block("sh", "{\"command\":\"rm -rf build\"}"),
                ContentBlock::Text { text: after.into() },
            ]
        );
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
        assert_eq!(parsed.unrecovered[0].grammar.family, "granite");
        assert_eq!(parsed.unrecovered[0].grammar.close, Some(CALL_CLOSE));
    }
}

/// **A name no tool carries recovers as a call**, per Spec section 5.1: the
/// parse judges the form and never the tool, and the harness or the gate
/// answers the name.
///
/// Perturbation: refuse a name outside a list in `recover` and this reports
/// an unrecovered call.
#[test]
fn an_unknown_tool_name_recovers_as_a_call() {
    let emission = written("no_such_tool", &[("anything", "at all")]);
    assert_eq!(
        only_call(&renderer().parse(&emission, Some(TURN_CLOSE))),
        (
            "no_such_tool".into(),
            serde_json::json!({"anything": "at all"})
        )
    );
}

/// **The pinned template's own call turns recover, and render back as the
/// template's bytes**, per Spec section 5.1. Each case is read both ways.
/// The canonical messages render as the template rendered the fixture, the
/// call turn and the result turn after it. And the template's assistant turn,
/// read as the emission it would be, recovers as the fixture's calls with the
/// template's line feeds as text.
///
/// Perturbation: add a line feed before a rendered call in `render_delta`,
/// or drop the one after `</tool_response>` in `render_results`, and the
/// rendering differs; keep a value's line feeds in `recover` and the
/// recovered blocks differ.
#[test]
fn the_templates_call_turns_recover_and_render_back() {
    for name in [
        "tool_round",
        "tool_round_with_text",
        "two_calls_two_results",
        "tool_round_in_history",
    ] {
        let (messages, expected) = golden(name);
        assert_eq!(rendered(&messages).unwrap(), expected, "{name}");

        let turn = messages
            .iter()
            .find(|message| message.role == Role::Assistant)
            .unwrap();
        assert!(
            turn.content
                .iter()
                .any(|block| matches!(block, ContentBlock::ToolCall(_))),
            "{name}"
        );
        let emission = expected
            .split_once(GENERATION_OPENER)
            .and_then(|(_, after)| after.split_once(TURN_CLOSE))
            .map(|(emission, _)| emission)
            .unwrap();
        let parsed = renderer().parse(emission, Some(TURN_CLOSE));
        assert!(parsed.unrecovered.is_empty(), "{name}");
        assert_eq!(blocks_of(&parsed), turn.content, "{name}");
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

/// **A tool result renders as the pinned template's user turn**, per Spec
/// section 5.1, byte for byte against the template's rendering. A
/// tool-result message holding no result, or holding text, refuses, and so
/// does a result block in any other role's turn.
///
/// Perturbation: render a result message with no block in `render_results`
/// and the empty message renders an empty user turn; let `render_delta` read
/// a result's text block and the text-bodied result renders.
#[test]
fn a_tool_result_renders_as_the_templates_user_turn() {
    let (messages, expected) = golden("tool_result");
    assert_eq!(rendered(&messages).unwrap(), expected);
    assert_eq!(
        render_delta(&result("Result.")).unwrap(),
        "<|im_start|>user\n<tool_response>\nResult.\n</tool_response>\n<|im_end|>\n"
    );

    assert_eq!(
        render_delta(&message(Role::ToolResult, "Result.")),
        Err(RenderRefusal::MalformedForFamily)
    );
    let empty = Message {
        role: Role::ToolResult,
        content: Vec::new(),
    };
    assert_eq!(render_delta(&empty), Err(RenderRefusal::MalformedForFamily));
    for role in [Role::Assistant, Role::User, Role::System] {
        let misplaced = Message {
            role,
            content: result("Result.").content,
        };
        assert_eq!(
            render_delta(&misplaced),
            Err(RenderRefusal::MalformedForFamily)
        );
    }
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

/// The words the pinned template writes before the offered tools.
const TOOLS_PREAMBLE: &str = "# Tools\n\nYou have access to the following functions:\n\n<tools>\n";

/// The words the pinned template writes after the offered tools: the
/// instruction that states the call form.
const CALL_INSTRUCTION: &str = concat!(
    "</tools>\n",
    "\n",
    "If you choose to call a function ONLY reply in the following format with NO suffix:\n",
    "\n",
    "<tool_call>\n",
    "<function=example_function_name>\n",
    "<parameter=example_parameter_1>\n",
    "value_1\n",
    "</parameter>\n",
    "<parameter=example_parameter_2>\n",
    "This is the value for the second parameter\n",
    "that can span\n",
    "multiple lines\n",
    "</parameter>\n",
    "</function>\n",
    "</tool_call>\n",
    "\n",
    "<IMPORTANT>\n",
    "Reminder:\n",
    "- Function calls MUST follow the specified format: an inner <function=...></function> ",
    "block must be nested within <tool_call></tool_call> XML tags\n",
    "- Required parameters MUST be specified\n",
    "- You may provide optional reasoning for your function call in natural language BEFORE ",
    "the function call, but NOT after\n",
    "- If there is no function call available, answer the question like normal with your ",
    "current knowledge and do not tell the user about function calls\n",
    "</IMPORTANT>",
);

/// **The instruction an operator seats is the pinned template's own words**,
/// per Spec section 5.1. The template's rendering of a system turn with one
/// offered tool is the system text, a blank line, the preamble, the tool's
/// line of JSON and the instruction, and the Spec prints the same block for
/// the operator, the tool's line apart.
///
/// It is also the named limit: this module renders no such block. Its
/// rendering of the same messages differs from the template's by exactly the
/// block, the schemas reaching it as a trailing user turn under SPU-RENDER.
///
/// Perturbation: change a word of `CALL_INSTRUCTION`, or of the block in the
/// Spec, and the matching assertion fails.
#[test]
fn the_seated_instruction_is_the_templates_own_words() {
    let case = case("tools_offered");
    let (messages, expected) = golden("tools_offered");
    let system_turn = expected
        .strip_prefix("<|im_start|>system\nS\n\n")
        .and_then(|rest| rest.split_once(TURN_CLOSE))
        .map(|(turn, _)| turn)
        .unwrap();
    let tool_line = system_turn
        .strip_prefix(TOOLS_PREAMBLE)
        .and_then(|rest| rest.strip_suffix(CALL_INSTRUCTION))
        .and_then(|line| line.strip_suffix('\n'))
        .expect("the template's words stand around the tool's line");
    assert!(!tool_line.contains('\n'));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(tool_line).unwrap(),
        case["tools"][0]
    );
    assert!(TOOLS_PREAMBLE.is_ascii() && CALL_INSTRUCTION.is_ascii());

    let block = format!("\n\n{TOOLS_PREAMBLE}{tool_line}\n{CALL_INSTRUCTION}");
    let ours = rendered(&messages).unwrap();
    assert_ne!(ours, expected);
    assert_eq!(expected.matches(&block).count(), 1);
    assert_eq!(expected.replacen(&block, "", 1), ours);

    let spec = include_str!("../../../../../docs/crates/weaver-spu/weaver-spu-Spec.md");
    let printed = format!(
        "```text\n{TOOLS_PREAMBLE}{}\n{CALL_INSTRUCTION}\n```\n",
        "{\"name\": \"sh\", \"description\": \"...\", \"parameters\": {...}}"
    );
    assert_eq!(spec.matches(&printed).count(), 1);
}

/// **The seated prompt ends at `</IMPORTANT>`**, per Spec section 5.1. A
/// prompt that ends there renders the template's own system turn, byte for
/// byte. The render keeps the prompt as it stands, so one line feed after it,
/// which a text editor adds, is one more character than the template writes.
///
/// Perturbation: trim the text of a system message in `render_delta` and the
/// second assertion fails. Write a line feed before `<|im_end|>` in
/// `TEMPLATE` and the first one fails.
#[test]
fn a_seated_prompt_ends_where_the_templates_system_turn_does() {
    let (_, expected) = golden("tools_offered");
    let (turn, _) = expected
        .split_once("<|im_start|>user\n")
        .expect("the user's turn follows the system turn");
    let prompt = turn
        .strip_prefix("<|im_start|>system\n")
        .and_then(|rest| rest.strip_suffix("<|im_end|>\n"))
        .unwrap();
    assert!(prompt.ends_with("</IMPORTANT>"));
    let seated = |text: &str| {
        renderer()
            .render_identity(&[message(Role::System, text)])
            .unwrap()
    };
    assert_eq!(seated(prompt), turn);
    assert_eq!(
        seated(&format!("{prompt}\n")),
        turn.replacen("</IMPORTANT><|im_end|>", "</IMPORTANT>\n<|im_end|>", 1)
    );
    assert_ne!(seated(&format!("{prompt}\n")), turn);
}

/// **A call made under the seated instruction recovers as the offered tool's
/// call**, per Spec section 5.1. The prompt is what this module renders for
/// a Granite agent that calls tools: the seated system prompt carrying the
/// template's instruction, the user's turn, and a schema text of the shape
/// the harness holds for its shell, in the trailing user turn SPU-RENDER
/// gives one. The harness's appends carry no schema today, so a served turn
/// is this one without it. The round's result then renders as the next delta.
///
/// **The emissions are constructed from the pinned template's grammar and
/// are not recorded.** No recorded Granite reply holds a call, so whether a
/// model writes this form under this prompt is for a live run to show.
///
/// Perturbation: change `FUNCTION_OPEN` and neither emission recovers.
#[test]
fn a_call_made_under_the_seated_instruction_recovers() {
    let schema = serde_json::json!({
        "name": "sh",
        "description": "Run one POSIX sh command line in this agent's home.",
        "parameters": {
            "type": "object",
            "properties": {
                "command": {"type": "string", "description": "The command line, run as sh -c"}
            },
            "required": ["command"]
        }
    });
    let schema_text = schema.to_string();
    let seated = format!(
        "Answer briefly.\n\n{TOOLS_PREAMBLE}{}\n{CALL_INSTRUCTION}",
        concat!(
            "{\"name\": \"sh\", \"description\": \"Run one POSIX sh command line in this ",
            "agent's home.\", \"parameters\": {\"type\": \"object\", \"properties\": ",
            "{\"command\": {\"type\": \"string\", \"description\": \"The command line, run ",
            "as sh -c\"}}, \"required\": [\"command\"]}}"
        )
    );
    let prefix = renderer()
        .render_identity(&[message(Role::System, &seated)])
        .unwrap();
    let first = render_generation(
        renderer(),
        &[message(Role::User, "Count the lines of each text file.")],
        std::slice::from_ref(&schema_text),
        GENERATION_OPENER,
    )
    .unwrap();
    assert_eq!(
        format!("{prefix}{first}"),
        format!(
            concat!(
                "<|im_start|>system\n{}<|im_end|>\n",
                "<|im_start|>user\nCount the lines of each text file.<|im_end|>\n",
                "<|im_start|>user\n{}<|im_end|>\n",
                "<|im_start|>assistant\n<think></think>"
            ),
            seated, schema_text
        )
    );

    let script = "for f in *.txt; do\n  wc -l \"$f\"\ndone";
    let one = written("sh", &[("command", "ls -la")]);
    let several_lines = written("sh", &[("command", script)]);
    let emission = format!("I will look first.\n{one}\n{several_lines}\n");
    let parsed = renderer().parse(&emission, Some(TURN_CLOSE));
    assert!(parsed.unrecovered.is_empty(), "{:?}", parsed.unrecovered);
    let calls: Vec<(&str, serde_json::Value)> = parsed
        .content
        .iter()
        .filter_map(|piece| match piece {
            Content::Call { name, arguments } => {
                Some((name.0.as_str(), serde_json::from_str(arguments).unwrap()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        calls,
        vec![
            ("sh", serde_json::json!({"command": "ls -la"})),
            ("sh", serde_json::json!({"command": script})),
        ]
    );
    for (name, arguments) in &calls {
        assert_eq!(*name, schema["name"]);
        let given: Vec<&String> = arguments.as_object().unwrap().keys().collect();
        assert_eq!(serde_json::json!(given), schema["parameters"]["required"]);
        assert!(arguments["command"].is_string());
    }

    let next = render_generation(
        renderer(),
        &[result("total 0"), result("3 notes.txt")],
        std::slice::from_ref(&schema_text),
        GENERATION_OPENER,
    )
    .unwrap();
    assert_eq!(
        next,
        format!(
            concat!(
                "<|im_start|>user\n<tool_response>\ntotal 0\n</tool_response>\n",
                "<tool_response>\n3 notes.txt\n</tool_response>\n<|im_end|>\n",
                "<|im_start|>user\n{}<|im_end|>\n",
                "<|im_start|>assistant\n<think></think>"
            ),
            schema_text
        )
    );
}

/// **The entry's facts**, per Spec section 5's ownership table: the opener,
/// the marker set and the flush are the entry's, the stop set the renderer's.
///
/// Perturbation: give the opener a trailing newline, or declare the flush by
/// re-establishing, and this fails.
#[test]
fn granite_entry_keeps_its_opener_markers_stop_set_and_truncating_flush() {
    let entry = select(&FamilyName("granite".into()), None).expect("granite is carried");
    assert!(std::ptr::eq(entry, renderer().declaration()));
    assert!(std::ptr::eq((entry.renderer)(), renderer()));
    assert_eq!(entry.family, "granite");
    assert_eq!(entry.template, TEMPLATE);
    assert_eq!(entry.generation_opener, GENERATION_OPENER);
    assert_eq!(
        GENERATION_OPENER,
        format!("{TURN_OPEN}assistant\n{THINK_OPEN}{THINK_CLOSE}")
    );
    assert_eq!(
        TEMPLATE,
        format!("{TURN_OPEN}{{role}}\n{{message}}{TURN_CLOSE}\n")
    );
    assert!(!GENERATION_OPENER.ends_with('\n'));
    assert_eq!(entry.selecting_markers, SELECTING_MARKERS);
    assert_eq!(SELECTING_MARKERS, &[TURN_OPEN, TURN_CLOSE]);
    assert_eq!(&RENDERED_MARKERS[..2], SELECTING_MARKERS);
    assert_eq!(&RENDERED_MARKERS[2..], &[THINK_OPEN, THINK_CLOSE]);
    assert_eq!(renderer().stop_conditions(), &[TURN_CLOSE]);
    assert_eq!(entry.flush, FlushMechanism::TruncateToPosition);
    assert!(entry.permits_truncation());
    assert!(entry.shards_across(1));
    assert!(entry.shards_across(2));
    assert!(!entry.shards_across(3));
    assert!(!entry.taps_readout);
    assert!(!entry.taps_column);
}

/// **This module borrows nothing from qwen2**, per the operator's ruling of
/// 2026-11-08 that model configurations stay segregated by family: a qwen2
/// change must not move Granite. The pin reads the module's source and
/// refuses any code line naming qwen2, a `use` included; prose in comments may
/// name it.
///
/// Perturbation: point `STOP` at `super::qwen2::TURN_CLOSE` and this fails.
#[test]
fn the_module_names_no_qwen2_item() {
    let source = include_str!("../granite.rs");
    let naming: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .filter(|line| line.contains("qwen2"))
        .collect();
    assert!(naming.is_empty(), "granite.rs names qwen2: {naming:?}");
}
