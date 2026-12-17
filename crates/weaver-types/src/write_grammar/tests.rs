use super::*;

fn strict(text: &str) -> Strict {
    parse_strict(text.as_bytes()).expect("the test's JSON parses")
}

#[test]
fn a_member_named_twice_and_a_lone_surrogate_do_not_parse() {
    assert_eq!(parse_strict(br#"{"a":1,"a":2}"#), Err(ParseBreak::Twice));
    assert_eq!(parse_strict(br#""\ud800""#), Err(ParseBreak::Surrogate));
    assert_eq!(parse_strict(br#""\ud800x""#), Err(ParseBreak::Surrogate));
    assert_eq!(parse_strict(b"{"), Err(ParseBreak::NotJson));
    assert_eq!(parse_strict(b"1 2"), Err(ParseBreak::NotJson));
}

#[test]
fn a_key_is_a_string_of_1_to_255_bytes() {
    assert_eq!(key(&strict(r#""k""#)), Some("k"));
    assert_eq!(
        key(&Strict::Str("x".repeat(255))),
        Some("x".repeat(255).as_str())
    );
    assert_eq!(key(&Strict::Str("x".repeat(256))), None);
    assert_eq!(key(&strict(r#""""#)), None);
    assert_eq!(key(&strict("1")), None);
}

#[test]
fn a_written_value_spells_compactly_in_the_order_given() {
    assert_eq!(
        written(&strict(r#"{ "b" : [1, -2, true, null], "a": "é\n" }"#)),
        Ok("{\"b\":[1,-2,true,null],\"a\":\"\u{e9}\\n\"}".to_string())
    );
    assert_eq!(
        written(&strict("18446744073709551615")),
        Ok("18446744073709551615".into())
    );
    assert_eq!(
        written(&strict("-9223372036854775808")),
        Ok("-9223372036854775808".into())
    );
}

#[test]
fn a_written_value_outside_the_grammar_breaks_by_name() {
    assert_eq!(written(&strict("null")), Err(WrittenBreak::Null));
    for number in [
        "1.5",
        "1e3",
        "-0",
        "18446744073709551616",
        "-9223372036854775809",
    ] {
        assert_eq!(
            written(&strict(number)),
            Err(WrittenBreak::Number),
            "{number}"
        );
    }
    let deep = "[".repeat(65) + &"]".repeat(65);
    assert_eq!(written(&strict(&deep)), Err(WrittenBreak::Depth));
    let at_depth = "[".repeat(64) + &"]".repeat(64);
    assert!(written(&strict(&at_depth)).is_ok());
    let at_bound = format!("\"{}\"", "x".repeat(WRITTEN_BOUND - 2));
    assert_eq!(
        written(&strict(&at_bound)).map(|s| s.len()),
        Ok(WRITTEN_BOUND)
    );
    let past = format!("\"{}\"", "x".repeat(WRITTEN_BOUND - 1));
    assert_eq!(written(&strict(&past)), Err(WrittenBreak::Bound));
}

/// **A double at the edge of its range parses, and breaks as a number**,
/// under the floor's own features: the grammar reads it alike in every crate
/// that calls it, admin built alone included. Perturbation: drop
/// `float_roundtrip` from the floor's manifest, and the parse refuses it as
/// no JSON, which fails here under `cargo test -p weaver-types`.
#[test]
fn a_double_at_the_edge_of_its_range_breaks_as_a_number() {
    let edge = parse_strict(b"1.7976931348623158e308").expect("a correctly rounded parse");
    assert_eq!(written(&edge), Err(WrittenBreak::Number));
}

#[test]
fn a_seeds_entries_judge_in_order_and_spell_canonically() {
    let entries = seed_entries(&strict(
        r#"[{"key":"approved-verbs","value":{"verbs": ["add", "check"]}},{"key":"rules","value":"Answer in one sentence."}]"#,
    ))
    .expect("the entries judge");
    assert_eq!(
        entries,
        vec![
            SeedEntry {
                key: "approved-verbs".into(),
                spelling: r#"{"verbs":["add","check"]}"#.into()
            },
            SeedEntry {
                key: "rules".into(),
                spelling: r#""Answer in one sentence.""#.into()
            },
        ]
    );
    let form = canonical_form(&entries);
    assert_eq!(
        form,
        r#"[{"key":"approved-verbs","value":{"verbs":["add","check"]}},{"key":"rules","value":"Answer in one sentence."}]"#
    );
    assert_eq!(read_canonical_form(form.as_bytes()), Some(entries));
    assert_eq!(canonical_form(&[]), "[]");
    assert_eq!(read_canonical_form(b"[]"), Some(Vec::new()));
}

#[test]
fn a_seeds_entries_refuse_by_cause() {
    let cases: &[(&str, EntriesBreak)] = &[
        (r#"{"key":"k","value":1}"#, EntriesBreak::NotArray),
        (r#"[1]"#, EntriesBreak::Shape(0)),
        (r#"[{"key":"k"}]"#, EntriesBreak::Shape(0)),
        (r#"[{"value":1,"key":"k"}]"#, EntriesBreak::Shape(0)),
        (r#"[{"key":"k","value":1,"x":2}]"#, EntriesBreak::Shape(0)),
        (r#"[{"key":"","value":1}]"#, EntriesBreak::Key(0)),
        (r#"[{"key":7,"value":1}]"#, EntriesBreak::Key(0)),
        (
            r#"[{"key":"k","value":null}]"#,
            EntriesBreak::Value(0, WrittenBreak::Null),
        ),
        (
            r#"[{"key":"a","value":1},{"key":"k","value":1.5}]"#,
            EntriesBreak::Value(1, WrittenBreak::Number),
        ),
        (
            r#"[{"key":"k","value":1},{"key":"k","value":2}]"#,
            EntriesBreak::KeyTwice(1),
        ),
    ];
    for (text, cause) in cases {
        assert_eq!(seed_entries(&strict(text)).as_ref(), Err(cause), "{text}");
    }
    let at_bound = format!(
        "[{}]",
        (0..SEED_ENTRIES_BOUND)
            .map(|i| format!(r#"{{"key":"k{i}","value":{i}}}"#))
            .collect::<Vec<_>>()
            .join(",")
    );
    assert_eq!(
        seed_entries(&strict(&at_bound)).map(|e| e.len()),
        Ok(SEED_ENTRIES_BOUND)
    );
    let past = format!(
        "[{}]",
        (0..=SEED_ENTRIES_BOUND)
            .map(|i| format!(r#"{{"key":"k{i}","value":{i}}}"#))
            .collect::<Vec<_>>()
            .join(",")
    );
    assert_eq!(
        seed_entries(&strict(&past)),
        Err(EntriesBreak::TooMany(SEED_ENTRIES_BOUND + 1))
    );
}

#[test]
fn only_the_canonical_spelling_reads_back() {
    // The same entries, spelled with a space, an escape the canonical form
    // does not use, or a trailing newline, are not the canonical form.
    for text in [
        r#"[{"key":"k","value":1} ]"#,
        r#"[{"key":"\u006b","value":1}]"#,
        "[{\"key\":\"k\",\"value\":1}]\n",
        r#"[{"key":"k","value":{"a":1,"a":2}}]"#,
    ] {
        assert_eq!(read_canonical_form(text.as_bytes()), None, "{text}");
    }
    assert!(read_canonical_form(br#"[{"key":"k","value":1}]"#).is_some());
}

#[test]
fn a_state_form_reads_its_prompt_and_entries_in_order() {
    let read = |bytes: &[u8]| read_state_form(bytes).expect("the shape reads");
    let (prompt, entries) = read(
        br#"{"prompt":"You are Ada.","entries":[{"key":"b","value":{"z":1,"a":[true]}},{"key":"a","value":"x"}]}"#,
    );
    assert_eq!(prompt, "You are Ada.");
    assert_eq!(
        canonical_form(&entries.expect("the entries judge")),
        r#"[{"key":"b","value":{"z":1,"a":[true]}},{"key":"a","value":"x"}]"#
    );
    let (_, none) = read(br#"{"prompt":"p","entries":[]}"#);
    assert_eq!(none, Ok(Vec::new()));
    // White space between the members is the frame's to carry.
    assert!(
        read(b" { \"prompt\" : \"p\" , \"entries\" : [ ] } ")
            .1
            .is_ok()
    );
}

#[test]
fn a_state_form_refuses_its_shape_as_the_frame_and_an_entry_as_the_entries() {
    for shape in [
        &b"[]"[..],
        b"not json",
        br#"{"prompt":"p","entries":[]} {}"#,
        br#"{"entries":[],"prompt":"p"}"#,
        br#"{"prompt":"p"}"#,
        br#"{"prompt":"p","entries":[],"more":1}"#,
        br#"{"prompt":"p","prompt":"q","entries":[]}"#,
        br#"{"prompt":"","entries":[]}"#,
        br#"{"prompt":7,"entries":[]}"#,
        br#"{"prompt":"\ud800","entries":[]}"#,
        br#"{"prompt":"p","entries":{}}"#,
    ] {
        assert!(
            read_state_form(shape).is_err(),
            "{} read past the shape",
            String::from_utf8_lossy(shape)
        );
    }
    let entries = |bytes: &[u8]| read_state_form(bytes).expect("the shape reads").1;
    assert_eq!(
        entries(br#"{"prompt":"p","entries":[{"key":"k","value":{"a":1,"a":2}}]}"#),
        Err(StateEntriesBreak::Entry(0, ParseBreak::Twice))
    );
    assert_eq!(
        entries(br#"{"prompt":"p","entries":[{"key":"k","value":"\udc00"}]}"#),
        Err(StateEntriesBreak::Entry(0, ParseBreak::Surrogate))
    );
    assert_eq!(
        entries(br#"{"prompt":"p","entries":[{"key":"k","value":null}]}"#),
        Err(StateEntriesBreak::Entries(EntriesBreak::Value(
            0,
            WrittenBreak::Null
        )))
    );
    assert_eq!(
        entries(br#"{"prompt":"p","entries":[{"key":"k","value":1},{"key":"k","value":2}]}"#),
        Err(StateEntriesBreak::Entries(EntriesBreak::KeyTwice(1)))
    );
    let many = format!(
        r#"{{"prompt":"p","entries":[{}]}}"#,
        vec![r#"{"key":"k","value":1}"#; 33].join(",")
    );
    assert_eq!(
        entries(many.as_bytes()),
        Err(StateEntriesBreak::Entries(EntriesBreak::TooMany(33)))
    );
    // A value nested past the write's depth is the entries' cause, however
    // deep: 65 levels and 200 alike.
    for depth in [65, 200] {
        let deep = format!(
            r#"{{"prompt":"p","entries":[{{"key":"k","value":{}{}}}]}}"#,
            "[".repeat(depth),
            "]".repeat(depth)
        );
        assert!(
            entries(deep.as_bytes()).is_err(),
            "a value {depth} deep judged"
        );
    }
}

/// **A tables-form object is exactly `entries`** (`weaver-admin-operator-contract`
/// section 8.18): its entries read in order as the state form's do, and its
/// shape refuses as the frame where the object is not one, names `prompt` or
/// another member beside `entries`, names `entries` twice, or holds no array;
/// an entry out of the rules is the entries' cause.
///
/// Perturbation: admit any member beside `entries`, and the second shape
/// reads.
#[test]
fn a_tables_form_is_exactly_its_entries() {
    let read = |bytes: &[u8]| read_tables_form(bytes).expect("the shape reads");
    let entries = read(br#"{"entries":[{"key":"routes","value":[]},{"key":"tools","value":[]}]}"#)
        .expect("the entries judge");
    assert_eq!(
        canonical_form(&entries),
        r#"[{"key":"routes","value":[]},{"key":"tools","value":[]}]"#
    );
    assert_eq!(read(b" { \"entries\" : [ ] } "), Ok(Vec::new()));
    for shape in [
        &b"[]"[..],
        b"not json",
        br#"{"prompt":"p","entries":[]}"#,
        br#"{"entries":[],"more":1}"#,
        br#"{"entries":[],"entries":[]}"#,
        br#"{"entries":{}}"#,
        br#"{}"#,
    ] {
        assert!(
            read_tables_form(shape).is_err(),
            "{} read past the shape",
            String::from_utf8_lossy(shape)
        );
    }
    assert_eq!(
        read(br#"{"entries":[{"key":"routes","value":1},{"key":"routes","value":2}]}"#),
        Err(StateEntriesBreak::Entries(EntriesBreak::KeyTwice(1)))
    );
}
