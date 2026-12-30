//! The refusal words of the service's socket, read from the source that
//! states them.

use super::admin_service::word;

/// **The twenty-one words are spelled as the contract's section 8.2 writes
/// them**, each constant checked once against the literal, so the fake and
/// the client cannot agree on a misspelling. They are every word a
/// connector can be refused with at version 11. The section's table holds
/// two more: `stopping`, which answers an `intake` opening alone, admin's
/// own, and `buffer_short`, which answers an ask of version 12 or an
/// `intake` opening. The count is of the constants the module declares, so
/// a word added there is spelled here.
///
/// Perturbation (measured 2026-12-27): spell `AGENT_UNKNOWN` as
/// `unknown_agent`, and its row fails.
#[test]
fn the_twenty_one_words_are_spelled_as_the_contract_writes_them() {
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
