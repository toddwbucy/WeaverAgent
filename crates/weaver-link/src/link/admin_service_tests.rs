//! The refusal words of the service's socket, read from the source that
//! states them.

use super::admin_service::word;

/// **The twenty-one words are spelled as the contract's section 8.2 writes
/// them**, each constant checked once against the literal, so the fake and
/// the client cannot agree on a misspelling. They are every word a
/// connector can be refused with at version 11, and `side_feed_closed` of
/// version 15. The section's table holds
/// two more: `stopping`, which answers an `intake` opening alone, admin's
/// own, and `buffer_short`, which answers an ask of version 12 or an
/// `intake` opening. The count is of the constants the module declares, so
/// a word added there is spelled here.
///
/// Perturbation (measured 2026-12-27): spell `AGENT_UNKNOWN` as
/// `unknown_agent`, and its row fails.
#[test]
fn the_twenty_two_words_are_spelled_as_the_contract_writes_them() {
    let spelled = [
        (word::OPENING_MALFORMED, "opening_malformed"),
        (word::OPENING_LATE, "opening_late"),
        (word::VERSION_UNKNOWN, "version_unknown"),
        (word::PURPOSE_UNKNOWN, "purpose_unknown"),
        (word::NAME_REFUSED, "name_refused"),
        (word::FULL, "full"),
        (word::RELAY_UNREACHABLE, "relay_unreachable"),
        (word::LOG_UNREAD, "log_unread"),
        (word::ASK_UNKNOWN, "ask_unknown"),
        (word::ASK_MALFORMED, "ask_malformed"),
        (word::ASK_OUTSTANDING, "ask_outstanding"),
        (word::GRANTS_UNREAD, "grants_unread"),
        (word::VERB_UNKNOWN, "verb_unknown"),
        (word::NOT_GRANTED, "not_granted"),
        (word::GRANT_UNREAD, "grant_unread"),
        (word::BUSY, "busy"),
        (word::NOT_STARTED, "not_started"),
        (word::LOG_BEHIND, "log_behind"),
        (word::AGENT_UNKNOWN, "agent_unknown"),
        (word::BUFFER_REFUSED, "buffer_refused"),
        (word::BUFFER_FULL, "buffer_full"),
        (word::SIDE_FEED_CLOSED, "side_feed_closed"),
    ];
    let source = include_str!("admin_service.rs");
    let (_, module) = source.split_once("pub mod word {").unwrap();
    let (module, _) = module.split_once("\n}\n").unwrap();
    assert_eq!(
        module.matches("    pub const ").count() - 1,
        spelled.len(),
        "every word declared, the opening's list aside"
    );
    for (constant, literal) in spelled {
        assert_eq!(constant, literal);
    }
    assert_eq!(
        word::OPENING,
        [
            "opening_malformed",
            "opening_late",
            "version_unknown",
            "purpose_unknown",
            "name_refused",
            "full"
        ]
    );
}

/// **The values of `keep_save_points` are judged as the agent's floor judges
/// them** (the contract's section 8.22). This crate links none of the
/// agent's crates, so the table holds the values that `weaver-types`'
/// `kept` tests accept and refuse.
///
/// Perturbations: let the number be 0 or 1001, take an uppercase digit,
/// take any owner, or take a member more in a mark.
#[test]
fn the_save_points_values_are_judged_as_the_floor_judges_them() {
    use super::admin_service::{KeepAsk, SavePointMark};
    let mark = |save_point: &str, owner: &str| SavePointMark {
        save_point: save_point.to_owned(),
        owner: owner.to_owned(),
    };
    let a = "a".repeat(64);
    for good in [
        KeepAsk::Keep(1),
        KeepAsk::Keep(10),
        KeepAsk::Keep(1000),
        KeepAsk::Mark(mark(&a, "person")),
        KeepAsk::Mark(mark(&a, "tp-0123456789abcdef")),
        KeepAsk::Unmark(mark(&a, "person")),
    ] {
        assert!(good.admitted(), "{good:?}");
    }
    let mut wrong = vec![KeepAsk::Keep(0), KeepAsk::Keep(1001)];
    for owner in [
        "Person",
        "",
        "tp-0123456789ABCDEF",
        "tp-0123456789abcde",
        "tp-0123456789abcdef0",
    ] {
        wrong.push(KeepAsk::Mark(mark(&a, owner)));
        wrong.push(KeepAsk::Unmark(mark(&a, owner)));
    }
    for save_point in [
        "",
        &"A".repeat(64),
        &"a".repeat(63),
        &"a".repeat(65),
        &"g".repeat(64),
    ] {
        wrong.push(KeepAsk::Mark(mark(save_point, "person")));
        wrong.push(KeepAsk::Unmark(mark(save_point, "person")));
    }
    for ask in wrong {
        assert!(!ask.admitted(), "{ask:?}");
    }
    let more = r#"{"save_point":"a","owner":"person","until":"2027-01-01"}"#;
    assert!(serde_json::from_str::<SavePointMark>(more).is_err());
}

/// **The ask's line is one of three forms, then the principal** (section
/// 8.22).
///
/// Perturbation: put the principal before the flattened member.
#[test]
fn the_save_points_ask_is_spelled_in_three_forms() {
    use super::admin_service::{Ask, KeepAsk, SavePointMark, to_line};
    use super::frames::Principal;
    let d = "d".repeat(64);
    let mark = SavePointMark {
        save_point: d.clone(),
        owner: "person".to_owned(),
    };
    let server = r#""principal":{"kind":"server"}"#;
    for (asked, member) in [
        (KeepAsk::Keep(10), r#""keep":10"#.to_owned()),
        (
            KeepAsk::Mark(mark.clone()),
            format!(r#""mark":{{"save_point":"{d}","owner":"person"}}"#),
        ),
        (
            KeepAsk::Unmark(mark),
            format!(r#""unmark":{{"save_point":"{d}","owner":"person"}}"#),
        ),
    ] {
        let ask = Ask::KeepSavePoints {
            asked,
            principal: Principal::Server,
        };
        let line = format!("{{\"keep_save_points\":{{{member},{server}}}}}\n");
        assert_eq!(String::from_utf8(to_line(&ask)).unwrap(), line);
        assert_eq!(serde_json::from_str::<Ask>(&line).unwrap(), ask);
    }
}

/// **Version 14's grants name twenty-five lines**, `keep-save-points` after
/// `replay` (section 8.22), and version 15's twenty-seven, a fork's two after
/// it (section 8.23).
///
/// Perturbation: leave `KEEP_LINES` or `FORK_LINES` out of `lines`.
#[test]
fn versions_14_and_15_name_their_own_lines() {
    use super::admin_service::{VERSION, lines};
    assert_eq!(VERSION, 15);
    let at14 = lines(14);
    assert_eq!(at14.len(), 25);
    assert_eq!(&at14[23..], ["replay", "keep-save-points"]);
    assert_eq!(lines(13), &at14[..24]);
    let at15 = lines(15);
    assert_eq!(&at15[..25], at14);
    assert_eq!(&at15[25..], ["fork", "end-fork"]);
}
