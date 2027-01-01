use super::*;

const BOOT: &str = "0123abcd-4567-89ab-cdef-0123456789ab";
const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn record() -> AdminActRecord {
    AdminActRecord {
        act: "0123456789abcdef".into(),
        verb: "load".into(),
        command: "weaver-admin load a1".into(),
        uid: 1000,
        inputs: vec![ActInput {
            name: "declaration".into(),
            sha256: DIGEST.into(),
            bytes: 812,
        }],
        answer: Some("loaded".into()),
        refused: None,
        run: Some("r-1".into()),
        save_point: None,
        started_wall_ms: 1_795_651_200_000,
        ended_wall_ms: 1_795_651_201_840,
        started_monotonic_ns: "5000000000".into(),
        ended_monotonic_ns: "6840000000".into(),
        boot: BOOT.into(),
    }
}

fn line(record: &AdminActRecord) -> Vec<u8> {
    record.render().into_bytes()
}

#[test]
fn a_record_renders_in_declaration_order_and_judges_back_to_itself() {
    let record = record();
    let rendered = record.render();
    assert_eq!(
        rendered,
        concat!(
            r#"{"act":"0123456789abcdef","verb":"load","command":"weaver-admin load a1","uid":1000,"#,
            r#""inputs":[{"name":"declaration","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","bytes":812}],"#,
            r#""answer":"loaded","run":"r-1","started_wall_ms":1795651200000,"ended_wall_ms":1795651201840,"#,
            r#""started_monotonic_ns":"5000000000","ended_monotonic_ns":"6840000000","#,
            r#""boot":"0123abcd-4567-89ab-cdef-0123456789ab"}"#
        )
    );
    assert_eq!(judge(rendered.as_bytes()), Ok(record));
}

#[test]
fn an_empty_input_list_and_absent_options_are_left_out() {
    let mut record = record();
    record.inputs.clear();
    record.run = None;
    let rendered = record.render();
    assert!(
        !rendered.contains("inputs") && !rendered.contains("\"run\""),
        "{rendered}"
    );
    assert_eq!(judge(rendered.as_bytes()), Ok(record));
}

#[test]
fn the_record_spelled_another_way_judges_and_renders_canonically() {
    let spelled = br#"{"boot":"0123abcd-4567-89ab-cdef-0123456789ab", "act":"0123456789abcdef","verb":"stop","command":"weaver-admin stop a1","uid":0,"refused":"OutOfOrder","started_wall_ms":1,"ended_wall_ms":1,"started_monotonic_ns":"7","ended_monotonic_ns":"7"}"#;
    let judged = judge(spelled).expect("judged");
    assert!(
        judged
            .render()
            .starts_with(r#"{"act":"0123456789abcdef","verb":"stop""#)
    );
    assert_ne!(judged.render().as_bytes(), &spelled[..]);
}

#[test]
fn the_judgment_refuses_each_broken_rule() {
    let cases: Vec<(Vec<u8>, ActBreak)> = vec![
        (b"[1]".to_vec(), ActBreak::NotStrict),
        (b"{\"act\":1,\"act\":2}".to_vec(), ActBreak::NotStrict),
        (
            b"{\"act\":\"0123456789abcdef\"".to_vec(),
            ActBreak::NotStrict,
        ),
        (b"{\"act\":\"0123456789abcdef\"}".to_vec(), ActBreak::Shape),
        (
            {
                let mut text = record().render();
                text.insert_str(1, r#""extra":true,"#);
                text.into_bytes()
            },
            ActBreak::Shape,
        ),
        (
            line(&AdminActRecord {
                act: "0123456789ABCDEF".into(),
                ..record()
            }),
            ActBreak::Act,
        ),
        (
            line(&AdminActRecord {
                act: "0123".into(),
                ..record()
            }),
            ActBreak::Act,
        ),
        (
            line(&AdminActRecord {
                verb: "reboot".into(),
                ..record()
            }),
            ActBreak::Verb,
        ),
        (
            line(&AdminActRecord {
                refused: Some("Malformed".into()),
                ..record()
            }),
            ActBreak::Outcome,
        ),
        (
            line(&AdminActRecord {
                answer: None,
                ..record()
            }),
            ActBreak::Outcome,
        ),
        (
            line(&AdminActRecord {
                started_monotonic_ns: "05".into(),
                ..record()
            }),
            ActBreak::Monotonic,
        ),
        (
            line(&AdminActRecord {
                ended_monotonic_ns: "18446744073709551616".into(),
                ..record()
            }),
            ActBreak::Monotonic,
        ),
        (
            line(&AdminActRecord {
                started_monotonic_ns: "-1".into(),
                ..record()
            }),
            ActBreak::Monotonic,
        ),
        (
            line(&AdminActRecord {
                ended_monotonic_ns: "4999999999".into(),
                ..record()
            }),
            ActBreak::Order,
        ),
        (
            line(&AdminActRecord {
                boot: "0123abcd456789abcdef0123456789ab".into(),
                ..record()
            }),
            ActBreak::Boot,
        ),
        (
            line(&AdminActRecord {
                boot: BOOT.to_uppercase(),
                ..record()
            }),
            ActBreak::Boot,
        ),
        (
            line(&AdminActRecord {
                inputs: vec![ActInput {
                    name: "stdin".into(),
                    sha256: "ab".into(),
                    bytes: 2,
                }],
                ..record()
            }),
            ActBreak::Input,
        ),
        (
            line(&AdminActRecord {
                command: "x".repeat(ADMIN_ACT_BOUND),
                ..record()
            }),
            ActBreak::Bound,
        ),
    ];
    for (bytes, expected) in cases {
        assert_eq!(
            judge(&bytes),
            Err(expected.clone()),
            "{}",
            String::from_utf8_lossy(&bytes)
        );
    }
}

#[test]
fn the_wall_clock_may_step_backwards_and_the_record_still_judges() {
    let stepped = AdminActRecord {
        ended_wall_ms: 1,
        ..record()
    };
    assert_eq!(judge(&line(&stepped)), Ok(stepped));
}

#[test]
fn a_record_at_the_bound_judges_and_one_byte_past_it_does_not() {
    let base = record();
    let room = ADMIN_ACT_BOUND - base.render().len();
    let at = AdminActRecord {
        command: format!("{}{}", base.command, "x".repeat(room)),
        ..base.clone()
    };
    assert_eq!(at.render().len(), ADMIN_ACT_BOUND);
    assert!(judge(&line(&at)).is_ok());
    let past = AdminActRecord {
        command: format!("{}x", at.command),
        ..base
    };
    assert_eq!(judge(&line(&past)), Err(ActBreak::Bound));
}

#[test]
fn elapsed_is_the_monotonic_difference_in_whole_milliseconds() {
    assert_eq!(record().elapsed_ms(), Some(1840));
    let short = AdminActRecord {
        ended_monotonic_ns: "5000999999".into(),
        ..record()
    };
    assert_eq!(short.elapsed_ms(), Some(0));
    let backwards = AdminActRecord {
        ended_monotonic_ns: "1".into(),
        ..record()
    };
    assert_eq!(backwards.elapsed_ms(), None);
}

#[test]
fn the_byte_bound_is_256_records_of_the_record_bound_and_a_line_feed() {
    assert_eq!(HANDED_ACTS_BYTES, 1_048_832);
}

/// **A record of the verb `install-state` had is taken still**: an act that
/// ran before the update is handed after it. Perturbation: judge against
/// `ADMIN_VERBS` alone, and the record of `seed` is refused `Verb`.
#[test]
fn a_record_of_a_retired_verb_judges() {
    for verb in RETIRED_VERBS {
        assert!(!ADMIN_VERBS.contains(&verb), "{verb}");
        let mut old = record();
        old.verb = verb.into();
        assert_eq!(judge(&line(&old)), Ok(old));
    }
}

#[test]
fn every_read_is_a_verb() {
    for read in READ_VERBS {
        assert!(ADMIN_VERBS.contains(&read), "{read}");
    }
}
