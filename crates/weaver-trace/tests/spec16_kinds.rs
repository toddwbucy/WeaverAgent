//! **`state.filtered`, the kind of `state-management-spec-16`**, per
//! `weaver-trace-Spec` sections 3 and 5: it pairs with its own payload alone,
//! it forbids a turn under every turnless rule, and its payload renders as
//! section 3 spells it, each member absent where it has nothing to say.

use std::os::fd::OwnedFd;

use weaver_trace::{
    ConversationSet, Envelope, Event, Exchange, Failure, Kind, MonotonicNs, Opener, Payload,
    Recorder, ReplyEnd, ReplyEnded, RuleGap, RuleOutcome, RuleRefusal, RuleResult, RunRef,
    Sequence, SessionRef, StateFiltered, StateWrite, SubmitRefusal, Subsystem, TurnClose, TurnRef,
    TurnStarted, TurnlessWrites, raw_payload,
};

struct Scratch(std::path::PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn sink() -> (OwnedFd, Scratch) {
    let path = Scratch(std::env::temp_dir().join(format!(
        "weaver-trace-spec16-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    let _ = std::fs::remove_file(&path.0);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path.0)
        .expect("temp sink");
    (OwnedFd::from(file), path)
}

/// A recorder under the given turnless rule, its `load` already admitted.
fn recorder(writes: TurnlessWrites) -> (Recorder, Scratch) {
    let (fd, path) = sink();
    let mut r = Recorder::receive(fd, RunRef("r-1".into()), SessionRef("s-1".into()), writes)
        .expect("receives");
    r.submit(event(Kind::Load, None, Some(elections())))
        .expect("the load");
    (r, path)
}

fn event(kind: Kind, turn: Option<&str>, payload: Option<Payload>) -> Event {
    Event {
        envelope: Envelope {
            session: SessionRef("s-1".into()),
            run: RunRef("r-1".into()),
            turn: turn.map(|t| TurnRef(t.into())),
            sequence: Sequence(0),
            kind,
            subsystem: Subsystem::Coordinator,
            causal_parent: None,
            wall_ms: 1_754_400_000_000,
            monotonic_ns: MonotonicNs(5),
        },
        payload,
    }
}

fn elections() -> Payload {
    Payload::Elections(Box::new(weaver_trace::Elections {
        beside: None,
        loops: Vec::new(),
        residual_readout: false,
        field: None,
        surprisal: false,
        tee: Some(weaver_trace::Election::default()),
        state_member: false,
        declaration: Default::default(),
        lineage: None,
        reset: None,
        stack: Default::default(),
        boundary: None,
        runner: None,
        shell_con: None,
        cause: weaver_trace::Cause { uid: 0 },
        library_path: None,
        state_store: Default::default(),
        composer: weaver_trace::LoopIdentity::compiled("test"),
        schema: None,
        turn_context: weaver_trace::TurnContext::Continuous,
        changes: None,
        files: None,
    }))
}

fn refused(result: Result<Sequence, Failure>) -> Option<SubmitRefusal> {
    match result {
        Err(Failure::RefusedOnSubmit { reason }) => Some(reason),
        _ => None,
    }
}

fn malformed(result: Result<Sequence, Failure>) -> bool {
    matches!(refused(result), Some(SubmitRefusal::PayloadMalformed))
}

/// A `state.filtered` holding nothing, each test filling what it reads.
fn nothing() -> StateFiltered {
    StateFiltered {
        through: None,
        outcomes: Vec::new(),
        gap: None,
        unanswered: false,
        tee_lost_at: None,
    }
}

/// One landed row and one refusal on the event at sequence 4, seen through 9.
fn two_outcomes() -> StateFiltered {
    StateFiltered {
        through: Some(Sequence(9)),
        outcomes: vec![
            RuleOutcome {
                n: 1,
                sequence: Sequence(4),
                rule: "chat_turns".into(),
                result: RuleResult::Row(7),
            },
            RuleOutcome {
                n: 2,
                sequence: Sequence(4),
                rule: "dialers".into(),
                result: RuleResult::Refused(RuleRefusal::TypeMismatch),
            },
        ],
        ..nothing()
    }
}

fn filtered(payload: StateFiltered) -> Option<Payload> {
    Some(Payload::StateFiltered(payload))
}

fn a_write() -> Payload {
    Payload::StateWrite(StateWrite {
        key: "k".into(),
        value: raw_payload("1").unwrap(),
        origin: None,
        derived_from: Vec::new(),
    })
}

fn started() -> Payload {
    Payload::TurnStarted(TurnStarted {
        request: "hi".into(),
        source: None,
        loop_name: None,
        conversation: None,
        person: None,
        exchange: None,
    })
}

/// The latest `state.filtered` line's payload, as the record holds it.
fn payload_of(r: &Recorder) -> String {
    let line = r
        .structure()
        .by_kind(Kind::StateFiltered)
        .last()
        .expect("a state.filtered line")
        .line
        .to_string();
    let at = line.find(r#""payload":"#).expect("a payload");
    line[at + 10..line.len() - 2].to_string()
}

/// **`state.filtered` pairs with `StateFiltered` alone**, per section 3's
/// mapping: a well-formed one is admitted, another kind's payload under it is
/// refused, its payload under another kind is refused, and none is refused.
///
/// Perturbation: drop its row from `payload_pairing_licensed` and the
/// well-formed submission refuses.
#[test]
fn state_filtered_pairs_with_its_own_payload() {
    let (mut r, _path) = recorder(TurnlessWrites::Refused);
    r.submit(event(Kind::StateFiltered, None, filtered(two_outcomes())))
        .expect("state.filtered pairs with StateFiltered");
    assert!(
        malformed(r.submit(event(Kind::StateFiltered, None, Some(a_write())))),
        "a write under state.filtered is refused"
    );
    assert!(
        malformed(r.submit(event(
            Kind::StateFiltered,
            None,
            Some(Payload::ConversationSet(ConversationSet {
                channel: 0,
                conversation: None,
                uid: 0,
            }))
        ))),
        "a conversation under state.filtered is refused"
    );
    assert!(
        matches!(
            refused(r.submit(event(Kind::StateFiltered, None, None))),
            Some(SubmitRefusal::RequiredFieldAbsent { field }) if field.0 == "payload"
        ),
        "state.filtered with no payload is refused"
    );
    r.submit(event(Kind::TurnStarted, Some("t-1"), Some(started())))
        .unwrap();
    for kind in [Kind::StateWrite, Kind::StateAppend, Kind::Match] {
        assert!(
            malformed(r.submit(event(kind, Some("t-1"), filtered(two_outcomes())))),
            "a StateFiltered under {kind:?} is refused"
        );
    }
    assert!(
        malformed(r.submit(event(Kind::ConversationSet, None, filtered(two_outcomes())))),
        "a StateFiltered under conversation.set is refused"
    );
}

/// **`state.filtered` forbids a turn**, per section 5: the harness authors it
/// after a turn's close or in a leave, so it is admitted turnless under every
/// `TurnlessWrites`, a turned one is refused, and the turn it follows stays a
/// closed bracket.
///
/// Perturbation: drop the kind from `turn_forbidden` and the turned one is
/// admitted.
#[test]
fn state_filtered_forbids_a_turn_under_every_turnless_rule() {
    for writes in [
        TurnlessWrites::Refused,
        TurnlessWrites::Admitted,
        TurnlessWrites::Tables,
    ] {
        let (mut r, _path) = recorder(writes);
        // In a leave, with no turn in the run at all.
        r.submit(event(Kind::StateFiltered, None, filtered(two_outcomes())))
            .unwrap_or_else(|error| panic!("turnless under {writes:?}: {error:?}"));
        r.submit(event(Kind::TurnStarted, Some("t-1"), Some(started())))
            .unwrap();
        assert!(
            malformed(r.submit(event(
                Kind::StateFiltered,
                Some("t-1"),
                filtered(two_outcomes())
            ))),
            "a turned state.filtered is refused under {writes:?}"
        );
        r.submit(event(
            Kind::TurnClosed,
            Some("t-1"),
            Some(Payload::TurnClosed(
                TurnClose::Clean {
                    reply: None,
                    reply_text: None,
                }
                .into(),
            )),
        ))
        .unwrap();
        // After the turn's close, naming no turn.
        let at = r
            .submit(event(Kind::StateFiltered, None, filtered(two_outcomes())))
            .expect("turnless after the close");
        let record = r
            .structure()
            .by_kind(Kind::StateFiltered)
            .last()
            .expect("recorded");
        assert_eq!(record.sequence, at);
        assert_eq!(record.turn, None, "the record names no turn");
        assert!(
            malformed(r.submit(event(
                Kind::StateFiltered,
                Some("t-1"),
                filtered(two_outcomes())
            ))),
            "nor does it name the closed turn under {writes:?}"
        );
    }
}

/// **The canonical line of a `state.filtered`**, per sections 2 and 3: the
/// envelope's members with no `turn`, then the payload's in declaration
/// order, every sequence a decimal string and a row's key a number.
///
/// Perturbation: rename the kind's wire spelling and the line differs.
#[test]
fn the_canonical_line_of_a_state_filtered() {
    let (mut r, _path) = recorder(TurnlessWrites::Refused);
    r.submit(event(Kind::StateFiltered, None, filtered(two_outcomes())))
        .unwrap();
    let line = r
        .structure()
        .by_kind(Kind::StateFiltered)
        .next()
        .unwrap()
        .line
        .to_string();
    assert_eq!(
        line,
        concat!(
            r#"{"session":"s-1","run":"r-1","sequence":"1","kind":"state.filtered","#,
            r#""subsystem":"coordinator","wall_ms":1754400000000,"monotonic_ns":"5","#,
            r#""payload":{"through":"9","outcomes":["#,
            r#"{"n":1,"sequence":"4","rule":"chat_turns","row":7},"#,
            r#"{"n":2,"sequence":"4","rule":"dialers","refused":"type-mismatch"}]}}"#,
            "\n"
        )
    );
}

/// **Each member renders as section 3 spells it and is absent where it has
/// nothing to say**: the gap's six members, `unanswered` only where true,
/// `tee_lost_at` as a decimal string, and the five refusals in kebab-case.
///
/// Perturbations: write `unanswered` where it is false and the first payload
/// names it; respell a refusal in snake_case and its payload differs.
#[test]
fn the_payload_renders_each_member_or_omits_it() {
    let (mut r, _path) = recorder(TurnlessWrites::Refused);
    let mut submit = |payload: StateFiltered| {
        r.submit(event(Kind::StateFiltered, None, filtered(payload)))
            .unwrap();
        payload_of(&r)
    };
    assert_eq!(submit(nothing()), "{}", "nothing to say is no member");
    assert_eq!(
        submit(StateFiltered {
            through: Some(Sequence(u64::MAX)),
            ..nothing()
        }),
        r#"{"through":"18446744073709551615"}"#
    );
    assert_eq!(
        submit(StateFiltered {
            gap: Some(RuleGap {
                from_n: 1025,
                through_n: 1030,
                from_sequence: Sequence(40),
                through_sequence: Sequence(52),
                landed: 4,
                refused: 2,
            }),
            ..nothing()
        }),
        concat!(
            r#"{"gap":{"from_n":1025,"through_n":1030,"from_sequence":"40","#,
            r#""through_sequence":"52","landed":4,"refused":2}}"#
        )
    );
    assert_eq!(
        submit(StateFiltered {
            unanswered: true,
            ..nothing()
        }),
        r#"{"unanswered":true}"#
    );
    assert_eq!(
        submit(StateFiltered {
            unanswered: true,
            tee_lost_at: Some(Sequence(12)),
            ..nothing()
        }),
        r#"{"unanswered":true,"tee_lost_at":"12"}"#
    );
    for (refusal, spelled) in [
        (RuleRefusal::TypeMismatch, "type-mismatch"),
        (RuleRefusal::MissingMember, "missing-member"),
        (RuleRefusal::RowTooLarge, "row-too-large"),
        (RuleRefusal::TablesFull, "tables-full"),
        (RuleRefusal::LandingRefused, "landing-refused"),
    ] {
        assert_eq!(
            submit(StateFiltered {
                outcomes: vec![RuleOutcome {
                    n: 3,
                    sequence: Sequence(8),
                    rule: "r".into(),
                    result: RuleResult::Refused(refusal),
                }],
                ..nothing()
            }),
            format!(
                r#"{{"outcomes":[{{"n":3,"sequence":"8","rule":"r","refused":"{spelled}"}}]}}"#
            )
        );
    }
    assert_eq!(
        submit(StateFiltered {
            outcomes: vec![RuleOutcome {
                n: 4,
                sequence: Sequence(8),
                rule: "r".into(),
                result: RuleResult::Row(i64::MAX),
            }],
            ..nothing()
        }),
        r#"{"outcomes":[{"n":4,"sequence":"8","rule":"r","row":9223372036854775807}]}"#
    );
}

/// **A payload read back holds what was submitted**: this crate reads no
/// event back, so the trip is through a JSON reader, as a reader of the
/// record makes it, member by member.
///
/// Perturbation: drop the flatten from the outcome's result and `row` is no
/// member of the outcome.
#[test]
fn a_state_filtered_payload_reads_back_as_it_was_written() {
    let (mut r, _path) = recorder(TurnlessWrites::Refused);
    let sent = StateFiltered {
        gap: Some(RuleGap {
            from_n: 3,
            through_n: 5,
            from_sequence: Sequence(6),
            through_sequence: Sequence(8),
            landed: 2,
            refused: 1,
        }),
        tee_lost_at: Some(Sequence(11)),
        ..two_outcomes()
    };
    r.submit(event(Kind::StateFiltered, None, filtered(sent.clone())))
        .unwrap();
    let read: serde_json::Value = serde_json::from_str(&payload_of(&r)).expect("one JSON object");
    let sequence = |value: &serde_json::Value| -> Sequence {
        Sequence(value.as_str().expect("a decimal string").parse().unwrap())
    };
    assert_eq!(
        read.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["gap", "outcomes", "tee_lost_at", "through"],
        "the four members written, and no `unanswered`"
    );
    assert_eq!(Some(sequence(&read["through"])), sent.through);
    assert_eq!(Some(sequence(&read["tee_lost_at"])), sent.tee_lost_at);
    let outcomes: Vec<RuleOutcome> = read["outcomes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|outcome| {
            let members = outcome.as_object().unwrap();
            assert_eq!(members.len(), 4, "n, sequence, rule and one result");
            RuleOutcome {
                n: outcome["n"].as_u64().unwrap(),
                sequence: sequence(&outcome["sequence"]),
                rule: outcome["rule"].as_str().unwrap().into(),
                result: match (members.get("row"), members.get("refused")) {
                    (Some(row), None) => RuleResult::Row(row.as_i64().unwrap()),
                    (None, Some(reason)) => {
                        assert_eq!(reason, "type-mismatch");
                        RuleResult::Refused(RuleRefusal::TypeMismatch)
                    }
                    other => panic!("exactly one of row and refused: {other:?}"),
                },
            }
        })
        .collect();
    assert_eq!(outcomes, sent.outcomes);
    let gap = &read["gap"];
    assert_eq!(
        Some(RuleGap {
            from_n: gap["from_n"].as_u64().unwrap(),
            through_n: gap["through_n"].as_u64().unwrap(),
            from_sequence: sequence(&gap["from_sequence"]),
            through_sequence: sequence(&gap["through_sequence"]),
            landed: gap["landed"].as_u64().unwrap(),
            refused: gap["refused"].as_u64().unwrap(),
        }),
        sent.gap
    );
}

/// **`reply.ended` is turnless and pairs with its own payload alone**
/// (`weaver-trace-Spec` sections 3 and 5): its turn is closed by then, so the
/// payload names it. `report` is absent on a failed send. Perturbations: let
/// the kind take a turn, or drop its pair, and a refusal here is admitted or
/// an admission refused.
#[test]
fn a_reply_ended_names_its_turn_in_the_payload() {
    let ended = |end, report| {
        Some(Payload::ReplyEnded(ReplyEnded {
            exchange: Exchange {
                opener: Opener::Gate,
                ordinal: 5,
            },
            turn: TurnRef("t-1".into()),
            end,
            report,
        }))
    };
    let failed = || ended(ReplyEnd::Failed, None);
    let (mut r, _path) = recorder(TurnlessWrites::Refused);
    assert!(malformed(r.submit(event(
        Kind::ReplyEnded,
        None,
        filtered(two_outcomes())
    ))));
    assert!(malformed(r.submit(event(
        Kind::StateFiltered,
        None,
        failed()
    ))));
    r.submit(event(Kind::TurnStarted, Some("t-1"), Some(started())))
        .unwrap();
    assert!(malformed(r.submit(event(
        Kind::ReplyEnded,
        Some("t-1"),
        failed()
    ))));
    r.submit(event(Kind::ReplyEnded, None, failed()))
        .expect("turnless");
    let report = Exchange {
        opener: Opener::Gate,
        ordinal: 6,
    };
    r.submit(event(
        Kind::ReplyEnded,
        None,
        ended(ReplyEnd::Delivered, Some(report)),
    ))
    .expect("turnless");
    let payloads: Vec<serde_json::Value> = r
        .structure()
        .by_kind(Kind::ReplyEnded)
        .map(|record| {
            serde_json::from_str::<serde_json::Value>(record.line.as_ref()).expect("one value")
                ["payload"]
                .clone()
        })
        .collect();
    assert_eq!(
        payloads,
        [
            serde_json::json!({
                "exchange": {"opener": "gate", "ordinal": 5}, "turn": "t-1", "end": "failed",
            }),
            serde_json::json!({
                "exchange": {"opener": "gate", "ordinal": 5}, "turn": "t-1", "end": "delivered",
                "report": {"opener": "gate", "ordinal": 6},
            }),
        ]
    );
}

/// **`tool.files` is turned and takes the tool bracket's payload**
/// (`weaver-trace-Spec` sections 3 and 5). Perturbations: let it stand with no
/// turn, or drop its pair, and a refusal here is admitted or the admission
/// refused.
#[test]
fn a_calls_file_list_is_turned_and_deferred() {
    let list = || {
        let raw = serde_json::value::RawValue::from_string(r#"{"count":0}"#.to_owned()).unwrap();
        Some(Payload::Deferred(raw))
    };
    let (mut r, _path) = recorder(TurnlessWrites::Refused);
    r.submit(event(Kind::TurnStarted, Some("t-1"), Some(started())))
        .unwrap();
    assert!(malformed(r.submit(event(
        Kind::ToolFiles,
        Some("t-1"),
        filtered(two_outcomes())
    ))));
    assert!(r.submit(event(Kind::ToolFiles, None, list())).is_err());
    r.submit(event(Kind::ToolFiles, Some("t-1"), list()))
        .expect("inside its turn");
    assert_eq!(r.structure().by_kind(Kind::ToolFiles).count(), 1);
}
