//! **The five kinds of `state-management-spec-15` and the members it adds**,
//! per `weaver-trace-Spec` sections 3 and 5: each kind pairs with its own
//! payload, each takes its turn rule, each bound refuses before the line takes
//! a sequence, and each payload renders as section 3 spells it.

use std::os::fd::OwnedFd;

use weaver_trace::{
    BehaviourSide, BoundHit, ConversationSet, Envelope, Event, FailedCause, Failure, HeldBy, Kind,
    Match, MatchEnd, MonotonicNs, Origin, Pair, Payload, Recorder, RefusedCause, RiskyHit, RowRef,
    RunRef, Sequence, SessionRef, Side, SourceRef, StateAppend, StateClear, StopReason,
    SubmitRefusal, Subsystem, Translation, TurnClose, TurnPath, TurnRef, TurnSource, TurnStarted,
    TurnlessWrites, raw_payload,
};

struct Scratch(std::path::PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn sink() -> (OwnedFd, Scratch) {
    let path = Scratch(std::env::temp_dir().join(format!(
        "weaver-trace-spec15-{}-{:?}",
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
        cause: weaver_trace::Cause { uid: 0 },
        library_path: None,
        state_store: Default::default(),
        composer: weaver_trace::LoopIdentity::compiled("test"),
        schema: None,
        turn_context: weaver_trace::TurnContext::Continuous,
        runner: None,
        shell_con: None,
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

fn turn_absent(result: Result<Sequence, Failure>) -> bool {
    matches!(
        refused(result),
        Some(SubmitRefusal::RequiredFieldAbsent { field }) if field.0 == "turn"
    )
}

fn malformed(result: Result<Sequence, Failure>) -> bool {
    matches!(refused(result), Some(SubmitRefusal::PayloadMalformed))
}

fn held() -> Payload {
    Payload::TurnPath(TurnPath::Held {
        by: HeldBy::Tripwire,
        risky: vec![RiskyHit {
            word: "delete".into(),
            risky_verb: "remove".into(),
        }],
        english: Some("delete the file".into()),
        ste: None,
        hold_ms: 30_000,
        deadline_ns: MonotonicNs(30_000_000_005),
        deadline_wall_ms: 1_754_400_030_000,
    })
}

fn dropped() -> Payload {
    Payload::TurnPath(TurnPath::AnswerDropped {
        of_turn: TurnRef("t-1".into()),
        of_sequence: Sequence(4),
    })
}

/// A `no_match` on the gate's input, with the given text.
fn a_match(text: Option<String>) -> Match {
    Match {
        state: MatchEnd::NoMatch,
        side: Side::GateInput,
        answer_of: None,
        at: 0,
        text,
        text_bytes: None,
        pair: None,
        hop: 0,
        parent: None,
        row: None,
        action_kind: None,
        action: None,
        bound: None,
        cause: None,
        translation: None,
        translate_ns: None,
        started_ns: MonotonicNs(1),
        script_ns: None,
    }
}

fn matched(text: Option<String>) -> Payload {
    Payload::Match(a_match(text))
}

fn clear(tables: &[&str]) -> Payload {
    Payload::StateClear(StateClear {
        tables: tables.iter().map(|table| table.to_string()).collect(),
    })
}

fn append(values: &str) -> Payload {
    Payload::StateAppend(StateAppend {
        table: "ledger".into(),
        append: "note".into(),
        values: raw_payload(values).unwrap(),
        origin: Origin::External,
        derived_from: Vec::new(),
    })
}

fn conversation() -> Payload {
    Payload::ConversationSet(ConversationSet {
        channel: 2,
        conversation: Some("billing".into()),
        uid: 1000,
    })
}

fn write() -> Payload {
    Payload::StateWrite(weaver_trace::StateWrite {
        key: "plan".into(),
        value: raw_payload("1").unwrap(),
        origin: None,
        derived_from: Vec::new(),
    })
}

fn started(source: Option<TurnSource>, conversation: Option<Option<String>>) -> Payload {
    Payload::TurnStarted(TurnStarted {
        request: "hello".into(),
        loop_name: source.as_ref().map(|_| "gate".to_string()),
        source,
        conversation,
        person: None,
        exchange: None,
    })
}

const NINE: [&str; 9] = [
    "vocabulary",
    "gate_input",
    "state_output",
    "model_output",
    "supervisory",
    "risky_words",
    "tools",
    "settings",
    "routes",
];

/// **Each of the five pairs with its own payload alone**, per section 3's
/// mapping: a well-formed one is admitted, another kind's payload under it is
/// refused, its payload under another kind is refused, and none is refused.
///
/// Perturbation: drop any of the five rows from `payload_pairing_licensed` and
/// its well-formed submission refuses.
#[test]
fn each_of_the_five_pairs_with_its_own_payload() {
    let (mut r, _path) = recorder(TurnlessWrites::Tables);
    r.submit(event(Kind::StateClear, None, Some(clear(&NINE))))
        .expect("state.clear pairs with StateClear");
    r.submit(event(Kind::ConversationSet, None, Some(conversation())))
        .expect("conversation.set pairs with ConversationSet");
    r.submit(event(Kind::TurnPath, None, Some(dropped())))
        .expect("turn.path pairs with TurnPath");
    r.submit(event(
        Kind::TurnStarted,
        Some("t-1"),
        Some(started(None, None)),
    ))
    .unwrap();
    r.submit(event(Kind::TurnPath, Some("t-1"), Some(held())))
        .expect("a turned turn.path");
    r.submit(event(Kind::Match, Some("t-1"), Some(matched(None))))
        .expect("match pairs with Match");
    r.submit(event(Kind::StateAppend, Some("t-1"), Some(append("{}"))))
        .expect("state.append pairs with StateAppend");
    for (kind, turn) in [
        (Kind::TurnPath, Some("t-1")),
        (Kind::Match, Some("t-1")),
        (Kind::StateClear, None),
        (Kind::StateAppend, Some("t-1")),
        (Kind::ConversationSet, None),
    ] {
        assert!(
            malformed(r.submit(event(kind, turn, Some(write())))),
            "{kind:?} under another kind's payload is refused"
        );
        assert!(
            matches!(
                refused(r.submit(event(kind, turn, None))),
                Some(SubmitRefusal::RequiredFieldAbsent { field }) if field.0 == "payload"
            ),
            "{kind:?} with no payload is refused"
        );
    }
    for (payload, what) in [
        (held(), "a turn path"),
        (matched(None), "a match"),
        (append("{}"), "an append"),
        (conversation(), "a conversation"),
    ] {
        assert!(
            malformed(r.submit(event(Kind::StateWrite, Some("t-1"), Some(payload)))),
            "{what} under state.write is refused"
        );
    }
    // **The five cross each other's payloads**: each kind, under its own turn
    // rule, refuses every other of the five payloads, so a license widened
    // between two of them fails here.
    let five = [
        (Kind::TurnPath, Some("t-1")),
        (Kind::Match, Some("t-1")),
        (Kind::StateClear, None),
        (Kind::StateAppend, Some("t-1")),
        (Kind::ConversationSet, None),
    ];
    let payloads = || {
        [
            held(),
            matched(None),
            clear(&NINE),
            append("{}"),
            conversation(),
        ]
    };
    for (own, (kind, turn)) in five.into_iter().enumerate() {
        for (other, payload) in payloads().into_iter().enumerate() {
            if other != own {
                assert!(
                    malformed(r.submit(event(kind, turn, Some(payload)))),
                    "{kind:?} under the payload of the five's #{other} is refused"
                );
            }
        }
    }
}

/// **`turn.path` takes its turn rule from its state**, per section 5: every
/// state is turned but `answer_dropped`, which forbids a turn.
///
/// Perturbations: read the rule from the kind alone, required or forbidden, and
/// one of the four cases below inverts.
#[test]
fn a_turn_path_takes_its_turn_rule_from_its_state() {
    let (mut r, _path) = recorder(TurnlessWrites::Refused);
    r.submit(event(
        Kind::TurnStarted,
        Some("t-1"),
        Some(started(None, None)),
    ))
    .unwrap();
    assert!(
        turn_absent(r.submit(event(Kind::TurnPath, None, Some(held())))),
        "a turnless held is refused for its turn"
    );
    r.submit(event(Kind::TurnPath, Some("t-1"), Some(held())))
        .expect("a turned held");
    assert!(
        malformed(r.submit(event(Kind::TurnPath, Some("t-1"), Some(dropped())))),
        "a turned answer_dropped is refused"
    );
    r.submit(event(Kind::TurnPath, None, Some(dropped())))
        .expect("a turnless answer_dropped");
}

/// **`match` and `state.append` require a turn; `conversation.set` and
/// `state.clear` forbid one**, per section 5.
///
/// Perturbations: drop `Match` or `StateAppend` from `turn_required` and its
/// turnless submission is admitted; drop `ConversationSet` or `StateClear`
/// from `turn_forbidden` and its turned submission is admitted.
#[test]
fn the_turned_and_the_turnless_kinds_hold_their_rules() {
    let (mut r, _path) = recorder(TurnlessWrites::Tables);
    assert!(turn_absent(r.submit(event(
        Kind::Match,
        None,
        Some(matched(None))
    ))));
    assert!(turn_absent(r.submit(event(
        Kind::StateAppend,
        None,
        Some(append("{}"))
    ))));
    assert!(
        malformed(r.submit(event(
            Kind::ConversationSet,
            Some("t-1"),
            Some(conversation())
        ))),
        "a turned conversation.set is refused"
    );
    assert!(
        malformed(r.submit(event(Kind::StateClear, Some("t-1"), Some(clear(&NINE))))),
        "a turned state.clear is refused"
    );
    r.submit(event(Kind::ConversationSet, None, Some(conversation())))
        .expect("a turnless conversation.set");
    r.submit(event(Kind::StateClear, None, Some(clear(&NINE))))
        .expect("the turnless clear, after the refused turned one took nothing");
}

/// **A `state.clear` stands once, in a tables-form run alone, naming the nine
/// in their order or `routes` alone**, per section 5; and that run's turnless
/// `state.write` is admitted only after it.
///
/// Perturbations, each watched to fail: drop the `Tables` check and the clear
/// under `Refused` or `Admitted` is admitted; drop the `cleared` check and the
/// second clear is admitted; compare the tables as a set and the reordered nine
/// are admitted; drop the `cleared` condition on the seeded write and the write
/// before the clear is admitted; leave `cleared` unset at the submit and the
/// write after the clear refuses.
#[test]
fn a_state_clear_stands_once_in_a_tables_run_naming_its_tables() {
    for writes in [TurnlessWrites::Refused, TurnlessWrites::Admitted] {
        let (mut r, _path) = recorder(writes);
        assert!(
            malformed(r.submit(event(Kind::StateClear, None, Some(clear(&NINE))))),
            "a clear under {writes:?} is refused"
        );
    }
    let (mut r, _path) = recorder(TurnlessWrites::Tables);
    assert!(
        turn_absent(r.submit(event(Kind::StateWrite, None, Some(write())))),
        "a turnless write before the clear is refused"
    );
    let mut reordered = NINE;
    reordered.swap(0, 1);
    for tables in [
        &NINE[..8],
        &reordered[..],
        &["queries"][..],
        &["queries", "routes"][..],
        &["routes", "queries", "queries"][..],
        &["routes", "vocabulary"][..],
        &[][..],
        &["ledger"][..],
    ] {
        assert!(
            malformed(r.submit(event(Kind::StateClear, None, Some(clear(tables))))),
            "a clear naming {tables:?} is refused"
        );
    }
    let at = r
        .submit(event(Kind::StateClear, None, Some(clear(&NINE))))
        .expect("the nine in their order");
    assert_eq!(at, Sequence(1), "the refused clears took no sequence");
    r.submit(event(Kind::StateWrite, None, Some(write())))
        .expect("a turnless write after the clear");
    assert!(
        malformed(r.submit(event(Kind::StateClear, None, Some(clear(&["routes"]))))),
        "a second clear is refused"
    );
    let (mut routes, _path) = recorder(TurnlessWrites::Tables);
    routes
        .submit(event(Kind::StateClear, None, Some(clear(&["routes"]))))
        .expect("routes alone");
    // `queries` follows either, last (`state-management-spec-15` VB-QUERIES).
    let ten: Vec<&str> = NINE.iter().copied().chain(["queries"]).collect();
    for tables in [&ten[..], &["routes", "queries"][..]] {
        let (mut r, _path) = recorder(TurnlessWrites::Tables);
        r.submit(event(Kind::StateClear, None, Some(clear(tables))))
            .unwrap_or_else(|e| panic!("{tables:?}: {e:?}"));
    }
}

/// **A match's text and its STE hold within 61440 bytes, and a `state_output`
/// match whose `answer_of` and `parent` differ is refused**, per section 3,
/// each before the line takes a sequence.
///
/// Perturbations: drop the text check, or the STE check, and its long value is
/// admitted; drop the chain check and the differing pair is admitted.
#[test]
fn a_match_past_its_bounds_is_refused_unsequenced() {
    let (mut r, _path) = recorder(TurnlessWrites::Refused);
    r.submit(event(
        Kind::TurnStarted,
        Some("t-1"),
        Some(started(None, None)),
    ))
    .unwrap();
    let bound = weaver_trace::STATE_WRITE_VALUE_BOUND;
    r.submit(event(
        Kind::Match,
        Some("t-1"),
        Some(matched(Some("x".repeat(bound)))),
    ))
    .expect("a text at the bound");
    assert!(malformed(r.submit(event(
        Kind::Match,
        Some("t-1"),
        Some(matched(Some("x".repeat(bound + 1))))
    ))));
    let translated = |ste: usize| {
        let mut m = a_match(None);
        m.translation = Some(Translation::Ste("s".repeat(ste)));
        Payload::Match(m)
    };
    r.submit(event(Kind::Match, Some("t-1"), Some(translated(bound))))
        .expect("an STE at the bound");
    assert!(malformed(r.submit(event(
        Kind::Match,
        Some("t-1"),
        Some(translated(bound + 1))
    ))));
    let chained = |answer_of: Option<u64>, parent: Option<u64>| {
        let mut m = a_match(None);
        m.side = Side::StateOutput;
        m.hop = 1;
        m.answer_of = answer_of.map(Sequence);
        m.parent = parent.map(Sequence);
        Payload::Match(m)
    };
    for (answer_of, parent) in [
        (Some(2), Some(3)),
        (None, Some(3)),
        (Some(2), None),
        (None, None),
    ] {
        assert!(
            malformed(r.submit(event(
                Kind::Match,
                Some("t-1"),
                Some(chained(answer_of, parent))
            ))),
            "answer_of {answer_of:?} against parent {parent:?} is refused"
        );
    }
    let at = r
        .submit(event(
            Kind::Match,
            Some("t-1"),
            Some(chained(Some(2), Some(2))),
        ))
        .expect("a state_output match whose answer is its parent's");
    assert_eq!(at, Sequence(4), "the refused matches took no sequence");
}

/// **An append's values are one object and hold within the write's bound**,
/// per section 3.
///
/// Perturbations: drop the bound's check and the long values are admitted;
/// drop the object's check and an array is admitted.
#[test]
fn a_state_append_past_its_bound_is_refused() {
    let (mut r, _path) = recorder(TurnlessWrites::Refused);
    r.submit(event(
        Kind::TurnStarted,
        Some("t-1"),
        Some(started(None, None)),
    ))
    .unwrap();
    let spelled = |bytes: usize| format!("{{\"n\":\"{}\"}}", "x".repeat(bytes - 8));
    assert_eq!(spelled(61440).len(), 61440);
    r.submit(event(
        Kind::StateAppend,
        Some("t-1"),
        Some(append(&spelled(61440))),
    ))
    .expect("values at the bound");
    assert!(malformed(r.submit(event(
        Kind::StateAppend,
        Some("t-1"),
        Some(append(&spelled(61441)))
    ))));
    for values in ["[1,2]", "\"x\"", "1", "null"] {
        assert!(
            malformed(r.submit(event(Kind::StateAppend, Some("t-1"), Some(append(values))))),
            "values {values} are not one object"
        );
    }
}

/// A write or an append naming the given sources.
fn sourced(append_kind: bool, sources: &[(&str, u64)]) -> (Kind, Payload) {
    let derived_from = sources
        .iter()
        .map(|(run, sequence)| SourceRef {
            run: run.to_string(),
            sequence: Sequence(*sequence),
        })
        .collect();
    if append_kind {
        let Payload::StateAppend(mut appended) = append("{}") else {
            unreachable!()
        };
        appended.derived_from = derived_from;
        (Kind::StateAppend, Payload::StateAppend(appended))
    } else {
        let Payload::StateWrite(mut written) = write() else {
            unreachable!()
        };
        written.derived_from = derived_from;
        (Kind::StateWrite, Payload::StateWrite(written))
    }
}

/// **A source in the line's own run is one already recorded, named in record
/// order**, per section 3, for `state.write` and `state.append` alike: a
/// reference at or above the line's own sequence, or the run's references out
/// of order, is refused before the line takes a sequence, and a source in
/// another run is not judged.
///
/// Perturbations: drop the at-or-above check and the forward references are
/// admitted; drop the order check and the reversed pair is admitted; judge
/// every run's references and the earlier run's is refused.
#[test]
fn a_source_in_the_own_run_is_recorded_and_in_order() {
    for append_kind in [false, true] {
        let (mut r, _path) = recorder(TurnlessWrites::Refused);
        r.submit(event(
            Kind::TurnStarted,
            Some("t-1"),
            Some(started(None, None)),
        ))
        .unwrap();
        // The load is 0 and the turn 1, so the next line is 2.
        for sources in [
            &[("r-1", 2)][..],
            &[("r-1", 999)],
            &[("r-1", 1), ("r-1", 0)],
            &[("r-1", 0), ("r-0", 5), ("r-1", 2)],
        ] {
            let (kind, payload) = sourced(append_kind, sources);
            assert!(
                malformed(r.submit(event(kind, Some("t-1"), Some(payload)))),
                "{kind:?} naming {sources:?} is refused"
            );
        }
        let (kind, payload) = sourced(append_kind, &[("r-1", 0), ("r-0", 999), ("r-1", 1)]);
        let at = r
            .submit(event(kind, Some("t-1"), Some(payload)))
            .expect("recorded sources in order, and another run's");
        assert_eq!(at, Sequence(2), "the refused lines took no sequence");
        let (kind, payload) = sourced(append_kind, &[("r-1", 2)]);
        r.submit(event(kind, Some("t-1"), Some(payload)))
            .expect("the line just recorded is a source");
    }
}

/// The rendered payload of the recorder's last line of `kind`.
fn payload_of(r: &Recorder, kind: Kind) -> String {
    let line = r.structure().by_kind(kind).last().unwrap().line.to_string();
    let at = line.find("\"payload\":").expect("a payload") + "\"payload\":".len();
    let line = line.trim_end_matches('\n');
    line[at..line.len() - 1].to_string()
}

/// **Each payload renders as section 3 spells it**: `turn.started`'s
/// `conversation` absent where `None` and `null` where `Some(None)`, its
/// `source` and `loop`; `turn.path` tagged by `state`; a row by its key or by
/// its `id`; a match's members and its translation in both forms; the
/// write's and the ask's new members; and the `held` stop.
#[test]
fn each_payload_renders_as_section_three_spells_it() {
    let (mut r, _path) = recorder(TurnlessWrites::Refused);
    let source = TurnSource {
        dialer: 1001,
        groups: vec![1001, 1500],
        route: 3,
    };
    r.submit(event(
        Kind::TurnStarted,
        Some("t-1"),
        Some(started(Some(source), Some(None))),
    ))
    .unwrap();
    assert_eq!(
        payload_of(&r, Kind::TurnStarted),
        concat!(
            r#"{"request":"hello","source":{"dialer":1001,"groups":[1001,1500],"route":3},"#,
            r#""loop":"gate","conversation":null}"#
        )
    );
    r.submit(event(
        Kind::TurnStarted,
        Some("t-2"),
        Some(started(None, Some(Some("billing".into())))),
    ))
    .unwrap();
    assert_eq!(
        payload_of(&r, Kind::TurnStarted),
        r#"{"request":"hello","conversation":"billing"}"#
    );
    r.submit(event(
        Kind::TurnStarted,
        Some("t-3"),
        Some(started(None, None)),
    ))
    .unwrap();
    assert_eq!(payload_of(&r, Kind::TurnStarted), r#"{"request":"hello"}"#);

    r.submit(event(Kind::TurnPath, Some("t-3"), Some(held())))
        .unwrap();
    assert_eq!(
        payload_of(&r, Kind::TurnPath),
        concat!(
            r#"{"state":"held","by":"tripwire","risky":[{"word":"delete","risky_verb":"remove"}],"#,
            r#""english":"delete the file","hold_ms":30000,"deadline_ns":"30000000005","#,
            r#""deadline_wall_ms":1754400030000}"#
        )
    );
    for (path, spelled) in [
        (
            TurnPath::Refused {
                cause: RefusedCause::HoldMs,
                line: None,
                uid: None,
            },
            r#"{"state":"refused","cause":"hold_ms"}"#,
        ),
        (
            TurnPath::Released {
                line: "release-turn".into(),
                uid: 0,
            },
            r#"{"state":"released","line":"release-turn","uid":0}"#,
        ),
        (
            TurnPath::Untranslated { tag: 7 },
            r#"{"state":"untranslated","tag":7}"#,
        ),
        (
            TurnPath::Withheld {
                by: RowRef::Behaviour {
                    side: BehaviourSide::ModelOutput,
                    verb: "send".into(),
                    noun_kind: "secret".into(),
                },
            },
            concat!(
                r#"{"state":"withheld","by":{"side":"model_output","verb":"send","#,
                r#""noun_kind":"secret"}}"#
            ),
        ),
        (
            TurnPath::Withheld {
                by: RowRef::Rule {
                    id: "no-loop".into(),
                },
            },
            r#"{"state":"withheld","by":{"id":"no-loop"}}"#,
        ),
    ] {
        r.submit(event(
            Kind::TurnPath,
            Some("t-3"),
            Some(Payload::TurnPath(path)),
        ))
        .unwrap();
        assert_eq!(payload_of(&r, Kind::TurnPath), spelled);
    }

    let mut stopped = a_match(Some("send it".into()));
    stopped.state = MatchEnd::Stopped;
    stopped.side = Side::ModelOutput;
    stopped.pair = Some(Pair {
        verb: "send".into(),
        noun: "it".into(),
        noun_kind: "thing".into(),
    });
    stopped.bound = Some(BoundHit {
        name: "repeat".into(),
        value: 2,
        earlier: Some(Sequence(9)),
    });
    stopped.translation = Some(Translation::Untranslated);
    stopped.translate_ns = Some(40);
    r.submit(event(
        Kind::Match,
        Some("t-3"),
        Some(Payload::Match(stopped)),
    ))
    .unwrap();
    assert_eq!(
        payload_of(&r, Kind::Match),
        concat!(
            r#"{"state":"stopped","side":"model_output","at":0,"text":"send it","#,
            r#""pair":{"verb":"send","noun":"it","noun_kind":"thing"},"hop":0,"#,
            r#""bound":{"name":"repeat","value":2,"earlier":"9"},"#,
            r#""translation":"untranslated","translate_ns":40,"started_ns":"1"}"#
        )
    );
    let mut failed = a_match(None);
    failed.state = MatchEnd::Failed;
    failed.cause = Some(FailedCause::AppendUnanswered);
    failed.translation = Some(Translation::Ste("Send it.".into()));
    failed.script_ns = Some(3);
    r.submit(event(
        Kind::Match,
        Some("t-3"),
        Some(Payload::Match(failed)),
    ))
    .unwrap();
    assert_eq!(
        payload_of(&r, Kind::Match),
        concat!(
            r#"{"state":"failed","side":"gate_input","at":0,"hop":0,"#,
            r#""cause":"append_unanswered","translation":{"ste":"Send it."},"#,
            r#""started_ns":"1","script_ns":3}"#
        )
    );

    r.submit(event(
        Kind::StateWrite,
        Some("t-3"),
        Some(Payload::StateWrite(weaver_trace::StateWrite {
            key: "plan".into(),
            value: raw_payload("1").unwrap(),
            origin: Some(Origin::Model),
            derived_from: vec![SourceRef {
                run: "r-0".into(),
                sequence: Sequence(12),
            }],
        })),
    ))
    .unwrap();
    assert_eq!(
        payload_of(&r, Kind::StateWrite),
        r#"{"key":"plan","value":1,"origin":"model","derived_from":[{"run":"r-0","sequence":"12"}]}"#
    );
    r.submit(event(
        Kind::StateAppend,
        Some("t-3"),
        Some(append(r#"{"b":1,"a":2}"#)),
    ))
    .unwrap();
    assert_eq!(
        payload_of(&r, Kind::StateAppend),
        r#"{"table":"ledger","append":"note","values":{"b":1,"a":2},"origin":"external"}"#
    );
    r.submit(event(
        Kind::LoopAsk,
        Some("t-3"),
        Some(Payload::LoopAsk(weaver_trace::LoopAsk {
            ask: "translate".into(),
            tag: 3,
            arguments: Some(raw_payload("{}").unwrap()),
            arguments_sha256: None,
            arguments_bytes: None,
            value: Some(raw_payload("1").unwrap()),
            value_sha256: None,
            value_bytes: None,
            written: None,
            translate_ns: Some(11),
            script_ns: Some(12),
            origin: Some(Origin::Tool),
        })),
    ))
    .unwrap();
    assert!(
        payload_of(&r, Kind::LoopAsk)
            .ends_with(r#""translate_ns":11,"script_ns":12,"origin":"tool"}"#),
        "{}",
        payload_of(&r, Kind::LoopAsk)
    );
    r.submit(event(Kind::ConversationSet, None, Some(conversation())))
        .unwrap();
    assert_eq!(
        payload_of(&r, Kind::ConversationSet),
        r#"{"channel":2,"conversation":"billing","uid":1000}"#
    );
    r.submit(event(
        Kind::ConversationSet,
        None,
        Some(Payload::ConversationSet(ConversationSet {
            channel: 2,
            conversation: None,
            uid: 0,
        })),
    ))
    .unwrap();
    assert_eq!(
        payload_of(&r, Kind::ConversationSet),
        r#"{"channel":2,"conversation":null,"uid":0}"#,
        "a cleared conversation is null, never absent"
    );
    r.submit(event(
        Kind::TurnClosed,
        Some("t-3"),
        Some(Payload::TurnClosed(
            TurnClose::Stopped {
                reason: StopReason::Held,
                cause: None,
            }
            .into(),
        )),
    ))
    .unwrap();
    assert_eq!(
        payload_of(&r, Kind::TurnClosed),
        r#"{"close":"stopped","reason":"held"}"#
    );
    r.submit(event(
        Kind::TurnClosed,
        Some("t-3"),
        Some(Payload::TurnClosed(
            TurnClose::Stopped {
                reason: StopReason::Capped,
                cause: None,
            }
            .into(),
        )),
    ))
    .unwrap();
    assert_eq!(
        payload_of(&r, Kind::TurnClosed),
        r#"{"close":"stopped","reason":"capped"}"#
    );
    let line = r
        .structure()
        .by_kind(Kind::TurnPath)
        .next()
        .unwrap()
        .line
        .to_string();
    assert!(line.contains(r#""kind":"turn.path""#), "{line}");
}

/// **A `load` whose schema declares no `queries` is spelled as it always was**
/// (`state-management-spec-15` VB-QUERIES). The line is the member of a load
/// that a build from before the table recorded. Perturbation: write the absent
/// member as `null`, and the spelling differs.
#[test]
fn a_loads_schema_without_queries_is_spelled_as_recorded() {
    const RECORDED: &str = concat!(
        r#"{"sha256":"043356ffdc3956aebcf58d6959804eee0e9e92c4fe1f07fb8ffc301665aa66dd","#,
        r#""version":3,"origin":"template-1"}"#
    );
    let mut schema = weaver_trace::SchemaIdentity {
        sha256: "043356ffdc3956aebcf58d6959804eee0e9e92c4fe1f07fb8ffc301665aa66dd".into(),
        version: 3,
        origin: "template-1".into(),
        queries: None,
    };
    let spelled = |schema: &weaver_trace::SchemaIdentity| serde_json::to_string(schema).unwrap();
    assert_eq!(spelled(&schema), RECORDED);
    schema.queries = Some(Vec::new());
    assert_eq!(
        spelled(&schema),
        RECORDED.replace('}', r#","queries":[]}"#),
        "a table with no row is named as empty"
    );
    let named = |frame_sha256: Option<String>| weaver_trace::QueryIdentity {
        name: "a".into(),
        sha256: "0f".into(),
        frame_sha256,
    };
    schema.queries = Some(vec![named(None), named(Some("1e".into()))]);
    assert_eq!(
        spelled(&schema),
        RECORDED.replace(
            '}',
            concat!(
                r#","queries":[{"name":"a","sha256":"0f"},"#,
                r#"{"name":"a","sha256":"0f","frame_sha256":"1e"}]}"#
            )
        ),
        "a frame's digest stands beside the text's, and only where a row holds one"
    );
}

/// **`turn.started` carries `person` where the request's line names one**, per
/// `weaver-trace-Spec` section 3, and leaves the member out where it names
/// nobody. Perturbations: render an absent person as `null`, or skip the
/// member always, and a line differs.
#[test]
fn a_turn_started_carries_its_person_or_no_member() {
    let (mut r, _path) = recorder(TurnlessWrites::Refused);
    for (turn, person, spelled) in [
        (
            "t-1",
            Some("pe-0123456789abcdef"),
            r#"{"request":"hello","conversation":"garden","person":"pe-0123456789abcdef"}"#,
        ),
        (
            "t-2",
            None,
            r#"{"request":"hello","conversation":"garden"}"#,
        ),
    ] {
        let mut payload = started(None, Some(Some("garden".into())));
        if let Payload::TurnStarted(started) = &mut payload {
            started.person = person.map(str::to_string);
        }
        r.submit(event(Kind::TurnStarted, Some(turn), Some(payload)))
            .unwrap();
        assert_eq!(payload_of(&r, Kind::TurnStarted), spelled);
    }
}
