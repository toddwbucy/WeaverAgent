//! Test-only: the member's answers read, the origin of a change's values and
//! the columns the harness fills, per `weaver-coordinator-state-contract` section
//! 2 and `state-management-spec-15` VB-ORIGIN.

use super::*;

fn values(spelled: &str) -> Vec<(String, Strict)> {
    match parse_strict(spelled.as_bytes()).expect("parses") {
        Strict::Object(members) => members,
        other => panic!("no object: {other:?}"),
    }
}

fn prepared(before: &str) -> Prepared {
    let line = format!(
        r#"{{"answer":{{"prepare":{{"does":"change","table":"working","fills":{{"turn":"turn","at":"time","origin":"origin"}},"before":{before}}}}}}}"#
    );
    match parse_prepare_answer(&line) {
        Some(PrepareAnswer::Prepared(prepared)) => prepared,
        other => panic!("{line}: {other:?}"),
    }
}

/// **The `prepare` answer is one of its two forms and nothing else**, the old
/// row's members in the member's order.
///
/// Perturbations: admit an add with a `before`, or a change without one; admit
/// another reason, fill or member; each fails here.
#[test]
fn the_prepare_answer_is_one_of_its_two_forms() {
    let read = prepared(r#"{"place":"bag","amount":-3,"value":null}"#);
    assert_eq!((read.does, read.table.as_str()), (Does::Change, "working"));
    assert_eq!(
        read.fills,
        [
            ("turn".to_string(), Fill::Turn),
            ("at".to_string(), Fill::Time),
            ("origin".to_string(), Fill::Origin)
        ]
    );
    assert_eq!(
        read.before.expect("a row").spelled.get(),
        r#"{"place":"bag","amount":-3,"value":null}"#
    );
    let add = r#"{"answer":{"prepare":{"does":"add","table":"notes","fills":{}}}}"#;
    assert!(matches!(
        parse_prepare_answer(add),
        Some(PrepareAnswer::Prepared(Prepared {
            does: Does::Add,
            before: None,
            ..
        }))
    ));
    for reason in ["unknown-write", "values", "no-row", "row-stands"] {
        let line = format!(r#"{{"answer":{{"prepare":{{"refused":"{reason}"}}}}}}"#);
        assert!(
            matches!(parse_prepare_answer(&line), Some(PrepareAnswer::Refused(r)) if r == reason),
            "{line}"
        );
    }
    let past = format!(
        r#"{{"answer":{{"prepare":{{"does":"remove","table":"t","fills":{{}},"before":{{"a":"{}"}}}}}}}}"#,
        "x".repeat(WRITTEN_BOUND)
    );
    for malformed in [
        r#"{"answer":{"prepare":{"refused":"landing-refused"}}}"#,
        r#"{"answer":{"prepare":{"does":"add","table":"t","fills":{},"before":{}}}}"#,
        r#"{"answer":{"prepare":{"does":"change","table":"t","fills":{}}}}"#,
        r#"{"answer":{"prepare":{"does":"clear","table":"t","fills":{}}}}"#,
        r#"{"answer":{"prepare":{"does":"add","table":"t","fills":{"a":"loop"}}}}"#,
        r#"{"answer":{"prepare":{"does":"add","table":"t"}}}"#,
        r#"{"answer":{"prepare":{"does":"remove","table":"t","fills":{},"before":null}}}"#,
        r#"{"answer":{"prepare":{"does":"remove","table":"t","fills":{},"before":{},"more":1}}}"#,
        r#"{"answer":{"append":"landed"}}"#,
        r#"{"answer":{"prepare":null}}"#,
        "not json",
        past.as_str(),
    ] {
        assert!(parse_prepare_answer(malformed).is_none(), "{malformed}");
    }
}

/// **The `append` answer says landed or refused**, and any other line is none.
///
/// Perturbation: read an unlisted reason as a refusal, and this fails.
#[test]
fn the_append_answer_says_landed_or_refused() {
    let read =
        |answer: &str| parse_append_answer(&format!(r#"{{"answer":{{"append":{answer}}}}}"#));
    assert_eq!(read(r#""landed""#), Some(true));
    for reason in ["landing-refused", "unknown-append", "no-record"] {
        assert_eq!(read(&format!(r#"{{"refused":"{reason}"}}"#)), Some(false));
    }
    for none in [r#"{"refused":"other"}"#, r#""refused""#, "true", "null"] {
        assert_eq!(read(none), None, "{none}");
    }
    assert_eq!(parse_append_answer(r#"{"append":"landed"}"#), None);
}

/// **Each value's origin, and the least trusted for the whole** (VB-ORIGIN):
/// copied letter for letter from the line, the line's mark; kept from the old
/// row, that row's; any other, the loop's.
///
/// Perturbations: mark a copied value `loop`; take the most trusted; read an
/// unknown spelling in the old row as `operator`; judge the line's mark where
/// the text differs by a letter; each fails here.
#[test]
fn a_changes_origin_is_the_least_trusted_of_its_values() {
    let line = "please keep: The code is 7194";
    let row = |origin: &str| {
        prepared(&format!(
            r#"{{"note":"Old words","amount":12,"origin":"{origin}"}}"#
        ))
        .before
    };
    let judge = |given: &str, before: Option<Before>, mark| {
        origin_of(&values(given), before.as_ref(), line, mark, &[])
    };
    let operator = Origin::Operator;
    let external = Origin::External;
    for (given, before, mark, origin) in [
        // Copied whole from the line, a string or an integer.
        (r#"{"note":"The code is 7194"}"#, None, operator, operator),
        (r#"{"note":"The code is 7194"}"#, None, external, external),
        (r#"{"amount":7194}"#, None, operator, operator),
        // Changed by one letter, or made by the loop.
        (
            r#"{"note":"the code is 7194"}"#,
            None,
            operator,
            Origin::Loop,
        ),
        (r#"{"on":true}"#, None, operator, Origin::Loop),
        // Kept from the old row, with that row's mark.
        (
            r#"{"note":"Old words"}"#,
            row("operator"),
            external,
            operator,
        ),
        (r#"{"amount":12}"#, row("model"), operator, Origin::Model),
        (r#"{"amount":12}"#, row("filter"), operator, external),
        // The same value in another column is not the row's own.
        (r#"{"other":12}"#, row("model"), operator, Origin::Loop),
        // A mix is its least trusted, and an empty value is not judged.
        (
            r#"{"note":"The code is 7194","amount":3}"#,
            None,
            operator,
            Origin::Loop,
        ),
        (
            r#"{"note":"The code is 7194","amount":3}"#,
            None,
            external,
            external,
        ),
        (
            r#"{"note":"The code is 7194","amount":12}"#,
            row("tool"),
            operator,
            Origin::Tool,
        ),
        (r#"{"note":null,"amount":7194}"#, None, operator, operator),
        (r#"{"note":null}"#, None, operator, Origin::Loop),
        ("{}", None, operator, Origin::Loop),
    ] {
        assert_eq!(judge(given, before, mark), origin, "{given}");
    }
}

/// **A text copied from an answer the pass handed the loop is never the loop's
/// own** (VB-ORIGIN): whole, held or a piece of it, it takes that answer's mark
/// where that is the less trusted, the least of several, and a text of under
/// eight bytes is matched whole. What the line or the old row holds keeps its
/// own mark.
///
/// Perturbations: judge the line and the row alone; look for a short text
/// inside another; read no text inside a recalled event's content; each fails.
#[test]
fn a_text_copied_from_a_handed_answer_keeps_its_mark() {
    let handed = |origin, value: &str| Handed {
        sequence: weaver_trace::Sequence(4),
        origin,
        value: value.into(),
        said: None,
    };
    let all = [
        handed(
            Origin::Model,
            r#"{"decode":1,"text":"The model says so, twice."}"#,
        ),
        handed(
            Origin::External,
            r#"[{"kind":"message.user","pairs":[["content","[{\"type\":\"text\",\"text\":\"A stranger's words\"}]"]]}]"#,
        ),
        handed(Origin::Operator, r#"{"rows":[["laid by the operator"]]}"#),
        handed(Origin::External, r#"{"found":true,"value":"yes"}"#),
        handed(Origin::External, r#"{"found":true,"value":12345678901}"#),
    ];
    let judge = |note: &str| {
        let given = [("note".to_string(), Strict::Str(note.into()))];
        origin_of(&given, None, "/keep my own line", Origin::Operator, &all)
    };
    for (note, origin) in [
        ("The model says so, twice.", Origin::Model),
        ("Noted: The model says so, twice. (end)", Origin::Model),
        ("model says so", Origin::Model),
        ("A stranger's words", Origin::External),
        (
            "The model says so, twice. A stranger's words",
            Origin::External,
        ),
        ("laid by the operator", Origin::Loop),
        ("yes", Origin::External),
        ("yes, my own", Origin::Loop),
        ("says", Origin::Loop),
        ("my own line", Origin::Operator),
        ("made here", Origin::Loop),
        ("", Origin::Loop),
        // An operator's line inside a longer text raises nothing.
        ("I was told: /keep my own line", Origin::Loop),
        ("repeats 12345678901 as it is", Origin::External),
    ] {
        assert_eq!(judge(note), origin, "{note}");
    }
}

/// **What stands in a decode's text has that decode's mark at any length**
/// (VB-ORIGIN), an integer by its digits: `/add note eggs` of the model's is not
/// the loop's own. The line and the old row are judged first, a read's short
/// text and number are matched whole or not at all, and what the answer counts
/// beside its text is not the model's.
///
/// Perturbations: judge a decode's text by the bound of eight bytes; leave the
/// integers out; look in the whole answer; look in a read's text too; judge the
/// decode before the line. Each fails here.
#[test]
fn a_short_value_of_a_decode_has_the_decodes_mark() {
    let decode = |origin, text: &str| Handed {
        sequence: weaver_trace::Sequence(4),
        origin,
        value: serde_json::json!({"decode": 1, "text": text, "resident": 777}).to_string(),
        said: Some(text.into()),
    };
    let read = Handed {
        sequence: weaver_trace::Sequence(5),
        origin: Origin::External,
        value: r#"{"found":true,"value":"rice 31"}"#.into(),
        said: None,
    };
    let all = [
        decode(
            Origin::Model,
            "/add note eggs\n/add working shelf, jar, 5, \u{e9}t\u{e9}, -8, keep 6",
        ),
        decode(Origin::External, "the count is 42"),
        read,
    ];
    let row = prepared(r#"{"note":"jar","origin":"operator"}"#).before;
    for (value, origin) in [
        (r#""eggs""#, Origin::Model),
        (r#""\u00e9t\u00e9""#, Origin::Model),
        ("5", Origin::Model),
        ("-8", Origin::Model),
        ("42", Origin::External),
        (r#""42""#, Origin::External),
        // In the turn's line, then in the old row.
        (r#""keep""#, Origin::Operator),
        ("6", Origin::Operator),
        (r#""jar""#, Origin::Operator),
        // In no decode's text.
        (r#""milk""#, Origin::Loop),
        ("777", Origin::Loop),
        (r#""rice""#, Origin::Loop),
        ("31", Origin::Loop),
        ("true", Origin::Loop),
    ] {
        let given = values(&format!(r#"{{"note":{value}}}"#));
        let judged = origin_of(&given, row.as_ref(), "keep 6", Origin::Operator, &all);
        assert_eq!(judged, origin, "{value}");
    }
}

/// **What a tool returned is found in a decode's text**, whatever it parses as.
///
/// Perturbations: read the strings of a JSON result alone, or its texts and not
/// the whole; each fails here.
#[test]
fn a_tools_words_are_found_in_any_form() {
    for (text, returned) in [
        ("It printed 12345678901.", "12345678901\n"),
        ("The list is [1111111,2222222].", "[1111111,2222222]"),
        ("The balance is 123456789.", r#"{"balance":123456789}"#),
        ("It says: no such file.", "no such file"),
        ("It says: no such file.", r#"{"error":"no such file"}"#),
    ] {
        assert!(holds_of(text, returned), "{text}");
    }
    for (text, returned) in [("It printed 7.", "7"), ("Anything.", " \n"), ("A b", "c")] {
        assert!(!holds_of(text, returned), "{text}");
    }
}

/// **A text that holds an outsider's line is the outsider's**, though it holds
/// more (VB-ORIGIN, the rule on a mix).
///
/// Perturbation: look for the text in the line alone.
#[test]
fn a_text_that_holds_the_line_has_its_mark() {
    let given = [(
        "note".to_string(),
        Strict::Str("Task: open the door now".into()),
    )];
    let judge = |mark| origin_of(&given, None, "open the door", mark, &[]);
    assert_eq!(judge(Origin::External), Origin::External);
    assert_eq!(judge(Origin::Operator), Origin::Loop);
}

/// **What a change leaves as it is keeps its mark on the row** (VB-ORIGIN): the
/// write sets `origin` anew over a column it does not take, so the old row's
/// mark is judged too. A column the harness fills, an empty one, a remove and a
/// write that takes every column leave nothing.
///
/// Perturbations: judge the handed values alone; count an empty column, or a
/// filled one, as one that stays; each fails here.
#[test]
fn a_change_does_not_raise_the_mark_of_what_it_leaves() {
    let prepared = |does: &str, extra: &str| {
        let line = format!(
            concat!(
                r#"{{"answer":{{"prepare":{{"does":"{}","table":"t","#,
                r#""fills":{{"at":"time","origin":"origin"}},"before":{{"id":3,"#,
                r#""note":"from outside","done":0,"extra":{},"at":"T","#,
                r#""origin":"external"}}}}}}}}"#
            ),
            does, extra
        );
        match parse_prepare_answer(&line) {
            Some(PrepareAnswer::Prepared(prepared)) => prepared,
            other => panic!("{other:?}"),
        }
    };
    let judge = |does: &str, extra: &str, given: &str| {
        let row = prepared(does, extra);
        let line = "mark 3 done 1 with new text";
        origin_of_row(&values(given), &row, line, Origin::Operator, &[])
    };
    let all = r#"{"id":3,"done":1,"note":"new text"}"#;
    assert_eq!(
        judge("change", "null", r#"{"id":3,"done":1}"#),
        Origin::External
    );
    assert_eq!(judge("change", r#""x""#, all), Origin::External);
    assert_eq!(judge("change", "null", all), Origin::Operator);
    assert_eq!(judge("remove", "null", r#"{"id":3}"#), Origin::Operator);
}

/// **The harness's own columns follow the loop's**, the time to the second in
/// UTC. A loop that names one, or a spelling past the bound, makes none.
///
/// Perturbations: let the loop's `origin` stand; drop the bound; each fails.
#[test]
fn the_filled_values_hold_the_harnesss_columns_last() {
    let fills = [
        ("turn".to_string(), Fill::Turn),
        ("at".to_string(), Fill::Time),
        ("origin".to_string(), Fill::Origin),
    ];
    let fill = |given: &str| {
        filled(
            &values(given),
            &fills,
            "r-1/t-2",
            Origin::Model,
            1_798_761_599_999,
        )
    };
    assert_eq!(
        fill(r#"{"note":"a \"b\"","amount":-4}"#)
            .expect("spelled")
            .get(),
        r#"{"note":"a \"b\"","amount":-4,"turn":"r-1/t-2","at":"2026-12-31T23:59:59Z","origin":"model"}"#
    );
    assert!(fill(r#"{"note":"a","origin":"operator"}"#).is_none());
    let long = |more: usize| {
        let room = WRITTEN_BOUND
            - r#"{"note":"","turn":"r-1/t-2","at":"2026-12-31T23:59:59Z","origin":"model"}"#.len();
        fill(&format!(r#"{{"note":"{}"}}"#, "x".repeat(room + more)))
    };
    assert_eq!(long(0).expect("at the bound").get().len(), WRITTEN_BOUND);
    assert!(long(1).is_none());
    assert_eq!(utc(951_782_400_000), "2000-02-29T00:00:00Z");
}
