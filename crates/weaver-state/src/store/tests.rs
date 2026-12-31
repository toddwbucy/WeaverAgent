use super::*;

/// **The numbered snapshot frames parse whole or not at all** (Codex on
/// #94, round 10): the ask with its ordinal, the acknowledgement with
/// its ordinal and digest; an ask without the ordinal, or an
/// acknowledgement with one member, is not this ask.
#[test]
fn the_numbered_snapshot_frames_parse_whole_or_not_at_all() {
    assert_eq!(
        parse_ask(r#"{"ask":{"snapshot":{"ask":2,"files":null}}}"#),
        Some(Ask::Snapshot {
            ordinal: 2,
            files: None
        })
    );
    let list = "5".repeat(64);
    assert_eq!(
        parse_ask(&format!(
            r#"{{"ask":{{"snapshot":{{"ask":2,"files":"{list}"}}}}}}"#
        )),
        Some(Ask::Snapshot {
            ordinal: 2,
            files: Some(list)
        })
    );
    // **`files` is always there, and is a digest or `null`**: the ask
    // without it, or with another shape, is no ask.
    for files in [
        r#"5"#.to_string(),
        r#""""#.to_string(),
        format!("\"{}\"", "5".repeat(63)),
        format!("\"{}\"", "A".repeat(64)),
    ] {
        let frame = format!(r#"{{"ask":{{"snapshot":{{"ask":2,"files":{files}}}}}}}"#);
        assert_eq!(parse_ask(&frame), None, "{frame}");
    }
    assert_eq!(parse_ask(r#"{"ask":{"snapshot":{"ask":2}}}"#), None);
    assert_eq!(parse_ask(r#"{"ask":{"snapshot":{}}}"#), None);
    assert_eq!(
        parse_ask(r#"{"acknowledge":{"snapshot":{"ask":2,"digest":"ab"}}}"#),
        Some(Ask::Acknowledge {
            ordinal: 2,
            digest: "ab".into()
        })
    );
    assert_eq!(
        parse_ask(r#"{"acknowledge":{"snapshot":{"digest":"ab"}}}"#),
        None
    );
    // **An extra member refuses as a missing one does** (the #99 area 1
    // review, T16): the acknowledgement's body, its outer object, the
    // whole frame and the snapshot ask's body each carry exactly their
    // members. Perturbations: drop any one member-count guard and its
    // frame parses.
    for frame in [
        r#"{"acknowledge":{"snapshot":{"ask":2,"digest":"ab","extra":1}}}"#,
        r#"{"acknowledge":{"snapshot":{"ask":2,"digest":"ab"},"other":{}}}"#,
        r#"{"acknowledge":{"snapshot":{"ask":2,"digest":"ab"}},"ask":{"shape":{}}}"#,
        r#"{"ask":{"snapshot":{"ask":2,"files":null,"extra":1}}}"#,
        r#"{"acknowledge":{"snapshot":{"ask":"2","digest":"ab"}}}"#,
    ] {
        assert_eq!(parse_ask(frame), None, "{frame}");
    }
    assert!(
        render_finished_answer("x.save-point", 2)
            .starts_with(r#"{"answer":{"finished":{"ask":2,"save-point":"x.save-point"}}}"#)
    );
}

/// **The read ask's frame parses whole or not at all**, per the contract's
/// eighth ask: exactly one member, `key`, a string of 1 to 255 bytes. An
/// extra member, a missing key, a key that is no string, an empty key and a
/// key of 256 bytes are no ask.
///
/// Perturbations: drop the member count and the extra member parses; drop
/// the length range and the empty and long keys parse.
#[test]
fn the_read_frame_parses_whole_or_not_at_all() {
    assert_eq!(
        parse_ask(r#"{"ask":{"read":{"key":"plan"}}}"#),
        Some(Ask::Read { key: "plan".into() })
    );
    let at_bound = format!(
        r#"{{"ask":{{"read":{{"key":"{}a"}}}}}}"#,
        "\u{e9}".repeat(127)
    );
    assert_eq!(
        parse_ask(&at_bound),
        Some(Ask::Read {
            key: format!("{}a", "\u{e9}".repeat(127))
        }),
        "a key of 255 bytes"
    );
    let past_bound = format!(
        r#"{{"ask":{{"read":{{"key":"{}"}}}}}}"#,
        "\u{e9}".repeat(128)
    );
    for frame in [
        r#"{"ask":{"read":{"key":"plan","extra":1}}}"#,
        r#"{"ask":{"read":{}}}"#,
        r#"{"ask":{"read":{"key":7}}}"#,
        r#"{"ask":{"read":{"key":""}}}"#,
        past_bound.as_str(),
    ] {
        assert_eq!(parse_ask(frame), None, "{frame}");
    }
}

/// **The read answer splices the value as it crossed**, per the contract's
/// eighth ask: an object's members stay in the order they landed and a large
/// negative integer stays exact, and at the value's bound of 61440 bytes the
/// frame is 61,484 with its newline. Perturbation: render the value through
/// `serde_json::Value` and the members come out sorted.
#[test]
fn the_read_answer_splices_its_value() {
    let held = |value: &str| HeldWrite {
        value: value.to_string(),
        run: "r-1".into(),
        sequence: 7,
        landed: 3,
    };
    let value = r#"{"zeta":-9223372036854775808,"alpha":[1,"\u0001"]}"#;
    assert_eq!(
        render_read_answer(Some(&held(value))),
        format!(
            "{{\"answer\":{{\"read\":{{\"found\":true,\"value\":{value},\"written\":{{\"run\":\"r-1\",\"sequence\":7,\"landed\":3}}}}}}}}\n"
        )
    );
    assert_eq!(
        render_read_answer(None),
        "{\"answer\":{\"read\":{\"found\":false}}}\n"
    );
    // At the value's bound the frame is 61,567 with its newline and the run
    // reference's spelling inside its quotes, the contract's figure, with
    // `written`'s numbers at their widest.
    let worst = HeldWrite {
        value: format!("\"{}\"", "x".repeat(61440 - 2)),
        run: String::new(),
        sequence: u64::MAX,
        landed: u64::MAX,
    };
    assert_eq!(render_read_answer(Some(&worst)).len(), 61_567);
    // And 61,823 at a run id's bound, 128 printable ASCII bytes each JSON
    // spells in two, the contract's ceiling.
    let widest = HeldWrite {
        run: "\"".repeat(128),
        ..worst
    };
    assert_eq!(render_read_answer(Some(&widest)).len(), 61_823);
}

/// **The asks of 2026-12-16 name themselves as a string**: `tables` alone,
/// and `append` with exactly a string `run` and a count `sequence`; any other
/// member, or a member of another type, is no ask.
#[test]
fn the_tables_and_append_asks_parse_exactly() {
    assert_eq!(parse_ask(r#"{"ask":"tables"}"#), Some(Ask::Tables));
    assert_eq!(
        parse_ask(r#"{"ask":"append","run":"r-1","sequence":7}"#),
        Some(Ask::Append {
            run: "r-1".into(),
            sequence: 7
        })
    );
    for frame in [
        r#"{"ask":"tables","run":"r"}"#,
        r#"{"ask":"append","run":"r"}"#,
        r#"{"ask":"append","run":"r","sequence":-1}"#,
        r#"{"ask":"append","run":1,"sequence":7}"#,
        r#"{"ask":"append","run":"r","sequence":7,"more":0}"#,
        r#"{"ask":"append","run":"r","seq":7}"#,
        r#"{"ask":"shape"}"#,
    ] {
        assert_eq!(parse_ask(frame), None, "{frame}");
    }
}

/// **The `prepare` ask is read as strictly as `query`**: `name` a string and
/// `values` an object, and nothing else, so no member of another name crosses
/// as one. Perturbation: read either ask's object under the other's name.
#[test]
fn the_prepare_ask_parses_exactly() {
    use weaver_types::write_grammar::Strict;
    assert_eq!(
        parse_ask(r#"{"ask":"prepare","name":"w","values":{"b":-1,"a":null}}"#),
        Some(Ask::Prepare {
            name: "w".into(),
            values: vec![("b".into(), Strict::Neg(-1)), ("a".into(), Strict::Null)],
        })
    );
    for frame in [
        r#"{"ask":"prepare","name":"w"}"#,
        r#"{"ask":"prepare","name":"w","params":{}}"#,
        r#"{"ask":"query","name":"w","values":{}}"#,
        r#"{"ask":"prepare","name":7,"values":{}}"#,
        r#"{"ask":"prepare","name":"w","values":[]}"#,
        r#"{"ask":"prepare","name":"w","values":{},"table":"notes"}"#,
        r#"{"ask":"prepare","name":"w","values":{"a":1,"a":2}}"#,
    ] {
        assert_eq!(parse_ask(frame), None, "{frame}");
    }
}

/// **The `query` ask names itself as a string**, with exactly a string `name`
/// and an object `params`, read strictly so its members keep their order and
/// their types for the member's judgment; any other member, a member of
/// another type, or a member named twice is no ask. Perturbations: read the
/// frame loosely, and a `params` member named twice is one; admit a member
/// beside the three.
#[test]
fn the_query_ask_parses_exactly() {
    use weaver_types::write_grammar::Strict;
    assert_eq!(
        parse_ask(r#"{"ask":"query","name":"q","params":{"b":"x","a":null}}"#),
        Some(Ask::Query {
            name: "q".into(),
            params: vec![
                ("b".into(), Strict::Str("x".into())),
                ("a".into(), Strict::Null)
            ],
        })
    );
    for frame in [
        r#"{"ask":"query","name":"q"}"#,
        r#"{"ask":"query","params":{}}"#,
        r#"{"ask":"query","name":7,"params":{}}"#,
        r#"{"ask":"query","name":"q","params":[]}"#,
        r#"{"ask":"query","name":"q","params":{},"more":0}"#,
        r#"{"ask":"query","name":"q","params":{"a":1,"a":2}}"#,
        r#"{"ask":"query","name":"q","name":"r","params":{}}"#,
    ] {
        assert_eq!(parse_ask(frame), None, "{frame}");
    }
}

/// **The `filtered` ask names itself as a string and carries its run, its
/// ordinal and what is acknowledged**, and nothing else
/// (`weaver-coordinator-state-contract` section 2): a member missing, extra or of
/// another type is no ask. Perturbation: admit any length, and the frame with
/// a fifth member is one.
#[test]
fn the_filtered_ask_parses_exactly() {
    assert_eq!(
        parse_ask(r#"{"ask":"filtered","run":"r-1","ordinal":3,"acknowledged":0}"#),
        Some(Ask::Filtered {
            run: "r-1".into(),
            ordinal: 3,
            acknowledged: 0
        })
    );
    for frame in [
        r#"{"ask":"filtered"}"#,
        r#"{"ask":"filtered","run":"r-1","ordinal":3}"#,
        r#"{"ask":"filtered","run":"r-1","ordinal":3,"acknowledged":0,"more":1}"#,
        r#"{"ask":"filtered","run":"r-1","ordinal":3,"acked":0}"#,
        r#"{"ask":"filtered","run":7,"ordinal":3,"acknowledged":0}"#,
        r#"{"ask":"filtered","run":"r-1","ordinal":"3","acknowledged":0}"#,
        r#"{"ask":"filtered","run":"r-1","ordinal":3,"acknowledged":-1}"#,
        r#"{"ask":{"filtered":{"run":"r-1","ordinal":3,"acknowledged":0}}}"#,
    ] {
        assert_eq!(parse_ask(frame), None, "{frame}");
    }
}

/// **The `behind` ask carries its number and nothing else**. Perturbation: admit
/// any length, and the frame with a third member is one.
#[test]
fn the_behind_ask_parses_exactly() {
    assert_eq!(
        parse_ask(r#"{"ask":"behind","ordinal":3}"#),
        Some(Ask::Behind { ordinal: 3 })
    );
    for frame in [
        r#"{"ask":"behind"}"#,
        r#"{"ask":"behind","ordinal":3,"more":1}"#,
        r#"{"ask":"behind","ordinal":"3"}"#,
        r#"{"ask":"behind","ordinal":-1}"#,
        r#"{"ask":{"behind":{"ordinal":3}}}"#,
    ] {
        assert_eq!(parse_ask(frame), None, "{frame}");
    }
}

/// **A frame's `carried` pairs and `elided` paths are read apart from its
/// pairs**, the values raw as they crossed, and each absent where the tee sent
/// none (`weaver-trace-Spec` section 11). One of another shape refuses the
/// frame whole. Perturbation: read a malformed member as empty and the frames
/// below parse.
#[test]
fn a_frames_carried_pairs_and_elided_paths_are_read_apart() {
    let frame = |members: &str| {
        format!(
            r#"{{"envelope":{{"session":"s","run":"r","kind":"tool.call.completed","sequence":"1"}},"pairs":{{"a":1}}{members}}}"#
        )
    };
    let read = parse_distillate(&frame(
        r#","carried":{"b.c":{"z":1, "a":2}},"elided":["d"]"#,
    ))
    .expect("parses");
    assert_eq!(read.pairs, [("a".to_string(), "1".to_string())]);
    assert_eq!(
        read.carried,
        [("b.c".to_string(), r#"{"z":1, "a":2}"#.to_string())]
    );
    assert_eq!(read.elided, ["d"]);
    let bare = parse_distillate(&frame("")).expect("parses");
    assert!(bare.carried.is_empty() && bare.elided.is_empty());
    for members in [
        r#","carried":["b"]"#,
        r#","carried":null"#,
        r#","elided":"d""#,
        r#","elided":[1]"#,
    ] {
        assert_eq!(parse_distillate(&frame(members)), None, "{members}");
    }
}
