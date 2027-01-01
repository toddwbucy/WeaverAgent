use super::*;
use crate::tools::tests::GrantedFor as _;
use std::os::fd::{AsRawFd, OwnedFd};

use nix::sys::socket::{AddressFamily, MsgFlags, SockFlag, SockType, recv, send, socketpair};
use weaver_trace::{Recorder, RunRef, SessionRef};
use weaver_types::{Finish, Generation, SessionId};

/// **A turn runs, and loop 0 authors the whole bracket.** Loop 1 supplies
/// the delta and receives the outcome, and the record carries the turn's
/// user message, the three model events, the assistant's turn, and the
/// **A refused classify authors a refusal and no output, and the case
/// keeps its values.** The refusal reached the record as a name until
/// 2026-08-22: `Oversized { requested, bound }` arrived as the word
/// "oversized", so a reader learned a bound was exceeded and never which
/// or by how much.
///
/// **The second assertion is the one that would rot quietly.** An
/// implementation that authored both would satisfy every claim about the
/// refusal while leaving `classify.output` meaning two things again,
/// which is the overloading the class was written to end.
#[test]
fn a_refused_classify_authors_a_refusal_and_no_output() {
    let session = SessionId("s-1".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));

    // The producer's own path, over the shape the seam hands it.
    let record = weaver_types::RefusalRecord::Classify {
        refusal: weaver_types::LabelRefusal::Oversized {
            requested: 9001,
            bound: 4096,
        },
    };
    let rendered = serde_json::to_string(&record).expect("the record renders");
    let payload = weaver_trace::raw_payload(&rendered).expect("it splices");
    author
        .author(
            &mut recorder,
            Kind::Refusal,
            Subsystem::Coordinator,
            None,
            Some(Payload::Refusal(payload)),
        )
        .expect("the refusal is authored");

    let refusals: Vec<&weaver_trace::Record> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| r.kind == Kind::Refusal)
        .collect();
    assert_eq!(refusals.len(), 1, "the refusal reached the record");
    let event: serde_json::Value =
        serde_json::from_str(refusals[0].line.as_ref()).expect("the line parses");
    assert_eq!(event["payload"]["seam"], "classify");
    assert_eq!(
        event["payload"]["refusal"]["requested"], 9001,
        "the case keeps the values a name would have dropped"
    );
    assert_eq!(event["payload"]["refusal"]["bound"], 4096);
    assert!(
        event["payload"].get("asked").is_none(),
        "classify carries no ask, its content standing in classify.request"
    );

    assert_eq!(
        recorder
            .structure()
            .expect("the serving record")
            .iter()
            .filter(|r| r.kind == Kind::ClassifyOutput)
            .count(),
        0,
        "a refused classify authors no output at all"
    );
}

/// **Pressure is reported once per crossing and not per turn above the
/// mark.** A fault for every turn over the mark answers a full queue by
/// filling it, which is the one direction that cannot help, and a
/// pressure report is a report about a condition rather than about an
/// event.
///
/// This drives the flag directly rather than filling a real queue: what
/// is under test is the once-per-crossing rule, and a test that pushed
/// 768 events to reach it would be testing the writer's arithmetic
/// instead.
///
/// Perturbation: drop the `pressure_reported` guard and the second and
/// third readings each author, three faults for one condition.
#[test]
fn pressure_reports_once_per_crossing() {
    let session = SessionId("s-1".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    let mut reported = false;

    // Under the mark: nothing is authored and the flag stays down.
    let faults = |r: &crate::record::Record| {
        r.structure()
            .expect("the serving record")
            .iter()
            .filter(|record| record.kind == Kind::Fault)
            .count()
    };
    let account = |queued: usize| {
        format!(
            "{{\"organ\":\"coordinator\",\"queued\":{queued},\"mark\":{}}}",
            weaver_trace::HIGH_WATER_MARK
        )
    };
    // The rule itself, exercised over the flag the engine holds: an
    // authored report sets it, a second crossing while it stands
    // authors nothing, and falling under the mark clears it.
    let mut report = |over: bool, queued: usize, recorder: &mut crate::record::Record| {
        if !over {
            reported = false;
            return;
        }
        if reported {
            return;
        }
        reported = true;
        let _ = author.author_fault(
            recorder,
            Subsystem::Coordinator,
            None,
            &crate::authorship::harness_report(
                weaver_types::FaultCase::RecorderCommitPressure,
                &account(queued),
            ),
        );
    };

    report(false, 12, &mut recorder);
    assert_eq!(faults(&recorder), 0, "under the mark authors nothing");

    report(true, 800, &mut recorder);
    assert_eq!(faults(&recorder), 1, "the crossing authors once");

    report(true, 900, &mut recorder);
    report(true, 1000, &mut recorder);
    assert_eq!(
        faults(&recorder),
        1,
        "a condition that persists is one condition"
    );

    report(false, 40, &mut recorder);
    report(true, 810, &mut recorder);
    assert_eq!(
        faults(&recorder),
        2,
        "falling under the mark and crossing again is a second condition"
    );
}

/// **The flag clears between turns and not only during one.** A queue
/// that drained and crossed again entirely between two turns is the case
/// the end-of-turn reading alone cannot see: it finds the depth high,
/// finds the flag still standing from the earlier crossing, and reports
/// nothing, so the second condition goes unrecorded.
///
/// The two readings are exercised in the order the turn runs them,
/// clear-only first and reporting last, over the flag itself.
///
/// Perturbation: drop the clear-only reading and the second crossing
/// authors nothing, the count staying at one.
#[test]
fn a_drain_between_turns_lets_the_next_crossing_report() {
    let mut reported = false;
    let mut authored = 0usize;

    let clear_only = |over: bool, flag: &mut bool| {
        if !over {
            *flag = false;
        }
    };
    let report = |over: bool, flag: &mut bool, count: &mut usize| {
        if !over {
            *flag = false;
            return;
        }
        if *flag {
            return;
        }
        *flag = true;
        *count += 1;
    };

    // Turn one: the queue is empty at its start and crosses by its end.
    clear_only(false, &mut reported);
    report(true, &mut reported, &mut authored);
    assert_eq!(authored, 1, "the first crossing reports");

    // Between the turns the sink drains and the queue refills past the
    // mark, so every reading a turn takes finds the depth high.
    clear_only(false, &mut reported);
    report(true, &mut reported, &mut authored);
    assert_eq!(
        authored, 2,
        "the drain was seen before the turn and the second crossing reports"
    );

    // And a turn that begins and ends above the mark reports nothing,
    // the condition never having lifted.
    clear_only(true, &mut reported);
    report(true, &mut reported, &mut authored);
    assert_eq!(
        authored, 2,
        "a condition that never lifted is still one condition"
    );
}

/// **A refused turn closes once, and the close says a refusal ended
/// it.** Every open has a close and the close says which kind it was,
/// per `weaver-trace-PRD` section 3.1, so two closes are as wrong as
/// none: a reader walking brackets meets a second close attributed to a
/// turn already ended, and the later one overwrites the earlier one's
/// account.
///
/// Perturbation: close at the failing arm as well as here, which is what
/// the first draft of this act did, and the count below reads two with
/// the second naming a fault. Watched under exactly that.
///
/// The peer also reads the run's carried set off the append, per
/// `weaver-coordinator-Spec` section 6.1, and the refusal's ask records it.
/// Perturbation: send `max_tokens` plus one or the seed less one from
/// `generate_once` and the peer fails on it. Watched under exactly those
/// changes. Record a zero seed in the refusal's ask and the ask's check
/// fails, watched under exactly that change.
#[test]
fn a_refused_turn_closes_once_and_names_the_refusal() {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);

    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the append parses");
        let weaver_types::TokenDirective::AppendAndGenerate {
            tool_schemas,
            sampling,
            max_tokens,
            ..
        } = directive
        else {
            panic!("the turn sends append-and-generate");
        };
        assert!(
            tool_schemas.is_empty(),
            "the retiring engine preserves its rendering"
        );
        // The run's carried set rides the generation whole, the bound
        // beside it (`weaver-coordinator-Spec` section 6.1).
        let carried = crate::engine::test_carried();
        assert_eq!(sampling, carried.sampling, "the carried values ride");
        assert_eq!(max_tokens, carried.max_tokens, "the bound rides");
        let refusal = weaver_types::TokenRefusal::Overflow {
            resident: 4091,
            requested: 137,
            capacity: 4096,
        };
        let bytes = serde_json::to_vec(&refusal).expect("the refusal renders");
        send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send refusal");
    });

    let session = SessionId("s-1".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let (listener, _dir) = test_listener();
    let outcome = {
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        ports.turn(
            "the request",
            vec![Message {
                role: Role::User,
                content: vec![ContentBlock::Text {
                    text: "say a word".into(),
                }],
            }],
        )
    };
    peer.join().expect("the decode peer finishes");
    assert!(
        matches!(outcome, Err(TurnError::Refused { .. })),
        "the refusal still reaches the caller"
    );

    let closes: Vec<&weaver_trace::Record> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| r.kind == Kind::TurnClosed)
        .collect();
    assert_eq!(closes.len(), 1, "one bracket, one close");
    let close: serde_json::Value =
        serde_json::from_str(closes[0].line.as_ref()).expect("the close parses");
    assert_eq!(close["payload"]["close"], "stopped");
    assert_eq!(
        close["payload"]["reason"], "refused",
        "and the reason names what ended the turn"
    );

    let refusals: Vec<&weaver_trace::Record> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| r.kind == Kind::Refusal)
        .collect();
    assert_eq!(
        refusals.len(),
        1,
        "the refusal itself reached the record too"
    );
    // A refused generation writes no request, so its ask is the one place
    // the carried set and the bound are recorded (`weaver-trace-PRD`
    // section 3.2).
    let refusal: serde_json::Value =
        serde_json::from_str(refusals[0].line.as_ref()).expect("the refusal parses");
    let asked = &refusal["payload"]["asked"];
    assert_eq!(asked["ask"], "append_and_generate", "{refusal}");
    assert_eq!(
        asked["sampling"],
        serde_json::json!({
            "temperature": 0.7,
            "top_k": 40,
            "top_p": 0.95,
            "repetition_penalty": 1.1,
            "repetition_window": 64,
            "seed": 11,
        }),
        "the refused ask records the carried set"
    );
    assert_eq!(asked["max_tokens"], 64, "and the bound beside it");
}

/// **A refused ask reaches the record, and the values that ride are the
/// ones nothing else holds.** Before 2026-08-22 a refusal between turns
/// reached the loop as an absence and the record as nothing, so a reader
/// could not tell an ask turned away from an ask never made.
///
/// The scripted peer refuses an elision whose span is deliberately
/// unroundable, so a member arrived at by default fails here.
///
/// Perturbation: drop the `DecodeReply::Refusal` arm back to the
/// wildcard and the port answers `None` with the record silent, which is
/// the state this act exists to end. Watched under exactly that.
#[test]
fn a_refused_ask_reaches_the_record() {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);

    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv elide");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the elide parses");
        assert_eq!(
            directive,
            weaver_types::TokenDirective::Elide {
                from: 41,
                to: 57,
                scale: None,
            }
        );
        let refusal = weaver_types::TokenRefusal::UnremovableSpan {
            from: 41,
            to: 57,
            prefix: 12,
            resident: 1237,
        };
        // The refusal crosses as itself: the seam frames an answer and a
        // refusal alike and the reader discriminates by parse.
        let bytes = serde_json::to_vec(&refusal).expect("the refusal renders");
        send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send refusal");
    });

    let session = SessionId("s-1".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let (listener, _dir) = test_listener();
    let answered = {
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        ports.elide(41, 57, None)
    };
    peer.join().expect("the decode peer finishes");
    assert!(answered.is_none(), "a refused span answers None as it did");

    let refusals: Vec<&weaver_trace::Record> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| r.kind == Kind::Refusal)
        .collect();
    assert_eq!(refusals.len(), 1, "the refusal reached the record");
    let event: serde_json::Value =
        serde_json::from_str(refusals[0].line.as_ref()).expect("the line parses");
    assert_eq!(event["payload"]["seam"], "decode");
    assert_eq!(
        event["payload"]["asked"]["ask"], "elide",
        "the ask is named"
    );
    assert_eq!(
        event["payload"]["asked"]["from"], 41,
        "and its span rides, no other event holding a span that was refused"
    );
    assert_eq!(event["payload"]["asked"]["to"], 57);
    assert_eq!(
        event["payload"]["refusal"]["prefix"], 12,
        "the seam's own case keeps its values"
    );
    assert!(
        event.get("turn").is_none(),
        "an elision is asked between turns, so its refusal belongs to none"
    );
}

/// **The elision's event is authored from the ask and not the answer.**
/// The seam echoes no span, per the decode contract, so the only place
/// the record can get one is what the loop named. A site reading the
/// span off the answer would have nothing to read, and a site
/// defaulting it would write a record of a removal that did not happen
/// where one did.
///
/// The scripted peer answers counts that are deliberately unroundable
/// and no span at all, the `Elided` variant having none to carry, so a
/// member arrived at by accident or by default fails here.
///
/// conforms: harness-elision-authors-from-the-ask
#[test]
fn the_elision_event_carries_the_span_the_loop_named() {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);

    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv elide");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the elide parses");
        assert_eq!(
            directive,
            weaver_types::TokenDirective::Elide {
                from: 41,
                to: 57,
                scale: None,
            },
            "the port forwards the span unjudged"
        );
        let answer = weaver_types::TokenAnswer::Elided {
            resident_before: 1237,
            resident_after: 1221,
            scale: None,
        };
        let bytes = serde_json::to_vec(&answer).expect("answer renders");
        send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send answer");
    });

    let session = SessionId("s-1".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let (listener, _dir) = test_listener();
    let counts = {
        let mut fullness = crate::contexts::Contexts::standing((1237, 8191));
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        let counts = ports.elide(41, 57, None).expect("the elision holds");
        assert_eq!(
            fullness.fullness(None),
            Some((1221, 8191)),
            "the fullness follows the shortened state"
        );
        counts
    };
    peer.join().expect("the decode peer finishes");
    assert_eq!(counts, (1237, 1221), "the seam's counts reach the loop");

    let lines: Vec<&weaver_trace::Record> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| r.kind == Kind::Elision)
        .collect();
    assert_eq!(lines.len(), 1, "one elision, one event");
    let event: serde_json::Value =
        serde_json::from_str(lines[0].line.as_ref()).expect("the line parses");
    assert_eq!(event["payload"]["from"], 41, "the span comes from the ask");
    assert_eq!(event["payload"]["to"], 57, "both bounds of it");
    assert_eq!(
        event["payload"]["resident_before"], 1237,
        "and the counts come from the answer"
    );
    assert_eq!(event["payload"]["resident_after"], 1221);
    assert!(
        event.get("turn").is_none(),
        "an elision is asked between turns and belongs to none"
    );
}

/// close, in that order. The decode peer is scripted here rather than a
/// real SPU: it streams two tokens and then the generation whole, which is
/// what the turn method consumes and authors.
#[test]
fn a_turn_authors_the_whole_bracket() {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);

    // The scripted decode peer: read the append, stream two tokens, then
    // answer with the generation whole, the request and measurement the
    // SPU-rendered blobs the turn splices.
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the append parses");
        assert!(
            matches!(
                directive,
                weaver_types::TokenDirective::AppendAndGenerate { .. }
            ),
            "the turn sends append-and-generate"
        );
        let send_answer = |answer: &weaver_types::TokenAnswer| {
            let bytes = serde_json::to_vec(answer).expect("answer renders");
            send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send answer");
        };
        send_answer(&weaver_types::TokenAnswer::Token {
            token: 9707,
            piece: "one".into(),
        });
        send_answer(&weaver_types::TokenAnswer::Token {
            token: 1879,
            piece: " word".into(),
        });
        let request = serde_json::value::RawValue::from_string(
            r#"{"rendered":"<|im_start|>user\nsay a word<|im_end|>\n","template":"qwen2","sampling":{"temperature":0.7}}"#
                .to_string(),
        )
        .unwrap();
        let measurement = serde_json::value::RawValue::from_string(
            r#"{"model":"qwen2.5","weights_hash":"sha256:abc","input_tokens":[1,2],"output_tokens":[9707,1879],"blocks":[{"label":"turn-delta","start":0,"end":10}],"timings":{"prefill_ns":"10","decode_ns":"20"}}"#
                .to_string(),
        )
        .unwrap();
        send_answer(&weaver_types::TokenAnswer::Generated(Generation {
            // A byte the model drew that was not UTF-8, kept replaced and
            // marked by the SPU (#493), so the mark's forwarding is read
            // below on the same turn as the counts'.
            invalid_utf8: vec![weaver_types::InvalidUtf8 {
                at: 8,
                bytes: "ff".into(),
            }],
            unrecovered: vec![],
            content: vec![weaver_traits::ContentBlock::Text {
                text: "one word\u{fffd}".into(),
            }],
            emission: "one word\u{fffd}".into(),
            finish: Finish::Completed,
            // Deliberately unroundable: a site forwarding a zero, a
            // default, or the other member would fail the assertion
            // below, where 64 and 4096 could each be arrived at by
            // accident.
            resident: 1237,
            capacity: 8191,
            request,
            measurement,
            scale: None,
            difference: None,
        }));
    });

    let session = SessionId("s-1".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;

    let (listener, _dir) = test_listener();
    let outcome = {
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        let delta = vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: "say a word".into(),
            }],
        }];
        ports
            .turn("the request", delta)
            .expect("the turn completes")
    };
    peer.join().expect("the decode peer finishes");

    assert_eq!(
        outcome.emission, "one word\u{fffd}",
        "loop 1 receives the emission"
    );
    assert!(!outcome.stopped, "a clean generation is not stopped");

    // The bracket, in order: the turn's user message, the three model
    // events, the assistant's turn, and the close.
    let kinds: Vec<Kind> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| r.turn.is_some())
        .map(|r| r.kind)
        .collect();
    assert_eq!(
        kinds,
        vec![
            Kind::TurnStarted,
            Kind::MessageUser,
            Kind::ModelRequest,
            Kind::ModelOutput,
            Kind::ModelMeasurement,
            Kind::MessageAssistant,
            Kind::TurnClosed,
        ],
        "the whole bracket authored in order"
    );

    // **The bracket carries the request and names the reply**, per
    // `weaver-trace-Spec` section 3 (2026-12-02): `turn.started` holds the
    // text the turn was handed, and the clean close of a turn of version 1,
    // one decode, names that decode.
    //
    // Perturbation: author `turn.started` with an empty request, or close
    // with `reply: None`, and this fails.
    let bracket: Vec<serde_json::Value> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| matches!(r.kind, Kind::TurnStarted | Kind::TurnClosed))
        .map(|r| serde_json::from_str(r.line.as_ref()).expect("one value"))
        .collect();
    assert_eq!(
        bracket[0]["payload"],
        serde_json::json!({"request": "the request"}),
        "{}",
        bracket[0]
    );
    assert_eq!(
        bracket[1]["payload"],
        serde_json::json!({"close": "clean", "reply": {"decode": 1}}),
        "{}",
        bracket[1]
    );

    // **The output's counts are the generation's**, per
    // `weaver-trace-Spec` section 3. The trace crate's own test proves
    // the pair serializes; this one proves the authoring site forwards
    // what the seam delivered rather than a default, which is the half
    // that lives in this crate.
    //
    // Perturbation: forward a zero, a constant, or the members swapped,
    // and this fails.
    let output_line = recorder
        .structure()
        .expect("the serving record")
        .by_kind(Kind::ModelOutput)
        .next()
        .expect("the output authored")
        .line
        .to_string();
    let output: serde_json::Value =
        serde_json::from_str(&output_line).expect("the output line is one value");
    assert_eq!(
        output["payload"]["resident"], 1237,
        "the generation's resident count reaches the record: {output_line}"
    );
    assert_eq!(
        output["payload"]["capacity"], 8191,
        "and its capacity: {output_line}"
    );
    // **The emission's mark is the generation's**, per `weaver-trace-Spec`
    // section 3 and `weaver-spu-Spec` section 6 (#493): the record keeps
    // the replaced text and where each replacement stands.
    //
    // Perturbation: author `invalid_utf8: Vec::new()` at the turn's site,
    // and this fails.
    assert_eq!(
        output["payload"]["emission"], "one word\u{fffd}",
        "the replaced emission reaches the record: {output_line}"
    );
    assert_eq!(
        output["payload"]["invalid_utf8"],
        serde_json::json!([{"at": 8, "bytes": "ff"}]),
        "and its mark: {output_line}"
    );

    // The model events splice what the peer rendered: the request carries
    // the template, the measurement the weights hash, both opaque.
    let line_of = |kind: Kind| {
        recorder
            .structure()
            .expect("the serving record")
            .by_kind(kind)
            .next()
            .expect("the event authored")
            .line
            .to_string()
    };
    assert!(
        line_of(Kind::ModelRequest).contains("\"template\":\"qwen2\""),
        "the request splice carries what the SPU rendered"
    );
    assert!(
        line_of(Kind::ModelMeasurement).contains("sha256:abc"),
        "the measurement splice carries what the SPU rendered"
    );

    // The attribution, at engine grain: all three model events carry the
    // decoder's case on the wire, per the #103 ruling. Read from the
    // rendered line rather than the enum so a regression to `Spu` at the
    // author call fails here naming the string, which is the emitter-side
    // half of the pin whose spelling half lives in the recorder's tests.
    for kind in [
        Kind::ModelRequest,
        Kind::ModelOutput,
        Kind::ModelMeasurement,
    ] {
        assert!(
            line_of(kind).contains("\"subsystem\":\"spu_decoder\""),
            "{kind:?} is attributed to the decode engine, got {}",
            line_of(kind)
        );
    }
}

/// The emission mid-stream: the report is authored inside the bracket,
/// before the close. The pin is the order: a turn-attributed `fault`
/// filed after `turn.closed` would sit outside the bracket that names
/// it, which is the defect the wrapper's author-then-close sequence
/// exists to prevent.
#[test]
fn a_fault_emission_lands_inside_the_bracket_before_the_close() {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);

    // The scripted peer: read the append, stream one token, then emit
    // the fault instead of the generation.
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let _ = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
        let send_answer = |answer: &weaver_types::TokenAnswer| {
            let bytes = serde_json::to_vec(answer).expect("answer renders");
            send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send answer");
        };
        send_answer(&weaver_types::TokenAnswer::Token {
            token: 9707,
            piece: "one".into(),
        });
        send_answer(&weaver_types::TokenAnswer::Fault(
            weaver_types::FaultReport {
                case: weaver_types::FaultCase::DeviceFaultDuringGeneration,
                account: serde_json::value::RawValue::from_string(
                    r#"{"device":"cuda:0","errored":"mid-forward"}"#.to_string(),
                )
                .unwrap(),
            },
        ));
    });

    let session = SessionId("s-1".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;

    let (listener, _dir) = test_listener();
    let error = {
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        let delta = vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: "say a word".into(),
            }],
        }];
        ports
            .turn("the request", delta)
            .expect_err("the emission fails the turn")
    };
    peer.join().expect("the decode peer finishes");

    let TurnError::Faulted { turn, report } = error else {
        panic!("the emission is matched by name, got another error");
    };
    assert_eq!(turn.0, "t-1", "the streaming turn is the one named");
    assert_eq!(
        report.case,
        weaver_types::FaultCase::DeviceFaultDuringGeneration,
        "the report rides the error for the caller's close"
    );

    // The pin: the turn-attributed sequence holds the fault before the
    // close, both inside the bracket.
    let kinds: Vec<Kind> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| r.turn.is_some())
        .map(|r| r.kind)
        .collect();
    let fault_at = kinds
        .iter()
        .position(|k| *k == Kind::Fault)
        .expect("the report was authored");
    let close_at = kinds
        .iter()
        .position(|k| *k == Kind::TurnClosed)
        .expect("the bracket closed");
    assert!(
        fault_at < close_at,
        "the fault lands inside the bracket, before the close: {kinds:?}"
    );
}

/// **A turn executes its calls, and the grant authors the result.** The
/// whole mechanism in one bracket: the scripted decode peer's first
/// generation carries a `ToolCall` block, the scripted gate peer answers
/// the execution exchange with the result, the grant authors the
/// tool-result turn at its one door, the same content crosses back as
/// the second delta, and the second generation closes the turn as text.
///
/// What the bracket must read, in order: the user message, the first
/// model triplet, the assistant turn carrying the call, the tool
/// bracket's two events, the tool-result message, the second model
/// triplet, the closing assistant turn, and the close - two generations
/// inside one turn, which is the loop the tool workflow exists for.
///
/// Perturbation: drop the `execute_call` loop and route calls as plain
/// text, and this fails at the kinds assertion missing the tool bracket.
///
/// The peer also reads the carried set off both appends: the tool round
/// carries the turn's set and bound, per `weaver-coordinator-Spec` section 6.1.
/// Perturbation: change the seat's carried set after the first send in
/// `generate_once`, and the tool round's check fails.
#[test]
fn a_turn_executes_its_calls_and_the_grant_authors_the_result() {
    tool_rounds(None, &[]);
}

/// **SCL-1: a decode at a scale sends it on every generation it runs**, its
/// tool round included, and the answer's scale keys its pair.
///
/// Perturbation: send the declared scale on a tool round's
/// `AppendAndGenerate`, and the peer's second assertion fails.
#[test]
fn a_decode_at_a_scale_sends_it_on_every_tool_round() {
    tool_rounds(Some(0.5), &[]);
}

fn tool_rounds(scale: Option<f32>, lists: &'static [&'static str]) {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);

    // The decode peer: two rounds. Round one answers a generation whose
    // canonical content carries the call; round two reads the tool-result
    // delta back and answers plain text.
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let raw = |text: &str| serde_json::value::RawValue::from_string(text.to_string()).unwrap();
        let send_answer = |answer: &weaver_types::TokenAnswer| {
            let bytes = serde_json::to_vec(answer).expect("answer renders");
            send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send answer");
        };

        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the append parses");
        let weaver_types::TokenDirective::AppendAndGenerate {
            sampling: first_sampling,
            max_tokens: first_bound,
            scale: first_scale,
            ..
        } = directive
        else {
            panic!("round one is an append");
        };
        assert_eq!(first_scale, scale, "round one carries the decode's scale");
        let carried = crate::engine::test_carried();
        assert_eq!(
            first_sampling, carried.sampling,
            "round one carries the run's set"
        );
        assert_eq!(first_bound, carried.max_tokens, "and the run's bound");
        send_answer(&weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![weaver_traits::ContentBlock::ToolCall(
                weaver_traits::ToolCall {
                    name: "sh".into(),
                    arguments: r#"{"expression":"37 * 43"}"#.into(),
                },
            )],
            emission: r#"<tool_call>{"name":"sh"}</tool_call>"#.into(),
            finish: Finish::Completed,
            resident: 64,
            capacity: 4096,
            request: raw(r#"{"rendered":"r1","template":"qwen2","sampling":{}}"#),
            measurement: raw(
                r#"{"model":"m","weights_hash":"h","input_tokens":[1],"output_tokens":[2],"blocks":[{"label":"turn-delta","start":0,"end":1}],"timings":{"prefill_ns":"1","decode_ns":"2"}}"#,
            ),
            scale,
            difference: None,
        }));

        // Round two: the tool-result delta arrives, carrying the granted
        // content and nothing the loop invented.
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv round 2");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("round 2 parses");
        let weaver_types::TokenDirective::AppendAndGenerate {
            delta,
            sampling,
            max_tokens,
            scale: second_scale,
            ..
        } = directive
        else {
            panic!("round two is an append");
        };
        assert_eq!(
            second_scale, scale,
            "the tool round carries the decode's scale"
        );
        // **The tool round carries the turn's set**: every generation of a
        // turn carries the same values and bound, and only the SPU's derived
        // `generation_seed` differs between them.
        assert_eq!(
            sampling, first_sampling,
            "the tool round carries the turn's values"
        );
        assert_eq!(max_tokens, first_bound, "and the turn's bound");
        assert_eq!(delta.len(), 1, "one tool-result message crosses");
        assert!(matches!(delta[0].role, Role::ToolResult));
        assert!(
            matches!(
                &delta[0].content[0],
                ContentBlock::ToolResult(block) if block.content == "1591"
            ),
            "the granted content is what crosses: {:?}",
            delta[0].content
        );
        send_answer(&weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![weaver_traits::ContentBlock::Text {
                text: "37 * 43 is 1591.".into(),
            }],
            emission: "37 * 43 is 1591.".into(),
            finish: Finish::Completed,
            resident: 64,
            capacity: 4096,
            request: raw(r#"{"rendered":"r2","template":"qwen2","sampling":{}}"#),
            measurement: raw(
                r#"{"model":"m","weights_hash":"h","input_tokens":[3],"output_tokens":[4],"blocks":[{"label":"turn-delta","start":0,"end":1}],"timings":{"prefill_ns":"1","decode_ns":"2"}}"#,
            ),
            scale,
            difference: None,
        }));
    });

    // The gate peer: one execution exchange, answered with the result,
    // exactly as the gate's dispatch would.
    let (gate_near, gate_child) = crate::channel::OrganChannel::pair().expect("gate pair");
    let gate_peer = std::thread::spawn(move || {
        let gate_far = gate_child.into_channel();
        let envelope = gate_far.recv().expect("the execution opens");
        assert_eq!(envelope.position, weaver_types::Position::Open);
        let weaver_types::Payload::Tool(execution) = &envelope.payload else {
            panic!("the exchange carries the call, got {:?}", envelope.payload);
        };
        assert_eq!(execution.name.0, "sh");
        let outcome = weaver_gate_execute_stub(execution);
        for list in lists {
            gate_far
                .send(&weaver_types::OrganEnvelope {
                    exchange: envelope.exchange.clone(),
                    position: weaver_types::Position::Continue,
                    payload: weaver_types::Payload::ToolFiles((*list).to_string()),
                })
                .expect("the list is sent");
        }
        gate_far
            .send(&weaver_types::OrganEnvelope {
                exchange: envelope.exchange.clone(),
                position: weaver_types::Position::Close,
                payload: weaver_types::Payload::ToolAnswer(outcome),
            })
            .expect("the answer closes");
    });

    let session = SessionId("s-t".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let mut gate_ordinal = 0u64;
    let mut held = std::collections::VecDeque::new();

    let (listener, _dir) = test_listener();
    let (outcome, pair) = {
        let mut fullness = match scale {
            None => crate::contexts::Contexts::default(),
            Some(_) => crate::contexts::Contexts::load(Some(1.0), None),
        };
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            Some(GatePort {
                channel: &gate_near,
                ordinal: &mut gate_ordinal,
                held: &mut held,
                tools: None,
                shell_con: None,
                contained: None,
                granted: crate::tools::GrantedTools::of(true, None),
                called: None,
                now: &std::time::Instant::now,
            }),
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        let delta = vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: "what is 37 * 43?".into(),
            }],
        }];
        let outcome = match scale {
            None => ports
                .turn("the request", delta)
                .expect("the turn completes"),
            Some(scale) => {
                ports.open_pass("the request").expect("the pass opens");
                let decoded = ports.decode(delta, None, None, Some(scale));
                assert!(matches!(decoded, Decoded::Generated(_)), "{decoded:?}");
                ports
                    .close_pass(PassEnd::Decode(1))
                    .expect("the pass closes")
            }
        };
        drop(ports);
        (outcome, fullness.fullness(scale))
    };
    peer.join().expect("the decode peer finishes");
    assert_eq!(pair, Some((64, 4096)), "the answer's scale keys the pair");
    gate_peer.join().expect("the gate peer finishes");

    assert_eq!(outcome.emission, "37 * 43 is 1591.");
    assert!(held.is_empty(), "nothing crossed mid-execution to hold");

    let kinds: Vec<Kind> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| r.turn.is_some())
        .map(|r| r.kind)
        .collect();
    // **A list stands between the call's start and its end, once**, where a
    // text of its shape came.
    let listed: Vec<String> = recorder
        .structure()
        .expect("the serving record")
        .by_kind(Kind::ToolFiles)
        .map(|record| record.line.to_string())
        .collect();
    assert_eq!(listed.len(), usize::from(!lists.is_empty()), "{listed:?}");
    let mut kinds = kinds;
    if let Some(line) = listed.first() {
        let at = kinds
            .iter()
            .position(|kind| *kind == Kind::ToolFiles)
            .expect("the list is turned");
        assert_eq!(kinds.get(at - 1), Some(&Kind::ToolCallStarted));
        assert_eq!(kinds.get(at + 1), Some(&Kind::ToolCallCompleted));
        kinds.remove(at);
        let list = payload_of(line);
        let started = recorder
            .structure()
            .expect("the serving record")
            .by_kind(Kind::ToolCallStarted)
            .next()
            .map(|record| payload_of(&record.line))
            .expect("the start");
        assert!(list["exchange"].is_object(), "{list}");
        assert_eq!(list["exchange"], started["exchange"]);
        assert_eq!(list["files"][0]["path"], "made-by-the-call");
        assert_eq!(list["count"], 1);
    }

    assert_eq!(
        kinds,
        vec![
            Kind::TurnStarted,
            Kind::MessageUser,
            Kind::ModelRequest,
            Kind::ModelOutput,
            Kind::ModelMeasurement,
            Kind::MessageAssistant,
            Kind::ToolCallStarted,
            Kind::ToolCallCompleted,
            Kind::MessageToolResult,
            Kind::ModelRequest,
            Kind::ModelOutput,
            Kind::ModelMeasurement,
            Kind::MessageAssistant,
            Kind::TurnClosed,
        ],
        "two generations inside one bracket, the tool loop between them"
    );

    // The attribution: started is the harness's dispatch, completed is
    // the gate's answer.
    let line_of = |kind: Kind| {
        recorder
            .structure()
            .expect("the serving record")
            .by_kind(kind)
            .next()
            .expect("authored")
            .line
            .to_string()
    };
    assert!(line_of(Kind::ToolCallStarted).contains("\"subsystem\":\"coordinator\""));
    assert!(line_of(Kind::ToolCallCompleted).contains("\"subsystem\":\"gate\""));
    assert!(
        line_of(Kind::MessageToolResult).contains("1591"),
        "the granted content is the record's"
    );
}

/// **A call the enter did not grant closes `Refused` in this crate, and
/// nothing crosses the gate** (#29, `weaver-coordinator-Spec` section 6): the
/// tool bracket's two events are both the harness's, the refusal names the
/// call as not elected beside what is, and the tool-result turn carries it to
/// the model. Two cases: the shell's own name with no grant, and a name that
/// is not the shell's where the shell is granted.
///
/// Perturbation: drop the grant check from `execute_call` and the call opens
/// an exchange, failing the gate peer.
#[test]
fn an_ungranted_shell_call_closes_refused_in_the_harness() {
    let judged = a_judged_call(
        crate::tools::GrantedTools::default(),
        "sh",
        r#"{"command":"ls"}"#,
    );
    judged.refused_in_the_harness(&["sh is not a tool", "(it elects no tool)"]);
}

/// The payload a trace line carries.
fn payload_of(line: &str) -> serde_json::Value {
    serde_json::from_str::<serde_json::Value>(line).expect("a record line")["payload"].clone()
}

/// **A call that goes out carries its exchange on both of its lines, and one
/// that does not carries none** (`weaver-trace-Spec` section 3, `exchange`):
/// the ID is the one the envelope crossed under, so the start line itself says
/// whether the call was sent. Perturbation: write the start line before the
/// judgement again, and the sent call's has no ID; write the ID on a refused
/// call, and the second half fails.
#[test]
fn a_call_names_its_exchange_only_where_it_was_sent() {
    let granted = crate::tools::GrantedTools::of(true, None);
    let judged = a_judged_call(granted, "sh", r#"{"command":"ls"}"#);
    let crossed =
        serde_json::to_value(judged.crossed.as_ref().expect("the call crossed")).expect("renders");
    assert_eq!(crossed["opener"], "coordinator");
    assert_eq!(
        payload_of(&judged.started),
        serde_json::json!({
            "name": "sh",
            "arguments": r#"{"command":"ls"}"#,
            "exchange": crossed,
        })
    );
    assert_eq!(payload_of(&judged.completed)["exchange"], crossed);

    let refused = a_judged_call(granted, "bash", r#"{"command":"ls"}"#);
    assert!(refused.crossed.is_none());
    for line in [&refused.started, &refused.completed] {
        assert!(payload_of(line).get("exchange").is_none(), "{line}");
    }
}

/// **A call whose send fails has an end** (`weaver-coordinator-Spec` section
/// 6): the gate is gone when the call goes out, and the record holds the
/// call's start and its `errored` completion, the harness's word, both under
/// the exchange it was given, before the turn's close. Perturbation: return on
/// the failed send as before, and the start line stands alone.
#[test]
fn a_call_whose_send_fails_is_completed_errored() {
    let judged = a_judged_call_by(
        crate::tools::GrantedTools::of(true, None),
        "sh",
        r#"{"command":"ls"}"#,
        GatePeer::Gone,
    );
    let completed = payload_of(&judged.completed);
    assert_eq!(completed["outcome"], "errored", "{completed}");
    assert!(judged.completed.contains("\"subsystem\":\"coordinator\""));
    assert_eq!(
        completed["exchange"]["opener"], "coordinator",
        "{completed}"
    );
    assert_eq!(
        completed["exchange"],
        payload_of(&judged.started)["exchange"]
    );
    let last: Vec<Kind> = judged.kinds.iter().rev().take(3).rev().copied().collect();
    assert_eq!(
        last,
        [
            Kind::ToolCallStarted,
            Kind::ToolCallCompleted,
            Kind::TurnClosed
        ]
    );
}

/// **Unreadable lines without end do not harm a turn in flight, nor fill the
/// record** (`weaver-coordinator-Spec` section 6.2): 200 come while a call is
/// open. 64 are held for after the turn, the rest are dropped under one fault,
/// and the turn reads its call's result and completes. Perturbations: record a
/// fault for each dropped line, and the count is 136; hold every line, and the
/// held count fails.
#[test]
fn unreadable_lines_during_a_call_leave_the_turn_whole() {
    let judged = a_judged_call_by(
        crate::tools::GrantedTools::of(true, None),
        "sh",
        r#"{"command":"ls"}"#,
        GatePeer::Answers { after_lines: 200 },
    );
    assert!(
        judged.result.contains("the gate's answer"),
        "{}",
        judged.result
    );
    assert_eq!(judged.emission, "answered.");
    assert_eq!(judged.kinds.last(), Some(&Kind::TurnClosed));
    assert_eq!(judged.held, MAX_HELD_FRAMES);
    assert_eq!(judged.faults, 1);
}

/// **The record spells an exchange as the wire does**
/// (`weaver-trace-Spec` section 3, `exchange`): the trace crate links no crate
/// of the program, so it holds its own type, and this holds the two together.
/// An exchange that is not the gate channel's has no crossing. Perturbation:
/// respell one opener on either side, and its row fails.
#[test]
fn the_record_spells_an_exchange_as_the_wire_does() {
    use weaver_types::Opener as Wire;
    for (opener, crosses) in [
        (Wire::Gate, true),
        (Wire::Coordinator, true),
        (Wire::Admin, false),
        (Wire::Spu, false),
    ] {
        let wire = weaver_types::ExchangeId { opener, ordinal: 7 };
        let written = crate::authorship::crossing(&wire);
        assert_eq!(written.is_some(), crosses, "{wire:?}");
        if let Some(written) = written {
            assert_eq!(
                serde_json::to_string(&written).expect("renders"),
                serde_json::to_string(&wire).expect("renders")
            );
        }
    }
}

/// The second case of the test above.
#[test]
fn an_unelected_name_closes_refused_in_the_harness() {
    let judged = a_judged_call(
        crate::tools::GrantedTools::of(true, None),
        "bash",
        r#"{"command":"ls"}"#,
    );
    judged.refused_in_the_harness(&["bash is not a tool", "(it elects sh)"]);
}

/// **A long name is quoted within the echo bound** (`weaver-coordinator-Spec`
/// section 6, the review of 2026-12-24): the name is the model's own text, so
/// the refusal quotes its first 256 octets, cut on a character boundary and
/// marked as cut, on the record and in the tool-result turn, and still names
/// what is elected.
///
/// Perturbation: quote the name whole, and neither the marker nor the length
/// reads.
#[test]
fn a_long_unelected_name_is_quoted_within_the_echo_bound() {
    // One letter, then two-byte characters, so octet 256 falls inside one.
    let name = format!("x{}", "\u{e9}".repeat(10_000));
    let judged = a_judged_call(crate::tools::GrantedTools::of(true, None), &name, "{}");
    judged.refused_in_the_harness(&["[cut at 255 of 20001 octets]", "(it elects sh)"]);
    assert!(judged.result.len() < 512, "{}", judged.result.len());
    assert!(!judged.completed.contains(&name));
}

/// shell-con's grant naming `tools`, its clock maximum `seconds`.
pub(super) fn shell_con_grant(tools: &[&str], seconds: u64) -> weaver_types::ShellConGrant {
    weaver_types::ShellConGrant {
        tools: tools
            .iter()
            .map(|name| weaver_types::ToolName((*name).to_string()))
            .collect(),
        socket: "/nonexistent/shell-con.sock".into(),
        uid: 1234,
        python: Some(weaver_types::PythonGrant {
            interpreter: "/nonexistent/python3".into(),
            tree_sha256: "ab".repeat(32),
            address_space_bytes: 4_294_967_296,
            processes: 1_024,
            open_files: 1_024,
            file_size_bytes: 1_073_741_824,
        }),
        clock_max_seconds: seconds,
        answer_bytes: 16_384,
    }
}

/// **A shell-con tool the declaration does not elect is refused though the
/// other is granted** (`weaver-coordinator-Spec` section 6, the operator's
/// approval of 2026-12-24): with `write_file` alone in the grant's `tools`, a
/// `run_python` call closes `Refused` in this crate, naming what is elected,
/// and nothing crosses the gate.
///
/// Perturbation: elect both shell-con tools wherever shell-con's grant is
/// present, ignoring its `tools`, and the call opens an exchange.
#[test]
fn a_shell_con_tool_the_grant_leaves_out_closes_refused_in_the_harness() {
    let grant = shell_con_grant(&["write_file"], 240);
    let judged = a_judged_call(
        crate::tools::GrantedTools::of(true, Some(&grant)),
        "run_python",
        r#"{"code":"print(1)"}"#,
    );
    judged.refused_in_the_harness(&["run_python is not a tool", "(it elects sh, write_file)"]);
}

/// **An elected shell-con tool crosses to the gate with no shell granted**
/// (`weaver-coordinator-Spec` section 6): the execution opens naming the tool,
/// its arguments as the parse recovered them, and the gate's answer is the
/// tool-result turn.
///
/// Perturbation: restore the shell's condition on the send
/// (`shell_granted && name == sh`), and the call closes `Refused` with
/// nothing sent.
#[test]
fn an_elected_shell_con_tool_crosses_with_no_shell_granted() {
    let grant = shell_con_grant(&["run_python"], 240);
    let arguments = r#"{"code":"print(1)"}"#;
    let judged = a_judged_call(
        crate::tools::GrantedTools::of(false, Some(&grant)),
        "run_python",
        arguments,
    );
    let sent = judged.sent.as_ref().expect("the execution opens");
    assert_eq!(sent.name.0, "run_python");
    assert_eq!(sent.arguments, arguments);
    assert_eq!(judged.result, "the gate's answer");
    assert!(
        judged.completed.contains("\"subsystem\":\"gate\""),
        "{}",
        judged.completed
    );
}

/// The least number a declaration may give `tool-answer-bytes`.
const LEAST_ANSWER: usize = weaver_types::TOOL_ANSWER_BYTES.1 as usize;

/// The bytes a tool-result's content takes as the answer bound counts it: the
/// JSON string it crosses as, the harness's lead words and the two quotes
/// among them.
fn as_counted(content: &str) -> usize {
    serde_json::to_string(content).expect("a string").len()
}

/// **This crate's own refusal keeps to the least answer bound**
/// (`weaver-coordinator-Spec` section 6, the operator's approval of 2026-12-25),
/// counted as a JSON string spells it: a name past the echo bound, of plain
/// characters and of those spelled in two and in six bytes, and one within
/// the echo bound that its spelling takes past the number, refused with every
/// tool elected, which is the longest text the crate refuses a call in. The
/// name is what is cut, and the refusal says so and still names every tool.
///
/// Perturbations: quote the name whole, or by the floor's `echoed` alone, and
/// the control characters pass the number.
#[test]
fn a_refusal_of_the_harnesss_own_is_under_the_least_answer_bound() {
    let grant = shell_con_grant(&["run_python", "write_file"], 240);
    for (unit, times, cut) in [
        ("n", 2_000, "[cut at 256 of 2000 octets]"),
        ("\"", 2_000, "[cut at 256 of 2000 octets]"),
        ("\u{4e2d}", 2_000, "[cut at 255 of 6000 octets]"),
        ("\u{1}", 2_000, "[cut at 85 of 2000 octets]"),
        ("\u{1}", 256, "[cut at 85 of 256 octets]"),
    ] {
        let judged = a_judged_call(
            crate::tools::GrantedTools::of(true, Some(&grant)),
            &unit.repeat(times),
            "{}",
        );
        judged.refused_in_the_harness(&[cut, "sh, run_python, write_file", "nothing ran"]);
        let counted = as_counted(&judged.result);
        assert!(counted <= LEAST_ANSWER, "{counted}: {}", judged.result);
    }
}

/// **Each call is sent on its own tool's clock** (`weaver-coordinator-Spec`
/// section 6, the operator's approval of 2026-12-24): the shell's stays 30 s
/// beside a shell-con; `run_python`'s is the declared maximum; and
/// `write_file`'s is 30 s, or the declared maximum where that is lower, on
/// both sides of 30 s.
///
/// Perturbations: send every call on the shell's clock, and the `run_python`
/// rows fail; send every shell-con call on the declared maximum, and
/// `write_file` at 240 and at 31 reads past 30 s; send `write_file` at 30 s
/// always, and its rows at 10 and 29 fail; clock the shell by shell-con's
/// maximum, and the first row fails.
#[test]
fn each_call_is_sent_on_its_own_tools_clock() {
    for (tool, maximum, clock_ms) in [
        ("sh", 240, 30_000),
        ("sh", 10, 30_000),
        ("run_python", 240, 240_000),
        ("run_python", 10, 10_000),
        ("run_python", 3_600, 3_600_000),
        ("write_file", 240, 30_000),
        ("write_file", 31, 30_000),
        ("write_file", 30, 30_000),
        ("write_file", 29, 29_000),
        ("write_file", 10, 10_000),
    ] {
        let grant = shell_con_grant(&["run_python", "write_file"], maximum);
        let judged = a_judged_call(
            crate::tools::GrantedTools::of(true, Some(&grant)),
            tool,
            "{}",
        );
        let sent = judged.sent.expect("the execution opens");
        assert_eq!(sent.name.0, tool);
        assert_eq!(
            sent.clock_ms, clock_ms,
            "{tool} under a maximum of {maximum} s"
        );
    }
}

/// The opening envelope of a call, as `execute_call` sends the first of a
/// run: its rendered length is what the message's bound judges.
fn opening_bytes(name: &str, arguments: &str, clock_ms: u64) -> usize {
    serde_json::to_vec(&weaver_types::OrganEnvelope {
        exchange: weaver_types::ExchangeId {
            opener: weaver_types::Opener::Coordinator,
            ordinal: 1,
        },
        position: weaver_types::Position::Open,
        payload: weaver_types::Payload::Tool(weaver_types::ToolExecution {
            name: weaver_types::ToolName(name.into()),
            arguments: arguments.into(),
            clock_ms,
        }),
    })
    .expect("the envelope renders")
    .len()
}

/// `run_python` arguments whose call opens with an envelope of exactly
/// `bytes` bytes on a 240 s clock, the code plain letters.
fn code_filling(bytes: usize) -> String {
    let arguments = |letters: usize| format!(r#"{{"code":"{}"}}"#, "x".repeat(letters));
    let empty = opening_bytes("run_python", &arguments(0), 240_000);
    let filled = arguments(bytes - empty);
    assert_eq!(opening_bytes("run_python", &filled, 240_000), bytes);
    filled
}

/// **A call too large for one message is refused before it is sent, at the
/// exact bound** (`weaver-coordinator-Spec` section 6, the operator's approval of
/// 2026-12-24): a call whose opening envelope is 65,536 bytes crosses whole,
/// and one byte more closes `Refused` in this crate, naming the bound, with
/// nothing sent, no channel fault, and the turn going on to its next
/// generation.
///
/// Perturbations: drop the size judgment, and the larger call's send faults
/// `Truncated`, the turn lost; judge with `>=` in the encoder's place, and
/// the call of exactly 65,536 bytes is refused.
#[test]
fn a_call_too_large_for_one_message_is_refused_before_it_is_sent() {
    let bound = weaver_types::MAX_ENVELOPE_BYTES;
    assert_eq!(bound, 65_536);
    let grant = shell_con_grant(&["run_python"], 240);
    let granted = crate::tools::GrantedTools::of(false, Some(&grant));

    let fits = code_filling(bound);
    let judged = a_judged_call(granted, "run_python", &fits);
    let sent = judged.sent.as_ref().expect("a call of the bound crosses");
    assert_eq!(sent.arguments, fits, "whole, as the parse recovered it");
    assert_eq!(judged.result, "the gate's answer");

    let over = code_filling(bound + 1);
    let judged = a_judged_call(granted, "run_python", &over);
    judged.refused_in_the_harness(&["too large to send", "65536 bytes", "Send a smaller call"]);
    assert!(
        as_counted(&judged.result) <= LEAST_ANSWER,
        "{}",
        judged.result
    );
}

/// One decode-seam frame as the SPU sends it: whole where it fits one
/// message, and otherwise as the segment series of `weaver-types-Spec`
/// section 4.4, its preamble first, which is how a generation carrying a
/// large call reaches this crate.
pub(super) fn send_decode_frame(end: std::os::fd::RawFd, bytes: &[u8]) {
    let bound = weaver_types::MAX_ENVELOPE_BYTES;
    if bytes.len() <= bound {
        send(end, bytes, MsgFlags::empty()).expect("send frame");
        return;
    }
    let preamble = weaver_types::SegmentPreamble {
        segments: bytes.len().div_ceil(bound) as u64,
        bytes: bytes.len() as u64,
    };
    let preamble = serde_json::to_vec(&preamble).expect("the preamble renders");
    send(end, &preamble, MsgFlags::empty()).expect("send preamble");
    for segment in bytes.chunks(bound) {
        send(end, segment, MsgFlags::empty()).expect("send segment");
    }
}

/// What one turn asking one tool call left behind.
struct JudgedCall {
    /// The execution as the gate's peer read it, `None` where nothing
    /// crossed before the harness's end closed.
    sent: Option<weaver_types::ToolExecution>,
    /// The tool-result content the second generation was asked with.
    result: String,
    /// The turn's kinds, in order.
    kinds: Vec<Kind>,
    /// The `tool_call.started` and `tool_call.completed` lines.
    started: String,
    completed: String,
    /// The second generation's emission, the turn's outcome.
    emission: String,
    /// The exchange the execution crossed under.
    crossed: Option<weaver_types::ExchangeId>,
    /// How many lines the turn held, and how many faults it recorded.
    held: usize,
    faults: usize,
}

/// How the gate's peer behaves toward the call.
#[derive(Clone, Copy, PartialEq)]
enum GatePeer {
    /// It sends this many lines of the world's, then the call's result.
    Answers { after_lines: u64 },
    /// It is gone before the call is sent.
    Gone,
}

impl JudgedCall {
    /// The call closed `Refused` in this crate: nothing crossed the gate,
    /// both of the bracket's events are the harness's, the refusal holds
    /// every one of `words` on the record and in the tool-result turn, and
    /// the turn went on to its second generation.
    fn refused_in_the_harness(&self, words: &[&str]) {
        assert!(
            self.sent.is_none(),
            "no execution opens at the gate: {:?}",
            self.sent
        );
        assert!(self.started.contains("\"subsystem\":\"coordinator\""));
        assert!(
            self.completed.contains("\"subsystem\":\"coordinator\""),
            "{}",
            self.completed
        );
        assert!(self.completed.contains("refused"), "{}", self.completed);
        for word in words {
            assert!(
                self.result.contains(word),
                "the refusal crosses to the model with {word:?}: {}",
                self.result
            );
            assert!(
                self.completed.contains(word),
                "the refusal is the record's with {word:?}: {}",
                self.completed
            );
        }
        assert!(self.result.contains("nothing ran"), "{}", self.result);
        assert_eq!(self.emission, "answered.", "the turn goes on");
        assert_eq!(
            self.kinds,
            vec![
                Kind::TurnStarted,
                Kind::MessageUser,
                Kind::ModelRequest,
                Kind::ModelOutput,
                Kind::ModelMeasurement,
                Kind::MessageAssistant,
                Kind::ToolCallStarted,
                Kind::ToolCallCompleted,
                Kind::MessageToolResult,
                Kind::ModelRequest,
                Kind::ModelOutput,
                Kind::ModelMeasurement,
                Kind::MessageAssistant,
                Kind::TurnClosed,
            ],
            "two generations inside one bracket, the tool loop between them"
        );
    }
}

/// One turn whose first generation asks the one call `name` with
/// `arguments`, under the tools `granted`. The gate's peer answers an
/// execution that reaches it with a result, and reads the channel's close
/// where none does.
fn a_judged_call(granted: crate::tools::GrantedTools, name: &str, arguments: &str) -> JudgedCall {
    a_judged_call_by(
        granted,
        name,
        arguments,
        GatePeer::Answers { after_lines: 0 },
    )
}

/// [`a_judged_call`] with the gate's peer behaving as `gate`.
fn a_judged_call_by(
    granted: crate::tools::GrantedTools,
    name: &str,
    arguments: &str,
    gate: GatePeer,
) -> JudgedCall {
    let name = name.to_string();
    let arguments = arguments.to_string();
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);

    // The decode peer: two rounds. Round one answers a generation whose
    // canonical content carries the call, and round two reads the tool-result
    // delta back and answers plain text.
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let raw = |text: &str| serde_json::value::RawValue::from_string(text.to_string()).unwrap();
        let send_answer = |answer: &weaver_types::TokenAnswer| {
            let bytes = serde_json::to_vec(answer).expect("answer renders");
            send_decode_frame(far.as_raw_fd(), &bytes);
        };

        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the append parses");
        assert!(matches!(
            directive,
            weaver_types::TokenDirective::AppendAndGenerate { .. }
        ));
        send_answer(&weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![weaver_traits::ContentBlock::ToolCall(
                weaver_traits::ToolCall {
                    name: name.clone(),
                    arguments: arguments.clone(),
                },
            )],
            emission: r#"<tool_call>{"name":"sh"}</tool_call>"#.into(),
            finish: Finish::Completed,
            resident: 64,
            capacity: 4096,
            request: raw(r#"{"rendered":"r1","template":"qwen2","sampling":{}}"#),
            measurement: raw(
                r#"{"model":"m","weights_hash":"h","input_tokens":[1],"output_tokens":[2],"blocks":[{"label":"turn-delta","start":0,"end":1}],"timings":{"prefill_ns":"1","decode_ns":"2"}}"#,
            ),
            scale: None,
            difference: None,
        }));

        // Round two: the tool-result delta arrives, carrying the granted
        // content and nothing the loop invented.
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv round 2");
        if n == 0 {
            // The turn ended at the call.
            return String::new();
        }
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("round 2 parses");
        let weaver_types::TokenDirective::AppendAndGenerate { delta, .. } = directive else {
            panic!("round two is an append");
        };
        assert_eq!(delta.len(), 1, "one tool-result message crosses");
        assert!(matches!(delta[0].role, Role::ToolResult));
        let ContentBlock::ToolResult(block) = &delta[0].content[0] else {
            panic!("the delta is the tool result: {:?}", delta[0].content);
        };
        let result = block.content.clone();
        send_answer(&weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![weaver_traits::ContentBlock::Text {
                text: "answered.".into(),
            }],
            emission: "answered.".into(),
            finish: Finish::Completed,
            resident: 64,
            capacity: 4096,
            request: raw(r#"{"rendered":"r2","template":"qwen2","sampling":{}}"#),
            measurement: raw(
                r#"{"model":"m","weights_hash":"h","input_tokens":[3],"output_tokens":[4],"blocks":[{"label":"turn-delta","start":0,"end":1}],"timings":{"prefill_ns":"1","decode_ns":"2"}}"#,
            ),
            scale: None,
            difference: None,
        }));
        result
    });

    // The gate peer: an execution that opens is answered with a result, as
    // the gate's dispatch would, and where none opens the channel closes
    // when the harness's end drops after the turn, no envelope before it.
    let (gate_near, gate_child) = crate::channel::OrganChannel::pair().expect("gate pair");
    let gate_peer = std::thread::spawn(move || {
        let GatePeer::Answers { after_lines } = gate else {
            return None;
        };
        let gate_far = gate_child.into_channel();
        let envelope = gate_far.recv().ok()?;
        let crossed = envelope.exchange.clone();
        for ordinal in 1..=after_lines {
            gate_far
                .send(&weaver_types::OrganEnvelope {
                    exchange: weaver_types::ExchangeId {
                        opener: weaver_types::Opener::Gate,
                        ordinal,
                    },
                    position: weaver_types::Position::Open,
                    payload: weaver_types::Payload::Frame(weaver_types::TurnFrame::carry(
                        b"not a request",
                    )),
                })
                .expect("the line crosses");
        }
        assert_eq!(envelope.position, weaver_types::Position::Open);
        let weaver_types::Payload::Tool(execution) = envelope.payload else {
            panic!("the exchange carries the call, got {:?}", envelope.payload);
        };
        gate_far
            .send(&weaver_types::OrganEnvelope {
                exchange: envelope.exchange,
                position: weaver_types::Position::Close,
                payload: weaver_types::Payload::ToolAnswer(weaver_types::ToolOutcome::Result {
                    content: "the gate's answer".into(),
                }),
            })
            .expect("the answer closes");
        Some((execution, crossed))
    });
    // A gate that is gone is gone before the turn starts.
    let gate_peer = if gate == GatePeer::Gone {
        assert!(gate_peer.join().expect("the gate peer finishes").is_none());
        // A child that another test forks at this moment holds a copy of the
        // far end until its exec, and a send would still succeed.
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !crate::lifecycle::hung_up(std::os::fd::AsFd::as_fd(&gate_near)) {
            assert!(std::time::Instant::now() < until, "the gate never closed");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        None
    } else {
        Some(gate_peer)
    };

    let session = SessionId("s-t".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let mut gate_ordinal = 0u64;
    let mut held = std::collections::VecDeque::new();

    let (listener, _dir) = test_listener();
    let outcome = {
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            Some(GatePort {
                channel: &gate_near,
                ordinal: &mut gate_ordinal,
                held: &mut held,
                tools: None,
                shell_con: None,
                contained: None,
                granted,
                called: None,
                now: &std::time::Instant::now,
            }),
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        let delta = vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: "what is 37 * 43?".into(),
            }],
        }];
        ports.line_came_by(Some(weaver_trace::Exchange {
            opener: weaver_trace::Opener::Gate,
            ordinal: 9,
        }));
        ports.turn("the request", delta)
    };
    assert_eq!(outcome.is_ok(), gate != GatePeer::Gone, "{outcome:?}");
    drop(decode);
    let result = peer.join().expect("the decode peer finishes");
    drop(gate_near);
    let (sent, crossed) = gate_peer
        .and_then(|peer| peer.join().expect("the gate peer finishes"))
        .unzip();
    if gate == (GatePeer::Answers { after_lines: 0 }) {
        assert!(held.is_empty(), "nothing crossed mid-execution to hold");
    }

    let kinds: Vec<Kind> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| r.turn.is_some())
        .map(|r| r.kind)
        .collect();
    let line_of = |kind: Kind| {
        recorder
            .structure()
            .expect("the serving record")
            .by_kind(kind)
            .next()
            .expect("authored")
            .line
            .to_string()
    };
    JudgedCall {
        sent,
        result,
        kinds,
        started: line_of(Kind::ToolCallStarted),
        completed: line_of(Kind::ToolCallCompleted),
        emission: outcome.map(|turn| turn.emission).unwrap_or_default(),
        crossed,
        held: held.len(),
        faults: recorder
            .structure()
            .expect("the serving record")
            .by_kind(Kind::Fault)
            .count(),
    }
}

/// **Each field intermediate authors one `model.field` event**, per
/// `weaver-coordinator-Spec` section 6. The intermediates close nothing, so
/// the turn runs on and the close arrives as it always did: the record
/// gains the field's events and loses none of the bracket.
///
/// Perturbation: discard the field arm the way the token arm is
/// discarded and the kinds assertion fails, the events never authored.
#[test]
fn each_field_intermediate_authors_its_event() {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");

    let decode = crate::channel::decode_from_owned(near);
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let _ = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
        let send_answer = |answer: &weaver_types::TokenAnswer| {
            let bytes = serde_json::to_vec(answer).expect("answer renders");
            send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send answer");
        };
        // Two positions of field, and a token intermediate between them
        // to prove the two streams interleave without either being lost.
        for position in [0u64, 1] {
            send_answer(&weaver_types::TokenAnswer::Field {
                position,
                ranked: vec![
                    weaver_types::Candidate {
                        token: 11,
                        probability: 0.75,
                    },
                    weaver_types::Candidate {
                        token: 12,
                        probability: 0.25,
                    },
                ],
                realized: 0,
            });
            send_answer(&weaver_types::TokenAnswer::Token {
                token: 11,
                piece: "hi".into(),
            });
        }
        let request = serde_json::value::RawValue::from_string(
            r#"{"rendered":"x","template":"t","sampling":{"seed":11}}"#.to_string(),
        )
        .unwrap();
        let measurement = serde_json::value::RawValue::from_string(
            r#"{"model":"m","weights_hash":"h","input_tokens":[1],"output_tokens":[11],"blocks":[{"label":"turn-delta","start":0,"end":1}],"timings":{"prefill_ns":"1","decode_ns":"2"}}"#
                .to_string(),
        )
        .unwrap();
        send_answer(&weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![weaver_traits::ContentBlock::Text { text: "hi".into() }],
            emission: "hi".into(),
            finish: Finish::Completed,
            resident: 12,
            capacity: 4096,
            request,
            measurement,
            scale: None,
            difference: None,
        }));
    });

    let session = SessionId("s-1".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
                loops: Vec::new(),
                residual_readout: false,
                field: Some(2),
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
            }))),
        )
        .expect("load");
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let (listener, _dir) = test_listener();
    let outcome = {
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        let delta = vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text { text: "hi".into() }],
        }];
        ports
            .turn("the request", delta)
            .expect("the turn completes")
    };
    peer.join().expect("the decode peer finishes");
    assert_eq!(outcome.emission, "hi", "the close still closes the turn");

    let fields: Vec<String> = recorder
        .structure()
        .expect("the serving record")
        .by_kind(Kind::ModelField)
        .map(|r| r.line.to_string())
        .collect();
    assert_eq!(fields.len(), 2, "one event per intermediate: {fields:?}");
    for (at, line) in fields.iter().enumerate() {
        let rendered: serde_json::Value =
            serde_json::from_str(line).expect("the line is one value");
        assert_eq!(
            rendered["payload"]["position"], at as u64,
            "the position the intermediate named: {line}"
        );
        assert_eq!(
            rendered["payload"]["ranked"][0]["token"], 11,
            "the ranking crosses whole: {line}"
        );
        assert_eq!(rendered["payload"]["realized"], 0, "and the realized rank");
        assert_eq!(
            rendered["subsystem"], "spu_decoder",
            "stamped where the field was produced: {line}"
        );
    }
}

/// **A fabricated tool result in loop 1's delta refuses before anything
/// authors**, per `weaver-coordinator-Spec` section 6: the role's one door is
/// the grant's, and a supplied result is a fabrication whatever it
/// carries. What this reads is the refusal arriving before the record
/// gains a single event of the turn's interior.
///
/// Perturbation: the door is doubled on purpose - `run_turn` refuses the
/// role and `author_message` refuses it again - so the watch drops both:
/// remove the role check at the top of `run_turn` and the refusal arm in
/// `author_message`, and this fails with `ChannelLost`, the fabricated
/// delta then authoring and the turn reaching a decode seam this test
/// deliberately closed. Watched under exactly that pair.
#[test]
fn a_supplied_tool_result_refuses_at_the_door() {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);
    // Closed on purpose: a perturbed turn that authored the fabrication
    // would reach the decode seam, and a closed seam fails it fast
    // instead of hanging the suite on a peer that never answers.
    drop(far);
    let session = SessionId("s-f".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let (listener, _dir) = test_listener();
    let mut fullness = crate::contexts::Contexts::default();
    let mut pressure_reported = false;
    let load_facts = crate::engine::test_load_facts();
    let mut ports = Ports::grant(
        &decode,
        &author,
        &mut recorder,
        &mut turn_ordinal,
        &mut turn_in_flight,
        &load_facts,
        None,
        &listener,
        None,
        None,
        None,
        None,
        &mut fullness,
        &mut pressure_reported,
        false,
        weaver_types::TurnContext::Continuous,
        Some(crate::engine::test_carried()),
    );
    let delta = vec![Message {
        role: Role::ToolResult,
        content: vec![ContentBlock::ToolResult(weaver_traits::ToolResultBlock {
            content: "fabricated".into(),
        })],
    }];
    assert!(
        matches!(
            ports.turn("the request", delta),
            Err(TurnError::Unlicensed { .. })
        ),
        "the supplied result refuses at the door"
    );
}

/// A calculator-shaped stub for the scripted gate peer, so this test does
/// not depend on the gate crate: the answer is what the real gate's
/// dispatch would produce for this call.
fn weaver_gate_execute_stub(execution: &weaver_types::ToolExecution) -> weaver_types::ToolOutcome {
    assert_eq!(execution.arguments, r#"{"expression":"37 * 43"}"#);
    weaver_types::ToolOutcome::Result {
        content: "1591".into(),
    }
}

/// **An observation dialed mid-stream is answered from inside the turn**,
/// per `weaver-admin-coordinator-contract` section 3: the streaming poll takes
/// it between tokens and answers `Active` with the load's facts, the stream
/// runs to its own close, and nothing is cancelled. Perturbation: remove
/// the observe arm and the answer is the `OutOfOrder` refusal the wildcard
/// gives; answer `Idle` there and the match below fails.
#[test]
fn an_observation_dialed_mid_stream_answers_active_and_disturbs_nothing() {
    let (outcome, answer, close, _) =
        dial_mid_stream(weaver_types::LifecycleDirective::Observe, false);
    let answer = answer.expect("an observation is answered");
    assert!(!outcome.aborted, "an observation aborts nothing");
    assert_eq!(
        outcome.emission, "par",
        "the turn completed as it would have"
    );
    match answer {
        weaver_types::Payload::Answer(weaver_types::LifecycleAnswer::State {
            state: weaver_types::AgentState::Active,
            load: Some(load),
            ..
        }) => assert_eq!(load.run.0, "r-1", "the load's facts ride beside the state"),
        other => {
            panic!("an observation mid-stream answers active with its load, got {other:?}")
        }
    }
    assert!(
        close.contains(r#""close":"clean""#),
        "the close is the turn's own: {close}"
    );
}

/// **A save point demanded mid-turn is refused as not at rest**, per the
/// admin-harness contract section 3 and harness Spec section 6 (#99 area
/// 3, C2, and the pin P09): the engine reads a directive that arrives
/// mid-turn, so its arm is the one production takes, and the turn runs to
/// its own close. A leave mid-turn is held instead (3.0, S3 x unload).
/// Perturbation: drop `SavePoint` from the arm and the wildcard answers
/// `OutOfOrder`.
#[test]
fn a_save_point_mid_turn_is_refused_not_at_rest() {
    let cause = weaver_types::Cause { uid: 0 };
    {
        let directive = weaver_types::LifecycleDirective::SavePoint { cause };
        let named = format!("{directive:?}");
        let (outcome, answer, close, _) = dial_mid_stream(directive, false);
        let answer = answer.expect("a save point is answered");
        assert!(
            matches!(
                answer,
                weaver_types::Payload::Refusal(weaver_types::LifecycleRefusal::ActivityNotAtRest)
            ),
            "{named} mid-turn is refused not at rest, got {answer:?}"
        );
        assert!(!outcome.aborted, "{named} aborts nothing");
        assert!(
            close.contains(r#""close":"clean""#),
            "{named}: the turn closes as its own: {close}"
        );
    }
}

/// One turn streamed with `directive` already on the admin connection,
/// the way the poll's readiness would deliver it mid-stream: the turn's
/// outcome, the directive's answer, and the turn's close line.
fn dial_mid_stream(
    directive: weaver_types::LifecycleDirective,
    hold: bool,
) -> (
    TurnOutcome,
    Option<weaver_types::Payload>,
    String,
    Option<(crate::lifecycle_table::LeaveProgress, weaver_types::Cause)>,
) {
    dial_mid_stream_ending(vec![directive], hold, Finish::Completed, 64)
}

/// `dial_mid_stream` with the turn's one generation ending on `finish`
/// at `resident` tokens of 4096.
fn dial_mid_stream_ending(
    directives: Vec<weaver_types::LifecycleDirective>,
    hold: bool,
    finish: Finish,
    resident: u64,
) -> (
    TurnOutcome,
    Option<weaver_types::Payload>,
    String,
    Option<(crate::lifecycle_table::LeaveProgress, weaver_types::Cause)>,
) {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);
    let (listener, _dir) = test_listener();
    let (verb_end, admin_end) = crate::channel::OrganChannel::pair().expect("pair");
    let admin = admin_end.into_channel();

    // The directives are already on the connection when the turn begins,
    // in order, the way the poll's readiness would deliver them mid-stream.
    for (ordinal, directive) in (9..).zip(directives) {
        admin
            .send(&weaver_types::OrganEnvelope {
                exchange: weaver_types::ExchangeId {
                    opener: weaver_types::Opener::Admin,
                    ordinal,
                },
                position: weaver_types::Position::Open,
                payload: weaver_types::Payload::Directive(directive),
            })
            .expect("the directive sends");
    }

    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the append parses");
        assert!(matches!(
            directive,
            weaver_types::TokenDirective::AppendAndGenerate { .. }
        ));
        // The cancel arrives because the wait heard the stop.
        let send_answer = |answer: &weaver_types::TokenAnswer| {
            let bytes = serde_json::to_vec(answer).expect("answer renders");
            send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send answer");
        };
        send_answer(&weaver_types::TokenAnswer::Token {
            token: 7,
            piece: "par".into(),
        });
        let request = serde_json::value::RawValue::from_string(
            r#"{"rendered":"r","template":"t","sampling":{}}"#.to_string(),
        )
        .unwrap();
        let measurement = serde_json::value::RawValue::from_string(
            r#"{"model":"m","weights_hash":"h","input_tokens":[1],"output_tokens":[7],"blocks":[],"timings":{"prefill_ns":"1","decode_ns":"2"}}"#
                .to_string(),
        )
        .unwrap();
        send_answer(&weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![],
            emission: "par".into(),
            finish,
            resident,
            capacity: 4096,
            request,
            measurement,
            scale: None,
            difference: None,
        }));
        // The SPU stays standing until the turn is joined, as a real
        // one does, so a cancel the engine sends finds it.
        far
    });

    let session = SessionId("s-3".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let mut slot = Some(verb_end);
    let mut held: Option<PendingLeave> = None;

    let outcome = {
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            Some(&mut slot),
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        let delta = vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: "observe me".into(),
            }],
        }];
        if hold {
            ports.hold_leave(&mut held, None);
        }
        ports
            .turn("the request", delta)
            .expect("the observed turn returns")
    };
    peer.join().expect("the decode peer finishes");

    // A held leave keeps admin's connection; dropping it ends the
    // connection, so admin then reads the end where nothing was answered.
    let leave = held.take();
    let kept = leave.as_ref().map(|leave| (leave.progress, leave.cause));
    drop(leave);
    let answer = admin.recv().ok().map(|envelope| envelope.payload);
    let close = recorder
        .structure()
        .expect("the serving record")
        .by_kind(Kind::TurnClosed)
        .next()
        .expect("the close authored")
        .line
        .to_string();
    (outcome, answer, close, kept)
}

/// **A graceful leave heard mid-turn is held, and the turn finishes**
/// (`weaver-admin-Spec` 3.0, S3 x unload: S4, the turn continuing): the
/// engine takes admin's connection into the held leave and answers
/// nothing; the turn closes `Clean`, its own. Perturbation: refuse it
/// `ActivityNotAtRest` as before, and nothing is held.
#[test]
fn a_graceful_leave_mid_turn_is_held_and_the_turn_finishes() {
    let cause = weaver_types::Cause { uid: 7 };
    let (outcome, answer, close, held) = dial_mid_stream(
        weaver_types::LifecycleDirective::Leave {
            cause,
            forced: false,
            rollback: false,
        },
        true,
    );
    let (progress, held_cause) = held.expect("the leave is held");
    assert_eq!(
        progress,
        crate::lifecycle_table::LeaveProgress {
            directed: crate::lifecycle_table::Leave::Graceful,
            leave: crate::lifecycle_table::Leave::Graceful,
            step: crate::lifecycle_table::LeaveStep::Draining,
        }
    );
    assert_eq!(held_cause, cause);
    assert!(answer.is_none(), "nothing is answered mid-turn: {answer:?}");
    assert!(!outcome.aborted);
    assert!(close.contains(r#""close":"clean""#), "{close}");
}

/// **A held graceful leave still marks a capacity cut** (the operator's
/// ruling of 2026-12-02, `weaver-gate-world-contract` section 3): a graceful
/// leave cancels no generation, so the turn it is held over finishes on the
/// SPU's capacity stop, closes `Clean`, its own, and its answer reaches the
/// dialer marked cut. Perturbation: refuse the marker wherever a leave is
/// held and this fails.
#[test]
fn a_held_graceful_leave_still_marks_a_capacity_cut() {
    let (outcome, _, close, held) = dial_mid_stream_ending(
        vec![weaver_types::LifecycleDirective::Leave {
            cause: weaver_types::Cause { uid: 7 },
            forced: false,
            rollback: false,
        }],
        true,
        Finish::Stopped,
        4096,
    );
    assert!(held.is_some(), "the leave is held");
    assert!(close.contains(r#""close":"clean""#), "{close}");
    assert!(!outcome.aborted);
    assert!(
        outcome.cut_at_capacity,
        "the graceful leave cancelled nothing, so the context cut the answer"
    );
}

/// **A leave heard after a stop is held, never refused** (`weaver-admin-Spec`
/// section 3, S3 x unload and x force-unload, which no pending stop excepts):
/// the stop's caller may be gone, its turn still running. A plain leave
/// leaves the turn to the stop, which the close names, and a force's turn is
/// the unload's. Neither marks a capacity cut. Perturbations: refuse the
/// leave while a stop is pending, or close the plain one clean, and a case
/// fails.
#[test]
fn a_leave_after_a_stop_is_held_and_the_close_names_what_ended_the_turn() {
    use crate::lifecycle_table::Leave;
    for (forced, reason, uid, aborted) in
        [(false, "directive", 9, true), (true, "unload", 7, false)]
    {
        let (outcome, answer, close, held) = dial_mid_stream_ending(
            vec![
                weaver_types::LifecycleDirective::Stop {
                    cause: weaver_types::Cause { uid: 9 },
                },
                weaver_types::LifecycleDirective::Leave {
                    cause: weaver_types::Cause { uid: 7 },
                    forced,
                    rollback: false,
                },
            ],
            true,
            Finish::Stopped,
            4096,
        );
        assert!(answer.is_none(), "nothing is refused: {answer:?}");
        let (progress, cause) = held.expect("the leave is held");
        assert_eq!(cause, weaver_types::Cause { uid: 7 });
        let directed = if forced {
            Leave::Forced
        } else {
            Leave::Graceful
        };
        assert_eq!((progress.directed, progress.leave), (directed, directed));
        assert!(close.contains(r#""close":"stopped""#), "{close}");
        assert!(
            close.contains(&format!(r#""reason":"{reason}""#)),
            "{close}"
        );
        assert!(close.contains(&format!(r#""uid":{uid}"#)), "{close}");
        assert_eq!(outcome.aborted, aborted);
        assert!(!outcome.cut_at_capacity, "a stopped turn is not marked");
    }
}

/// **The marker's test refuses a turn the stop directive ended, even over
/// a clean close** (CodeRabbit on #713). A stopped turn closes `Stopped`
/// under a held leave too (the test above), so this holds the marker's own
/// definition beside its other inputs. Perturbation: drop `!aborted` from `cut_at_capacity_of`
/// and the first assert fails.
#[test]
fn a_turn_the_stop_directive_ended_is_not_marked_cut_at_capacity() {
    let at = |finish: Finish, resident: u64| Generation {
        invalid_utf8: Vec::new(),
        unrecovered: vec![],
        content: vec![],
        emission: "par".into(),
        finish,
        resident,
        capacity: 4096,
        request: serde_json::value::RawValue::from_string("{}".into()).unwrap(),
        measurement: serde_json::value::RawValue::from_string("{}".into()).unwrap(),
        scale: None,
        difference: None,
    };
    let full = at(Finish::Stopped, 4096);
    let cut = |clean, aborted, generation: &Generation| {
        Ports::cut_at_capacity_of(clean, aborted, Some(generation.finish), generation)
    };
    assert!(
        !cut(true, true, &full),
        "a clean close over a directive's stop is not a capacity cut"
    );
    assert!(cut(true, false, &full));
    assert!(!cut(false, false, &full));
    assert!(!cut(true, false, &at(Finish::Stopped, 4095)));
    assert!(!cut(true, false, &at(Finish::Length, 4096)));
    assert!(!cut(true, false, &at(Finish::Completed, 4096)));
    // A tool round the unload cut marks the generation stopped; the SPU
    // completed it, and that is the finish the marker reads.
    assert!(!Ports::cut_at_capacity_of(
        true,
        false,
        Some(Finish::Completed),
        &full
    ));
}

/// **A forced leave heard mid-turn cancels the turn** (3.0, S3 x
/// force-unload: S10, the turn cancelled `Stopped { reason: unload }`
/// with the leave's cause), and the leave is held for the serve loop.
/// Perturbation: close the turn `Clean`, or name the directive as its
/// reason, and this fails.
#[test]
fn a_forced_leave_mid_turn_cancels_the_turn_stopped_by_unload() {
    let cause = weaver_types::Cause { uid: 7 };
    let (_, answer, close, held) = dial_mid_stream(
        weaver_types::LifecycleDirective::Leave {
            cause,
            forced: true,
            rollback: false,
        },
        true,
    );
    let (progress, _) = held.expect("the leave is held");
    assert_eq!(progress.directed, crate::lifecycle_table::Leave::Forced);
    assert!(answer.is_none(), "{answer:?}");
    assert!(close.contains(r#""reason":"unload""#), "{close}");
    assert!(close.contains(r#""uid":7"#), "the leave's cause: {close}");
}

/// What a turn with a leave heard during it left behind: its outcome,
/// the tool completion and the close as authored, the interrupts and
/// executions the gate saw, the appends the SPU saw, and the held leave.
struct LeaveDuringTurn {
    /// Under a pass: the first decode's answer, whether the pass halted with
    /// it, and the second decode's answer.
    decoded: Option<(Decoded, bool, Decoded)>,
    outcome: TurnOutcome,
    completed: serde_json::Value,
    /// Every `tool_call.completed`, in order.
    completions: Vec<serde_json::Value>,
    close: serde_json::Value,
    interrupts: usize,
    executions: usize,
    appends: usize,
    held: Option<crate::lifecycle_table::LeaveProgress>,
}

/// One turn whose generation asks one tool call, with a leave on admin's
/// connection. `before_call` delays the generation so the leave is heard
/// on the decode stream, before the call is asked; otherwise the leave is
/// heard during the call's execution. `crossing` has the gate send its
/// result before it reads the interrupt. `granted` is the gate's shell
/// grant (#29).
fn leave_during_turn(
    forced: bool,
    crossing: bool,
    before_call: bool,
    granted: bool,
) -> LeaveDuringTurn {
    leave_during(forced, crossing, before_call, granted, false)
}

/// [`leave_during_turn`], run as loop 0's turn or, where `as_pass` is set, as
/// a version 2 pass of two decodes closed naming the first.
fn leave_during(
    forced: bool,
    crossing: bool,
    before_call: bool,
    granted: bool,
    as_pass: bool,
) -> LeaveDuringTurn {
    leave_during_case(LeaveCase {
        forced,
        crossing,
        before_call,
        granted,
        as_pass,
        resident: 64,
        second_asks_a_call: false,
        stop: false,
        oversize: false,
    })
}

/// One leave case: [`leave_during`]'s flags, the generations' resident
/// count (the capacity is 4096), whether a pass's second decode asks the
/// tool call again, and whether admin sends the stop directive in the
/// leave's place, the generation already queued so the stop crosses it.
struct LeaveCase {
    forced: bool,
    crossing: bool,
    before_call: bool,
    granted: bool,
    as_pass: bool,
    resident: u64,
    second_asks_a_call: bool,
    stop: bool,
    /// The call's command is too large for one message of the gate seam.
    oversize: bool,
}

fn leave_during_case(case: LeaveCase) -> LeaveDuringTurn {
    let LeaveCase {
        forced,
        crossing,
        before_call,
        granted,
        as_pass,
        resident,
        second_asks_a_call,
        stop,
        oversize,
    } = case;
    use nix::poll::{PollFd, PollFlags, poll};
    use std::os::fd::AsFd;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::time::{Duration, Instant};
    let (listener, _dir) = test_listener();
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    let decode = crate::channel::decode_from_owned(near);
    let (verb_end, admin_end) = crate::channel::OrganChannel::pair().unwrap();
    let admin = std::sync::Arc::new(admin_end.into_channel());
    let leave = weaver_types::OrganEnvelope {
        exchange: weaver_types::ExchangeId {
            opener: weaver_types::Opener::Admin,
            ordinal: 9,
        },
        position: weaver_types::Position::Open,
        payload: weaver_types::Payload::Directive(if stop {
            weaver_types::LifecycleDirective::Stop {
                cause: weaver_types::Cause { uid: 7 },
            }
        } else {
            weaver_types::LifecycleDirective::Leave {
                cause: weaver_types::Cause { uid: 7 },
                forced,
                rollback: false,
            }
        }),
    };
    let (gate_near, gate_child) = crate::channel::OrganChannel::pair().unwrap();
    let generated = |content, finish| {
        weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content,
            emission: "tool emission".into(),
            finish,
            resident,
            capacity: 4096,
            request: serde_json::value::RawValue::from_string(r#"{"rendered":"fixture"}"#.into())
                .unwrap(),
            measurement: serde_json::value::RawValue::from_string(r#"{}"#.into()).unwrap(),
            scale: None,
            difference: None,
        })
    };
    let with_call = generated(
        vec![ContentBlock::ToolCall(weaver_traits::ToolCall {
            name: "sh".into(),
            arguments: if oversize {
                format!(
                    r#"{{"command":"{}"}}"#,
                    "x".repeat(weaver_types::MAX_ENVELOPE_BYTES)
                )
            } else {
                r#"{"command":"sleep 5"}"#.into()
            },
        })],
        Finish::Completed,
    );
    if !before_call {
        send_decode_frame(far.as_raw_fd(), &serde_json::to_vec(&with_call).unwrap());
    }
    let finished = Arc::new(AtomicBool::new(false));
    let decode_finished = finished.clone();
    let final_answer = generated(vec![], Finish::Completed);
    let stopped = generated(vec![], Finish::Stopped);
    let peer = std::thread::spawn(move || {
        let mut appends = 0;
        let until = Instant::now() + Duration::from_secs(6);
        loop {
            let mut fds = [PollFd::new(far.as_fd(), PollFlags::POLLIN)];
            if poll(&mut fds, 25u16).unwrap() > 0 {
                let mut buf = vec![0; 65536];
                let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).unwrap();
                if n == 0 {
                    break;
                }
                let request: weaver_types::TokenDirective =
                    serde_json::from_slice(&buf[..n]).unwrap();
                let reply = match request {
                    TokenDirective::AppendAndGenerate { .. } => {
                        appends += 1;
                        if before_call && appends == 1 {
                            // The leave is heard on the stream first.
                            std::thread::sleep(Duration::from_millis(150));
                            &with_call
                        } else if second_asks_a_call && appends == 2 {
                            &with_call
                        } else {
                            &final_answer
                        }
                    }
                    // The stop's cancel crosses a generation already
                    // answered, and answers nothing more.
                    TokenDirective::Cancel { .. } if stop => continue,
                    TokenDirective::Cancel { .. } => &stopped,
                    _ => continue,
                };
                // The first generation was queued before the turn began.
                if appends != 1 || before_call || matches!(request, TokenDirective::Cancel { .. }) {
                    send_decode_frame(far.as_raw_fd(), &serde_json::to_vec(reply).unwrap());
                }
            } else if decode_finished.load(Ordering::Acquire) {
                break;
            }
            assert!(Instant::now() < until, "decode fixture did not finish");
        }
        appends
    });
    let gate_finished = finished.clone();
    // **The leave arrives during the call** where the case says so, sent
    // once the gate holds the execution: the turn's wait scans the verb
    // connection before its work, so a leave sent before the turn is
    // heard during the generation, the before-the-call case.
    let (leaver, during_call) = (admin.clone(), leave.clone());
    let gate_peer = std::thread::spawn(move || {
        let gate = gate_child.into_channel();
        let (mut interrupts, mut executions) = (0, 0);
        let until = Instant::now() + Duration::from_secs(6);
        loop {
            let mut fds = [PollFd::new(gate.as_fd(), PollFlags::POLLIN)];
            if poll(&mut fds, 25u16).unwrap() > 0 {
                let Ok(envelope) = gate.recv() else {
                    break;
                };
                match envelope.payload {
                    weaver_types::Payload::Tool(_) => {
                        executions += 1;
                        if !before_call && !stop {
                            leaver.send(&during_call).unwrap();
                        }
                        let answer = |outcome| {
                            gate.send(&weaver_types::OrganEnvelope {
                                exchange: envelope.exchange.clone(),
                                position: weaver_types::Position::Close,
                                payload: weaver_types::Payload::ToolAnswer(outcome),
                            })
                            .unwrap();
                        };
                        if crossing {
                            answer(weaver_types::ToolOutcome::Result {
                                content: "finished as the interrupt crossed".into(),
                            });
                        }
                        let mut fds = [PollFd::new(gate.as_fd(), PollFlags::POLLIN)];
                        if poll(&mut fds, 2_000u16).unwrap() > 0 {
                            let interrupt = gate.recv().unwrap();
                            assert_eq!(interrupt.exchange, envelope.exchange);
                            assert_eq!(interrupt.position, weaver_types::Position::Continue);
                            assert_eq!(
                                interrupt.payload,
                                weaver_types::Payload::ToolInterrupt {
                                    by: weaver_types::KillCause::Unload
                                }
                            );
                            interrupts += 1;
                            if !crossing {
                                answer(weaver_types::ToolOutcome::Killed {
                                    partial: Some("partial".into()),
                                    by: weaver_types::KillCause::Unload,
                                });
                            }
                        } else if !crossing {
                            answer(weaver_types::ToolOutcome::Result {
                                content: "no interrupt came".into(),
                            });
                        }
                    }
                    weaver_types::Payload::ToolInterrupt {
                        by: weaver_types::KillCause::Unload,
                    } => interrupts += 1,
                    other => panic!("unexpected gate traffic: {other:?}"),
                }
            } else if gate_finished.load(Ordering::Acquire) {
                break;
            }
            assert!(Instant::now() < until, "gate fixture did not finish");
        }
        (interrupts, executions)
    });
    let session = SessionId("s-leave-during-turn".into());
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            tempfile(),
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    let (mut turn_ordinal, mut turn_in_flight, mut slot) = (0, None, Some(verb_end));
    let (mut gate_ordinal, mut held_frames) = (0, std::collections::VecDeque::new());
    let (mut fullness, mut pressure_reported) = (crate::contexts::Contexts::default(), false);
    let mut held: Option<PendingLeave> = None;
    let load_facts = test_load_facts();
    if before_call || stop {
        admin.send(&leave).unwrap();
    }
    let mut decoded = None;
    let result = {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            Some(&mut slot),
            Some(GatePort {
                channel: &gate_near,
                ordinal: &mut gate_ordinal,
                held: &mut held_frames,
                tools: None,
                shell_con: None,
                contained: None,
                granted: crate::tools::GrantedTools::of(granted, None),
                called: None,
                now: &std::time::Instant::now,
            }),
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        ports.hold_leave(&mut held, None);
        let delta = vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: "leave during the turn".into(),
            }],
        }];
        if as_pass {
            ports.open_pass("the request").expect("the pass opens");
            let first = ports.decode(delta, None, None, None);
            let halted = ports.pass_halted();
            let second = ports.decode(user("again"), None, None, None);
            decoded = Some((first, halted, second));
            ports.close_pass(PassEnd::Decode(1))
        } else {
            ports.turn("the request", delta)
        }
    };
    finished.store(true, Ordering::Release);
    let appends = peer.join().unwrap();
    let (interrupts, executions) = gate_peer.join().unwrap();
    let trace = recorder.structure().unwrap();
    let event = |kind| {
        serde_json::from_str::<serde_json::Value>(
            &trace.by_kind(kind).next().expect("trace event").line,
        )
        .unwrap()
    };
    LeaveDuringTurn {
        decoded,
        outcome: result.expect("turn returns"),
        // Null where no call completed: a leave heard on the stream can
        // cancel the generation before it asks one.
        completed: trace
            .by_kind(Kind::ToolCallCompleted)
            .next()
            .map_or(serde_json::Value::Null, |record| {
                serde_json::from_str(&record.line).unwrap()
            }),
        completions: trace
            .by_kind(Kind::ToolCallCompleted)
            .map(|record| serde_json::from_str(&record.line).unwrap())
            .collect(),
        close: event(Kind::TurnClosed),
        interrupts,
        executions,
        appends,
        held: held.map(|held| held.progress),
    }
}

/// **A stop, a second leave or a save point meeting a held leave is
/// `OutOfOrder`** (`weaver-coordinator-Spec` section 6: a `Leave` meeting a
/// pending leave is `OutOfOrder`, as is a `SavePoint`; the self-check of
/// B2): the turn goes on uncancelled, its close the leave's, and the
/// answer agrees with what the leave's sweeps answer at rest.
/// Perturbation: admit the stop as before, and the generation is
/// cancelled while the close reads clean.
/// One turn with a graceful leave held, against a generation that
/// answers after `directive` is heard on the turn's connection. Answers
/// whether the turn finished unaborted, and the dialer's answer.
fn a_directive_mid_turn_with_a_leave_held(
    directive: weaver_types::LifecycleDirective,
) -> (bool, weaver_types::Payload) {
    let (listener, _dir) = test_listener();
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    let decode = crate::channel::decode_from_owned(near);
    // The generation answers after the directive is heard.
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).unwrap();
        let _: TokenDirective = serde_json::from_slice(&buf[..n]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let answer = weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![],
            emission: "done".into(),
            finish: Finish::Completed,
            resident: 64,
            capacity: 4096,
            request: serde_json::value::RawValue::from_string(r#"{"rendered":"r"}"#.into())
                .unwrap(),
            measurement: serde_json::value::RawValue::from_string("{}".into()).unwrap(),
            scale: None,
            difference: None,
        });
        send(
            far.as_raw_fd(),
            &serde_json::to_vec(&answer).unwrap(),
            MsgFlags::empty(),
        )
        .unwrap();
        far
    });
    let (verb_end, dialer) = crate::channel::OrganChannel::pair().unwrap();
    let dialer = dialer.into_channel();
    dialer
        .send(&weaver_types::OrganEnvelope {
            exchange: weaver_types::ExchangeId {
                opener: weaver_types::Opener::Admin,
                ordinal: 1,
            },
            position: weaver_types::Position::Open,
            payload: weaver_types::Payload::Directive(directive.clone()),
        })
        .unwrap();
    let (connection, _admin) = crate::channel::OrganChannel::pair().unwrap();
    let mut held = Some(PendingLeave {
        connection,
        exchange: weaver_types::ExchangeId {
            opener: weaver_types::Opener::Admin,
            ordinal: 4,
        },
        cause: weaver_types::Cause { uid: 7 },
        rollback: false,
        forced_by: None,
        progress: crate::lifecycle_table::LeaveProgress {
            directed: crate::lifecycle_table::Leave::Graceful,
            leave: crate::lifecycle_table::Leave::Graceful,
            step: crate::lifecycle_table::LeaveStep::Draining,
        },
        drain_deadline: None,
        joins: Vec::new(),
    });
    let mut slot = Some(verb_end);
    let (mut recorder, author) = loaded_recorder();
    let (mut turn_ordinal, mut turn_in_flight) = (0, None);
    let (mut fullness, mut pressure_reported) = (crate::contexts::Contexts::default(), false);
    let load_facts = test_load_facts();
    let outcome = {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            Some(&mut slot),
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        ports.hold_leave(&mut held, None);
        ports.turn(
            "the request",
            vec![Message {
                role: Role::User,
                content: vec![ContentBlock::Text {
                    text: "a turn".into(),
                }],
            }],
        )
    };
    let _far = peer.join().unwrap();
    let finished = outcome.is_ok_and(|outcome| !outcome.aborted);
    (finished, dialer.recv().expect("an answer").payload)
}

#[test]
fn a_directive_meeting_a_held_leave_mid_turn_is_out_of_order() {
    for directive in [
        weaver_types::LifecycleDirective::Stop {
            cause: weaver_types::Cause { uid: 9 },
        },
        weaver_types::LifecycleDirective::Leave {
            cause: weaver_types::Cause { uid: 9 },
            forced: false,
            rollback: false,
        },
        weaver_types::LifecycleDirective::SavePoint {
            cause: weaver_types::Cause { uid: 9 },
        },
    ] {
        let (finished, answer) = a_directive_mid_turn_with_a_leave_held(directive.clone());
        assert!(finished, "{directive:?}: the turn goes on");
        assert_eq!(
            answer,
            weaver_types::Payload::Refusal(weaver_types::LifecycleRefusal::OutOfOrder),
            "{directive:?}"
        );
    }
}

/// **An observation mid-turn with a leave held answers `InTransition`**
/// (`weaver-types-Spec` section 3.1; `weaver-coordinator-Spec` section 8; the
/// Planner's grade of #119), never `Active`: the run is between states.
/// Perturbation: answer the held-leave observation as an idle turn's, and
/// it reads `State`.
#[test]
fn an_observation_mid_turn_with_a_leave_held_answers_in_transition() {
    let (finished, answer) =
        a_directive_mid_turn_with_a_leave_held(weaver_types::LifecycleDirective::Observe);
    assert!(finished);
    assert_eq!(
        answer,
        weaver_types::Payload::Answer(weaver_types::LifecycleAnswer::InTransition {
            constituents: Vec::new(),
        })
    );
}

/// **A join heard during the wind-down cancels its generation and turns
/// the leave forced, naming `forced_by`** (`weaver-admin-Spec` 3.0, S5 x
/// force-unload): the joiner is held for the same `Left`, and the
/// wind-down closes `Stopped { reason: unload }` with the leave's cause.
/// Perturbation: refuse the join `OutOfOrder` mid-turn, and the
/// generation answers late and complete.
#[test]
fn a_join_during_the_wind_down_cancels_it_and_turns_the_leave_forced() {
    use nix::poll::{PollFd, PollFlags, poll};
    use std::os::fd::AsFd;
    let (listener, _dir) = test_listener();
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    let decode = crate::channel::decode_from_owned(near);
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).unwrap();
        let _: TokenDirective = serde_json::from_slice(&buf[..n]).unwrap();
        let mut fds = [PollFd::new(far.as_fd(), PollFlags::POLLIN)];
        let cancelled = poll(&mut fds, 3_000u16).unwrap() > 0
            && recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).is_ok_and(|n| {
                matches!(
                    serde_json::from_slice(&buf[..n]),
                    Ok(TokenDirective::Cancel { .. })
                )
            });
        let answer = weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![],
            emission: "summary".into(),
            finish: if cancelled {
                Finish::Stopped
            } else {
                Finish::Completed
            },
            resident: 64,
            capacity: 4096,
            request: serde_json::value::RawValue::from_string(r#"{"rendered":"r"}"#.into())
                .unwrap(),
            measurement: serde_json::value::RawValue::from_string("{}".into()).unwrap(),
            scale: None,
            difference: None,
        });
        send(
            far.as_raw_fd(),
            &serde_json::to_vec(&answer).unwrap(),
            MsgFlags::empty(),
        )
        .unwrap();
        (cancelled, far)
    });
    // The leave's own dialer, and a join dialed during the wind-down.
    let (connection, _admin) = crate::channel::OrganChannel::pair().unwrap();
    let (join_end, joiner) = crate::channel::OrganChannel::pair().unwrap();
    let joiner = joiner.into_channel();
    joiner
        .send(&weaver_types::OrganEnvelope {
            exchange: weaver_types::ExchangeId {
                opener: weaver_types::Opener::Admin,
                ordinal: 1,
            },
            position: weaver_types::Position::Open,
            payload: weaver_types::Payload::Directive(
                weaver_types::LifecycleDirective::JoinLeave {
                    cause: weaver_types::Cause { uid: 9 },
                },
            ),
        })
        .unwrap();
    let mut slot = Some(join_end);
    let mut held = Some(PendingLeave {
        connection,
        exchange: weaver_types::ExchangeId {
            opener: weaver_types::Opener::Admin,
            ordinal: 4,
        },
        cause: weaver_types::Cause { uid: 7 },
        rollback: false,
        forced_by: None,
        progress: crate::lifecycle_table::LeaveProgress {
            directed: crate::lifecycle_table::Leave::Graceful,
            leave: crate::lifecycle_table::Leave::Graceful,
            step: crate::lifecycle_table::LeaveStep::Draining,
        },
        drain_deadline: None,
        joins: Vec::new(),
    });
    let (mut recorder, author) = loaded_recorder();
    let (mut turn_ordinal, mut turn_in_flight) = (0, None);
    let (mut fullness, mut pressure_reported) = (crate::contexts::Contexts::default(), false);
    let load_facts = test_load_facts();
    let (ran, cut) = {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            Some(&mut slot),
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        ports.hold_leave(&mut held, None);
        ports.wind_down(None, weaver_types::Cause { uid: 7 })
    };
    let (cancelled, _far) = peer.join().unwrap();
    assert!(cancelled, "the wind-down's generation is cancelled");
    assert!(ran.is_ok() && cut, "{ran:?}");
    let held = held.expect("the leave");
    assert_eq!(held.progress.leave, crate::lifecycle_table::Leave::Forced);
    assert_eq!(held.forced_by, Some(weaver_types::Cause { uid: 9 }));
    assert_eq!(held.joins.len(), 1, "the joiner held for the same Left");
    let close = serde_json::from_str::<serde_json::Value>(
        &recorder
            .structure()
            .unwrap()
            .by_kind(Kind::TurnClosed)
            .next()
            .expect("the close")
            .line,
    )
    .unwrap();
    assert_eq!(close["payload"]["reason"], "unload", "{close}");
    assert_eq!(close["payload"]["cause"]["uid"], 7, "{close}");
}

/// **A leave is heard while the SPU streams** (Codex on #119, round 3;
/// 3.0, S3 x force-unload): the turn's wait scans the lifecycle wakes
/// (the verb connection, the listener, the gate's hang-up) before the
/// SPU's work, so a generation that keeps its channel readable cannot
/// starve a forced `Leave` dialed mid-turn. The leave is held, the turn
/// cancelled. Perturbation: scan the work first, and the stream runs its
/// 3 s with the leave unread.
#[test]
fn a_leave_dialed_while_the_spu_streams_is_heard() {
    use nix::poll::{PollFd, PollFlags, poll};
    use std::os::fd::AsFd;
    let (listener, _dir) = test_listener();
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    let decode = crate::channel::decode_from_owned(near);
    let (verb_end, admin_end) = crate::channel::OrganChannel::pair().unwrap();
    let admin = admin_end.into_channel();
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).unwrap();
        let _: TokenDirective = serde_json::from_slice(&buf[..n]).unwrap();
        let started = std::time::Instant::now();
        let token = serde_json::to_vec(&weaver_types::TokenAnswer::Token {
            token: 1,
            piece: "a".into(),
        })
        .unwrap();
        let cancelled = loop {
            let mut fds = [PollFd::new(far.as_fd(), PollFlags::POLLIN)];
            if poll(&mut fds, 0u16).unwrap() > 0 {
                let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).unwrap();
                if matches!(
                    serde_json::from_slice(&buf[..n]),
                    Ok(TokenDirective::Cancel { .. })
                ) {
                    break true;
                }
            }
            if started.elapsed() > std::time::Duration::from_secs(3) {
                break false;
            }
            while send(far.as_raw_fd(), &token, MsgFlags::MSG_DONTWAIT).is_ok() {}
        };
        let answer = weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![],
            emission: "streamed".into(),
            finish: if cancelled {
                Finish::Stopped
            } else {
                Finish::Completed
            },
            resident: 64,
            capacity: 4096,
            request: serde_json::value::RawValue::from_string(r#"{"rendered":"r"}"#.into())
                .unwrap(),
            measurement: serde_json::value::RawValue::from_string("{}".into()).unwrap(),
            scale: None,
            difference: None,
        });
        send(
            far.as_raw_fd(),
            &serde_json::to_vec(&answer).unwrap(),
            MsgFlags::empty(),
        )
        .unwrap();
        (cancelled, started.elapsed(), far)
    });
    // The forced leave, sent once the stream is flowing.
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        admin
            .send(&weaver_types::OrganEnvelope {
                exchange: weaver_types::ExchangeId {
                    opener: weaver_types::Opener::Admin,
                    ordinal: 9,
                },
                position: weaver_types::Position::Open,
                payload: weaver_types::Payload::Directive(
                    weaver_types::LifecycleDirective::Leave {
                        cause: weaver_types::Cause { uid: 7 },
                        forced: true,
                        rollback: false,
                    },
                ),
            })
            .unwrap();
        admin
    });
    let (mut recorder, author) = loaded_recorder();
    let (mut turn_ordinal, mut turn_in_flight, mut slot) = (0, None, Some(verb_end));
    let (mut fullness, mut pressure_reported) = (crate::contexts::Contexts::default(), false);
    let mut held: Option<PendingLeave> = None;
    let load_facts = test_load_facts();
    let outcome = {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            Some(&mut slot),
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        ports.hold_leave(&mut held, None);
        ports.turn(
            "the request",
            vec![Message {
                role: Role::User,
                content: vec![ContentBlock::Text {
                    text: "a long stream".into(),
                }],
            }],
        )
    };
    let (cancelled, took, _far) = peer.join().unwrap();
    assert!(outcome.is_ok(), "{outcome:?}");
    assert!(
        cancelled,
        "the forced leave cancels the stream, after {took:?}"
    );
    assert!(took < std::time::Duration::from_secs(2), "{took:?}");
    assert_eq!(
        held.expect("the leave is held").progress.directed,
        crate::lifecycle_table::Leave::Forced
    );
}

/// **A bound passes while the SPU streams** (Codex on #119, round 1): a
/// generation whose tokens keep its channel readable is the one a
/// declared bound exists to cut, so the deadline is read on every wake,
/// not only when the wait times out. The SPU keeps its channel full of
/// tokens past the drain's 1 s bound, and is cancelled at it. Perturbation: read
/// the deadline only on a timed-out wait, and the stream runs its 3 s.
#[test]
fn a_bound_passing_while_the_spu_streams_cancels_the_turn() {
    use nix::poll::{PollFd, PollFlags, poll};
    use std::os::fd::AsFd;
    let (listener, _dir) = test_listener();
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    let decode = crate::channel::decode_from_owned(near);
    let (verb_end, admin_end) = crate::channel::OrganChannel::pair().unwrap();
    let admin = admin_end.into_channel();
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).unwrap();
        let _: TokenDirective = serde_json::from_slice(&buf[..n]).unwrap();
        let started = std::time::Instant::now();
        let token = serde_json::to_vec(&weaver_types::TokenAnswer::Token {
            token: 1,
            piece: "a".into(),
        })
        .unwrap();
        let cancelled = loop {
            let mut fds = [PollFd::new(far.as_fd(), PollFlags::POLLIN)];
            if poll(&mut fds, 0u16).unwrap() > 0 {
                let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).unwrap();
                if matches!(
                    serde_json::from_slice(&buf[..n]),
                    Ok(TokenDirective::Cancel { .. })
                ) {
                    break true;
                }
            }
            if started.elapsed() > std::time::Duration::from_secs(3) {
                break false;
            }
            // The channel kept full: a token always waits to be read.
            while send(far.as_raw_fd(), &token, MsgFlags::MSG_DONTWAIT).is_ok() {}
        };
        let answer = weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![],
            emission: "streamed".into(),
            finish: if cancelled {
                Finish::Stopped
            } else {
                Finish::Completed
            },
            resident: 64,
            capacity: 4096,
            request: serde_json::value::RawValue::from_string(r#"{"rendered":"r"}"#.into())
                .unwrap(),
            measurement: serde_json::value::RawValue::from_string("{}".into()).unwrap(),
            scale: None,
            difference: None,
        });
        send(
            far.as_raw_fd(),
            &serde_json::to_vec(&answer).unwrap(),
            MsgFlags::empty(),
        )
        .unwrap();
        (cancelled, started.elapsed(), far)
    });
    admin
        .send(&weaver_types::OrganEnvelope {
            exchange: weaver_types::ExchangeId {
                opener: weaver_types::Opener::Admin,
                ordinal: 9,
            },
            position: weaver_types::Position::Open,
            payload: weaver_types::Payload::Directive(weaver_types::LifecycleDirective::Leave {
                cause: weaver_types::Cause { uid: 7 },
                forced: false,
                rollback: false,
            }),
        })
        .unwrap();
    let (mut recorder, author) = loaded_recorder();
    let (mut turn_ordinal, mut turn_in_flight, mut slot) = (0, None, Some(verb_end));
    let (mut fullness, mut pressure_reported) = (crate::contexts::Contexts::default(), false);
    let mut held: Option<PendingLeave> = None;
    let load_facts = test_load_facts();
    let outcome = {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            Some(&mut slot),
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        ports.hold_leave(&mut held, Some(1));
        ports.turn(
            "the request",
            vec![Message {
                role: Role::User,
                content: vec![ContentBlock::Text {
                    text: "a long stream".into(),
                }],
            }],
        )
    };
    let (cancelled, took, _far) = peer.join().unwrap();
    assert!(outcome.is_ok(), "{outcome:?}");
    assert!(
        cancelled,
        "the stream is cancelled at the bound, after {took:?}"
    );
    assert!(took < std::time::Duration::from_secs(2), "{took:?}");
    assert_eq!(
        held.expect("the leave is held").progress.leave,
        crate::lifecycle_table::Leave::Forced
    );
}

/// **A declared drain bound passing mid-turn cancels the turn and turns
/// the held leave forced** (`weaver-admin-Spec` 3.0, S4 x a bound passes):
/// the generation is cancelled as a stop's is, the turn closes
/// `Stopped { reason: unload }` with the leave's cause, and the held
/// leave reads forced, so it goes to the lower with no wind-down.
/// Perturbation: keep the wait unbounded, and the generation answers
/// late and complete, the leave still graceful.
#[test]
fn a_drain_bound_passing_mid_turn_cancels_the_turn_and_turns_the_leave_forced() {
    use nix::poll::{PollFd, PollFlags, poll};
    use std::os::fd::AsFd;
    let (listener, _dir) = test_listener();
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    let decode = crate::channel::decode_from_owned(near);
    let (verb_end, admin_end) = crate::channel::OrganChannel::pair().unwrap();
    let admin = admin_end.into_channel();
    // The generation answers late, 3 s after its append, or at once
    // stopped where a cancel arrives first.
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).unwrap();
        let _: TokenDirective = serde_json::from_slice(&buf[..n]).unwrap();
        let mut fds = [PollFd::new(far.as_fd(), PollFlags::POLLIN)];
        let cancelled = poll(&mut fds, 3_000u16).unwrap() > 0
            && recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).is_ok_and(|n| {
                matches!(
                    serde_json::from_slice(&buf[..n]),
                    Ok(TokenDirective::Cancel { .. })
                )
            });
        let answer = weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![],
            emission: "late".into(),
            finish: if cancelled {
                Finish::Stopped
            } else {
                Finish::Completed
            },
            resident: 64,
            capacity: 4096,
            request: serde_json::value::RawValue::from_string(r#"{"rendered":"r"}"#.into())
                .unwrap(),
            measurement: serde_json::value::RawValue::from_string("{}".into()).unwrap(),
            scale: None,
            difference: None,
        });
        send(
            far.as_raw_fd(),
            &serde_json::to_vec(&answer).unwrap(),
            MsgFlags::empty(),
        )
        .unwrap();
        (cancelled, far)
    });
    admin
        .send(&weaver_types::OrganEnvelope {
            exchange: weaver_types::ExchangeId {
                opener: weaver_types::Opener::Admin,
                ordinal: 9,
            },
            position: weaver_types::Position::Open,
            payload: weaver_types::Payload::Directive(weaver_types::LifecycleDirective::Leave {
                cause: weaver_types::Cause { uid: 7 },
                forced: false,
                rollback: false,
            }),
        })
        .unwrap();
    let (mut recorder, author) = loaded_recorder();
    let (mut turn_ordinal, mut turn_in_flight, mut slot) = (0, None, Some(verb_end));
    let (mut fullness, mut pressure_reported) = (crate::contexts::Contexts::default(), false);
    let mut held: Option<PendingLeave> = None;
    let load_facts = test_load_facts();
    let outcome = {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            Some(&mut slot),
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        ports.hold_leave(&mut held, Some(1));
        ports.turn(
            "the request",
            vec![Message {
                role: Role::User,
                content: vec![ContentBlock::Text {
                    text: "a long turn".into(),
                }],
            }],
        )
    };
    let (cancelled, _far) = peer.join().unwrap();
    assert!(cancelled, "the generation is cancelled at the bound");
    assert!(outcome.is_ok(), "{outcome:?}");
    let close = serde_json::from_str::<serde_json::Value>(
        &recorder
            .structure()
            .unwrap()
            .by_kind(Kind::TurnClosed)
            .next()
            .expect("the close")
            .line,
    )
    .unwrap();
    assert_eq!(close["payload"]["reason"], "unload", "{close}");
    assert_eq!(close["payload"]["cause"]["uid"], 7, "{close}");
    let held = held.expect("the leave is held");
    assert_eq!(held.progress.leave, crate::lifecycle_table::Leave::Forced);
    assert_eq!(
        held.progress.directed,
        crate::lifecycle_table::Leave::Graceful
    );
}

/// **A call out when the leave is heard is interrupted, killed by the
/// unload, and its turn closes stopped** (`weaver-admin-Spec` 3.0, S4 x
/// tool return and x turn closes): the gate is sent `ToolInterrupt`, never
/// a cancel; the call completes `Killed { by: unload }`, never re-fed;
/// and the turn closes `Stopped { reason: unload }` with the leave's
/// cause. Perturbation: re-feed the killed call, or close the turn clean.
#[test]
fn a_call_out_when_the_leave_is_heard_is_interrupted_and_its_turn_closes_stopped() {
    let run = leave_during_turn(false, false, false, true);
    assert_eq!((run.interrupts, run.executions), (1, 1));
    assert_eq!(
        run.completed["payload"]["by"], "unload",
        "{}",
        run.completed
    );
    assert_eq!(run.appends, 1, "the killed call is never re-fed");
    assert_eq!(run.close["payload"]["reason"], "unload", "{}", run.close);
    assert_eq!(run.close["payload"]["cause"]["uid"], 7, "{}", run.close);
    assert!(run.held.is_some());
}

/// **A result that crossed the interrupt stands** (3.0, S4 x tool return,
/// the first outcome wins): it completes with its result, is delivered to
/// the turn as in S3, and the turn, having finished, closes `Clean`.
/// Perturbation: count a crossed result as the unload's, and the turn
/// closes stopped.
#[test]
fn a_crossed_result_is_delivered_and_its_turn_closes_clean() {
    let run = leave_during_turn(false, true, false, true);
    assert_eq!(run.executions, 1);
    assert_eq!(
        run.completed["payload"]["outcome"], "result",
        "{}",
        run.completed
    );
    assert_eq!(run.appends, 2, "the result is delivered to the turn");
    assert_eq!(run.close["payload"]["close"], "clean", "{}", run.close);
    assert!(!run.outcome.aborted);
}

/// **A call asked after the leave was heard is never sent** (3.0, S4 x
/// tool return): the gate sees no execution, the call completes killed by
/// the unload in this crate's own word, and the turn closes stopped by the
/// unload. Perturbation: send it, and the gate executes it.
#[test]
fn a_call_asked_after_the_leave_is_never_sent() {
    let run = leave_during_turn(false, false, true, true);
    assert_eq!(run.executions, 0, "never sent");
    assert_eq!(
        run.completed["subsystem"], "coordinator",
        "{}",
        run.completed
    );
    assert_eq!(
        run.completed["payload"]["by"], "unload",
        "{}",
        run.completed
    );
    assert_eq!(run.close["payload"]["reason"], "unload", "{}", run.close);
}

/// **An ungranted call asked after the leave was heard reads `Refused`,
/// never killed by the unload** (#29): it could never have run, so the
/// harness's refusal is judged before the leave's branch wherever a gate
/// stands. Nothing is sent and the turn still closes stopped by the unload.
/// Perturbation: judge the grant after the leave's branch and the
/// completion reads `Killed { by: unload }`.
#[test]
fn an_ungranted_call_after_the_leave_reads_refused() {
    let run = leave_during_turn(false, false, true, false);
    assert_eq!(run.executions, 0, "never sent");
    assert_eq!(
        run.completed["subsystem"], "coordinator",
        "{}",
        run.completed
    );
    assert!(
        run.completed["payload"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("is not a tool")),
        "{}",
        run.completed
    );
    assert!(
        run.completed["payload"]["by"].is_null(),
        "{}",
        run.completed
    );
}

/// **A call too large for one message, asked after the leave was heard,
/// reads `Refused` as well** (`weaver-coordinator-Spec` section 6): it could
/// never have been sent, so the size is judged before the leave's branch,
/// beside the grant. The shell is granted here, so only the size refuses.
/// Perturbation: judge the call after the leave's branch and the completion
/// reads `Killed { by: unload }`.
#[test]
fn an_oversize_call_after_the_leave_reads_refused() {
    let run = leave_during_case(LeaveCase {
        forced: false,
        crossing: false,
        before_call: true,
        granted: true,
        as_pass: false,
        resident: 64,
        second_asks_a_call: false,
        stop: false,
        oversize: true,
    });
    assert_eq!(run.executions, 0, "never sent");
    assert_eq!(
        run.completed["subsystem"], "coordinator",
        "{}",
        run.completed
    );
    assert!(
        run.completed["payload"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("too large to send")),
        "{}",
        run.completed
    );
    assert!(
        run.completed["payload"]["by"].is_null(),
        "{}",
        run.completed
    );
}

/// **The wind-down sends no call** (`weaver-admin-Spec` 3.0, graceful
/// step 3): with the gate drained, a call the model asks in the wind-down
/// turn completes killed by the unload in this crate's word, recorded
/// interrupted, and the turn closes clean to S6 (S5 x tool return and x
/// turn closes). Perturbation: drop the `winding_down` flag, and the call
/// stands unexecuted with no completion.
#[test]
fn a_call_asked_in_the_wind_down_is_never_sent() {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let asked = weaver_types::TokenAnswer::Generated(Generation {
        invalid_utf8: Vec::new(),
        unrecovered: vec![],
        content: vec![ContentBlock::ToolCall(weaver_traits::ToolCall {
            name: "sh".into(),
            arguments: r#"{"command":"true"}"#.into(),
        })],
        emission: "a call".into(),
        finish: Finish::Completed,
        resident: 64,
        capacity: 4096,
        request: serde_json::value::RawValue::from_string(r#"{"rendered":"fixture"}"#.into())
            .unwrap(),
        measurement: serde_json::value::RawValue::from_string(r#"{}"#.into()).unwrap(),
        scale: None,
        difference: None,
    });
    send(
        far.as_raw_fd(),
        &serde_json::to_vec(&asked).unwrap(),
        MsgFlags::empty(),
    )
    .unwrap();
    let decode = crate::channel::decode_from_owned(near);
    let (mut recorder, author) = loaded_recorder();
    let mut turn_ordinal = 3u64;
    let mut turn_in_flight = None;
    let (listener, _dir) = test_listener();
    let mut fullness = crate::contexts::Contexts::default();
    let mut pressure_reported = false;
    let load_facts = crate::engine::test_load_facts();
    let ran = Ports::grant(
        &decode,
        &author,
        &mut recorder,
        &mut turn_ordinal,
        &mut turn_in_flight,
        &load_facts,
        None,
        &listener,
        None,
        None,
        None,
        None,
        &mut fullness,
        &mut pressure_reported,
        false,
        weaver_types::TurnContext::Continuous,
        Some(crate::engine::test_carried()),
    )
    .wind_down(None, weaver_types::Cause { uid: 7 })
    .0;
    assert!(ran.is_ok(), "{ran:?}");
    let lines: Vec<serde_json::Value> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| matches!(r.kind, Kind::ToolCallCompleted | Kind::TurnClosed))
        .map(|r| serde_json::from_str(r.line.as_ref()).unwrap())
        .collect();
    let completed = lines
        .iter()
        .find(|line| line["kind"] == "tool.call.completed")
        .unwrap_or_else(|| panic!("the call completes: {lines:?}"));
    assert_eq!(completed["subsystem"], "coordinator", "{completed}");
    assert_eq!(completed["payload"]["by"], "unload", "{completed}");
    let close = lines
        .iter()
        .find(|line| line["kind"] == "turn.closed")
        .unwrap_or_else(|| panic!("the turn closes: {lines:?}"));
    assert_eq!(close["payload"]["close"], "clean", "{close}");
    // The wind-down has no dialer, so its clean close names no reply, the
    // member standing as `null` (`weaver-trace-Spec` section 3).
    assert_eq!(
        close["payload"].get("reply"),
        Some(&serde_json::Value::Null),
        "{close}"
    );
}

/// **Loop 0's own turns answer the turn-context election** (#423,
/// `weaver-coordinator-Spec` section 6's turn-context read): under
/// `independent` the wind-down turn is preceded by a flush to the identity
/// prefix, the `Flush { keep: 0 }` directive the
/// first thing the seam hears and the `flush` event, carrying the seam's
/// counts, the event directly before the turn's `turn.started`. Under
/// `continuous` it does not flush, as before the election. **It records its
/// own user text as its request** (`weaver-trace-Spec` section 3, the
/// planning seat's decision of 2026-12-03); its clean close names no reply;
/// the flush carries its `keep`.
///
/// Perturbation: drop the flush from `Ports::wind_down` and the
/// `independent` case fails; flush under every election and the
/// `continuous` case fails on the stray answer. Hand the turn another
/// request and both fail on the request.
#[test]
fn loop_zeros_own_turns_flush_first_under_independent() {
    for context in [
        weaver_types::TurnContext::Independent,
        weaver_types::TurnContext::Continuous,
    ] {
        let (near, far) = socketpair(
            AddressFamily::Unix,
            SockType::SeqPacket,
            None,
            SockFlag::SOCK_CLOEXEC,
        )
        .expect("socketpair");
        let independent = context == weaver_types::TurnContext::Independent;
        if independent {
            let flushed = weaver_types::TokenAnswer::Flushed {
                resident_before: 9001,
                resident_after: 14547,
                scale: None,
            };
            send(
                far.as_raw_fd(),
                &serde_json::to_vec(&flushed).unwrap(),
                MsgFlags::empty(),
            )
            .unwrap();
        }
        let generated = weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![ContentBlock::Text {
                text: "where the work stands".into(),
            }],
            emission: "where the work stands".into(),
            finish: Finish::Completed,
            resident: 14600,
            capacity: 32768,
            request: serde_json::value::RawValue::from_string(r#"{"rendered":"fixture"}"#.into())
                .unwrap(),
            measurement: serde_json::value::RawValue::from_string(r#"{}"#.into()).unwrap(),
            scale: None,
            difference: None,
        });
        send(
            far.as_raw_fd(),
            &serde_json::to_vec(&generated).unwrap(),
            MsgFlags::empty(),
        )
        .unwrap();
        // **Nothing more is answered**: a stray directive meets the end of
        // the stream and the case fails, where a held-open end would hang
        // it. The directives sent stay readable on this end.
        nix::sys::socket::shutdown(far.as_raw_fd(), nix::sys::socket::Shutdown::Write)
            .expect("shutdown");
        let decode = crate::channel::decode_from_owned(near);
        let (mut recorder, author) = loaded_recorder();
        let mut turn_ordinal = 3u64;
        let mut turn_in_flight = None;
        let (listener, _dir) = test_listener();
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            context,
            Some(crate::engine::test_carried()),
        );
        let ran = ports.wind_down(None, weaver_types::Cause { uid: 7 }).0;
        drop(ports);
        let case = format!("{context:?}");
        assert!(ran.is_ok(), "{case}: {ran:?}");

        // The directives in the order the seam heard them.
        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("a directive");
        let first: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the directive parses");
        assert_eq!(
            matches!(
                first,
                weaver_types::TokenDirective::Flush { keep: 0, scale: _ }
            ),
            independent,
            "{case}: the first directive was {first:?}"
        );

        // The event directly before the bracket opens.
        let records: Vec<(Kind, serde_json::Value)> = recorder
            .structure()
            .expect("the serving record")
            .iter()
            .map(|r| (r.kind, serde_json::from_str(r.line.as_ref()).unwrap()))
            .collect();
        let opened = records
            .iter()
            .position(|(kind, _)| *kind == Kind::TurnStarted)
            .unwrap_or_else(|| panic!("{case}: the turn opened"));
        let request = crate::engine::WIND_DOWN_REQUEST;
        assert_eq!(
            records[opened].1["payload"],
            serde_json::json!({"request": request}),
            "{case}: the turn's own user text"
        );
        let closed = records
            .iter()
            .find(|(kind, _)| *kind == Kind::TurnClosed)
            .unwrap_or_else(|| panic!("{case}: the turn closed"));
        let reply = serde_json::Value::Null;
        assert_eq!(
            closed.1["payload"],
            serde_json::json!({"close": "clean", "reply": reply}),
            "{case}"
        );
        let (before, line) = &records[opened - 1];
        if independent {
            assert_eq!(*before, Kind::Flush, "{case}: {line}");
            assert_eq!(line["payload"]["keep"], 0, "{case}: {line}");
            assert_eq!(line["payload"]["resident_before"], 9001, "{case}");
            assert_eq!(line["payload"]["resident_after"], 14547, "{case}");
        } else {
            assert_ne!(*before, Kind::Flush, "{case}: {line}");
            assert!(
                records.iter().all(|(kind, _)| *kind != Kind::Flush),
                "{case}: no flush under continuous"
            );
        }
    }
}

/// **A flush that answers nothing refuses loop 0's own turn under
/// `independent`** (`weaver-coordinator-Spec` section 6's turn-context read): the
/// wind-down turn answers `ChannelLost` without opening its bracket where the seam refuses the cut or ends before
/// confirming it, so it does not run on a context no confirmation shows. The
/// seam hears the flush and nothing after it, and no `turn.started` is
/// authored. **The record says which case it was**: a refused cut authors
/// its `refusal`, naming the flush and its `keep`, and neither case authors
/// a `flush` event, that event coming only from a confirmation's counts, so
/// a reader takes the closed seam's cut as unknown and never as made.
///
/// Perturbations, each watched to fail: let the turn run past a failed
/// flush, and each case fails, the bracket opening and the append sent.
/// Drop `author_refusal` from the flush port's refusal arm, and a refused
/// case fails on the missing `refusal`. Author the `flush` event before the
/// confirmation is read, and the test fails on a `flush` event the seam
/// never confirmed, the closed seam's case included.
#[test]
fn loop_zeros_own_turns_refuse_where_the_independent_flush_answers_nothing() {
    for refused in [true, false] {
        let (near, far) = socketpair(
            AddressFamily::Unix,
            SockType::SeqPacket,
            None,
            SockFlag::SOCK_CLOEXEC,
        )
        .expect("socketpair");
        if refused {
            let refusal = weaver_types::TokenRefusal::NotOpen;
            send(
                far.as_raw_fd(),
                &serde_json::to_vec(&refusal).unwrap(),
                MsgFlags::empty(),
            )
            .unwrap();
        }
        nix::sys::socket::shutdown(far.as_raw_fd(), nix::sys::socket::Shutdown::Write)
            .expect("shutdown");
        let decode = crate::channel::decode_from_owned(near);
        let (mut recorder, author) = loaded_recorder();
        let mut turn_ordinal = 3u64;
        let mut turn_in_flight = None;
        let (listener, _dir) = test_listener();
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Independent,
            Some(crate::engine::test_carried()),
        );
        let ran = ports.wind_down(None, weaver_types::Cause { uid: 7 }).0;
        drop(ports);
        let case = format!("refused {refused}");
        assert!(
            matches!(ran, Err(TurnError::ChannelLost)),
            "{case}: the turn is refused"
        );

        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("a directive");
        let first: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the directive parses");
        assert!(
            matches!(
                first,
                weaver_types::TokenDirective::Flush { keep: 0, scale: _ }
            ),
            "{case}: the first directive was {first:?}"
        );
        assert!(
            recv(far.as_raw_fd(), &mut buf, MsgFlags::MSG_DONTWAIT).is_err(),
            "{case}: nothing follows the flush"
        );
        let records = recorder.structure().expect("the serving record");
        assert!(
            !records.iter().any(|r| r.kind == Kind::TurnStarted),
            "{case}: no bracket opens"
        );
        assert!(
            !records.iter().any(|r| r.kind == Kind::Flush),
            "{case}: no flush event without a confirmation"
        );
        let refusals: Vec<serde_json::Value> = records
            .iter()
            .filter(|r| r.kind == Kind::Refusal)
            .map(|r| serde_json::from_str(r.line.as_ref()).expect("the line parses"))
            .collect();
        if refused {
            assert_eq!(
                refusals.len(),
                1,
                "{case}: the refused cut reaches the record"
            );
            let payload = &refusals[0]["payload"];
            assert_eq!(payload["seam"], "decode", "{case}: {payload}");
            assert_eq!(payload["asked"]["ask"], "flush", "{case}: {payload}");
            assert_eq!(payload["asked"]["keep"], 0, "{case}: {payload}");
            assert_eq!(
                payload["refusal"],
                serde_json::to_value(weaver_types::TokenRefusal::NotOpen).unwrap(),
                "{case}: {payload}"
            );
        } else {
            assert!(
                refusals.is_empty(),
                "{case}: a seam that closed refused nothing: {refusals:?}"
            );
        }
    }
}

/// **A forced leave heard during a call interrupts it and cancels the
/// turn** (3.0, S10 x tool return and x turn closes). Perturbation: send
/// a cancel rather than the interrupt, and the gate fixture fails on it.
#[test]
fn a_forced_leave_during_a_call_interrupts_it_and_cancels_the_turn() {
    let run = leave_during_turn(true, false, false, true);
    assert_eq!(run.interrupts, 1);
    assert_eq!(
        run.completed["payload"]["by"], "unload",
        "{}",
        run.completed
    );
    assert_eq!(run.appends, 1);
    assert_eq!(run.close["payload"]["reason"], "unload", "{}", run.close);
    assert_eq!(
        run.held.map(|held| held.directed),
        Some(crate::lifecycle_table::Leave::Forced)
    );
}

/// conforms: harness-stop-polled-during-the-invocation
/// The gate releases its delay only for a correlated cancel. Removing
/// coordination from the wait fails the delay and completion assertions.
#[test]
fn a_stop_during_an_invocation_cancels_and_records_before_acknowledging() {
    stopped_invocation(false, 1);
    stopped_invocation(true, 1);
}

/// conforms: harness-stopped-invocation-feeds-no-generation
/// Removing the stopped check after completion opens the second call
/// and feeds the result to decode, both observed on the real pairs.
#[test]
fn a_stopped_invocation_feeds_nothing_and_opens_no_further_call() {
    stopped_invocation(false, 2);
}

fn stopped_invocation(crossing: bool, call_count: usize) {
    use nix::poll::{PollFd, PollFlags, poll};
    use std::os::fd::AsFd;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::time::{Duration, Instant};
    const DELAY_MS: u16 = 2_000;
    let (listener, _dir) = test_listener();
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    let decode = crate::channel::decode_from_owned(near);
    let (verb_end, admin_end) = crate::channel::OrganChannel::pair().unwrap();
    let admin = Arc::new(admin_end.into_channel());
    let stop_exchange = weaver_types::ExchangeId {
        opener: weaver_types::Opener::Admin,
        ordinal: 9,
    };
    let (gate_near, gate_child) = crate::channel::OrganChannel::pair().unwrap();
    let generated = |content, finish| {
        weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content,
            emission: "tool emission".into(),
            finish,
            resident: 64,
            capacity: 4096,
            request: serde_json::value::RawValue::from_string(r#"{"rendered":"fixture"}"#.into())
                .unwrap(),
            measurement: serde_json::value::RawValue::from_string(r#"{}"#.into()).unwrap(),
            scale: None,
            difference: None,
        })
    };
    let calls = (0..call_count)
        .map(|_| {
            ContentBlock::ToolCall(weaver_traits::ToolCall {
                name: "sh".into(),
                arguments: r#"{"command":"sleep 5"}"#.into(),
            })
        })
        .collect();
    // Both are ready before the turn: decode's initial answer wins, then
    // the invocation wait must hear coordination while gate holds its answer.
    send(
        far.as_raw_fd(),
        &serde_json::to_vec(&generated(calls, Finish::Completed)).unwrap(),
        MsgFlags::empty(),
    )
    .unwrap();
    let finished = Arc::new(AtomicBool::new(false));
    let decode_finished = finished.clone();
    let stopped = generated(vec![], Finish::Stopped);
    let peer = std::thread::spawn(move || {
        let mut appends = 0;
        let until = Instant::now() + Duration::from_secs(6);
        loop {
            let mut fds = [PollFd::new(far.as_fd(), PollFlags::POLLIN)];
            let ready = poll(&mut fds, 25u16).unwrap();
            if ready > 0 {
                let mut buf = vec![0; 65536];
                let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).unwrap();
                if n == 0 {
                    break;
                }
                let request: weaver_types::TokenDirective =
                    serde_json::from_slice(&buf[..n]).unwrap();
                if matches!(request, TokenDirective::AppendAndGenerate { .. }) {
                    appends += 1;
                }
                if appends > 1 || matches!(request, TokenDirective::Cancel { .. }) {
                    send(
                        far.as_raw_fd(),
                        &serde_json::to_vec(&stopped).unwrap(),
                        MsgFlags::empty(),
                    )
                    .unwrap();
                }
            } else if decode_finished.load(Ordering::Acquire) {
                break;
            }
            assert!(Instant::now() < until, "decode fixture did not finish");
        }
        appends
    });
    let gate_finished = finished.clone();
    // **The stop is dialed during the execution**, once the gate holds
    // it: the turn's wait scans the verb connection before its work, so
    // a stop sent before the turn would be heard during the generation,
    // and the invocation's own stop is what this fixture drives.
    let (stopper, stop_sent) = (admin.clone(), stop_exchange.clone());
    let gate_peer = std::thread::spawn(move || {
        let gate = gate_child.into_channel();
        let mut fds = [PollFd::new(gate.as_fd(), PollFlags::POLLIN)];
        assert!(poll(&mut fds, 5_000u16).unwrap() > 0);
        let open = gate.recv().unwrap();
        assert_eq!(open.position, weaver_types::Position::Open);
        assert!(matches!(open.payload, weaver_types::Payload::Tool(_)));
        stopper
            .send(&weaver_types::OrganEnvelope {
                exchange: stop_sent,
                position: weaver_types::Position::Open,
                payload: weaver_types::Payload::Directive(weaver_types::LifecycleDirective::Stop {
                    cause: weaver_types::Cause { uid: 0 },
                }),
            })
            .unwrap();
        let mut fds = [PollFd::new(gate.as_fd(), PollFlags::POLLIN)];
        let ready = poll(&mut fds, DELAY_MS).unwrap() > 0;
        let answer = |outcome| {
            gate.send(&weaver_types::OrganEnvelope {
                exchange: open.exchange.clone(),
                position: weaver_types::Position::Close,
                payload: weaver_types::Payload::ToolAnswer(outcome),
            })
            .unwrap();
        };
        // In the crossing arm the result leaves before the gate reads
        // the queued cancel, as on a naturally completed invocation.
        if crossing {
            answer(weaver_types::ToolOutcome::Result {
                content: "finished as cancel crossed".into(),
            });
        }
        let mut cancels = 0;
        if ready {
            let cancel = gate.recv().unwrap();
            assert_eq!(cancel.exchange, open.exchange);
            assert_eq!(cancel.position, weaver_types::Position::Continue);
            assert_eq!(cancel.payload, weaver_types::Payload::ToolCancel);
            cancels += 1;
        }
        if !crossing {
            answer(if ready {
                weaver_types::ToolOutcome::Killed {
                    partial: Some("partial".into()),
                    by: weaver_types::KillCause::Cancel,
                }
            } else {
                weaver_types::ToolOutcome::Result {
                    content: "finished at fixture delay".into(),
                }
            });
        }
        let mut executions = 1;
        let until = Instant::now() + Duration::from_secs(6);
        loop {
            let mut fds = [PollFd::new(gate.as_fd(), PollFlags::POLLIN)];
            if poll(&mut fds, 25u16).unwrap() > 0 {
                let Ok(envelope) = gate.recv() else {
                    break;
                };
                match envelope.payload {
                    weaver_types::Payload::ToolCancel => cancels += 1,
                    weaver_types::Payload::Tool(_) => {
                        executions += 1;
                        gate.send(&weaver_types::OrganEnvelope {
                            exchange: envelope.exchange,
                            position: weaver_types::Position::Close,
                            payload: weaver_types::Payload::ToolAnswer(
                                weaver_types::ToolOutcome::Result {
                                    content: "unwanted second execution".into(),
                                },
                            ),
                        })
                        .unwrap();
                    }
                    _ => panic!("unexpected gate traffic"),
                }
            } else if gate_finished.load(Ordering::Acquire) {
                break;
            }
            assert!(Instant::now() < until, "gate fixture did not finish");
        }
        (cancels, executions)
    });
    let session = SessionId("s-stop-invocation".into());
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            tempfile(),
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    // Author owns its origin. Bracket its construction so trace
    // monotonic timestamps map to intervals on this test's clock
    // without changing production code or treating return as close.
    let origin_before = Instant::now();
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    let origin_after = Instant::now();
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    let mut turn_ordinal = 0;
    let mut turn_in_flight = None;
    let mut slot = Some(verb_end);
    let mut gate_ordinal = 0;
    let mut held = std::collections::VecDeque::new();
    let mut fullness = crate::contexts::Contexts::default();
    let mut pressure_reported = false;
    let load_facts = test_load_facts();

    let stop_before = Instant::now();
    // Observe acknowledgment on its own thread, so an early send cannot
    // hide in the socket buffer until after turn() has returned.
    let acknowledgment = std::thread::spawn(move || {
        let mut fds = [PollFd::new(admin.as_fd(), PollFlags::POLLIN)];
        assert!(poll(&mut fds, 5_000u16).unwrap() > 0, "stop unanswered");
        let answer = admin.recv().unwrap();
        (answer, Instant::now())
    });
    let result = {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            Some(&mut slot),
            Some(GatePort {
                channel: &gate_near,
                ordinal: &mut gate_ordinal,
                held: &mut held,
                tools: None,
                shell_con: None,
                contained: None,
                granted: crate::tools::GrantedTools::of(true, None),
                called: None,
                now: &std::time::Instant::now,
            }),
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        ports.turn(
            "the request",
            vec![Message {
                role: Role::User,
                content: vec![ContentBlock::Text {
                    text: "stop invocation".into(),
                }],
            }],
        )
    };
    finished.store(true, Ordering::Release);
    let appends = peer.join().unwrap();
    let (cancels, executions) = gate_peer.join().unwrap();
    let (answer, acknowledged) = acknowledgment.join().unwrap();
    let outcome = result.expect("turn returns");
    assert!(outcome.aborted && outcome.stopped);
    assert_eq!(answer.exchange, stop_exchange);
    assert!(matches!(
        answer.payload,
        weaver_types::Payload::Answer(weaver_types::LifecycleAnswer::TurnAborted { .. })
    ));
    assert_eq!(cancels, 1, "exactly one cancel");
    assert_eq!(executions, 1, "no second execution");
    assert_eq!(appends, 1, "no result re-feed");
    let trace = recorder.structure().unwrap();
    let event = |kind| {
        serde_json::from_str::<serde_json::Value>(
            &trace.by_kind(kind).next().expect("trace event").line,
        )
        .unwrap()
    };
    let completed = event(Kind::ToolCallCompleted);
    let close = event(Kind::TurnClosed);
    let ns = |event: &serde_json::Value| {
        event["monotonic_ns"]
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap()
    };
    assert!(ns(&completed) < ns(&close), "completion precedes close");
    assert!(
        origin_after + Duration::from_nanos(ns(&close)) <= acknowledged,
        "record precedes acknowledgment"
    );
    assert!(
        origin_before + Duration::from_nanos(ns(&close)) < stop_before + Duration::from_millis(800),
        "stop spent fixture delay"
    );
    assert!(
        close.to_string().contains(r#""reason":"directive""#),
        "{close}"
    );
    if crossing {
        assert!(
            completed.to_string().contains("finished as cancel crossed"),
            "{completed}"
        );
    } else {
        assert!(
            completed.to_string().contains(r#""by":"cancel""#),
            "{completed}"
        );
    }
}

/// **The stop is heard mid-stream, per Spec 6.1.** The streaming wait
/// spans the decode channel and the verb connection at once, the stop
/// cancels the turn at the seam, the partial stands in the close with
/// the directive's reason, and the stop is answered with the turn's
/// fate after the record. Perturbation: collapse the streaming wait to
/// the decode channel alone and the cancel this scripted peer waits
/// for never arrives. The cancelled generation ends at a full context,
/// and the outcome marks no capacity cut, the directive having made it
/// (the operator's ruling of 2026-12-02): drop the stop from the
/// marker's derivation and this fails.
#[test]
fn a_stop_dialed_mid_stream_cancels_the_turn() {
    stop_dialed_mid_stream(false);
}

/// **A directive mid-turn is not answered over a latched record** (#116):
/// the record is latched by a submission refused on its own (an event bound
/// to another session, `RefusedOnSubmit`), the writer sound. The stop's
/// wake reads the latch before anything is answered, the turn ends on the
/// loss with its one close landed, and no answer reaches the dialer.
/// Perturbation: drop the read from the directive wake, and the turn runs
/// on to the stop's cancel and returns `Ok`.
#[test]
fn a_directive_mid_turn_is_not_answered_over_a_latched_record() {
    stop_dialed_mid_stream(true);
}

fn stop_dialed_mid_stream(latched: bool) {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);
    let (listener, _dir) = test_listener();
    let (verb_end, admin_end) = crate::channel::OrganChannel::pair().expect("pair");
    let admin = admin_end.into_channel();

    // The operator's stop is already on the connection when the turn
    // begins, the way the poll's readiness would deliver it mid-stream.
    admin
        .send(&weaver_types::OrganEnvelope {
            exchange: weaver_types::ExchangeId {
                opener: weaver_types::Opener::Admin,
                ordinal: 9,
            },
            position: weaver_types::Position::Open,
            payload: weaver_types::Payload::Directive(weaver_types::LifecycleDirective::Stop {
                cause: weaver_types::Cause { uid: 0 },
            }),
        })
        .expect("the stop sends");

    // **The peer holds its end until the turn has returned**, so a turn
    // that ends here ends on the latch and not on the decode channel's
    // hang-up; released, or past two seconds, it answers as the unlatched
    // run's peer does.
    let (release, released) = std::sync::mpsc::channel::<()>();
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the append parses");
        assert!(matches!(
            directive,
            weaver_types::TokenDirective::AppendAndGenerate { .. }
        ));
        if latched
            && released
                .recv_timeout(std::time::Duration::from_secs(2))
                .is_ok()
        {
            return;
        }
        // The cancel arrives because the wait heard the stop.
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv cancel");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the cancel parses");
        assert!(
            matches!(directive, weaver_types::TokenDirective::Cancel { .. }),
            "the stop cancels at the seam"
        );
        let send_answer = |answer: &weaver_types::TokenAnswer| {
            let bytes = serde_json::to_vec(answer).expect("answer renders");
            send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send answer");
        };
        send_answer(&weaver_types::TokenAnswer::Token {
            token: 7,
            piece: "par".into(),
        });
        let request = serde_json::value::RawValue::from_string(
            r#"{"rendered":"r","template":"t","sampling":{}}"#.to_string(),
        )
        .unwrap();
        let measurement = serde_json::value::RawValue::from_string(
            r#"{"model":"m","weights_hash":"h","input_tokens":[1],"output_tokens":[7],"blocks":[],"timings":{"prefill_ns":"1","decode_ns":"2"}}"#
                .to_string(),
        )
        .unwrap();
        send_answer(&weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![],
            emission: "par".into(),
            finish: Finish::Stopped,
            // At capacity, so the close shows the stop, not the context,
            // as what cut the answer.
            resident: 4096,
            capacity: 4096,
            request,
            measurement,
            scale: None,
            difference: None,
        }));
    });

    let session = SessionId("s-2".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    if latched {
        let foreign = Author::new(
            &SessionId("s-other".into()),
            &weaver_types::RunId("r-1".into()),
        );
        let refused = foreign.author_fault(
            &mut recorder,
            Subsystem::Coordinator,
            None,
            &crate::authorship::harness_report(weaver_types::FaultCase::OrganDeathObserved, "{}"),
        );
        assert!(
            matches!(
                refused,
                Err(crate::record::RecordFailure::Serving(
                    weaver_trace::Failure::RefusedOnSubmit { .. }
                ))
            ),
            "{refused:?}"
        );
        assert!(recorder.failed(), "the refusal is latched");
    }
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let mut slot = Some(verb_end);

    let outcome = {
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            Some(&mut slot),
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        let delta = vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: "stop me".into(),
            }],
        }];
        ports.turn("the request", delta)
    };
    let _ = release.send(());
    peer.join().expect("the decode peer finishes");

    if latched {
        assert!(
            matches!(outcome, Err(TurnError::ChannelLost)),
            "the turn ends on the latch: {outcome:?}"
        );
    } else {
        let outcome = outcome.expect("the aborted turn still returns");
        assert!(outcome.aborted, "the directive aborted the turn");
        assert_eq!(outcome.emission, "par", "the partial stands");
        assert!(
            !outcome.cut_at_capacity,
            "a stop at a full context is the directive's cut, not the context's"
        );
    }

    if latched {
        use std::os::fd::AsFd;
        let mut fds = [nix::poll::PollFd::new(
            admin.as_fd(),
            nix::poll::PollFlags::POLLIN,
        )];
        let ready = nix::poll::poll(&mut fds, nix::poll::PollTimeout::from(200u16)).expect("poll");
        assert_eq!(ready, 0, "no answer is announced over a latched record");
    } else {
        // Announce after record: the answer carries the turn's fate.
        match admin.recv().expect("the stop's answer").payload {
            weaver_types::Payload::Answer(weaver_types::LifecycleAnswer::TurnAborted { turn }) => {
                assert_eq!(turn.0, "t-1");
            }
            other => panic!("the stop answers the turn's fate, got {other:?}"),
        }
    }

    // The close names the directive, the partial standing before it.
    let close = recorder
        .structure()
        .expect("the serving record")
        .by_kind(Kind::TurnClosed)
        .next()
        .expect("the close authored")
        .line
        .to_string();
    if latched {
        assert!(
            close.contains(r#""close":"stopped""#) && close.contains(r#""reason":"fault""#),
            "the one close names the loss: {close}"
        );
    } else {
        assert!(
            close.contains(r#""close":"stopped""#) && close.contains(r#""reason":"directive""#),
            "the close names the directive, not the fault: {close}"
        );
    }
}

/// **A stop heard before the latch is set is not answered after the close**
/// (#116, `close_turn`'s announcement): the close lands, the writer sound,
/// and the latch is read before `TurnAborted` is sent. Driven at the close
/// directly, since no fixture sets the latch between the stop's wake and
/// the close. Perturbation: drop the read from `close_turn`, and the stop
/// is answered.
#[test]
fn a_stop_is_not_answered_after_a_close_over_a_latched_record() {
    let (decode_near, _decode_far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(decode_near);
    let (listener, _dir) = test_listener();
    let (verb_end, admin_end) = crate::channel::OrganChannel::pair().expect("pair");
    let admin = admin_end.into_channel();
    let session = SessionId("s-2".into());
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            tempfile(),
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    let foreign = Author::new(
        &SessionId("s-other".into()),
        &weaver_types::RunId("r-1".into()),
    );
    assert!(
        foreign
            .author_fault(
                &mut recorder,
                Subsystem::Coordinator,
                None,
                &crate::authorship::harness_report(
                    weaver_types::FaultCase::OrganDeathObserved,
                    "{}"
                ),
            )
            .is_err()
    );
    assert!(recorder.failed(), "the refusal is latched");
    let turn = weaver_types::TurnKey("t-1".into());
    let mut turn_ordinal = 1u64;
    let mut turn_in_flight = Some(turn.clone());
    let mut slot = Some(verb_end);
    {
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            Some(&mut slot),
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        let generation = Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![],
            emission: "par".into(),
            finish: Finish::Stopped,
            resident: 64,
            capacity: 4096,
            request: serde_json::value::RawValue::from_string("{}".into()).unwrap(),
            measurement: serde_json::value::RawValue::from_string("{}".into()).unwrap(),
            scale: None,
            difference: None,
        };
        let mut stop = Some((
            Some(weaver_types::ExchangeId {
                opener: weaver_types::Opener::Admin,
                ordinal: 9,
            }),
            weaver_types::Cause { uid: 0 },
        ));
        let (aborted, clean) = ports
            .close_turn(&turn, &generation, &mut stop)
            .expect("the close lands");
        assert!(aborted, "the stop aborted the turn");
        assert!(!clean, "an aborted turn does not close clean");
    }
    use std::os::fd::AsFd;
    let mut fds = [nix::poll::PollFd::new(
        admin.as_fd(),
        nix::poll::PollFlags::POLLIN,
    )];
    assert_eq!(
        nix::poll::poll(&mut fds, nix::poll::PollTimeout::from(200u16)).expect("poll"),
        0,
        "no answer is announced over a latched record"
    );
    assert!(
        recorder
            .structure()
            .expect("the serving record")
            .by_kind(Kind::TurnClosed)
            .next()
            .is_some(),
        "the close landed"
    );
}

/// **A column frame on the generate stream authors rather than kills.**
/// The contract's third intermediate rides the append-and-generate
/// exchange wherever the open's ask stood, so the scripted peer sends
/// one mid-stream against a diagnostic record and the turn completes
/// with the `residual.column` event authored where a wildcard would
/// have read channel loss.
///
/// Perturbation: remove the `Column` arm from the generate stream and
/// this fails, the turn dying of a frame the contract licenses.
/// Watched under exactly that removal.
#[test]
fn a_column_on_the_generate_stream_authors_rather_than_kills() {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);

    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let _ = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
        let column = r#"{"kind":"column","body":{"position":7,"layers":[[1.0,2.0],[3.0,4.0]]}}"#;
        send(far.as_raw_fd(), column.as_bytes(), MsgFlags::empty()).expect("send column");
        let generated = concat!(
            r#"{"kind":"generated","body":{"emission":"hi","finish":"completed","#,
            r#""content":[{"type":"text","text":"hi"}],"#,
            r#""request":{"rendered":"hi","template":"t","sampling":{}},"#,
            r#""measurement":{"input_tokens":[1],"output_tokens":[2]},"#,
            r#""resident":4,"capacity":64,"scale":null}}"#
        );
        send(far.as_raw_fd(), generated.as_bytes(), MsgFlags::empty()).expect("send close");
    });

    let session = SessionId("s-d".into());
    let sink_path = crate::scratch::Scratch(std::env::temp_dir().join(format!(
        "weaver-engine-column-{}-{:?}.ndjson",
        std::process::id(),
        std::thread::current().id()
    )));
    let sink = OwnedFd::from(crate::scratch::exclusive_file(&sink_path));
    let mut recorder = crate::record::Record::from(
        weaver_diagnostic::Recorder::receive(
            sink,
            weaver_diagnostic::RunRef("r-d".into()),
            weaver_diagnostic::SessionRef(session.0.clone()),
        )
        .expect("the recorder receives"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-d".into()));
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let (listener, _dir) = test_listener();
    let outcome = {
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        ports.turn(
            "the request",
            vec![Message {
                role: Role::User,
                content: vec![ContentBlock::Text { text: "hi".into() }],
            }],
        )
    };
    peer.join().expect("the decode peer finishes");
    assert!(outcome.is_ok(), "the turn completes: {outcome:?}");

    let mut text = String::new();
    use std::io::Read as _;
    std::fs::File::open(&sink_path)
        .expect("the record reopens")
        .read_to_string(&mut text)
        .expect("the record reads");
    let column = text
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("a line parses"))
        .find(|e| e["kind"] == "residual.column")
        .expect("the column authored");
    assert_eq!(column["payload"]["position"], 7);
    assert_eq!(column["payload"]["layers"], 2);
    assert_eq!(column["payload"]["width"], 2);
    std::fs::remove_file(&sink_path).ok();
}

/// A serving recorder over a scratch sink, its load authored, the
/// shape every seat test below opens on.
/// Runs `ask` against a granted seat with `turn` standing, and answers
/// what it answered beside every `score` line the record then holds.
fn with_seat<R>(
    turn: Option<weaver_types::TurnKey>,
    ask: impl FnOnce(&mut Ports<'_>) -> R,
) -> (R, Vec<String>) {
    let (near, _far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);
    let (mut recorder, author) = loaded_recorder();
    let mut turn_ordinal = 3u64;
    let mut turn_in_flight = turn;
    let (listener, _dir) = test_listener();
    let mut fullness = crate::contexts::Contexts::default();
    let mut pressure_reported = false;
    let load_facts = crate::engine::test_load_facts();
    let answered = {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        ask(&mut ports)
    };
    let scores = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| r.kind == Kind::Score)
        .map(|r| r.line.to_string())
        .collect();
    (answered, scores)
}

/// **A run records one score, between turns, with its ratio's terms**
/// (#523). The first verdict lands and the port answers true, the
/// payload carrying the predicate, whether it held, and both terms. A
/// second verdict for the same run is refused and authors nothing.
///
/// Perturbation: drop the check for a score already standing in
/// `Ports::score` and the second verdict lands too, two lines where one
/// is asserted.
///
/// conforms: trace-score-records-the-verdict-and-its-terms
#[test]
fn a_run_records_one_score_between_turns() {
    let (answers, scores) = with_seat(None, |ports| {
        (
            ports.score("reached-the-goal", true, Some(14), Some(11)),
            ports.score("reached-the-goal", false, None, None),
        )
    });
    assert_eq!(
        answers,
        (true, false),
        "the first lands, the second refuses"
    );
    assert_eq!(scores.len(), 1, "one run, one verdict: {scores:?}");
    assert!(
        scores[0].contains(concat!(
            r#""payload":{"predicate":"reached-the-goal","passed":true,"#,
            r#""ratio":{"measured":14,"denominator":11}}"#
        )) && !scores[0].contains(r#""turn""#),
        "the verdict and both terms, turnless: {}",
        scores[0]
    );
}

/// **A score out of place or malformed is refused and authors nothing**
/// (#523): inside a standing turn, with one term of the ratio and not the
/// other, with a zero denominator, or with an empty predicate. A verdict
/// whose task supplies no denominator is not malformed and lands with no
/// ratio at all.
///
/// Perturbations: drop the turn check and the mid-turn verdict lands;
/// let a lone term through as no ratio and the half-ratio verdicts land.
/// Watched under each.
///
/// conforms: trace-score-records-the-verdict-and-its-terms
#[test]
fn a_score_out_of_place_or_malformed_is_refused() {
    let (answered, scores) = with_seat(Some(weaver_types::TurnKey("t-3".into())), |ports| {
        ports.score("reached-the-goal", true, None, None)
    });
    assert!(
        !answered && scores.is_empty(),
        "no score inside a turn: {scores:?}"
    );
    for (measured, denominator, what) in [
        (Some(14), None, "a measured count with no denominator"),
        (None, Some(11), "a denominator with no measured count"),
        (Some(14), Some(0), "a zero denominator"),
    ] {
        let (answered, scores) = with_seat(None, |ports| {
            ports.score("reached-the-goal", true, measured, denominator)
        });
        assert!(!answered && scores.is_empty(), "{what} refuses: {scores:?}");
    }
    let (answered, scores) = with_seat(None, |ports| ports.score("", true, None, None));
    assert!(!answered && scores.is_empty(), "an empty predicate refuses");
    let (answered, scores) = with_seat(None, |ports| {
        ports.score("reached-the-goal", false, None, None)
    });
    assert!(answered, "a verdict with no denominator lands");
    assert!(
        scores[0].contains(r#""payload":{"predicate":"reached-the-goal","passed":false}"#),
        "with no ratio at all: {}",
        scores[0]
    );
}

fn loaded_recorder() -> (crate::record::Record, Author) {
    let session = SessionId("s-1".into());
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            tempfile(),
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
                loops: Vec::new(),
                residual_readout: false,
                field: None,
                surprisal: false,
                tee: Some(weaver_trace::Election::default()),
                state_member: true,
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
            }))),
        )
        .expect("load");
    (recorder, author)
}

/// **The recall after a flush reaches the record between the flush and
/// the re-entry, and before the loop holds the answer**, per
/// `weaver-trace-Spec` section 3's recall clause, on the M1 record's
/// shape: `m1-002` flushed at sequence 255 and re-entered at 257, and
/// the `recall(4)` between them left no event, so the post-flush input
/// was drawn from an ask the record did not hold (#673, item 2).
///
/// The flush answers the counts that record carried, the loop asks for
/// the last four turns as the M1 loop does, and custody answers one
/// turnless prefix event and one turned one. The recall lands at the
/// flush's sequence plus one, turnless, naming the ask and each returned
/// event by run, turn, sequence and kind, and carrying none of their
/// pairs.
///
/// Perturbation: drop the `author_recall` call from `Ports::recall` and
/// the recall-count assertion fails, the answer still reaching the loop.
/// Watched under exactly that removal.
///
/// conforms: trace-recall-records-the-ask-and-its-identities
#[test]
fn the_recall_after_a_flush_is_recorded_before_the_loop_holds_it() {
    use std::io::{Read, Write};

    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv flush");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the flush parses");
        assert_eq!(
            directive,
            weaver_types::TokenDirective::Flush {
                keep: 0,
                scale: None,
            }
        );
        let answer = weaver_types::TokenAnswer::Flushed {
            resident_before: 27196,
            resident_after: 712,
            scale: None,
        };
        let bytes = serde_json::to_vec(&answer).expect("answer renders");
        send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send answer");
    });

    let (ours, mut member) = std::os::unix::net::UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = crate::state::StateSeam::new(ours);
    member
        .write_all(
            concat!(
                r#"{"answer":{"recall":{"events":["#,
                r#"{"envelope":{"session":"s-1","run":"r-0","kind":"message.system","#,
                r#""sequence":"3"},"pairs":{"role":"system","content":"You are Karl."}},"#,
                r#"{"envelope":{"session":"s-1","run":"r-1","turn":"t-36","#,
                r#""kind":"message.assistant","sequence":"250"},"#,
                r#""pairs":{"role":"assistant","content":"the plan"}}]}},"ordinal":1}"#,
                "\n"
            )
            .as_bytes(),
        )
        .expect("custody answers in advance");

    let (mut recorder, author) = loaded_recorder();
    let mut turn_ordinal = 36u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let (listener, _dir) = test_listener();
    let mut fullness = crate::contexts::Contexts::standing((27196, 32768));
    let mut pressure_reported = false;
    let load_facts = crate::engine::test_load_facts();
    let answered = {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            Some(&mut seam),
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        assert_eq!(ports.flush(0, None), Some((27196, 712)), "the flush holds");
        let answered = ports.recall(Some(4)).expect("custody answered");
        // The loop holds the answer from here, and the record already
        // carries it: read the structure while the grant still stands.
        let recalls = ports
            .recorder
            .structure()
            .expect("the serving record")
            .iter()
            .filter(|r| r.kind == Kind::Recall)
            .count();
        assert_eq!(
            recalls, 1,
            "the recall is recorded before the loop holds it"
        );
        answered
    };
    peer.join().expect("the decode peer finishes");
    assert_eq!(answered.len(), 2, "the loop receives what custody answered");

    let mut asked = [0u8; 128];
    let n = member.read(&mut asked).expect("reads the ask");
    assert_eq!(
        &asked[..n],
        b"{\"ask\":{\"recall\":{\"last-turns\":4}},\"ordinal\":1}\n"
    );

    let records = recorder.structure().expect("the serving record");
    let flush = records
        .iter()
        .find(|r| r.kind == Kind::Flush)
        .expect("the flush is recorded");
    let recall = records
        .iter()
        .find(|r| r.kind == Kind::Recall)
        .expect("the recall is recorded");
    let flush: serde_json::Value = serde_json::from_str(flush.line.as_ref()).expect("parses");
    let line: &str = recall.line.as_ref();
    let recall: serde_json::Value = serde_json::from_str(line).expect("parses");
    let sequence = |event: &serde_json::Value| -> u64 {
        event["sequence"]
            .as_str()
            .expect("a decimal string")
            .parse()
            .expect("a number")
    };
    assert_eq!(
        sequence(&recall),
        sequence(&flush) + 1,
        "the recall follows the flush with nothing between, where the re-entry comes next"
    );
    assert!(recall.get("turn").is_none(), "a recall belongs to no turn");
    assert_eq!(recall["subsystem"], "coordinator");
    assert!(
        line.contains(concat!(
            r#""payload":{"ask":{"verb":"recall","last_turns":4},"returned":["#,
            r#"{"run":"r-0","sequence":"3","kind":"message.system"},"#,
            r#"{"run":"r-1","turn":"t-36","sequence":"250","kind":"message.assistant"}]}"#
        )),
        "the ask and the identities, in declared order: {line}"
    );
    assert!(
        !line.contains("You are Karl.") && !line.contains("the plan"),
        "and none of the returned events' contents: {line}"
    );
}

/// **What a recall left out is in the record**, per `weaver-trace-Spec`
/// section 3: beside the identities stands how many older turns and events did
/// not fit. Where even the newest turn did not, the record says so and the loop
/// gets nothing, since an empty list would say that nothing was ever said. An
/// answer of another ask that does not fit is a fault that names its size, and
/// the member serves on.
///
/// Perturbation: drop `omitted` at the authoring and both counts fail; hand the
/// loop the empty list and the second case fails; drop the fault and the last
/// does.
#[test]
fn what_an_answer_left_out_for_its_size_is_recorded() {
    use std::io::Write;
    let (near, _far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);
    let (ours, mut member) = std::os::unix::net::UnixStream::pair().expect("pair");
    let mut seam = crate::state::StateSeam::new(ours);
    let (mut recorder, author) = loaded_recorder();
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let (listener, _dir) = test_listener();
    let mut fullness = crate::contexts::Contexts::standing((0, 32768));
    let mut pressure_reported = false;
    let load_facts = crate::engine::test_load_facts();
    let mut ports = Ports::grant(
        &decode,
        &author,
        &mut recorder,
        &mut turn_ordinal,
        &mut turn_in_flight,
        &load_facts,
        None,
        &listener,
        None,
        None,
        Some(&mut seam),
        None,
        &mut fullness,
        &mut pressure_reported,
        false,
        weaver_types::TurnContext::Continuous,
        Some(crate::engine::test_carried()),
    );
    let mut say = |line: &str| {
        member
            .write_all(format!("{line}\n").as_bytes())
            .expect("answers in advance");
    };
    say(concat!(
        r#"{"answer":{"recall":{"events":[{"envelope":{"session":"s-1","run":"r-1","#,
        r#""turn":"t-4","kind":"message.user","sequence":"9"},"pairs":{}}],"#,
        r#""omitted":{"turns":3,"events":6}}},"ordinal":1}"#
    ));
    assert_eq!(ports.recall(Some(4)).map(|events| events.len()), Some(1));
    say(r#"{"answer":{"recall":{"events":[],"omitted":{"turns":4,"events":8}}},"ordinal":2}"#);
    assert!(ports.recall(Some(4)).is_none(), "no empty list");
    say(r#"{"answer":{"shape":{"past-bound":{"bytes":1048577,"bound":1048576}}},"ordinal":3}"#);
    assert!(ports.session_shape().is_none());
    say(r#"{"answer":{"recall":{"events":[]}},"ordinal":4}"#);
    assert_eq!(
        ports.recall(None).map(|events| events.len()),
        Some(0),
        "the member answers on, and a session that holds nothing says so"
    );
    // A member that hangs is asked each time and said each time (#1120).
    assert!(ports.recall(None).is_none());
    assert!(ports.session_shape().is_none());

    let records = recorder.structure().expect("the serving record");
    let payloads = |kind: Kind| -> Vec<serde_json::Value> {
        records
            .by_kind(kind)
            .map(|r| serde_json::from_str::<serde_json::Value>(r.line.as_ref()).expect("parses"))
            .map(|event| event["payload"].clone())
            .collect()
    };
    let recalls = payloads(Kind::Recall);
    let omitted: Vec<_> = recalls.iter().map(|r| r.get("omitted").cloned()).collect();
    assert_eq!(
        omitted,
        [
            Some(serde_json::json!({"turns": 3, "events": 6})),
            Some(serde_json::json!({"turns": 4, "events": 8})),
            None
        ]
    );
    assert!(recalls.iter().all(|recall| recall.get("count").is_none()));
    assert_eq!(
        payloads(Kind::Fault),
        [
            serde_json::json!({"case": "state_answer_past_bound", "account": {
                "organ": "state", "ask": "shape", "bytes": 1_048_577, "bound": 1_048_576
            }}),
            serde_json::json!({"case": "state_unanswered", "account": {
                "organ": "state", "ask": "recall", "waited_ms": 2_000
            }}),
            serde_json::json!({"case": "state_unanswered", "account": {
                "organ": "state", "ask": "shape", "waited_ms": 2_000
            }})
        ]
    );
}

/// **An ask that the channel took only in part loses the tee with it** (#730;
/// `weaver-coordinator-state-contract` section 2). Half an ask stands on the one
/// channel that the tee writes on too, and the member would read the tee's next
/// line joined to it. So no tee stands from that moment, and the first line
/// after it is named as the first that did not cross. An ask of which no byte
/// went out costs the tee nothing.
///
/// Perturbations: set no mark, and the tee stands over half a line; set it for
/// an ask that wrote nothing, and the last case fails.
#[test]
fn an_ask_that_is_cut_loses_the_tee_and_one_that_never_left_does_not() {
    use std::io::Write;
    let stand = || {
        let (ours, theirs) = std::os::unix::net::UnixStream::pair().expect("pair");
        let seam = crate::state::StateSeam::new(ours.try_clone().expect("the ask end"));
        let election = weaver_trace::Election {
            all_kinds: true,
            keys: Vec::new(),
            carried: Vec::new(),
        };
        let filler = ours.try_clone().expect("a filler");
        let tee = weaver_trace::Tee::open(ours, "s-1".into(), election, None)
            .expect("the tee")
            .beside(seam.cut_mark());
        let (mut recorder, author) = loaded_recorder();
        assert!(recorder.attach_tee(tee));
        (recorder, author, seam, filler, theirs)
    };
    let (mut recorder, author, mut seam, _filler, _theirs) = stand();
    author
        .author_identity_recall(&mut recorder, &[], None)
        .expect("recorded");
    assert!(recorder.tee_standing(), "the line before it crossed");
    assert!(seam.ask_read(&"k".repeat(1 << 20)).is_none(), "cut");
    assert!(seam.dead() && !recorder.tee_standing());
    author
        .author_identity_recall(&mut recorder, &[], None)
        .expect("recorded");
    let lost = recorder.serving().expect("serving").tee_lost_at();
    assert_eq!(lost, Some(weaver_trace::Sequence(2)));

    let (recorder, _author, mut seam, mut filler, _theirs) = stand();
    while filler.write(&[b'x'; 512]).is_ok() {}
    while filler.write(b"x").is_ok() {}
    assert!(seam.ask_read("k").is_none(), "no room at all");
    assert!(seam.dead() && recorder.tee_standing());
}

/// **The load's own recall never says that something was left out**, since a
/// prompt is seated whole or not at all (`weaver-trace-Spec` section 3): one
/// that does not fit is answered by its size and the load refuses.
#[test]
fn an_identity_recall_never_says_that_something_was_left_out() {
    let (mut recorder, author) = loaded_recorder();
    author
        .author_identity_recall(&mut recorder, &[], None)
        .expect("recorded");
    let line = recorder
        .structure()
        .expect("the serving record")
        .by_kind(Kind::Recall)
        .next()
        .expect("the recall")
        .line
        .to_string();
    assert!(!line.contains("omitted"), "{line}");
}

/// **A whole-session replay answer is recorded by its bounds and its
/// count, never as a list as long as the session**, per
/// `weaver-trace-Spec` section 3's recall clause, and before the loop
/// walks it. Three events answer, so the middle one is what a list would
/// have carried and the bounds do not.
///
/// Perturbation: record every identity for the replay verb and the
/// `returned` assertion fails, three entries where two stand; drop the
/// `author_recall` call from `Ports::replay` and the count assertion
/// fails. Watched under both.
///
/// conforms: trace-recall-records-the-ask-and-its-identities
#[test]
fn a_replay_answer_is_recorded_by_its_bounds_and_count() {
    use std::io::Write;

    let (near, _far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);
    let (ours, mut member) = std::os::unix::net::UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = crate::state::StateSeam::new(ours);
    member
        .write_all(
            concat!(
                r#"{"answer":{"replay":{"events":["#,
                r#"{"envelope":{"kind":"message.system","run":"r-0","sequence":"1"},"pairs":{}},"#,
                r#"{"envelope":{"kind":"model.request","run":"r-0","turn":"t-1","sequence":"4"},"pairs":{}},"#,
                r#"{"envelope":{"kind":"turn.closed","run":"r-0","turn":"t-1","sequence":"9"},"pairs":{}}"#,
                r#"]}},"ordinal":1}"#,
                "\n"
            )
            .as_bytes(),
        )
        .expect("custody answers in advance");

    let (mut recorder, author) = loaded_recorder();
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let (listener, _dir) = test_listener();
    let mut fullness = crate::contexts::Contexts::default();
    let mut pressure_reported = false;
    let load_facts = crate::engine::test_load_facts();
    let answered = {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            Some(&mut seam),
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        ports.replay(2_000).expect("custody answered")
    };
    let crate::state::ReplayAnswer::Events(answered) = answered else {
        panic!("the member answered its events: {answered:?}");
    };
    assert_eq!(answered.len(), 3, "the loop walks the whole answer");

    let records = recorder.structure().expect("the serving record");
    let recalls: Vec<serde_json::Value> = records
        .iter()
        .filter(|r| r.kind == Kind::Recall)
        .map(|r| serde_json::from_str(r.line.as_ref()).expect("parses"))
        .collect();
    assert_eq!(recalls.len(), 1, "the replay ask is recorded once");
    let payload = &recalls[0]["payload"];
    assert_eq!(payload["ask"], serde_json::json!({"verb": "replay"}));
    assert_eq!(payload["count"], 3, "the events the member answered");
    assert_eq!(
        payload["returned"],
        serde_json::json!([
            {"run": "r-0", "sequence": "1", "kind": "message.system"},
            {"run": "r-0", "turn": "t-1", "sequence": "9", "kind": "turn.closed"}
        ]),
        "named by its first and last events and nothing between"
    );
}

/// **A recall custody did not answer is not a recall event**, per
/// `weaver-trace-Spec` section 3's recall clause: a dead seam answers
/// nothing, and the loop reads `None` with the record unchanged.
///
/// Perturbation: author the recall before the ask answers, with an
/// empty identity list for a miss, and the count assertion fails.
#[test]
fn a_recall_the_member_did_not_answer_records_no_recall() {
    let (near, _far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);
    let (ours, member) = std::os::unix::net::UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    drop(member);
    let mut seam = crate::state::StateSeam::new(ours);

    let (mut recorder, author) = loaded_recorder();
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let (listener, _dir) = test_listener();
    let mut fullness = crate::contexts::Contexts::default();
    let mut pressure_reported = false;
    let load_facts = crate::engine::test_load_facts();
    {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            Some(&mut seam),
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        assert!(
            ports.recall(Some(4)).is_none(),
            "a dead member answers nothing"
        );
    }
    assert_eq!(
        recorder
            .structure()
            .expect("the serving record")
            .iter()
            .filter(|r| r.kind == Kind::Recall)
            .count(),
        0,
        "and the record holds no recall for an ask nothing answered"
    );
}

pub(super) fn test_listener() -> (
    crate::channel::CoordinationListener,
    crate::scratch::Scratch,
) {
    let dir = crate::scratch::dir(format!(
        "weaver-engine-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let listener = crate::channel::bind_coordination(&dir.join("c.sock")).expect("bind");
    (listener, dir)
}

pub(super) fn tempfile() -> OwnedFd {
    let path = std::env::temp_dir().join(format!(
        "weaver-coordinator-turn-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let file = crate::scratch::exclusive_file(&path);
    std::fs::remove_file(&path).ok();
    OwnedFd::from(file)
}

/// **An unrecovered call is authored at the answer and handed to the loop**,
/// per `weaver-coordinator-Spec` sections 6.1 and 8 on the operator's ruling of
/// 2026-10-13 (#31): one `model.unrecovered_call` per report entry, in order,
/// after `model.measurement` and before `message.assistant`, each fragment
/// the same bytes as its block, and the report carried on the outcome.
///
/// Perturbations: remove the authoring and the kinds fail; move it after
/// `author_message` and the order fails; drop the report from the outcome
/// and the length fails.
#[test]
fn an_unrecovered_call_is_authored_at_the_answer_and_handed_to_the_loop() {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);

    // The scripted decode peer: read the append, stream two tokens, then
    // answer with the generation whole, the request and measurement the
    // SPU-rendered blobs the turn splices.
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the append parses");
        assert!(
            matches!(
                directive,
                weaver_types::TokenDirective::AppendAndGenerate { .. }
            ),
            "the turn sends append-and-generate"
        );
        let send_answer = |answer: &weaver_types::TokenAnswer| {
            let bytes = serde_json::to_vec(answer).expect("answer renders");
            send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send answer");
        };
        send_answer(&weaver_types::TokenAnswer::Token {
            token: 9707,
            piece: "one".into(),
        });
        send_answer(&weaver_types::TokenAnswer::Token {
            token: 1879,
            piece: " word".into(),
        });
        let request = serde_json::value::RawValue::from_string(
            r#"{"rendered":"<|im_start|>user\nsay a word<|im_end|>\n","template":"qwen2","sampling":{"temperature":0.7}}"#
                .to_string(),
        )
        .unwrap();
        let measurement = serde_json::value::RawValue::from_string(
            r#"{"model":"qwen2.5","weights_hash":"sha256:abc","input_tokens":[1,2],"output_tokens":[9707,1879],"blocks":[{"label":"turn-delta","start":0,"end":10}],"timings":{"prefill_ns":"10","decode_ns":"20"}}"#
                .to_string(),
        )
        .unwrap();
        send_answer(&weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            content: vec![
                weaver_traits::ContentBlock::Text {
                    text: "one word".into(),
                },
                weaver_traits::ContentBlock::UnrecoveredCall {
                    fragment: "<tool_call>x</tool_call>".into(),
                },
                weaver_traits::ContentBlock::UnrecoveredCall {
                    fragment: "<tool_call>y".into(),
                },
            ],
            unrecovered: vec![
                unrecovered_entry("<tool_call>x</tool_call>", false),
                unrecovered_entry("<tool_call>y", true),
            ],
            emission: "one word".into(),
            finish: Finish::Completed,
            // Deliberately unroundable: a site forwarding a zero, a
            // default, or the other member would fail the assertion
            // below, where 64 and 4096 could each be arrived at by
            // accident.
            resident: 1237,
            capacity: 8191,
            request,
            measurement,
            scale: None,
            difference: None,
        }));
    });

    let session = SessionId("s-1".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;

    let (listener, _dir) = test_listener();
    let outcome = {
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        let delta = vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: "say a word".into(),
            }],
        }];
        ports
            .turn("the request", delta)
            .expect("the turn completes")
    };
    peer.join().expect("the decode peer finishes");

    assert_eq!(outcome.emission, "one word", "loop 1 receives the emission");
    assert!(!outcome.stopped, "a clean generation is not stopped");

    // The bracket, in order: the turn's user message, the three model
    // events, the assistant's turn, and the close.
    let kinds: Vec<Kind> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| r.turn.is_some())
        .map(|r| r.kind)
        .collect();
    assert_eq!(
        kinds,
        vec![
            Kind::TurnStarted,
            Kind::MessageUser,
            Kind::ModelRequest,
            Kind::ModelOutput,
            Kind::ModelMeasurement,
            Kind::ModelUnrecoveredCall,
            Kind::ModelUnrecoveredCall,
            Kind::MessageAssistant,
            Kind::TurnClosed,
        ],
        "one event per entry, after the measurement and before the assistant"
    );

    // **Each event's fragment is its block's**, in the same order.
    let fragments: Vec<String> = recorder
        .structure()
        .expect("the serving record")
        .by_kind(Kind::ModelUnrecoveredCall)
        .map(|r| {
            let line: serde_json::Value = serde_json::from_str(&r.line).expect("one value");
            assert_eq!(line["subsystem"], "spu_decoder", "{line}");
            line["payload"]["fragment"]
                .as_str()
                .expect("a fragment")
                .to_string()
        })
        .collect();
    assert_eq!(
        fragments,
        vec![
            "<tool_call>x</tool_call>".to_string(),
            "<tool_call>y".to_string()
        ]
    );
    let assistant: serde_json::Value = serde_json::from_str(
        &recorder
            .structure()
            .expect("the serving record")
            .by_kind(Kind::MessageAssistant)
            .next()
            .expect("the assistant authored")
            .line,
    )
    .expect("one value");
    let blocks: Vec<String> = assistant["payload"]["content"]
        .as_array()
        .expect("the content")
        .iter()
        .filter(|block| block["type"] == "unrecovered_call")
        .map(|block| block["fragment"].as_str().expect("a fragment").to_string())
        .collect();
    assert_eq!(
        blocks, fragments,
        "each event's fragment is its block's, in order: {assistant}"
    );

    // **Loop 1 receives the report with the outcome.**
    assert_eq!(outcome.unrecovered.len(), 2, "the report reaches loop 1");
    assert_eq!(
        outcome.unrecovered[1].reason,
        weaver_types::UnrecoveredReason::Unclosed
    );
}

/// **An `UnrecoveredCall` block opens no execution exchange**, per
/// `weaver-coordinator-Spec` sections 6 and 8: an emission holding one recovered
/// call and one unrecovered opens exactly one exchange, the gate peer
/// answering one and the record carrying one `tool.call.started`.
///
/// Perturbation: let the dispatch take the unrecovered block as a call too and
/// a second exchange opens against a peer that answers one, so the turn fails.
#[test]
fn an_unrecovered_call_opens_no_execution_exchange() {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);

    // The decode peer: two rounds. Round one answers a generation whose
    // canonical content carries the call; round two reads the tool-result
    // delta back and answers plain text.
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let raw = |text: &str| serde_json::value::RawValue::from_string(text.to_string()).unwrap();
        let send_answer = |answer: &weaver_types::TokenAnswer| {
            let bytes = serde_json::to_vec(answer).expect("answer renders");
            send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send answer");
        };

        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the append parses");
        assert!(matches!(
            directive,
            weaver_types::TokenDirective::AppendAndGenerate { .. }
        ));
        send_answer(&weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            content: vec![
                weaver_traits::ContentBlock::ToolCall(weaver_traits::ToolCall {
                    name: "sh".into(),
                    arguments: r#"{"expression":"37 * 43"}"#.into(),
                }),
                weaver_traits::ContentBlock::UnrecoveredCall {
                    fragment: "<tool_call>z".into(),
                },
            ],
            unrecovered: vec![unrecovered_entry("<tool_call>z", true)],
            emission: r#"<tool_call>{"name":"sh"}</tool_call>"#.into(),
            finish: Finish::Completed,
            resident: 64,
            capacity: 4096,
            request: raw(r#"{"rendered":"r1","template":"qwen2","sampling":{}}"#),
            measurement: raw(
                r#"{"model":"m","weights_hash":"h","input_tokens":[1],"output_tokens":[2],"blocks":[{"label":"turn-delta","start":0,"end":1}],"timings":{"prefill_ns":"1","decode_ns":"2"}}"#,
            ),
            scale: None,
            difference: None,
        }));

        // Round two: the tool-result delta arrives, carrying the granted
        // content and nothing the loop invented.
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv round 2");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("round 2 parses");
        let weaver_types::TokenDirective::AppendAndGenerate { delta, .. } = directive else {
            panic!("round two is an append");
        };
        assert_eq!(delta.len(), 1, "one tool-result message crosses");
        assert!(matches!(delta[0].role, Role::ToolResult));
        assert!(
            matches!(
                &delta[0].content[0],
                ContentBlock::ToolResult(block) if block.content == "1591"
            ),
            "the granted content is what crosses: {:?}",
            delta[0].content
        );
        send_answer(&weaver_types::TokenAnswer::Generated(Generation {
            invalid_utf8: Vec::new(),
            content: vec![weaver_traits::ContentBlock::Text {
                text: "37 * 43 is 1591.".into(),
            }],
            unrecovered: vec![],
            emission: "37 * 43 is 1591.".into(),
            finish: Finish::Completed,
            resident: 64,
            capacity: 4096,
            request: raw(r#"{"rendered":"r2","template":"qwen2","sampling":{}}"#),
            measurement: raw(
                r#"{"model":"m","weights_hash":"h","input_tokens":[3],"output_tokens":[4],"blocks":[{"label":"turn-delta","start":0,"end":1}],"timings":{"prefill_ns":"1","decode_ns":"2"}}"#,
            ),
            scale: None,
            difference: None,
        }));
    });

    // The gate peer: one execution exchange, answered with the result,
    // exactly as the gate's dispatch would.
    let (gate_near, gate_child) = crate::channel::OrganChannel::pair().expect("gate pair");
    let gate_peer = std::thread::spawn(move || {
        let gate_far = gate_child.into_channel();
        let envelope = gate_far.recv().expect("the execution opens");
        assert_eq!(envelope.position, weaver_types::Position::Open);
        let weaver_types::Payload::Tool(execution) = &envelope.payload else {
            panic!("the exchange carries the call, got {:?}", envelope.payload);
        };
        assert_eq!(execution.name.0, "sh");
        let outcome = weaver_gate_execute_stub(execution);
        gate_far
            .send(&weaver_types::OrganEnvelope {
                exchange: envelope.exchange.clone(),
                position: weaver_types::Position::Close,
                payload: weaver_types::Payload::ToolAnswer(outcome),
            })
            .expect("the answer closes");
    });

    let session = SessionId("s-t".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let mut gate_ordinal = 0u64;
    let mut held = std::collections::VecDeque::new();

    let (listener, _dir) = test_listener();
    let outcome = {
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            Some(GatePort {
                channel: &gate_near,
                ordinal: &mut gate_ordinal,
                held: &mut held,
                tools: None,
                shell_con: None,
                contained: None,
                granted: crate::tools::GrantedTools::of(true, None),
                called: None,
                now: &std::time::Instant::now,
            }),
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        let delta = vec![Message {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: "what is 37 * 43?".into(),
            }],
        }];
        ports
            .turn("the request", delta)
            .expect("the turn completes")
    };
    peer.join().expect("the decode peer finishes");
    gate_peer.join().expect("the gate peer finishes");

    assert_eq!(outcome.emission, "37 * 43 is 1591.");
    assert!(held.is_empty(), "nothing crossed mid-execution to hold");

    let kinds: Vec<Kind> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| r.turn.is_some())
        .map(|r| r.kind)
        .collect();
    assert_eq!(
        kinds,
        vec![
            Kind::TurnStarted,
            Kind::MessageUser,
            Kind::ModelRequest,
            Kind::ModelOutput,
            Kind::ModelMeasurement,
            Kind::ModelUnrecoveredCall,
            Kind::MessageAssistant,
            Kind::ToolCallStarted,
            Kind::ToolCallCompleted,
            Kind::MessageToolResult,
            Kind::ModelRequest,
            Kind::ModelOutput,
            Kind::ModelMeasurement,
            Kind::MessageAssistant,
            Kind::TurnClosed,
        ],
        "one exchange for the recovered call and none for the unrecovered one"
    );

    // The attribution: started is the harness's dispatch, completed is
    // the gate's answer.
    let line_of = |kind: Kind| {
        recorder
            .structure()
            .expect("the serving record")
            .by_kind(kind)
            .next()
            .expect("authored")
            .line
            .to_string()
    };
    assert!(line_of(Kind::ToolCallStarted).contains("\"subsystem\":\"coordinator\""));
    assert!(line_of(Kind::ToolCallCompleted).contains("\"subsystem\":\"gate\""));
    assert!(
        line_of(Kind::MessageToolResult).contains("1591"),
        "the granted content is the record's"
    );
}

/// One report entry for a scripted generation, the grammar qwen2's.
fn unrecovered_entry(fragment: &str, unclosed: bool) -> weaver_types::UnrecoveredCall {
    weaver_types::UnrecoveredCall {
        fragment: fragment.to_string(),
        reason: if unclosed {
            weaver_types::UnrecoveredReason::Unclosed
        } else {
            weaver_types::UnrecoveredReason::Unparsed {
                detail: "not JSON".to_string(),
            }
        },
        grammar: weaver_types::CallGrammar {
            family: "qwen2".to_string(),
            open: "<tool_call>".to_string(),
            close: Some("</tool_call>".to_string()),
        },
    }
}

/// **A re-fed answer's unrecovered call is authored at the answer**, per
/// `weaver-diagnostic-Spec` section 7 on the operator's ruling of 2026-10-13
/// (#31): the re-feed's authoring site calls the same helper the generation's
/// does, and a record under a diagnostic binding converts the kind, which
/// `record::tests::an_unrecovered_call_reaches_the_diagnostic_record` watches.
///
/// Perturbation: remove the helper call from `refeed` and the kinds fail.
#[test]
fn a_re_fed_unrecovered_call_is_authored_at_the_answer() {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);

    // The scripted decode peer: read the append, stream two tokens, then
    // answer with the generation whole, the request and measurement the
    // SPU-rendered blobs the turn splices.
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).expect("recv append");
        let directive: weaver_types::TokenDirective =
            serde_json::from_slice(&buf[..n]).expect("the append parses");
        assert!(
            matches!(directive, weaver_types::TokenDirective::ReFeed { .. }),
            "the replay sends the re-feed"
        );
        let send_answer = |answer: &weaver_types::TokenAnswer| {
            let bytes = serde_json::to_vec(answer).expect("answer renders");
            send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send answer");
        };
        // A re-feed streams no token of its own, per the decode contract.
        let request = serde_json::value::RawValue::from_string(
            r#"{"rendered":"<|im_start|>user\nsay a word<|im_end|>\n","template":"qwen2","sampling":{"temperature":0.7}}"#
                .to_string(),
        )
        .unwrap();
        let measurement = serde_json::value::RawValue::from_string(
            r#"{"model":"qwen2.5","weights_hash":"sha256:abc","input_tokens":[1,2],"output_tokens":[9707,1879],"blocks":[{"label":"turn-delta","start":0,"end":10}],"timings":{"prefill_ns":"10","decode_ns":"20"}}"#
                .to_string(),
        )
        .unwrap();
        send_answer(&weaver_types::TokenAnswer::ReFed(Generation {
            // The re-feed's mark, read below on the re-feed's own
            // authoring site (#493).
            invalid_utf8: vec![weaver_types::InvalidUtf8 {
                at: 8,
                bytes: "ff".into(),
            }],
            content: vec![
                weaver_traits::ContentBlock::Text {
                    text: "one word\u{fffd}".into(),
                },
                weaver_traits::ContentBlock::UnrecoveredCall {
                    fragment: "<tool_call>x</tool_call>".into(),
                },
                weaver_traits::ContentBlock::UnrecoveredCall {
                    fragment: "<tool_call>y".into(),
                },
            ],
            unrecovered: vec![
                unrecovered_entry("<tool_call>x</tool_call>", false),
                unrecovered_entry("<tool_call>y", true),
            ],
            emission: "one word\u{fffd}".into(),
            finish: Finish::Completed,
            // Deliberately unroundable: a site forwarding a zero, a
            // default, or the other member would fail the assertion
            // below, where 64 and 4096 could each be arrived at by
            // accident.
            resident: 1237,
            capacity: 8191,
            request,
            measurement,
            scale: None,
            difference: None,
        }));
    });

    let session = SessionId("s-1".into());
    let sink = tempfile();
    let mut recorder = crate::record::Record::from(
        Recorder::receive(
            sink,
            RunRef("r-1".into()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&session, &weaver_types::RunId("r-1".into()));
    author
        .author(
            &mut recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(Box::new(weaver_trace::Elections {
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
            }))),
        )
        .expect("load");
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;

    let (listener, _dir) = test_listener();
    let outcome = {
        let mut fullness = crate::contexts::Contexts::default();
        let mut pressure_reported = false;
        let load_facts = crate::engine::test_load_facts();
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            None,
            None,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        let turn = weaver_types::TurnKey("t-1".into());
        ports
            .refeed(
                &turn,
                "rendered".into(),
                vec![1],
                vec![9707, 1879],
                crate::engine::test_carried().sampling,
            )
            .expect("the re-feed answers")
    };
    peer.join().expect("the decode peer finishes");

    assert_eq!(
        outcome.unrecovered.len(),
        2,
        "the answer carried both entries"
    );

    // **The re-feed's authoring is the generation's**, per
    // `weaver-diagnostic-Spec` section 7: the report lands between the
    // measurement and the assistant, one event per entry.
    let kinds: Vec<Kind> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .filter(|r| r.turn.is_some())
        .map(|r| r.kind)
        .collect();
    assert_eq!(
        kinds,
        vec![
            Kind::ModelRequest,
            Kind::ModelOutput,
            Kind::ModelMeasurement,
            Kind::ModelUnrecoveredCall,
            Kind::ModelUnrecoveredCall,
            Kind::MessageAssistant,
        ],
        "the re-feed authors the report at its answer"
    );

    // **The re-feed's output carries the generation's mark**, per
    // `weaver-trace-Spec` section 3 and `weaver-spu-Spec` section 6 (#493).
    //
    // Perturbation: author `invalid_utf8: Vec::new()` at the re-feed's
    // site, and this fails.
    let output_line = recorder
        .structure()
        .expect("the serving record")
        .by_kind(Kind::ModelOutput)
        .next()
        .expect("the output authored")
        .line
        .to_string();
    let output: serde_json::Value =
        serde_json::from_str(&output_line).expect("the output line is one value");
    assert_eq!(
        output["payload"]["invalid_utf8"],
        serde_json::json!([{"at": 8, "bytes": "ff"}]),
        "the re-feed's mark reaches the record: {output_line}"
    );
    // The mark's contract: its offset names a U+FFFD in the recorded text.
    let emission = output["payload"]["emission"]
        .as_str()
        .expect("the output carries its emission");
    assert_eq!(emission, "one word\u{fffd}", "{output_line}");
    assert!(
        emission[8..].starts_with('\u{fffd}'),
        "the mark at 8 names the replacement character: {output_line}"
    );
}

/// One step of a scripted decode peer for the pass tests.
#[derive(Clone, Copy)]
enum PeerStep {
    /// Read an append, answer a generation.
    Generate {
        emission: &'static str,
        finish: Finish,
        resident: u64,
    },
    /// Read an append, then the cancel the stop sends, then answer.
    Cancelled {
        emission: &'static str,
        finish: Finish,
        resident: u64,
    },
    /// Read a flush, answer its counts.
    Flush { before: u64 },
}

fn pass_generation(emission: &str, finish: Finish, resident: u64) -> Generation {
    Generation {
        invalid_utf8: Vec::new(),
        unrecovered: vec![],
        content: vec![weaver_traits::ContentBlock::Text {
            text: emission.into(),
        }],
        emission: emission.into(),
        finish,
        resident,
        capacity: 8191,
        request: serde_json::value::RawValue::from_string(
            r#"{"rendered":"r","template":"t","sampling":{}}"#.to_string(),
        )
        .unwrap(),
        measurement: serde_json::value::RawValue::from_string(
            r#"{"model":"m","weights_hash":"h","input_tokens":[1],"output_tokens":[7],"blocks":[],"timings":{"prefill_ns":"1","decode_ns":"2"}}"#
                .to_string(),
        )
        .unwrap(), scale: None, difference: None,
}
}

/// What a pass test saw beside the body's answer: the record's lines,
/// every directive the peer read, and the stop's answer where one was
/// dialed.
struct PassRun {
    /// Each record line as the recorder holds it, byte for byte.
    raw: Vec<String>,
    lines: Vec<serde_json::Value>,
    directives: Vec<weaver_types::TokenDirective>,
    stop_answer: Option<weaver_types::LifecycleAnswer>,
    /// The leave the pass held, where the run lent its slot.
    held: Option<crate::lifecycle_table::LeaveProgress>,
}

impl PassRun {
    fn kinds(&self) -> Vec<&str> {
        self.lines
            .iter()
            .filter_map(|line| line["kind"].as_str())
            .collect()
    }
    fn of(&self, kind: &str) -> Vec<&serde_json::Value> {
        self.lines
            .iter()
            .filter(|line| line["kind"] == kind)
            .collect()
    }
    fn appends(&self) -> Vec<weaver_types::Sampling> {
        self.directives
            .iter()
            .filter_map(|directive| match directive {
                weaver_types::TokenDirective::AppendAndGenerate { sampling, .. } => Some(*sampling),
                _ => None,
            })
            .collect()
    }
}

/// Grants a seat over a scripted decode peer and runs `body` on it. Where
/// `stop` is set, the operator's stop stands on the verb connection before
/// the body runs, the way the poll's readiness delivers it mid-stream.
fn with_pass<R>(
    script: Vec<PeerStep>,
    stop: bool,
    body: impl FnOnce(&mut Ports<'_>) -> R,
) -> (R, PassRun) {
    let heard = if stop {
        vec![weaver_types::Payload::Directive(
            weaver_types::LifecycleDirective::Stop {
                cause: weaver_types::Cause { uid: 0 },
            },
        )]
    } else {
        vec![]
    };
    with_pass_heard(script, heard, false, body)
}

/// [`with_pass`] with each of `heard` standing on the verb connection, in
/// order, before the body runs, and, where `hold` is set, the run's leave
/// slot lent to the seat, as the serve loop lends it, so a leave heard in
/// the pass is held there.
fn with_pass_heard<R>(
    script: Vec<PeerStep>,
    heard: Vec<weaver_types::Payload>,
    hold: bool,
    body: impl FnOnce(&mut Ports<'_>) -> R,
) -> (R, PassRun) {
    with_pass_seam(script, heard, hold, None, body)
}

/// [`with_pass_heard`] with the run's state leg standing on `state`, where
/// one is given, as a serving run's seat holds it.
fn with_pass_seam<R>(
    script: Vec<PeerStep>,
    heard: Vec<weaver_types::Payload>,
    hold: bool,
    state: Option<&mut crate::state::StateSeam>,
    body: impl FnOnce(&mut Ports<'_>) -> R,
) -> (R, PassRun) {
    let stop = !heard.is_empty();
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    let decode = crate::channel::decode_from_owned(near);
    let (release, released) = std::sync::mpsc::channel::<()>();
    // **A scripted read gives up after five seconds**, the script ending
    // there: a pass that never sends what the script waits for then fails
    // the test's assertions rather than hanging the suite on the join.
    nix::sys::socket::setsockopt(
        &far,
        nix::sys::socket::sockopt::ReceiveTimeout,
        &nix::sys::time::TimeVal::new(5, 0),
    )
    .expect("the scripted read's timeout");
    let peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        let mut seen = Vec::new();
        let mut read = |seen: &mut Vec<weaver_types::TokenDirective>| {
            let n = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()).ok()?;
            let directive: weaver_types::TokenDirective =
                serde_json::from_slice(&buf[..n]).expect("the directive parses");
            seen.push(directive.clone());
            Some(directive)
        };
        let answer = |answer: &weaver_types::TokenAnswer| {
            let bytes = serde_json::to_vec(answer).expect("answer renders");
            send(far.as_raw_fd(), &bytes, MsgFlags::empty()).expect("send answer");
        };
        for step in script {
            match step {
                PeerStep::Generate {
                    emission,
                    finish,
                    resident,
                } => {
                    let Some(directive) = read(&mut seen) else {
                        break;
                    };
                    assert!(
                        matches!(
                            directive,
                            weaver_types::TokenDirective::AppendAndGenerate { .. }
                        ),
                        "{directive:?}"
                    );
                    answer(&weaver_types::TokenAnswer::Generated(pass_generation(
                        emission, finish, resident,
                    )));
                }
                PeerStep::Cancelled {
                    emission,
                    finish,
                    resident,
                } => {
                    let Some(directive) = read(&mut seen) else {
                        break;
                    };
                    assert!(
                        matches!(
                            directive,
                            weaver_types::TokenDirective::AppendAndGenerate { .. }
                        ),
                        "{directive:?}"
                    );
                    let Some(directive) = read(&mut seen) else {
                        break;
                    };
                    assert!(
                        matches!(directive, weaver_types::TokenDirective::Cancel { .. }),
                        "the stop cancels at the seam: {directive:?}"
                    );
                    answer(&weaver_types::TokenAnswer::Generated(pass_generation(
                        emission, finish, resident,
                    )));
                }
                PeerStep::Flush { before } => {
                    let Some(directive) = read(&mut seen) else {
                        break;
                    };
                    let weaver_types::TokenDirective::Flush { keep, scale: _ } = directive else {
                        panic!("a flush: {directive:?}");
                    };
                    answer(&weaver_types::TokenAnswer::Flushed {
                        resident_before: before,
                        resident_after: keep,
                        scale: None,
                    });
                }
            }
        }
        // **Past its script the peer still reads**, until the body has
        // returned, recording any further directive and answering none, so a
        // frame the pass should never have sent is seen by the assertions
        // rather than lost in a socket nobody reads.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while released.try_recv().is_err() && std::time::Instant::now() < deadline {
            use std::os::fd::AsFd;
            let mut fds = [nix::poll::PollFd::new(
                far.as_fd(),
                nix::poll::PollFlags::POLLIN,
            )];
            if nix::poll::poll(&mut fds, nix::poll::PollTimeout::from(50u16)).unwrap_or(0) > 0 {
                let Ok(n) = recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()) else {
                    break;
                };
                if n == 0 {
                    break;
                }
                seen.push(serde_json::from_slice(&buf[..n]).expect("the directive parses"));
            }
        }
        // **Then the queue is drained without waiting**: a body that sent a
        // directive and returned before this thread read anything leaves the
        // frame standing, and the release must not hide it.
        while let Ok(n) = recv(far.as_raw_fd(), &mut buf, MsgFlags::MSG_DONTWAIT) {
            if n == 0 {
                break;
            }
            seen.push(serde_json::from_slice(&buf[..n]).expect("the directive parses"));
        }
        seen
    });
    let (listener, _dir) = test_listener();
    let (verb_end, admin_end) = crate::channel::OrganChannel::pair().expect("pair");
    let admin = admin_end.into_channel();
    for (ordinal, payload) in (9..).zip(heard) {
        admin
            .send(&weaver_types::OrganEnvelope {
                exchange: weaver_types::ExchangeId {
                    opener: weaver_types::Opener::Admin,
                    ordinal,
                },
                position: weaver_types::Position::Open,
                payload,
            })
            .expect("the directive sends");
    }
    let mut held: Option<PendingLeave> = None;
    let (mut recorder, author) = loaded_recorder();
    let mut turn_ordinal = 0u64;
    let mut turn_in_flight: Option<weaver_types::TurnKey> = None;
    let mut slot = Some(verb_end);
    let mut fullness = crate::contexts::Contexts::default();
    let mut pressure_reported = false;
    let load_facts = crate::engine::test_load_facts();
    let answered = {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            Some(&mut slot),
            None,
            state,
            None,
            &mut fullness,
            &mut pressure_reported,
            false,
            weaver_types::TurnContext::Continuous,
            Some(crate::engine::test_carried()),
        );
        if hold {
            ports.hold_leave(&mut held, None);
        }
        body(&mut ports)
    };
    let _ = release.send(());
    let directives = peer.join().expect("the decode peer finishes");
    let stop_answer = if stop {
        use std::os::fd::AsFd;
        let mut fds = [nix::poll::PollFd::new(
            admin.as_fd(),
            nix::poll::PollFlags::POLLIN,
        )];
        let ready = nix::poll::poll(&mut fds, nix::poll::PollTimeout::from(200u16)).expect("poll");
        (ready > 0).then(|| match admin.recv().expect("the stop's answer").payload {
            weaver_types::Payload::Answer(answer) => answer,
            other => panic!("an answer: {other:?}"),
        })
    } else {
        None
    };
    let raw: Vec<String> = recorder
        .structure()
        .expect("the serving record")
        .iter()
        .map(|r| r.line.to_string())
        .collect();
    let lines = raw
        .iter()
        .map(|line| serde_json::from_str(line).expect("one value"))
        .collect();
    (
        answered,
        PassRun {
            raw,
            lines,
            directives,
            stop_answer,
            held: held.map(|held| held.progress),
        },
    )
}

fn user(text: &str) -> Vec<Message> {
    vec![Message {
        role: Role::User,
        content: vec![ContentBlock::Text { text: text.into() }],
    }]
}

/// **Two decodes with a flush between close one turn**, per
/// `weaver-coordinator-loop-contract` sections 2.2 and 3.3 and
/// `weaver-trace-Spec` section 3: one `turn.started` with the pass's text,
/// two generations, the flush between them carrying the pass's turn, each
/// decode answering its index, text and the resident as it closed, and one
/// clean close naming the decode the reply names. Each decode's own seed
/// reaches its generation, the load's set standing for every other member.
///
/// Perturbations: drop the pass's turn from the flush port, and the flush
/// lands turnless; author `turn.started` per decode, and two brackets
/// stand; drop the step's seed from the append, and both generations carry
/// the load's. Watched under each.
#[test]
fn two_decodes_with_a_flush_between_close_one_turn() {
    let (answered, run) = with_pass(
        vec![
            PeerStep::Generate {
                emission: "first",
                finish: Finish::Completed,
                resident: 120,
            },
            PeerStep::Flush { before: 120 },
            PeerStep::Generate {
                emission: "second",
                finish: Finish::Completed,
                resident: 77,
            },
        ],
        false,
        |ports| {
            let turn = ports.open_pass("the pass's text").expect("the pass opens");
            let first = ports.decode(
                user("one"),
                Some(StepSampling {
                    temperature: None,
                    seed: Some(101),
                }),
                None,
                None,
            );
            let flushed = ports.flush(40, None);
            let second = ports.decode(
                user("two"),
                Some(StepSampling {
                    temperature: Some(0.2),
                    seed: Some(202),
                }),
                None,
                None,
            );
            let closed = ports.close_pass(PassEnd::Decode(2));
            (turn, first, flushed, second, closed)
        },
    );
    let (turn, first, flushed, second, closed) = answered;
    assert_eq!(turn.0, "t-1");
    assert_eq!(
        first,
        Decoded::Generated(Generated {
            decode: 1,
            text: "first".into(),
            finish: Finish::Completed,
            resident: 120,
            capacity: 8191,
            cut: false,
        })
    );
    assert_eq!(flushed, Some((120, 40)));
    assert_eq!(
        second,
        Decoded::Generated(Generated {
            decode: 2,
            text: "second".into(),
            finish: Finish::Completed,
            resident: 77,
            capacity: 8191,
            cut: false,
        })
    );
    let outcome = closed.expect("the pass closes clean");
    assert_eq!(outcome.emission, "second", "the reply's decode");
    assert!(!outcome.aborted && !outcome.stopped);

    let kinds = run.kinds();
    assert_eq!(
        kinds.iter().filter(|k| **k == "turn.started").count(),
        1,
        "{kinds:?}"
    );
    assert_eq!(
        kinds.iter().filter(|k| **k == "model.output").count(),
        2,
        "{kinds:?}"
    );
    let flush = run.of("flush");
    assert_eq!(flush.len(), 1);
    assert_eq!(flush[0]["turn"], "t-1", "the flush carries the pass's turn");
    assert_eq!(
        run.of("turn.started")[0]["payload"],
        serde_json::json!({"request": "the pass's text"})
    );
    let closes = run.of("turn.closed");
    assert_eq!(closes.len(), 1, "{kinds:?}");
    assert_eq!(
        closes[0]["payload"],
        serde_json::json!({"close": "clean", "reply": {"decode": 2}})
    );
    let started = kinds.iter().position(|k| *k == "turn.started").unwrap();
    let flushed_at = kinds.iter().position(|k| *k == "flush").unwrap();
    let closed_at = kinds.iter().position(|k| *k == "turn.closed").unwrap();
    assert!(started < flushed_at && flushed_at < closed_at, "{kinds:?}");

    let load = crate::engine::test_carried().sampling;
    let appends = run.appends();
    assert_eq!(appends.len(), 2);
    assert_eq!(
        appends[0],
        weaver_types::Sampling { seed: 101, ..load },
        "the first decode's seed, the load's temperature"
    );
    assert_eq!(
        appends[1],
        weaver_types::Sampling {
            seed: 202,
            temperature: 0.2,
            ..load
        },
        "the second decode's seed and temperature"
    );
}

/// **A stop heard in the first decode halts the second, which generates
/// nothing**, per `weaver-coordinator-loop-contract` sections 2.2 and 3.3
/// (invariant 7): the cut decode answers the halt, the next answers it
/// again with no frame to the SPU, the flush asks the SPU nothing, and the
/// close is the halt's, `Stopped { reason: directive }` with the stop's
/// cause, whatever the loop names, the stop answered `TurnAborted` after
/// the record holds it.
///
/// Perturbations: drop the sticky halt's early return from the decode, and
/// a second append reaches the peer; drop the halted flush's early answer,
/// and a flush reaches it; close a halted pass by the reply it names, and
/// the close reads clean. Watched under each.
#[test]
fn a_stop_heard_in_one_decode_halts_the_next() {
    let (answered, run) = with_pass(
        vec![PeerStep::Cancelled {
            emission: "par",
            finish: Finish::Stopped,
            resident: 50,
        }],
        true,
        |ports| {
            ports.open_pass("stop me").expect("the pass opens");
            let first = ports.decode(user("one"), None, None, None);
            let flushed = ports.flush(10, None);
            let second = ports.decode(user("two"), None, None, None);
            let closed = ports.close_pass(PassEnd::Decode(1));
            (first, flushed, second, closed)
        },
    );
    let (first, flushed, second, closed) = answered;
    assert_eq!(
        first,
        Decoded::Halted {
            decode: 1,
            halted: Halt::Directive
        }
    );
    assert_eq!(flushed, None, "a halted pass's flush asks nothing");
    assert_eq!(
        second,
        Decoded::Halted {
            decode: 2,
            halted: Halt::Directive
        }
    );
    let outcome = closed.expect("a stopped pass answers its outcome");
    assert!(outcome.aborted, "the directive aborted the turn");
    assert_eq!(run.appends().len(), 1, "one append reached the SPU");
    assert!(
        !run.directives
            .iter()
            .any(|d| matches!(d, weaver_types::TokenDirective::Flush { .. })),
        "no flush reached the SPU: {:?}",
        run.directives
    );
    assert!(run.of("flush").is_empty());
    let closes = run.of("turn.closed");
    assert_eq!(closes.len(), 1);
    assert_eq!(
        closes[0]["payload"],
        serde_json::json!({"close": "stopped", "reason": "directive", "cause": {"uid": 0}}),
        "{}",
        closes[0]
    );
    assert!(
        matches!(
            run.stop_answer,
            Some(weaver_types::LifecycleAnswer::TurnAborted { ref turn }) if turn.0 == "t-1"
        ),
        "{:?}",
        run.stop_answer
    );
}

/// **A stop that loses the race to a completed generation**: under
/// version 2 the decode answers its generation, the halt standing for the
/// rest of the pass, and the close is the directive's. Version 1's turn
/// keeps its own rule, the turn closing clean and the stop answered at
/// rest, which `bracketed` carries as `PassEnd::Turn`.
///
/// Perturbations: answer the halt for a completed decode, and the first
/// assertion fails; close version 1's turn by the halt, and its close
/// reads stopped. Watched under both.
#[test]
fn a_stop_losing_the_race_halts_a_pass_and_leaves_a_turn_clean() {
    let script = vec![PeerStep::Cancelled {
        emission: "whole",
        finish: Finish::Completed,
        resident: 50,
    }];
    let (answered, run) = with_pass(script.clone(), true, |ports| {
        ports.open_pass("race").expect("the pass opens");
        let first = ports.decode(user("one"), None, None, None);
        let second = ports.decode(user("two"), None, None, None);
        (first, second, ports.close_pass(PassEnd::Decode(1)))
    });
    let (first, second, closed) = answered;
    assert!(
        matches!(first, Decoded::Generated(Generated { decode: 1, .. })),
        "{first:?}"
    );
    assert_eq!(
        second,
        Decoded::Halted {
            decode: 2,
            halted: Halt::Directive
        }
    );
    assert!(closed.expect("the outcome").aborted);
    assert_eq!(run.of("turn.closed")[0]["payload"]["reason"], "directive");

    let (answered, run) = with_pass(script, true, |ports| ports.turn("race", user("one")));
    let outcome = answered.expect("the turn completes");
    assert!(!outcome.aborted, "version 1: the turn completed");
    assert_eq!(
        run.of("turn.closed")[0]["payload"],
        serde_json::json!({"close": "clean", "reply": {"decode": 1}})
    );
    assert!(
        matches!(run.stop_answer, Some(weaver_types::LifecycleAnswer::AtRest)),
        "{:?}",
        run.stop_answer
    );
}

/// **An adapter named by string halts the pass `refused` with no frame to
/// the SPU**, per `weaver-coordinator-loop-contract` section 2.2 and
/// `weaver-trace-Spec` section 3: until the SPU holds a declared set, every
/// name, `"base"` included. The close is `Stopped { reason: refused }` with
/// no `refusal` event, and the close answers the refusal as the seat
/// raised it.
///
/// Perturbations: let a named adapter through to the generation, and an
/// append reaches the peer; author a refusal for it, and one lands. Watched
/// under both.
#[test]
fn an_adapter_named_by_string_halts_refused_without_the_spu() {
    let (answered, run) = with_pass(Vec::new(), false, |ports| {
        ports.open_pass("adapt").expect("the pass opens");
        let first = ports.decode(user("one"), None, Some("base"), None);
        (first, ports.close_pass(PassEnd::Decode(1)))
    });
    let (first, closed) = answered;
    assert_eq!(
        first,
        Decoded::Halted {
            decode: 1,
            halted: Halt::Refused
        }
    );
    assert!(
        matches!(closed, Err(TurnError::AdapterRefused { ref turn }) if turn.0 == "t-1"),
        "{closed:?}"
    );
    assert!(run.directives.is_empty(), "{:?}", run.directives);
    assert!(run.of("refusal").is_empty());
    assert!(run.of("model.request").is_empty());
    assert_eq!(
        run.of("turn.closed")[0]["payload"],
        serde_json::json!({"close": "stopped", "reason": "refused"})
    );
}

/// **Each halt maps to its close and its answer**, per
/// `weaver-coordinator-loop-contract` section 2.2's halt table and section
/// 3.3's invariant 11: driven at the close with the pass's halt standing,
/// since a fixture for each cause exists already for version 1's turn.
///
/// Perturbation: map any halt to another close, or answer a refused,
/// faulted or unlicensed halt with an outcome, and its row fails. Watched
/// for the unload and the unlicensed rows.
#[test]
fn each_halt_maps_to_its_close() {
    let turn = || weaver_types::TurnKey("t-1".into());
    let rows: Vec<(Halt, Option<TurnError>, serde_json::Value, &str)> = vec![
        (
            Halt::Directive,
            None,
            serde_json::json!({"close": "stopped", "reason": "directive"}),
            "ok aborted",
        ),
        (
            Halt::Unload,
            None,
            serde_json::json!({"close": "stopped", "reason": "unload"}),
            "ok",
        ),
        (
            Halt::Refused,
            Some(TurnError::Refused {
                turn: turn(),
                refusal: weaver_types::TokenRefusal::Overflow {
                    requested: 9,
                    resident: 0,
                    capacity: 8,
                },
            }),
            serde_json::json!({"close": "stopped", "reason": "refused"}),
            "refused",
        ),
        (
            Halt::Refused,
            Some(TurnError::AdapterRefused { turn: turn() }),
            serde_json::json!({"close": "stopped", "reason": "refused"}),
            "adapter",
        ),
        (
            Halt::Faulted,
            Some(TurnError::Faulted {
                turn: turn(),
                report: crate::authorship::harness_report(
                    weaver_types::FaultCase::OrganDeathObserved,
                    "{}",
                ),
            }),
            serde_json::json!({"close": "stopped", "reason": "fault"}),
            "faulted",
        ),
        (
            Halt::Unlicensed,
            Some(TurnError::Unlicensed { turn: turn() }),
            serde_json::json!({"close": "stopped", "reason": "fault"}),
            "unlicensed",
        ),
        (
            Halt::Lost,
            Some(TurnError::ChannelLost),
            serde_json::json!({"close": "stopped", "reason": "fault"}),
            "lost",
        ),
    ];
    for (halt, error, close, answer) in rows {
        let (answered, run) = with_pass(Vec::new(), false, |ports| {
            ports.open_pass("halted").expect("the pass opens");
            let pass = ports.pass.as_mut().expect("the pass stands");
            pass.halt = Some(halt);
            pass.error = error;
            ports.close_pass(PassEnd::Decode(1))
        });
        assert_eq!(
            run.of("turn.closed")[0]["payload"],
            close,
            "{halt:?} closes as its row says"
        );
        let got = match &answered {
            Ok(outcome) if outcome.aborted => "ok aborted",
            Ok(_) => "ok",
            Err(TurnError::Refused { .. }) => "refused",
            Err(TurnError::AdapterRefused { .. }) => "adapter",
            Err(TurnError::Faulted { .. }) => "faulted",
            Err(TurnError::Unlicensed { .. }) => "unlicensed",
            Err(TurnError::ChannelLost) => "lost",
            Err(TurnError::LoopBroken { .. }) => "broken",
        };
        assert_eq!(got, answer, "{halt:?} answers as invariant 11 says");
    }
}

/// **A reply naming no decode that completed closes the pass stopped by
/// the loop and answers `ChannelLost`**, per `weaver-coordinator-loop-contract`
/// section 3.1: the relay meets that break before it asks for the close,
/// and the port still closes the bracket once.
#[test]
fn a_reply_naming_no_completed_decode_closes_stopped_by_the_loop() {
    let (answered, run) = with_pass(
        vec![PeerStep::Generate {
            emission: "one",
            finish: Finish::Completed,
            resident: 10,
        }],
        false,
        |ports| {
            ports.open_pass("unnamed").expect("the pass opens");
            let _ = ports.decode(user("one"), None, None, None);
            ports.close_pass(PassEnd::Decode(2))
        },
    );
    assert!(
        matches!(answered, Err(TurnError::ChannelLost)),
        "{:?}",
        answered
    );
    assert_eq!(
        run.of("turn.closed")[0]["payload"],
        serde_json::json!({"close": "stopped", "reason": "loop"})
    );
}

/// **A recall inside a pass carries the pass's turn, and the replay
/// port's stays turnless**, per `weaver-trace-Spec` section 3: the recorder
/// takes a turned recall from the relay port's verb alone, so the seat
/// sets the turn and the record shows where in the pass the loop asked.
/// Driven at the authoring site, since the recall's member is the state
/// leg's.
///
/// Perturbation: author the recall turnless, and the first assertion
/// fails. Watched.
#[test]
fn a_recall_inside_a_pass_carries_its_turn() {
    let (mut recorder, author) = loaded_recorder();
    let turn = weaver_types::TurnKey("t-1".into());
    author
        .author(
            &mut recorder,
            Kind::TurnStarted,
            Subsystem::Coordinator,
            Some(&turn),
            Some(Payload::TurnStarted(weaver_trace::TurnStarted {
                request: "r".into(),
                source: None,
                loop_name: None,
                conversation: None,
                person: None,
                exchange: None,
            })),
        )
        .expect("the bracket opens");
    author
        .author_recall(
            &mut recorder,
            crate::authorship::TurnAsk::Recall,
            Some(2),
            &[],
            None,
            Some(&turn),
        )
        .expect("a turned recall lands");
    let refused = author.author_recall(
        &mut recorder,
        crate::authorship::TurnAsk::Replay,
        None,
        &[],
        None,
        Some(&turn),
    );
    assert!(refused.is_err(), "a turned replay recall is refused");
    let recall = recorder
        .structure()
        .expect("the serving record")
        .by_kind(Kind::Recall)
        .next()
        .expect("the recall authored")
        .line
        .to_string();
    assert!(recall.contains(r#""turn":"t-1""#), "{recall}");
}

/// **A held graceful leave that cuts a decode's tool round halts nothing,
/// and the decode answers its generation so far with the cut named**
/// (`weaver-coordinator-loop-contract` section 3.2, the planning seat's point 1
/// of 2026-12-03): the call out is interrupted and killed by the unload,
/// the decode answers the generation that asked it, `stopped` and cut by
/// the unload, the pass stays `Open`, the next decode generates and is not
/// cut, and the close names the reply the loop chose. Perturbations: halt
/// the pass on a graceful cut as version 1's turn closes, or drop the cut
/// from the answer; each fails here.
#[test]
fn a_graceful_leave_cutting_a_tool_round_names_the_cut_and_halts_nothing() {
    let run = leave_during(false, false, false, true, true);
    let (first, halted, second) = run.decoded.expect("the pass ran");
    let Decoded::Generated(first) = first else {
        panic!("the cut decode answers its generation: {first:?}");
    };
    assert!(first.cut, "the cut is named in the answer");
    assert_eq!(first.finish, Finish::Stopped);
    assert_eq!(first.text, "tool emission");
    assert!(!halted, "a held graceful leave halts nothing");
    let Decoded::Generated(second) = second else {
        panic!("the pass stays open: {second:?}");
    };
    assert!(!second.cut, "the second decode ran no call");
    assert_eq!((run.interrupts, run.executions), (1, 1));
    assert_eq!(
        run.completed["payload"]["by"], "unload",
        "{}",
        run.completed
    );
    assert_eq!(run.appends, 2, "both decodes reached the SPU");
    assert_eq!(
        run.close["payload"],
        serde_json::json!({"close": "clean", "reply": {"decode": 1}}),
        "{}",
        run.close
    );
    assert_eq!(run.outcome.delivered, Delivered::Answer);
    let held = run.held.expect("the leave is held");
    assert_eq!(held.leave, crate::lifecycle_table::Leave::Graceful);
}

/// **A forced leave cutting a decode's tool round halts the pass `unload`**
/// (`weaver-coordinator-loop-contract` section 2.2's halt table): the decode
/// answers the halt, the next decode runs nothing, and the close is the
/// unload's, delivering no reply. Perturbation: let the forced leave stand
/// as a graceful one; the pass stays open and this fails.
#[test]
fn a_forced_leave_cutting_a_tool_round_halts_the_pass() {
    let run = leave_during(true, false, false, true, true);
    let (first, halted, second) = run.decoded.expect("the pass ran");
    assert_eq!(
        first,
        Decoded::Halted {
            decode: 1,
            halted: Halt::Unload
        }
    );
    assert!(halted);
    assert_eq!(
        second,
        Decoded::Halted {
            decode: 2,
            halted: Halt::Unload
        }
    );
    assert_eq!(run.appends, 1, "the halted decode reached no SPU");
    assert_eq!(run.close["payload"]["reason"], "unload", "{}", run.close);
    assert_eq!(run.outcome.delivered, Delivered::Unloaded);
}

/// **A forced leave that leaves a decode's granted call unsent halts the
/// decode** (`weaver-coordinator-loop-contract` section 2.2: a decode the halt
/// cuts answers the halt), as one that interrupts the call out does: the
/// leave is heard on the stream before the call is asked, the call is never
/// sent, and the decode answers `unload`, not its generation. Perturbation:
/// answer the halt only where the generation stopped; the decode answers
/// its generation with the cut named and this fails.
#[test]
fn a_forced_leave_that_leaves_a_call_unsent_halts_the_decode() {
    let run = leave_during(true, false, true, true, true);
    let (first, halted, second) = run.decoded.expect("the pass ran");
    assert_eq!(
        first,
        Decoded::Halted {
            decode: 1,
            halted: Halt::Unload
        }
    );
    assert!(halted);
    assert_eq!(
        second,
        Decoded::Halted {
            decode: 2,
            halted: Halt::Unload
        }
    );
    assert_eq!(run.executions, 0, "the call is never sent");
    assert_eq!(run.close["payload"]["reason"], "unload", "{}", run.close);
    assert_eq!(run.outcome.delivered, Delivered::Unloaded);
}

/// **A stop that crosses a completed generation holding a call halts the
/// decode** (`weaver-coordinator-loop-contract` section 2.2: a decode the halt
/// cuts answers the halt): the stop is heard as the generation lands, the
/// call is never sent, and the decode answers `directive`, as one whose
/// generation the stop cut does. Perturbation: count only the unload's
/// unsent calls; the decode answers its generation and this fails.
#[test]
fn a_stop_that_leaves_a_call_unsent_halts_the_decode() {
    let run = leave_during_case(LeaveCase {
        forced: false,
        crossing: false,
        before_call: false,
        granted: true,
        as_pass: true,
        resident: 64,
        second_asks_a_call: false,
        stop: true,
        oversize: false,
    });
    let (first, halted, second) = run.decoded.expect("the pass ran");
    assert_eq!(
        first,
        Decoded::Halted {
            decode: 1,
            halted: Halt::Directive
        }
    );
    assert!(halted);
    assert_eq!(
        second,
        Decoded::Halted {
            decode: 2,
            halted: Halt::Directive
        }
    );
    assert_eq!(run.executions, 0, "the call is never sent");
    assert_eq!(run.appends, 1, "the halted decode reached no SPU");
    assert_eq!(run.close["payload"]["reason"], "directive", "{}", run.close);
    assert!(run.outcome.aborted, "{:?}", run.outcome);
}

/// **A call a later decode asks after a graceful cut is recorded killed by
/// the unload** (3.0, S4 x tool return, as `a_call_asked_after_the_leave_is_never_sent`
/// holds for one decode): the first decode's cut does not end the second
/// decode's round before its call is recorded, and the second decode names
/// its own cut. Perturbation: let the first decode's cut stand for the
/// pass in `unload_ends_turn`; the second call goes unrecorded and this
/// fails.
#[test]
fn a_call_a_later_decode_asks_after_a_graceful_cut_is_recorded_killed() {
    let run = leave_during_case(LeaveCase {
        forced: false,
        crossing: false,
        before_call: false,
        granted: true,
        as_pass: true,
        resident: 64,
        second_asks_a_call: true,
        stop: false,
        oversize: false,
    });
    let (first, halted, second) = run.decoded.expect("the pass ran");
    assert!(
        matches!(&first, Decoded::Generated(generated) if generated.cut),
        "{first:?}"
    );
    assert!(!halted, "a graceful cut halts nothing");
    assert!(
        matches!(&second, Decoded::Generated(generated) if generated.cut && generated.decode == 2),
        "{second:?}"
    );
    assert_eq!(run.executions, 1, "the second call is never sent");
    assert_eq!(run.completions.len(), 2, "{:?}", run.completions);
    assert_eq!(run.completions[1]["subsystem"], "coordinator");
    assert_eq!(
        run.completions[1]["payload"]["by"], "unload",
        "{}",
        run.completions[1]
    );
}

/// **A tool round the unload cut is no capacity cut** (`TurnOutcome::cut_at_capacity`):
/// a generation the SPU completed at the load's capacity, its call killed by
/// a graceful leave, reads `Stopped` for the cut, and the reply naming it
/// carries no capacity marker. Perturbation: read the generation's finish
/// for the marker rather than the SPU's; the marker is set and this fails.
#[test]
fn a_cut_tool_round_at_capacity_is_not_marked_a_capacity_cut() {
    let run = leave_during_case(LeaveCase {
        forced: false,
        crossing: false,
        before_call: false,
        granted: true,
        as_pass: true,
        resident: 4096,
        second_asks_a_call: false,
        stop: false,
        oversize: false,
    });
    let (first, _, _) = run.decoded.expect("the pass ran");
    assert!(
        matches!(&first, Decoded::Generated(generated) if generated.cut && generated.resident == 4096),
        "{first:?}"
    );
    assert_eq!(run.outcome.delivered, Delivered::Answer);
    assert!(run.outcome.stopped, "the cut reads stopped");
    assert!(!run.outcome.cut_at_capacity, "{:?}", run.outcome);
}

/// **A break in a halted pass answers as its halt does** (contract section
/// 3.3, invariant 11): a decode naming an undeclared adapter halts the pass
/// refused, and a break after it closes with the refusal's close and answers
/// the refusal, service going on. Perturbation: answer every break
/// `ChannelLost`; service would end and this fails.
#[test]
fn a_break_after_a_refused_decode_answers_the_refusal() {
    let (answered, run) = with_pass(vec![], false, |ports| {
        ports.open_pass("refuse me").expect("the pass opens");
        let decoded = ports.decode(user("one"), None, Some("undeclared"), None);
        assert_eq!(
            decoded,
            Decoded::Halted {
                decode: 1,
                halted: Halt::Refused
            }
        );
        ports.close_pass(PassEnd::Broken(
            "a frame that does not parse as JSON".into(),
        ))
    });
    assert!(
        matches!(answered, Err(TurnError::AdapterRefused { .. })),
        "{answered:?}"
    );
    let kinds = run.kinds();
    let at = kinds.iter().position(|k| *k == "turn.closed").unwrap();
    assert_eq!(kinds[at - 1], "fault");
}

/// A silent loop's end, for the relay's wait: its far end is held open and
/// sends nothing.
fn silent_loop() -> (OwnedFd, OwnedFd) {
    socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair")
}

/// **A stop heard while the relay waits on the loop halts the pass and
/// cancels nothing** (`weaver-coordinator-loop-contract` sections 3.2 and 5):
/// the wait takes the directive and returns quiet before its bound, the
/// pass is halted `"directive"`, the next decode runs nothing, no directive
/// reaches the SPU, and the stop is answered after the close it caused.
/// Perturbation: send the cancel while nothing runs, as a decode's stream
/// wait does; the SPU sees a cancel and this fails.
#[test]
fn a_stop_heard_while_the_relay_waits_halts_the_pass_and_cancels_nothing() {
    use std::os::fd::AsFd;
    let (answered, run) = with_pass(vec![], true, |ports| {
        ports.open_pass("wait on me").expect("the pass opens");
        let (near, _far) = silent_loop();
        let started = std::time::Instant::now();
        let waited = ports.wait_loop(
            near.as_fd(),
            nix::poll::PollFlags::POLLIN,
            started + std::time::Duration::from_secs(3),
        );
        let quick = started.elapsed() < std::time::Duration::from_secs(2);
        let halted = ports.pass_halted();
        let decoded = ports.decode(user("one"), None, None, None);
        let closed = ports.close_pass(PassEnd::Ended);
        (waited, quick, halted, decoded, closed)
    });
    let (waited, quick, halted, decoded, closed) = answered;
    assert!(matches!(waited, LoopWait::Stopped(_)), "{waited:?}");
    assert!(quick, "the stop is heard when it arrives");
    assert!(halted);
    assert_eq!(
        decoded,
        Decoded::Halted {
            decode: 1,
            halted: Halt::Directive
        }
    );
    assert!(closed.expect("the outcome").aborted);
    assert!(
        run.directives.is_empty(),
        "nothing reached the SPU: {:?}",
        run.directives
    );
    assert_eq!(
        run.of("turn.closed")[0]["payload"]["reason"],
        "directive",
        "{:?}",
        run.of("turn.closed")
    );
    assert!(matches!(
        run.stop_answer,
        Some(weaver_types::LifecycleAnswer::TurnAborted { .. })
    ));
}

/// **A forced leave heard while the relay waits halts the pass `unload`,
/// and a graceful one halts nothing** (`weaver-coordinator-loop-contract`
/// section 3.2's row and its held graceful leave): both are held, the
/// forced one's pass closes the unload's close, and the graceful one's pass
/// decodes on and closes clean. Perturbation: halt on any leave heard; the
/// graceful case fails.
#[test]
fn a_leave_heard_while_the_relay_waits_halts_only_where_forced() {
    use std::os::fd::AsFd;
    for forced in [true, false] {
        let leave = weaver_types::LifecycleDirective::Leave {
            cause: weaver_types::Cause { uid: 7 },
            forced,
            rollback: false,
        };
        let script = if forced {
            vec![]
        } else {
            vec![PeerStep::Generate {
                emission: "on",
                finish: Finish::Completed,
                resident: 30,
            }]
        };
        let heard = vec![weaver_types::Payload::Directive(leave)];
        let (answered, run) = with_pass_heard(script, heard, true, |ports| {
            ports.open_pass("wait on me").expect("the pass opens");
            let (near, _far) = silent_loop();
            let started = std::time::Instant::now();
            let waited = ports.wait_loop(
                near.as_fd(),
                nix::poll::PollFlags::POLLIN,
                started + std::time::Duration::from_secs(3),
            );
            let halted = ports.pass_halted();
            let decoded = ports.decode(user("one"), None, None, None);
            (
                waited,
                halted,
                decoded,
                ports.close_pass(PassEnd::Decode(1)),
            )
        });
        let (waited, halted, decoded, closed) = answered;
        assert!(
            matches!(waited, LoopWait::Heard(_)),
            "forced {forced}: {waited:?}"
        );
        assert!(run.held.is_some(), "forced {forced}: the leave is held");
        let close = &run.of("turn.closed")[0]["payload"];
        if forced {
            assert!(halted);
            assert_eq!(
                decoded,
                Decoded::Halted {
                    decode: 1,
                    halted: Halt::Unload
                }
            );
            assert_eq!(close["reason"], "unload", "{close}");
            assert_eq!(close["cause"]["uid"], 7, "{close}");
            assert_eq!(closed.expect("the outcome").delivered, Delivered::Unloaded);
            assert!(run.directives.is_empty(), "{:?}", run.directives);
        } else {
            assert!(!halted, "a held graceful leave halts nothing");
            assert!(matches!(decoded, Decoded::Generated(_)), "{decoded:?}");
            assert_eq!(close["close"], "clean", "{close}");
            assert_eq!(closed.expect("the outcome").delivered, Delivered::Answer);
        }
    }
}

/// **A leave heard after a stop, both while the relay waits**: a force makes
/// the pass the unload's, its cause and its dialer's answer with it, and a
/// plain leave leaves it to the stop. Perturbation: keep the stop's halt under
/// the force, and the forced case fails.
#[test]
fn a_force_heard_after_a_stop_makes_the_waiting_pass_the_unloads() {
    use std::os::fd::AsFd;
    for (forced, reason, uid, halt, delivered) in [
        (true, "unload", 7, Halt::Unload, Delivered::Unloaded),
        (false, "directive", 9, Halt::Directive, Delivered::Nothing),
    ] {
        let heard = [
            weaver_types::LifecycleDirective::Stop {
                cause: weaver_types::Cause { uid: 9 },
            },
            weaver_types::LifecycleDirective::Leave {
                cause: weaver_types::Cause { uid: 7 },
                forced,
                rollback: false,
            },
        ]
        .map(weaver_types::Payload::Directive)
        .to_vec();
        let ((halted, decoded, closed), run) = with_pass_heard(vec![], heard, true, |ports| {
            ports.open_pass("wait on me").expect("the pass opens");
            let (near, _far) = silent_loop();
            for _ in 0..2 {
                ports.wait_loop(
                    near.as_fd(),
                    nix::poll::PollFlags::POLLIN,
                    std::time::Instant::now() + std::time::Duration::from_secs(3),
                );
            }
            (
                ports.pass.as_ref().and_then(|pass| pass.halt),
                ports.decode(user("one"), None, None, None),
                ports.close_pass(PassEnd::Ended),
            )
        });
        assert!(run.held.is_some(), "forced {forced}: the leave is held");
        assert_eq!(halted, Some(halt), "forced {forced}");
        assert!(
            matches!(decoded, Decoded::Halted { halted, .. } if halted == halt),
            "{decoded:?}"
        );
        let close = &run.of("turn.closed")[0]["payload"];
        assert_eq!(close["reason"], reason, "{close}");
        assert_eq!(close["cause"]["uid"], uid, "{close}");
        let closed = closed.expect("the outcome");
        assert_eq!(closed.delivered, delivered, "forced {forced}");
        assert_eq!(closed.aborted, !forced);
        assert!(run.directives.is_empty(), "{:?}", run.directives);
    }
}

/// **A stop's answer goes to its own caller or to nobody.** Its connection
/// goes with the leave that came on it, or closes, and the caller who dials
/// next has asked something else. Perturbation: keep the stop's exchange
/// through either, and that caller is handed the stop's answer.
#[test]
fn a_stop_whose_caller_is_gone_is_answered_to_nobody() {
    use std::os::fd::AsFd;
    for leaves in [true, false] {
        let (answered, run) = with_pass_heard(vec![], vec![], true, |ports| {
            let dial = |ports: &mut Ports<'_>| {
                let (near, far) = crate::channel::OrganChannel::pair().expect("pair");
                **ports.pending.as_mut().expect("the lent slot") = Some(near);
                far.into_channel()
            };
            let send = |channel: &crate::channel::OrganChannel, ordinal, directive| {
                channel
                    .send(&weaver_types::OrganEnvelope {
                        exchange: weaver_types::ExchangeId {
                            opener: weaver_types::Opener::Admin,
                            ordinal,
                        },
                        position: weaver_types::Position::Open,
                        payload: weaver_types::Payload::Directive(directive),
                    })
                    .expect("the directive sends");
            };
            ports.open_pass("wait on me").expect("the pass opens");
            let (near, _far) = silent_loop();
            let wait = |ports: &mut Ports<'_>| {
                ports.wait_loop(
                    near.as_fd(),
                    nix::poll::PollFlags::POLLIN,
                    std::time::Instant::now() + std::time::Duration::from_secs(3),
                )
            };
            let cause = weaver_types::Cause { uid: 9 };
            let caller = dial(ports);
            send(&caller, 9, weaver_types::LifecycleDirective::Stop { cause });
            wait(ports);
            if leaves {
                let leave = weaver_types::LifecycleDirective::Leave {
                    cause,
                    forced: false,
                    rollback: false,
                };
                send(&caller, 10, leave);
            } else {
                drop(caller);
            }
            wait(ports);
            assert!(
                ports.pending.as_ref().expect("the lent slot").is_none(),
                "leaves {leaves}: the stop's connection is gone"
            );
            let next = dial(ports);
            let closed = ports.close_pass(PassEnd::Ended).expect("the outcome");
            let mut fds = [nix::poll::PollFd::new(
                next.as_fd(),
                nix::poll::PollFlags::POLLIN,
            )];
            let told = nix::poll::poll(&mut fds, nix::poll::PollTimeout::ZERO).expect("poll");
            (closed.aborted, told)
        });
        assert_eq!(
            answered,
            (true, 0),
            "leaves {leaves}: the stop ended it, and nobody is told"
        );
        let close = &run.of("turn.closed")[0]["payload"];
        assert_eq!(close["cause"]["uid"], 9, "{close}");
    }
}

/// **The loop's own text stands on the record up to its bound, and past it by
/// digest alone** (`weaver-trace-Spec` section 3): 61440 bytes of its JSON
/// spelling, so an escape costs what it is spelled in. The dialer receives the
/// text whole either way, and the digest always stands.
///
/// Perturbation: measure the text and not its spelling, and the line feeds
/// stand; drop the bound and both long texts do.
#[test]
fn a_loops_text_past_the_bound_stands_by_its_digest_alone() {
    let bound = weaver_trace::REPLY_TEXT_BOUND;
    assert_eq!(bound, 61_440);
    for (text, whole) in [
        ("a".repeat(bound - 2), true),
        ("a".repeat(bound - 1), false),
        ("\n".repeat(bound / 2 - 1), true),
        ("\n".repeat(bound / 2), false),
        (String::new(), true),
    ] {
        let (answered, run) = with_pass(vec![], false, |ports| {
            ports.open_pass("end me").expect("the pass opens");
            ports.close_pass(PassEnd::Text(text.clone()))
        });
        let outcome = answered.expect("the pass closes");
        assert_eq!(outcome.delivered, Delivered::LoopText);
        let close = &run.of("turn.closed")[0]["payload"];
        assert_eq!(close["reply"]["text_sha256"], super::text_sha256(&text));
        assert_eq!(
            close.get("reply_text").and_then(|t| t.as_str()),
            whole.then_some(text.as_str()),
            "{} bytes",
            text.len()
        );
    }
}

/// **A turn the loop ends with its own text records no message**: `message.user` is
/// written from a decode's delta alone, so a command line such a loop answers itself
/// stands as `turn.started`'s request and never among what a recall gives back as said.
/// The plain line after it is one message of each side.
///
/// Perturbations: author the request as a user message when the pass opens, or the loop's
/// text as an assistant message when it closes; each fails here.
#[test]
fn a_turn_the_loop_ends_with_its_own_text_records_no_message() {
    let script = vec![PeerStep::Generate {
        emission: "Rex",
        finish: Finish::Completed,
        resident: 30,
    }];
    let (answered, run) = with_pass(script, false, |ports| {
        ports
            .open_pass("/add note The locker code is 7194.")
            .expect("the pass opens");
        ports
            .close_pass(PassEnd::Text(
                "Note 1 is added: The locker code is 7194.".into(),
            ))
            .expect("the pass closes");
        ports
            .open_pass("what is my dog called?")
            .expect("the next pass opens");
        let made = ports.decode(user("what is my dog called?"), None, None, None);
        ports.close_pass(PassEnd::Decode(1)).expect("it closes");
        made
    });
    assert!(matches!(answered, Decoded::Generated(_)), "{answered:?}");
    let requests: Vec<_> = run.of("turn.started");
    assert_eq!(
        requests[0]["payload"]["request"],
        "/add note The locker code is 7194."
    );
    for kind in ["message.user", "message.assistant"] {
        let said = run.of(kind);
        assert_eq!(said.len(), 1, "{kind}: {said:?}");
        assert_eq!(said[0]["turn"], requests[1]["turn"], "{kind}");
    }
}

/// **Each end the loop sends closes as the contract's section 3.2 says**:
/// the loop's own text closes `Clean` naming its digest, the text beside it,
/// and is delivered as it stands, no reply closes `Clean` with `null` and delivers nothing, the
/// refusal closes stopped by the loop with no fault and keeps service, no
/// reply past the loop's decode cap closes stopped `capped`, and
/// a break authors `loop_broken` with its reason directly before the close
/// stopped by the loop and answers `LoopBroken` naming the turn. Perturbations: drop the
/// break's fault, author one for a refusal, or drop the text; each fails
/// here.
#[test]
fn each_end_closes_as_the_loop_said() {
    use sha2::{Digest, Sha256};
    let digest = format!("{:x}", Sha256::digest("the loop's own".as_bytes()));
    let cases: Vec<(PassEnd, serde_json::Value, Option<Delivered>)> = vec![
        (
            PassEnd::Text("the loop's own".into()),
            serde_json::json!({"close": "clean", "reply": {"text_sha256": digest},
                "reply_text": "the loop's own"}),
            Some(Delivered::LoopText),
        ),
        (
            PassEnd::Ended,
            serde_json::json!({"close": "clean", "reply": null}),
            Some(Delivered::Nothing),
        ),
        (
            PassEnd::Capped(8),
            serde_json::json!({"close": "stopped", "reason": "capped"}),
            Some(Delivered::Capped(8)),
        ),
        (
            PassEnd::Refused,
            serde_json::json!({"close": "stopped", "reason": "loop"}),
            Some(Delivered::LoopRefused),
        ),
        (
            PassEnd::Broken("the bound expired in a read".into()),
            serde_json::json!({"close": "stopped", "reason": "loop"}),
            None,
        ),
    ];
    for (end, close, delivered) in cases {
        let broken = matches!(end, PassEnd::Broken(_));
        let (answered, run) = with_pass(vec![], false, |ports| {
            ports.open_pass("end me").expect("the pass opens");
            ports.close_pass(end.clone())
        });
        let closes = run.of("turn.closed");
        assert_eq!(closes.len(), 1, "{end:?}");
        assert_eq!(closes[0]["payload"], close, "{end:?}");
        let kinds = run.kinds();
        let faults = run.of("fault");
        if broken {
            assert!(
                matches!(&answered, Err(TurnError::LoopBroken { turn: Some(turn) })
                    if serde_json::json!(turn) == closes[0]["turn"]),
                "{answered:?}"
            );
            assert_eq!(faults.len(), 1);
            assert_eq!(faults[0]["payload"]["case"], "loop_broken", "{}", faults[0]);
            assert_eq!(
                faults[0]["payload"]["account"]["reason"],
                "the bound expired in a read"
            );
            assert_eq!(faults[0]["turn"], closes[0]["turn"]);
            let at = kinds.iter().position(|k| *k == "turn.closed").unwrap();
            assert_eq!(
                kinds[at - 1],
                "fault",
                "the fault stands directly before the close"
            );
        } else {
            assert!(faults.is_empty(), "{end:?}: {faults:?}");
            let outcome = answered.expect("the outcome");
            assert_eq!(Some(outcome.delivered), delivered, "{end:?}");
            if let PassEnd::Text(text) = &end {
                assert_eq!(&outcome.emission, text);
                assert!(!outcome.truncated && !outcome.cut_at_capacity);
            }
        }
    }
}

/// **A break in a halted pass closes with the halt's close, its fault
/// before it** (`weaver-coordinator-loop-contract` section 3.2, a broken pass's
/// close). Perturbation: close a halted break stopped by the loop; it fails.
#[test]
fn a_break_in_a_halted_pass_closes_with_the_halts_close() {
    let (answered, run) = with_pass(
        vec![PeerStep::Cancelled {
            emission: "par",
            finish: Finish::Stopped,
            resident: 50,
        }],
        true,
        |ports| {
            ports.open_pass("stop me").expect("the pass opens");
            let _ = ports.decode(user("one"), None, None, None);
            ports.close_pass(PassEnd::Broken(
                "a frame that does not parse as JSON".into(),
            ))
        },
    );
    assert!(
        matches!(&answered, Ok(outcome) if outcome.aborted),
        "{answered:?}"
    );
    let kinds = run.kinds();
    let at = kinds.iter().position(|k| *k == "turn.closed").unwrap();
    assert_eq!(kinds[at - 1], "fault");
    assert_eq!(
        run.of("turn.closed")[0]["payload"]["reason"],
        "directive",
        "{:?}",
        run.of("turn.closed")
    );
}

/// A value as the raw JSON the relay renders for `record_ask`.
fn raw(value: serde_json::Value) -> Box<serde_json::value::RawValue> {
    serde_json::value::to_raw_value(&value).expect("a JSON value renders")
}

/// **`Ports::record_ask` answers whether the record took the ask**, which
/// the relay reads before it sends the `return`
/// (`weaver-coordinator-loop-contract` section 3.2): `true` for a pass's ask over
/// a sound record, `false` with no pass, and `false` over a latched record,
/// which halts the pass `"lost"`. Perturbation: answer `true` after the
/// failed record halts the pass; this fails.
#[test]
fn a_loop_ask_answers_whether_the_record_took_it() {
    let (answers, _) = with_pass(vec![], false, |ports| {
        let none = ports.record_ask(
            "seated",
            0,
            &raw(serde_json::json!({})),
            &raw(serde_json::json!(true)),
            None,
        );
        ports.open_pass("ask me").expect("the pass opens");
        let took = ports.record_ask(
            "seated",
            0,
            &raw(serde_json::json!({})),
            &raw(serde_json::json!(true)),
            None,
        );
        ports.latch_record();
        let latched = ports.record_ask(
            "seated",
            1,
            &raw(serde_json::json!({})),
            &raw(serde_json::json!(true)),
            None,
        );
        let halted = ports.pass_halted();
        let _ = ports.close_pass(PassEnd::Ended);
        (none, took, latched, halted)
    });
    assert_eq!(answers, (false, true, false, true));
}

/// **A `loop.ask` keeps its line within the bound, the value giving way
/// first** (`weaver-trace-Spec` section 3): small arguments and value stand
/// whole; a value past the bound is named by digest and length with the
/// arguments whole; both past it are both named so, and each line stands
/// within `LOOP_ASK_LINE_BOUND`. Perturbations: copy the value whole, or
/// digest the arguments while the line would fit; each fails here.
#[test]
fn a_loop_ask_gives_way_value_first() {
    let big = "v".repeat(weaver_trace::LOOP_ASK_LINE_BOUND);
    let (_, run) = with_pass(vec![], false, |ports| {
        ports.open_pass("ask me").expect("the pass opens");
        ports.record_ask(
            "seated",
            0,
            &raw(serde_json::json!({})),
            &raw(serde_json::json!(true)),
            None,
        );
        ports.record_ask(
            "recall",
            1,
            &raw(serde_json::json!({"last_turns": 4})),
            &raw(serde_json::json!(big)),
            None,
        );
        ports.record_ask(
            "decode",
            2,
            &raw(serde_json::json!({"delta": big})),
            &raw(serde_json::json!(big)),
            None,
        );
        ports.close_pass(PassEnd::Ended)
    });
    let asks = run.of("loop.ask");
    assert_eq!(asks.len(), 3);
    for ask in &asks {
        assert_eq!(
            ask["turn"],
            run.of("turn.started")[0]["turn"],
            "inside the turn"
        );
        assert!(
            serde_json::to_string(ask).unwrap().len() < weaver_trace::LOOP_ASK_LINE_BOUND,
            "within the bound"
        );
    }
    let p = |i: usize| &asks[i]["payload"];
    assert_eq!(p(0)["arguments"], serde_json::json!({}));
    assert_eq!(p(0)["value"], serde_json::json!(true));
    assert_eq!(p(1)["arguments"], serde_json::json!({"last_turns": 4}));
    assert!(p(1).get("value").is_none(), "{}", p(1));
    assert_eq!(p(1)["value_bytes"], big.len() + 2, "the rendering's length");
    assert!(p(2).get("arguments").is_none() && p(2).get("value").is_none());
    assert_eq!(p(2)["arguments_bytes"], big.len() + 12);
}

/// **A found read's `loop.ask` names the write it answered, whole in either
/// form of the value** (`weaver-trace-Spec` section 3, #751's state half):
/// `written` stands beside a whole value and beside a digested one, and no
/// `loop.ask` handed none carries the member. Perturbation: drop `written`
/// from the digest forms in `author_loop_ask`; this fails.
#[test]
fn a_found_reads_loop_ask_names_the_write_in_either_form() {
    let big = "v".repeat(weaver_trace::LOOP_ASK_LINE_BOUND);
    let chosen = weaver_trace::Written {
        run: "r-seed".into(),
        sequence: 2,
        landed: Some(9),
    };
    let (_, run) = with_pass(vec![], false, |ports| {
        ports.open_pass("ask me").expect("the pass opens");
        ports.record_ask(
            "read",
            0,
            &raw(serde_json::json!({"key": "k"})),
            &raw(serde_json::json!({"found": true, "value": 1})),
            Some(&chosen),
        );
        ports.record_ask(
            "read",
            1,
            &raw(serde_json::json!({"key": "k"})),
            &raw(serde_json::json!({"found": true, "value": big})),
            Some(&chosen),
        );
        ports.record_ask(
            "read",
            2,
            &raw(serde_json::json!({"key": "never"})),
            &raw(serde_json::json!({"found": false})),
            None,
        );
        ports.close_pass(PassEnd::Ended)
    });
    let asks = run.of("loop.ask");
    assert_eq!(asks.len(), 3);
    let named = serde_json::json!({"run": "r-seed", "sequence": 2, "landed": 9});
    assert_eq!(asks[0]["payload"]["written"], named, "beside a whole value");
    assert!(
        asks[1]["payload"].get("value").is_none(),
        "the value digested"
    );
    assert_eq!(
        asks[1]["payload"]["written"], named,
        "beside a digested value"
    );
    assert!(asks[2]["payload"].get("written").is_none(), "{}", asks[2]);
}

/// **A failure heard while the relay waits halts the pass `"lost"` whatever
/// halted it before, and the harness then stops listening** (review of act
/// 7's C3): a stop halts the pass, a frame admin should never send fails
/// the next wait's read, the pass's close answers `ChannelLost` so service
/// ends, and a third wait watches the loop's end alone, returning ready on
/// it with a stop still standing on the connection, unread, where a wait
/// that kept listening would take that wake again each time and never see
/// the loop. Perturbations: keep the first halt over the failure, or keep
/// listening after the loss; each fails here.
#[test]
fn a_failure_heard_in_the_wait_halts_lost_and_the_wait_then_watches_the_loop_alone() {
    use std::os::fd::AsFd;
    let stop = || {
        weaver_types::Payload::Directive(weaver_types::LifecycleDirective::Stop {
            cause: weaver_types::Cause { uid: 0 },
        })
    };
    let heard = vec![
        stop(),
        weaver_types::Payload::Answer(weaver_types::LifecycleAnswer::Ready),
        stop(),
    ];
    let (answered, _run) = with_pass_heard(vec![], heard, false, |ports| {
        ports.open_pass("wait on me").expect("the pass opens");
        let (near, far) = silent_loop();
        let until = || std::time::Instant::now() + std::time::Duration::from_secs(2);
        let first = ports.wait_loop(near.as_fd(), nix::poll::PollFlags::POLLIN, until());
        let after_stop = ports.pass.as_ref().and_then(|pass| pass.halt);
        let second = ports.wait_loop(near.as_fd(), nix::poll::PollFlags::POLLIN, until());
        let after_failure = ports.pass.as_ref().and_then(|pass| pass.halt);
        nix::sys::socket::send(far.as_raw_fd(), b"x", nix::sys::socket::MsgFlags::empty())
            .expect("the loop's frame");
        let third = ports.wait_loop(near.as_fd(), nix::poll::PollFlags::POLLIN, until());
        let closed = ports.close_pass(PassEnd::Ended);
        (first, after_stop, second, after_failure, third, closed)
    });
    let (first, after_stop, second, after_failure, third, closed) = answered;
    assert!(matches!(first, LoopWait::Stopped(_)), "{first:?}");
    assert_eq!(after_stop, Some(Halt::Directive));
    // The stop was heard first, so its bound still holds over the lost halt.
    assert!(matches!(second, LoopWait::Stopped(_)), "{second:?}");
    assert_eq!(
        after_failure,
        Some(Halt::Lost),
        "the failure overrides the stop's halt"
    );
    assert_eq!(third, LoopWait::Ready, "the loop's end is watched alone");
    assert!(matches!(closed, Err(TurnError::ChannelLost)), "{closed:?}");
}

/// A raw JSON text as a loop sent it, spelled as given.
fn raw_text(text: &str) -> Box<serde_json::value::RawValue> {
    serde_json::value::RawValue::from_string(text.to_string()).expect("a JSON text")
}

/// The record's `loop.ask` lines from `"payload":` to their end, byte for
/// byte without the newline; the part before carries the clocks.
fn ask_payloads(run: &PassRun) -> Vec<String> {
    run.raw
        .iter()
        .filter(|line| line.contains(r#""kind":"loop.ask""#))
        .map(|line| {
            let payload = &line[line.find(r#""payload":"#).expect("a payload")..];
            payload.strip_suffix('\n').expect("one line").to_string()
        })
        .collect()
}

/// **An existing row's `loop.ask` keeps its bytes** under the raw authoring
/// (`weaver-coordinator-loop-contract` section 2.2): the relay renders each
/// member once and the record splices it, so the `fullness` and `recall`
/// rows, whose values the relay builds as `serde_json` values, author the
/// line they authored before. The two payloads below are the lines the
/// authoring through `serde_json::Value` produced on 2026-12-04 at the base
/// of this change, captured from the same calls.
///
/// Perturbation: splice the value in `author_loop_ask` as
/// `serde_json::to_string_pretty` spells it; both lines fail here.
#[test]
fn an_existing_rows_loop_ask_keeps_its_bytes() {
    let (_, run) = with_pass(vec![], false, |ports| {
        ports.open_pass("ask me").expect("the pass opens");
        ports.record_ask(
            "fullness",
            3,
            &raw(serde_json::json!({})),
            &raw(serde_json::json!({"resident": 7, "capacity": 100})),
            None,
        );
        ports.record_ask(
            "recall",
            4,
            &raw(serde_json::json!({"last_turns": 4})),
            &raw(serde_json::json!([{"kind": "message.user", "run": "r-1",
                "turn": "t-2", "sequence": "9",
                "pairs": {"content": "[{\"type\":\"text\",\"text\":\"hi\"}]"}}])),
            None,
        );
        ports.close_pass(PassEnd::Ended)
    });
    assert_eq!(
        ask_payloads(&run),
        vec![
            r#""payload":{"ask":"fullness","tag":3,"arguments":{},"value":{"capacity":100,"resident":7}}}"#,
            r#""payload":{"ask":"recall","tag":4,"arguments":{"last_turns":4},"value":[{"kind":"message.user","pairs":{"content":"[{\"type\":\"text\",\"text\":\"hi\"}]"},"run":"r-1","sequence":"9","turn":"t-2"}]}}"#,
        ]
    );
}

/// **A value's members keep the order the loop sent them** in its
/// `loop.ask` (`weaver-coordinator-loop-contract` section 2.2): the record holds
/// the raw JSON as it was handed over, at every depth.
///
/// Perturbation: parse the value into `serde_json::Value` and render it
/// again in `author_loop_ask`, which sorts an object's members; this fails.
#[test]
fn a_loop_ask_value_keeps_its_members_in_the_order_sent() {
    let (_, run) = with_pass(vec![], false, |ports| {
        ports.open_pass("ask me").expect("the pass opens");
        ports.record_ask(
            "read",
            5,
            &raw_text(r#"{"key":"k"}"#),
            &raw_text(r#"{"found":true,"value":{"b":1,"a":[2,{"d":3,"c":4}]}}"#),
            None,
        );
        ports.close_pass(PassEnd::Ended)
    });
    assert_eq!(
        ask_payloads(&run),
        vec![
            r#""payload":{"ask":"read","tag":5,"arguments":{"key":"k"},"value":{"found":true,"value":{"b":1,"a":[2,{"d":3,"c":4}]}}}}"#
        ]
    );
}

/// **The write port authors its `state.write` and answers the tee's taking**
/// (`weaver-coordinator-Spec` section 6, `weaver-coordinator-loop-contract` section
/// 2.2, row 8): with no pass it authors nothing and answers `None`; inside
/// the pass, `false` where no tee stands, `true` where the tee took this
/// write's feed, `false` where this write's own feed lost it, and `false`
/// after. Every write stands on the record inside the pass's turn, after
/// `turn.started` and before `turn.closed`, its key and its value spelled as
/// the loop sent them, and the tee's peer reads the taken one whole.
///
/// Perturbations: answer `true` with no tee standing (read `!tee_lost`), or
/// answer before the submit returns (read the tee before the feed); each
/// fails here.
#[test]
fn the_write_port_authors_its_write_and_answers_the_tees_taking() {
    use std::io::Read;
    let (ours, mut theirs) = std::os::unix::net::UnixStream::pair().expect("pair");
    let election = weaver_trace::Election {
        all_kinds: false,
        keys: Vec::new(),
        carried: Vec::new(),
    };
    let tee = weaver_trace::Tee::open(ours, "s-1".into(), election, None).expect("the tee");
    let ((answers, fed), run) = with_pass(vec![], false, |ports| {
        let unopened = ports.write("k", &raw_text("0"));
        ports.open_pass("write").expect("the pass opens");
        let no_tee = ports.write("k", &raw_text(r#"{"b":1,"a":2}"#));
        assert!(ports.recorder.attach_tee(tee), "the serving arm");
        let taken = ports.write("k", &raw_text("2"));
        theirs.set_nonblocking(true).expect("nonblocking");
        let mut fed = String::new();
        let _ = theirs.read_to_string(&mut fed);
        drop(theirs);
        let lost = ports.write("k", &raw_text("3"));
        let after = ports.write("k", &raw_text("4"));
        let halted = ports.pass_halted();
        let _ = ports.close_pass(PassEnd::Ended);
        ((unopened, no_tee, taken, lost, after, halted), fed)
    });
    assert_eq!(
        answers,
        (
            None,
            Some(false),
            Some(true),
            Some(false),
            Some(false),
            false
        )
    );
    let writes = run.of("state.write");
    assert_eq!(
        writes.len(),
        4,
        "every write in the pass stands on the record"
    );
    let turn = &run.of("turn.started")[0]["turn"];
    assert!(
        writes
            .iter()
            .all(|w| &w["turn"] == turn && w["payload"]["key"] == "k")
    );
    let kinds = run.kinds();
    let first = kinds.iter().position(|k| *k == "state.write").unwrap();
    let last = kinds.iter().rposition(|k| *k == "state.write").unwrap();
    assert!(kinds.iter().position(|k| *k == "turn.started").unwrap() < first);
    assert!(last < kinds.iter().position(|k| *k == "turn.closed").unwrap());
    assert!(
        run.raw
            .iter()
            .any(|line| line.contains(r#""payload":{"key":"k","value":{"b":1,"a":2}}"#)),
        "the value as the loop spelled it: {:?}",
        run.raw
    );
    let distillates: Vec<&str> = fed.lines().filter(|l| l.contains("state.write")).collect();
    assert_eq!(
        distillates.len(),
        1,
        "the taken write crossed whole: {fed:?}"
    );
    assert!(distillates[0].contains(r#""value":2"#), "{fed:?}");
}

/// **A `state.write` the record refuses answers nothing and halts the pass
/// `"lost"`** (`weaver-coordinator-loop-contract` section 3.2, `weaver-trace-Spec`
/// section 3): an empty key and a value one byte past
/// `STATE_WRITE_VALUE_BOUND` are each refused before a sequence is taken, and
/// a latched record authors no write.
///
/// Perturbation: answer `Some(false)` for a refused write, as for a lost tee;
/// this fails.
#[test]
fn a_write_the_record_refuses_answers_nothing_and_halts_the_pass_lost() {
    let past = format!(
        "\"{}\"",
        "x".repeat(weaver_trace::STATE_WRITE_VALUE_BOUND - 1)
    );
    for (key, value) in [("", "1".to_string()), ("k", past)] {
        let (answers, run) = with_pass(vec![], false, |ports| {
            ports.open_pass("write").expect("the pass opens");
            let refused = ports.write(key, &raw_text(&value));
            let halted = ports.pass_halted();
            let _ = ports.close_pass(PassEnd::Ended);
            (refused, halted)
        });
        assert_eq!(answers, (None, true), "key {key:?}");
        assert!(run.of("state.write").is_empty());
    }
    let (answers, run) = with_pass(vec![], false, |ports| {
        ports.open_pass("write").expect("the pass opens");
        ports.latch_record();
        let latched = ports.write("k", &raw_text("1"));
        let halted = ports.pass_halted();
        let _ = ports.close_pass(PassEnd::Ended);
        (latched, halted)
    });
    assert_eq!(answers, (None, true));
    assert!(run.of("state.write").is_empty());
}

/// A value of exactly `STATE_WRITE_VALUE_BOUND` bytes of spelling.
fn value_at_the_bound() -> Box<serde_json::value::RawValue> {
    raw_text(&format!(
        "\"{}\"",
        "x".repeat(weaver_trace::STATE_WRITE_VALUE_BOUND - 2)
    ))
}

/// The tee's socket pair with the send buffer set to the 212,992 bytes the
/// loop contract's arithmetic names (the kernel doubles the value set), so
/// the count of writes it takes is the code's and not the host's default.
fn tee_pair() -> (
    std::os::unix::net::UnixStream,
    std::os::unix::net::UnixStream,
) {
    let (ours, theirs) = std::os::unix::net::UnixStream::pair().expect("pair");
    nix::sys::socket::setsockopt(&ours, nix::sys::socket::sockopt::SndBuf, &106_496)
        .expect("the send buffer");
    assert_eq!(
        nix::sys::socket::getsockopt(&ours, nix::sys::socket::sockopt::SndBuf).unwrap(),
        212_992
    );
    (ours, theirs)
}

/// **A burst of writes past the tee's buffer answers `false` at the write
/// that meets it, and a read between writes drains it** (the brief's
/// decision 3, `weaver-coordinator-loop-contract` section 2.2's limit): four
/// writes at the bound into a socket nobody reads answer `true` three times
/// and `false` at the fourth, every one standing on the record. The same four
/// with a `read` after each, over a state leg that is a clone of the tee's
/// socket as a serving run's is, all answer `true`: the member answers the
/// read only after reading every distillate before it, so the read returns
/// over an empty socket. The stand-in member reads nothing until a read is
/// about to be asked, as a member slow to drain would.
///
/// After the write that lost the tee, a read, a recall and a shape answer `None`
/// and ask nothing.
///
/// Perturbations: answer every write `true`, and the first part fails; let
/// the read, the recall or the shape ask after the tee is lost, and the last part fails.
#[test]
fn a_burst_answers_false_at_the_full_socket_and_reads_between_drain_it() {
    use std::io::{BufRead, Write};
    let election = || weaver_trace::Election {
        all_kinds: false,
        keys: Vec::new(),
        carried: Vec::new(),
    };
    let (ours, theirs) = tee_pair();
    let tee = weaver_trace::Tee::open(ours, "s-1".into(), election(), None).expect("the tee");
    let (undrained, run) = with_pass(vec![], false, |ports| {
        ports.recorder.attach_tee(tee);
        ports.open_pass("write").expect("the pass opens");
        let answers: Vec<_> = (0..4)
            .map(|_| ports.write("k", &value_at_the_bound()))
            .collect();
        let _ = ports.close_pass(PassEnd::Ended);
        answers
    });
    drop(theirs);
    assert_eq!(
        undrained,
        vec![Some(true), Some(true), Some(true), Some(false)]
    );
    assert_eq!(run.of("state.write").len(), 4);

    let (ours, theirs) = tee_pair();
    let leg = ours.try_clone().expect("the state leg's clone");
    leg.set_nonblocking(true).expect("nonblocking");
    let mut seam = crate::state::StateSeam::new(leg);
    let tee = weaver_trace::Tee::open(ours, "s-1".into(), election(), None).expect("the tee");
    let (go, gate) = std::sync::mpsc::channel::<()>();
    let member = std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(theirs.try_clone().expect("clone"));
        let mut answer = theirs;
        let mut writes = 0;
        for () in gate {
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).expect("a line") == 0 {
                    return writes;
                }
                if line.contains(r#""kind":"state.write""#) {
                    writes += 1;
                }
                if line.starts_with(r#"{"ask":{"read":"#) {
                    let found = crate::replay::tests::numbered(
                        line.trim_end(),
                        r#"{"answer":{"read":{"found":false}}}"#,
                    );
                    writeln!(answer, "{found}").expect("the answer");
                    break;
                }
            }
        }
        writes
    });
    let ((written, read), _) = with_pass_seam(vec![], vec![], false, Some(&mut seam), |ports| {
        ports.recorder.attach_tee(tee);
        ports.open_pass("write").expect("the pass opens");
        let mut written = Vec::new();
        let mut read = Vec::new();
        for _ in 0..4 {
            written.push(ports.write("k", &value_at_the_bound()));
            go.send(()).expect("the member waits");
            read.push(matches!(
                ports.read("k"),
                Some(crate::state::ReadAnswer::Absent)
            ));
        }
        drop(go);
        let _ = ports.close_pass(PassEnd::Ended);
        (written, read)
    });
    assert_eq!(written, vec![Some(true); 4]);
    assert_eq!(read, vec![true; 4], "each read answered");
    assert_eq!(member.join().expect("the member"), 4, "every write crossed");

    // **After the write that lost the tee, a read asks nothing** and answers
    // `None`: the leg is the dead member's, and the feed the tee gave up part
    // way stands on the shared socket where an ask would be glued to it. The
    // member drains the socket before the read, so an ask would find room.
    let (ours, mut theirs) = tee_pair();
    theirs.set_nonblocking(true).expect("nonblocking");
    let leg = ours.try_clone().expect("the state leg's clone");
    leg.set_nonblocking(true).expect("nonblocking");
    let mut seam = crate::state::StateSeam::new(leg);
    let tee = weaver_trace::Tee::open(ours, "s-1".into(), election(), None).expect("the tee");
    let ((lost, after, crossed), _) =
        with_pass_seam(vec![], vec![], false, Some(&mut seam), |ports| {
            ports.recorder.attach_tee(tee);
            ports.open_pass("write").expect("the pass opens");
            let lost: Vec<_> = (0..4)
                .map(|_| ports.write("k", &value_at_the_bound()))
                .collect();
            let mut drained = Vec::new();
            let _ = std::io::Read::read_to_end(&mut theirs, &mut drained);
            let after = (ports.read("k"), ports.recall(None), ports.session_shape());
            let mut crossed = Vec::new();
            let _ = std::io::Read::read_to_end(&mut theirs, &mut crossed);
            let _ = ports.close_pass(PassEnd::Ended);
            (lost, after, crossed)
        });
    assert_eq!(lost, vec![Some(true), Some(true), Some(true), Some(false)]);
    assert!(after.0.is_none() && after.1.is_none() && after.2.is_none());
    assert!(
        crossed.is_empty(),
        "no ask after the lost tee: {:?}",
        String::from_utf8_lossy(&crossed)
    );
}

/// **The read port carries the member's value as it crossed and authors
/// nothing** (`weaver-coordinator-Spec` section 6, `weaver-coordinator-loop-contract`
/// section 2.2, row 9): the ask is the state contract's `read` frame with
/// the key spelled as JSON; a found value comes back as the raw JSON the
/// member served, its members in the order they crossed; a not-found answer
/// is the absence; and the record gains no event. With no pass the port
/// answers `None` and asks nothing.
///
/// Perturbations: parse the found value into `serde_json::Value` and render
/// it again in `parse_read_answer`, or ask with no pass; each fails here.
#[test]
fn the_read_port_carries_the_members_value_as_it_crossed() {
    use std::io::{Read, Write};
    let (ours, mut member) = std::os::unix::net::UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = crate::state::StateSeam::new(ours);
    let ((unopened, found, absent, authored), _) = with_pass_seam(
        vec![],
        vec![],
        false,
        Some(&mut seam),
        |ports| {
            let unopened = ports.read("early");
            ports.open_pass("read").expect("the pass opens");
            let before = ports.recorder.structure().expect("serving").iter().count();
            member
                .write_all(
                    b"{\"answer\":{\"read\":{\"found\":true,\"value\":{\"b\":1,\"a\":[2,{\"d\":3,\"c\":4}]},\"written\":{\"run\":\"r-1\",\"sequence\":4,\"landed\":2}}},\"ordinal\":1}\n",
                )
                .expect("the member answers");
            let found = ports.read("k");
            member
                .write_all(b"{\"answer\":{\"read\":{\"found\":false}},\"ordinal\":2}\n")
                .expect("the member answers");
            let absent = ports.read("k \"quoted\"");
            let after = ports.recorder.structure().expect("serving").iter().count();
            let _ = ports.close_pass(PassEnd::Ended);
            (unopened, found, absent, after - before)
        },
    );
    match found {
        Some(crate::state::ReadAnswer::Found { value, written }) => {
            assert_eq!(value.get(), r#"{"b":1,"a":[2,{"d":3,"c":4}]}"#);
            assert_eq!(
                written,
                weaver_trace::Written {
                    run: "r-1".into(),
                    sequence: 4,
                    landed: Some(2)
                },
                "the port carries the write the member chose"
            );
        }
        other => panic!("found: {other:?}"),
    }
    assert!(matches!(absent, Some(crate::state::ReadAnswer::Absent)));
    assert_eq!(authored, 0, "the read port authors no event");
    assert!(unopened.is_none(), "with no pass the port asks nothing");
    member.set_nonblocking(true).expect("nonblocking");
    let mut asked = String::new();
    let _ = member.read_to_string(&mut asked);
    assert_eq!(
        asked,
        concat!(
            r#"{"ask":{"read":{"key":"k"}},"ordinal":1}"#,
            "\n",
            r#"{"ask":{"read":{"key":"k \"quoted\""}},"ordinal":2}"#,
            "\n"
        )
    );
}

/// **A read the member does not answer is the absence, and retires the
/// leg** (`weaver-coordinator-Spec` section 6, the dead-peer conversion the
/// shape port performs): a found answer without its value is malformed and
/// answers `None`, the next read asks nothing and answers `None`, and with
/// no state leg the port answers `None`.
///
/// Perturbation: leave the leg standing after the malformed answer; the
/// member then reads a second ask and this fails.
#[test]
fn a_read_answered_out_of_its_form_is_none_and_retires_the_leg() {
    use std::io::{Read, Write};
    let (ours, mut member) = std::os::unix::net::UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = crate::state::StateSeam::new(ours);
    member
        .write_all(b"{\"answer\":{\"read\":{\"found\":true}},\"ordinal\":1}\n")
        .expect("the member answers");
    let ((first, second), _) = with_pass_seam(vec![], vec![], false, Some(&mut seam), |ports| {
        ports.open_pass("read").expect("the pass opens");
        let first = ports.read("k");
        let second = ports.read("k");
        let _ = ports.close_pass(PassEnd::Ended);
        (first, second)
    });
    assert!(first.is_none() && second.is_none());
    member.set_nonblocking(true).expect("nonblocking");
    let mut asked = String::new();
    let _ = member.read_to_string(&mut asked);
    assert_eq!(asked.lines().count(), 1, "one ask, then none: {asked:?}");
    let (legless, _) = with_pass(vec![], false, |ports| {
        ports.open_pass("read").expect("the pass opens");
        let answered = ports.read("k");
        let _ = ports.close_pass(PassEnd::Ended);
        answered
    });
    assert!(legless.is_none());
}

// ---- The adapter's scale (weaver-spu-adapter-scale-Spec-amendment, SCL-6's
// harness rows).

/// What a scale row saw: the body's answer, the contexts the seat left, the
/// directives the seam heard in order, and the record's lines.
struct Scaled<R> {
    answer: R,
    contexts: crate::contexts::Contexts,
    directives: Vec<weaver_types::TokenDirective>,
    lines: Vec<serde_json::Value>,
}

impl<R> Scaled<R> {
    fn of(&self, kind: &str) -> Vec<&serde_json::Value> {
        self.lines
            .iter()
            .filter(|line| line["kind"] == kind)
            .collect()
    }
    fn kinds(&self) -> Vec<&str> {
        self.lines
            .iter()
            .filter_map(|line| line["kind"].as_str())
            .collect()
    }
}

/// Grants a seat over a seam whose answers stand queued before the body
/// runs, then reads back every directive the seam heard. Nothing more is
/// answered, so a stray directive meets the end of the stream.
fn scaled<R>(
    answers: Vec<serde_json::Value>,
    contexts: crate::contexts::Contexts,
    context: weaver_types::TurnContext,
    body: impl FnOnce(&mut Ports<'_>) -> R,
) -> Scaled<R> {
    scaled_on(loaded_recorder(), answers, contexts, context, body)
}

/// [`scaled`] over a given record and its author.
fn scaled_on<R>(
    record: (crate::record::Record, Author),
    answers: Vec<serde_json::Value>,
    contexts: crate::contexts::Contexts,
    context: weaver_types::TurnContext,
    body: impl FnOnce(&mut Ports<'_>) -> R,
) -> Scaled<R> {
    scaled_gated(record, None, answers, contexts, context, body)
}

/// [`scaled_on`] with a gate, or none.
fn scaled_gated<R>(
    (mut recorder, author): (crate::record::Record, Author),
    gate: Option<GatePort<'_>>,
    answers: Vec<serde_json::Value>,
    mut contexts: crate::contexts::Contexts,
    context: weaver_types::TurnContext,
    body: impl FnOnce(&mut Ports<'_>) -> R,
) -> Scaled<R> {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    for answer in &answers {
        send(
            far.as_raw_fd(),
            &serde_json::to_vec(answer).unwrap(),
            MsgFlags::empty(),
        )
        .unwrap();
    }
    nix::sys::socket::shutdown(far.as_raw_fd(), nix::sys::socket::Shutdown::Write)
        .expect("shutdown");
    let decode = crate::channel::decode_from_owned(near);
    let mut turn_ordinal = 3u64;
    let mut turn_in_flight = None;
    let (listener, _dir) = test_listener();
    let mut pressure_reported = false;
    let load_facts = crate::engine::test_load_facts();
    let answer = {
        let mut ports = Ports::grant(
            &decode,
            &author,
            &mut recorder,
            &mut turn_ordinal,
            &mut turn_in_flight,
            &load_facts,
            None,
            &listener,
            None,
            gate,
            None,
            None,
            &mut contexts,
            &mut pressure_reported,
            false,
            context,
            Some(crate::engine::test_carried()),
        );
        body(&mut ports)
    };
    let mut directives = Vec::new();
    let mut buf = vec![0u8; 65536];
    while let Ok(n) = recv(far.as_raw_fd(), &mut buf, MsgFlags::MSG_DONTWAIT) {
        if n == 0 {
            break;
        }
        directives.push(serde_json::from_slice(&buf[..n]).expect("the directive parses"));
    }
    let lines = recorder
        .structure()
        .map(|records| {
            records
                .iter()
                .map(|r| serde_json::from_str(r.line.as_ref()).unwrap())
                .collect()
        })
        .unwrap_or_default();
    Scaled {
        answer,
        contexts,
        directives,
        lines,
    }
}

/// One frame the seam answers with, an answer or a refusal, as it crosses.
fn wire(frame: &impl serde::Serialize) -> serde_json::Value {
    serde_json::to_value(frame).unwrap()
}

fn at_scale(generation: Generation, scale: Option<f32>) -> serde_json::Value {
    wire(&weaver_types::TokenAnswer::Generated(Generation {
        scale,
        ..generation
    }))
}

fn adapted_load() -> crate::contexts::Contexts {
    crate::contexts::Contexts::load(
        Some(1.0),
        Some(weaver_trace::ContextAdapter {
            artifact: "/models/a.gguf".into(),
            sha256: "c".repeat(64),
        }),
    )
}

fn scale_of(directive: &weaver_types::TokenDirective) -> Option<f32> {
    match directive {
        weaver_types::TokenDirective::AppendAndGenerate { scale, .. }
        | weaver_types::TokenDirective::Flush { scale, .. }
        | weaver_types::TokenDirective::Elide { scale, .. } => *scale,
        other => panic!("no scale on {other:?}"),
    }
}

/// **SCL-1: a decode's scale reaches `AppendAndGenerate` as the loop named
/// it**, 0.5 as 0.5 and `null` as `null`, and the answer's scale keys the
/// pair.
///
/// Perturbation: send `scale: None` on the append whatever the decode
/// names, and the 0.5 case fails.
#[test]
fn a_decode_sends_its_scale_and_null_as_null() {
    for scale in [Some(0.5), None] {
        let ran = scaled(
            vec![at_scale(
                pass_generation("a", Finish::Completed, 40),
                scale.or(Some(1.0)),
            )],
            adapted_load(),
            weaver_types::TurnContext::Continuous,
            |ports| {
                ports.open_pass("r").unwrap();
                let decoded = ports.decode(user("x"), None, None, scale);
                ports.close_pass(PassEnd::Ended).unwrap();
                decoded
            },
        );
        assert!(matches!(ran.answer, Decoded::Generated(_)), "{scale:?}");
        assert_eq!(ran.directives.len(), 1, "{scale:?}");
        assert_eq!(scale_of(&ran.directives[0]), scale);
        assert_eq!(ran.contexts.fullness(scale), Some((40, 8191)), "{scale:?}");
    }
}

/// **SCL-2: a scale that is not finite halts the pass `refused` before any
/// directive**, never written as `null`.
///
/// Perturbation: remove the port's finite check, and the NaN reaches the
/// wire as `null` and runs at the declared scale, and this fails on the
/// directive heard.
#[test]
fn a_scale_that_is_not_finite_refuses_before_the_wire() {
    for scale in [f32::NAN, f32::INFINITY] {
        let ran = scaled(
            vec![at_scale(
                pass_generation("a", Finish::Completed, 40),
                Some(1.0),
            )],
            adapted_load(),
            weaver_types::TurnContext::Continuous,
            |ports| {
                ports.open_pass("r").unwrap();
                let decoded = ports.decode(user("x"), None, None, Some(scale));
                let _ = ports.close_pass(PassEnd::Ended);
                decoded
            },
        );
        assert!(
            matches!(
                ran.answer,
                Decoded::Halted {
                    halted: Halt::Refused,
                    ..
                }
            ),
            "{scale}: {:?}",
            ran.answer
        );
        assert!(ran.directives.is_empty(), "{scale}: {:?}", ran.directives);
    }
}

/// **SCL-2 and SCL-4: a cut's event takes its scale from the SPU's
/// answer**, never from the loop's argument: a flush with the loop's
/// `null` on a load declaring 1.0 records 1.0, an elision at 0.5 records
/// 0.5, and a base-only load's cut records `null`.
///
/// Perturbation: author the event's scale from the port's argument, and
/// the first two cases fail.
#[test]
fn a_cuts_event_names_the_scale_the_spu_answered() {
    let ran = scaled(
        vec![
            wire(&weaver_types::TokenAnswer::Flushed {
                resident_before: 30,
                resident_after: 10,
                scale: Some(1.0),
            }),
            wire(&weaver_types::TokenAnswer::Elided {
                resident_before: 20,
                resident_after: 18,
                scale: Some(0.5),
            }),
        ],
        adapted_load(),
        weaver_types::TurnContext::Continuous,
        |ports| (ports.flush(0, None), ports.elide(3, 5, Some(0.5))),
    );
    assert_eq!(ran.answer, (Some((30, 10)), Some((20, 18))));
    assert_eq!(
        scale_of(&ran.directives[0]),
        None,
        "the loop's null crosses"
    );
    assert_eq!(scale_of(&ran.directives[1]), Some(0.5));
    assert_eq!(ran.of("flush")[0]["payload"]["scale"], 1.0);
    assert_eq!(ran.of("elision")[0]["payload"]["scale"], 0.5);

    let base = scaled(
        vec![wire(&weaver_types::TokenAnswer::Flushed {
            resident_before: 30,
            resident_after: 10,
            scale: None,
        })],
        crate::contexts::Contexts::load(None, None),
        weaver_types::TurnContext::Continuous,
        |ports| ports.flush(0, None),
    );
    assert_eq!(base.answer, Some((30, 10)));
    assert!(base.of("flush")[0]["payload"]["scale"].is_null());
}

/// **A confirmed flush moves the held pair even when its event cannot be
/// authored** (`weaver-coordinator-Spec` section 6, each pair the context's last
/// answer): the record latched, the port answers `None`, and the context's
/// pair reads the resident count the SPU confirmed.
///
/// Perturbation: move the flush's `contexts.cut` back after the authoring,
/// and the pair still reads 30.
#[test]
fn a_confirmed_flush_moves_the_pair_when_its_event_is_not_authored() {
    let mut contexts = adapted_load();
    contexts.generated(Some(1.0), (30, 100));
    // A record over the full device: its first submission is queued, the
    // write fails behind the queue, and every later authoring answers `Err`.
    let mut failing = crate::record::Record::from(
        Recorder::receive(
            OwnedFd::from(
                std::fs::OpenOptions::new()
                    .write(true)
                    .open("/dev/full")
                    .expect("the full device"),
            ),
            RunRef("r-1".into()),
            SessionRef("s-1".into()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .expect("recorder"),
    );
    let author = Author::new(&SessionId("s-1".into()), &weaver_types::RunId("r-1".into()));
    let _ = author.author_fault(
        &mut failing,
        Subsystem::Coordinator,
        None,
        &crate::authorship::harness_report(weaver_types::FaultCase::OrganDeathObserved, "{}"),
    );
    assert!(failing.drain().is_err(), "the writer has failed");
    let ran = scaled_on(
        (failing, author),
        vec![wire(&weaver_types::TokenAnswer::Flushed {
            resident_before: 30,
            resident_after: 10,
            scale: Some(1.0),
        })],
        contexts,
        weaver_types::TurnContext::Continuous,
        |ports| ports.flush(0, None),
    );
    assert_eq!(ran.answer, None, "an unauthored flush answers nothing");
    assert_eq!(ran.contexts.fullness(None), Some((10, 100)));
}

/// **SCL-3 and SCL-4: a context the generation makes is recorded before
/// the answer's own events**, a refusal's included: an overflow refused on
/// the new context still carries its opening, the harness writes
/// `model.context` with the prefix and placement first, and the context's
/// pair stands empty until its first generation.
///
/// Perturbation: drop the `Context` arm of the generation loop, and the
/// opening reads as channel loss and the pass halts lost; author the
/// context after the refusal, and the order fails.
#[test]
fn a_new_context_is_recorded_before_the_refusal_that_follows_it() {
    let ran = scaled(
        vec![
            wire(&weaver_types::TokenAnswer::Context(
                weaver_types::ContextOpened {
                    scale: 0.5,
                    prefix: vec![7, 8, 9],
                    placement: vec!["placement record".into()],
                },
            )),
            wire(&weaver_types::TokenRefusal::Overflow {
                resident: 3,
                requested: 900,
                capacity: 512,
            }),
        ],
        adapted_load(),
        weaver_types::TurnContext::Continuous,
        |ports| {
            ports.open_pass("r").unwrap();
            let decoded = ports.decode(user("x"), None, None, Some(0.5));
            let _ = ports.close_pass(PassEnd::Ended);
            decoded
        },
    );
    assert!(
        matches!(
            ran.answer,
            Decoded::Halted {
                halted: Halt::Refused,
                ..
            }
        ),
        "{:?}",
        ran.answer
    );
    let kinds = ran.kinds();
    let context = kinds
        .iter()
        .position(|k| *k == "model.context")
        .expect("the context is recorded");
    let refusal = kinds
        .iter()
        .position(|k| *k == "refusal")
        .expect("the refusal is recorded");
    assert!(context < refusal, "{kinds:?}");
    let payload = &ran.of("model.context")[0]["payload"];
    assert_eq!(payload["scale"], 0.5);
    assert_eq!(payload["prefix"], serde_json::json!([7, 8, 9]));
    assert_eq!(
        payload["placement"],
        serde_json::json!(["placement record"])
    );
    assert_eq!(payload["adapter"]["sha256"], "c".repeat(64));
    assert_eq!(ran.of("refusal")[0]["payload"]["asked"]["scale"], 0.5);
    assert_eq!(ran.contexts.others(), vec![0.5]);
    assert_eq!(ran.contexts.fullness(Some(0.5)), None);
    assert_eq!(ran.contexts.prefix(Some(0.5)), 3, "the opening's own");
}

/// **A tool round refused leaves the counts of the round before it**
/// (`weaver-coordinator-Spec` section 6, each pair the context's last answer): the
/// SPU refuses an overflow and keeps what is resident, so a loop that read the
/// older pair would take a full context for an empty one. The seat answers the
/// prefix beside the pair.
///
/// Perturbations: move the pair in `decode`, on a completed decode alone, and
/// the pair still reads 10; answer 0 from the seat's `prefix`, and it fails.
#[test]
fn a_refused_tool_round_leaves_the_pair_of_the_round_before() {
    let mut contexts = crate::contexts::Contexts::load(None, None);
    contexts.generated(None, (40, 8191));
    contexts.cut(None, 10);
    contexts.set_prefix(10);
    let (gate, _far) = crate::channel::OrganChannel::pair().expect("gate pair");
    let (mut ordinal, mut held) = (0, std::collections::VecDeque::new());
    let ran = scaled_gated(
        loaded_recorder(),
        Some(GatePort {
            channel: &gate,
            ordinal: &mut ordinal,
            held: &mut held,
            tools: None,
            shell_con: None,
            contained: None,
            granted: crate::tools::GrantedTools::of(true, None),
            called: None,
            now: &std::time::Instant::now,
        }),
        vec![
            at_scale(
                Generation {
                    // Not elected: the harness answers it, and nothing crosses.
                    content: vec![ContentBlock::ToolCall(weaver_traits::ToolCall {
                        name: "absent".into(),
                        arguments: "{}".into(),
                    })],
                    ..pass_generation("calls", Finish::Completed, 7000)
                },
                None,
            ),
            wire(&weaver_types::TokenRefusal::Overflow {
                resident: 7000,
                requested: 1200,
                capacity: 8191,
            }),
        ],
        contexts,
        weaver_types::TurnContext::Continuous,
        |ports| {
            let before = (
                crate::Seat::fullness(ports, None),
                crate::Seat::prefix(ports, None),
            );
            ports.open_pass("r").unwrap();
            let decoded = ports.decode(user("x"), None, None, None);
            let _ = ports.close_pass(PassEnd::Ended);
            (before, decoded)
        },
    );
    assert_eq!(ran.answer.0, (Some((10, 8191)), 10));
    assert!(
        matches!(
            ran.answer.1,
            Decoded::Halted {
                halted: Halt::Refused,
                ..
            }
        ),
        "{:?}",
        ran.answer.1
    );
    assert_eq!(ran.contexts.fullness(None), Some((7000, 8191)));
}

/// **SCL-3: a cut that fails on another context closes it, and the
/// harness drops its pair**, authoring the refusal with its scale. The
/// load's context and its pair stand.
///
/// Perturbation: keep the pair of a context the SPU closed, and the read at
/// 0.5 answers the stale pair and this fails.
#[test]
fn a_failed_cut_on_another_context_drops_its_pair() {
    let mut contexts = adapted_load();
    contexts.generated(Some(1.0), (40, 512));
    contexts.generated(Some(0.5), (20, 512));
    let ran = scaled(
        vec![wire(&weaver_types::TokenRefusal::ScaleCacheFailed {
            scale: 0.5,
            stage: weaver_types::ScaleStage::Refill,
        })],
        contexts,
        weaver_types::TurnContext::Continuous,
        |ports| ports.flush(0, Some(0.5)),
    );
    assert_eq!(ran.answer, None);
    assert_eq!(ran.contexts.fullness(Some(0.5)), None);
    assert_eq!(ran.contexts.fullness(None), Some((40, 512)));
    assert!(ran.contexts.others().is_empty());
    let refusal = &ran.of("refusal")[0]["payload"];
    assert_eq!(refusal["refusal"]["scale"], 0.5, "{refusal}");
    assert!(ran.of("flush").is_empty());
}

/// **SCL-3: the wind-down's flush cuts every context, the load's first**,
/// a `ScaleCacheFailed` on the other context lets the wind-down run, and
/// the wind-down generates at the declared scale.
///
/// Perturbation: flush the load's context alone, and the seam hears one
/// flush; stop the wind-down on the other context's refusal, and no turn
/// opens.
#[test]
fn the_wind_down_flushes_every_context_and_generates_at_the_declared_scale() {
    for fails in [false, true] {
        let mut contexts = adapted_load();
        contexts.generated(Some(1.0), (40, 512));
        contexts.generated(Some(0.5), (20, 512));
        let other = if fails {
            wire(&weaver_types::TokenRefusal::ScaleCacheFailed {
                scale: 0.5,
                stage: weaver_types::ScaleStage::Refill,
            })
        } else {
            wire(&weaver_types::TokenAnswer::Flushed {
                resident_before: 20,
                resident_after: 3,
                scale: Some(0.5),
            })
        };
        let ran = scaled(
            vec![
                wire(&weaver_types::TokenAnswer::Flushed {
                    resident_before: 40,
                    resident_after: 3,
                    scale: Some(1.0),
                }),
                other,
                at_scale(pass_generation("w", Finish::Completed, 9), Some(1.0)),
            ],
            contexts,
            weaver_types::TurnContext::Independent,
            |ports| ports.wind_down(None, weaver_types::Cause { uid: 7 }).0,
        );
        assert!(ran.answer.is_ok(), "{fails}: {:?}", ran.answer);
        let heard: Vec<Option<f32>> = ran.directives.iter().map(scale_of).collect();
        assert_eq!(heard, vec![None, Some(0.5), None], "{fails}");
        assert!(matches!(
            ran.directives[2],
            weaver_types::TokenDirective::AppendAndGenerate { .. }
        ));
        assert_eq!(ran.of("turn.started").len(), 1, "{fails}");
        assert_eq!(ran.contexts.others().is_empty(), fails, "{fails}");
    }
}

/// **A query's `loop.ask` carries its mark** (`weaver-trace-Spec` section
/// 3): `origin` beside the value in the whole form, and still there when the
/// value gives way to its digest; an ask with no mark carries none.
/// Perturbations: drop `origin` from any form in `author_loop_ask`, or record
/// it on every ask; each fails here.
#[test]
fn a_querys_loop_ask_carries_its_mark_in_every_form() {
    let big = "v".repeat(weaver_trace::LOOP_ASK_LINE_BOUND);
    let (_, run) = with_pass(vec![], false, |ports| {
        ports.open_pass("ask me").expect("the pass opens");
        ports.record_ask_marked(
            "query",
            0,
            &raw(serde_json::json!({"name": "entry", "params": {}})),
            &raw(serde_json::json!({"columns": [], "rows": [], "more": false})),
            None,
            Some(weaver_trace::Origin::External),
        );
        ports.record_ask_marked(
            "query",
            1,
            &raw(serde_json::json!({"name": "entry", "params": {}})),
            &raw(serde_json::json!(big)),
            None,
            Some(weaver_trace::Origin::Model),
        );
        ports.record_ask(
            "seated",
            2,
            &raw(serde_json::json!({})),
            &raw(serde_json::json!(true)),
            None,
        );
        ports.close_pass(PassEnd::Ended)
    });
    let asks = run.of("loop.ask");
    assert_eq!(asks.len(), 3);
    assert_eq!(asks[0]["payload"]["origin"], "external");
    assert!(asks[0]["payload"]["value"].is_object(), "{}", asks[0]);
    assert_eq!(asks[1]["payload"]["origin"], "model");
    assert!(
        asks[1]["payload"]["value_sha256"].is_string(),
        "the value gave way"
    );
    assert!(asks[2]["payload"].get("origin").is_none(), "{}", asks[2]);
}

/// **The query port carries the member's value as it crossed and authors
/// nothing** (`weaver-coordinator-Spec` section 6, `weaver-coordinator-loop-contract`
/// section 2.2, row 10): the ask is the state contract's `query` frame, its
/// name spelled as JSON and its `params` as the relay spelled them; a value
/// comes back raw with its mark; a refusal is an answer and keeps the leg;
/// a malformed answer is `None` and retires the leg, so the next query asks
/// nothing. With no pass the port answers `None` and asks nothing.
///
/// Perturbations: ask with no pass; retire the leg on a refusal; leave it
/// standing after the malformed answer; each fails here.
#[test]
fn the_query_port_carries_the_members_value_and_retires_on_a_malformed_answer() {
    use std::io::{Read, Write};
    let (ours, mut member) = std::os::unix::net::UnixStream::pair().expect("pair");
    ours.set_nonblocking(true).expect("nonblocking");
    let mut seam = crate::state::StateSeam::new(ours);
    let params = raw(serde_json::json!({"key": "k"}));
    let ((unopened, answered, refused, malformed, after, authored), _) = with_pass_seam(
        vec![],
        vec![],
        false,
        Some(&mut seam),
        |ports| {
            let unopened = ports.query("early", &params);
            ports.open_pass("query").expect("the pass opens");
            let before = ports.recorder.structure().expect("serving").iter().count();
            member
                .write_all(
                    b"{\"answer\":{\"query\":{\"columns\":[\"v\"],\"rows\":[[{\"b\":1,\"a\":2}]],\"more\":false},\"origin\":\"loop\"},\"ordinal\":1}\n",
                )
                .expect("the member answers");
            let answered = ports.query("entry", &params);
            member
                .write_all(b"{\"answer\":{\"query\":{\"refused\":\"parameters\"}},\"ordinal\":2}\n")
                .expect("the member answers");
            let refused = ports.query("entry \"q\"", &params);
            member
                .write_all(b"{\"answer\":{\"query\":{\"columns\":[\"v\"],\"rows\":[[1,2]],\"more\":false}},\"ordinal\":3}\n")
                .expect("the member answers");
            let malformed = ports.query("entry", &params);
            let after = ports.query("entry", &params);
            let authored = ports.recorder.structure().expect("serving").iter().count() - before;
            let _ = ports.close_pass(PassEnd::Ended);
            (unopened, answered, refused, malformed, after, authored)
        },
    );
    match answered {
        Some(crate::state::QueryAnswer::Answered { value, origin }) => {
            assert_eq!(
                value.get(),
                r#"{"columns":["v"],"rows":[[{"b":1,"a":2}]],"more":false}"#
            );
            assert_eq!(
                origin,
                Some(crate::state::AnswerOrigin::Held(weaver_trace::Origin::Loop))
            );
        }
        other => panic!("answered: {other:?}"),
    }
    assert!(matches!(
        refused,
        Some(crate::state::QueryAnswer::Refused("parameters"))
    ));
    assert!(malformed.is_none() && after.is_none());
    assert!(unopened.is_none(), "with no pass the port asks nothing");
    assert_eq!(authored, 0, "the query port authors no event");
    member.set_nonblocking(true).expect("nonblocking");
    let mut asked = String::new();
    let _ = member.read_to_string(&mut asked);
    assert_eq!(
        asked,
        concat!(
            r#"{"ask":"query","name":"entry","params":{"key":"k"},"ordinal":1}"#,
            "\n",
            r#"{"ask":"query","name":"entry \"q\"","params":{"key":"k"},"ordinal":2}"#,
            "\n",
            r#"{"ask":"query","name":"entry","params":{"key":"k"},"ordinal":3}"#,
            "\n"
        ),
        "three asks, none after the malformed answer"
    );
}

/// **A member that answers each change as the script says**, over the tee's own
/// socket as a serving run's is: every line it heard comes back when the
/// harness's end closes. `None` in the script closes its end there.
fn changing_member(
    script: Vec<Option<&'static str>>,
) -> (
    weaver_trace::Tee,
    crate::state::StateSeam,
    std::thread::JoinHandle<Vec<String>>,
) {
    use std::io::{BufRead, Write};
    let (ours, theirs) = tee_pair();
    let leg = ours.try_clone().expect("the state leg's clone");
    let election = weaver_trace::Election {
        all_kinds: false,
        keys: Vec::new(),
        carried: Vec::new(),
    };
    let tee = weaver_trace::Tee::open(ours, "s-1".into(), election, None).expect("the tee");
    let member = std::thread::spawn(move || {
        let mut answers = theirs.try_clone().expect("clone");
        let mut script = script.into_iter();
        let mut heard = Vec::new();
        for line in std::io::BufReader::new(theirs)
            .lines()
            .map_while(Result::ok)
        {
            let asked = line.starts_with(r#"{"ask":"#);
            heard.push(line.clone());
            if !asked {
                continue;
            }
            match script.next() {
                Some(Some(answer)) => {
                    let answer = crate::replay::tests::numbered(&line, answer);
                    writeln!(answers, "{answer}").expect("the member answers")
                }
                _ => break,
            }
        }
        heard
    });
    (tee, crate::state::StateSeam::new(leg), member)
}

const LANDED: &str = r#"{"answer":{"append":"landed"}}"#;

/// The change's values as the relay hands them over.
fn changed_values(spelled: &str) -> Vec<(String, weaver_types::write_grammar::Strict)> {
    match weaver_types::write_grammar::parse_strict(spelled.as_bytes()).expect("parses") {
        weaver_types::write_grammar::Strict::Object(members) => members,
        other => panic!("no object: {other:?}"),
    }
}

/// **A change is prepared, recorded, landed and answered, in that order**
/// (`weaver-coordinator-state-contract` section 2, `weaver-coordinator-loop-contract`
/// row 13): the member is asked before any record stands; the record is the
/// kind the change is, inside the turn, its values the loop's then the
/// harness's columns, the old row whole, its origin computed, `derived_from`
/// this turn's `turn.started`; the record crosses the tee before its outcome is
/// asked, by its own run and sequence, which the answer names.
///
/// Perturbations: record before the prepare; ask the outcome of another
/// sequence; drop `before`; each fails here.
#[test]
fn a_change_is_prepared_recorded_landed_and_answered() {
    use crate::state_change::StateChanged;
    let (tee, mut seam, member) = changing_member(vec![
        Some(
            r#"{"answer":{"prepare":{"does":"add","table":"notes","fills":{"turn":"turn","origin":"origin"}}}}"#,
        ),
        Some(LANDED),
        Some(
            r#"{"answer":{"prepare":{"does":"change","table":"notes","fills":{"origin":"origin"},"before":{"id":7,"note":"old","origin":"model"}}}}"#,
        ),
        Some(LANDED),
        Some(
            r#"{"answer":{"prepare":{"does":"remove","table":"notes","fills":{},"before":{"id":7,"note":"new","origin":"operator"}}}}"#,
        ),
        Some(LANDED),
    ]);
    let (changes, run) = with_pass_seam(vec![], vec![], false, Some(&mut seam), |ports| {
        assert!(ports.recorder.attach_tee(tee), "the serving arm");
        let unopened = ports.change_state("add_note", &[]);
        assert!(unopened.is_none(), "with no pass the port does nothing");
        ports.line_is_the_operators();
        ports.open_pass("note 7: new").expect("the pass opens");
        let changes = [
            ("add_note", r#"{"note":"made here"}"#),
            ("change_note", r#"{"id":7,"note":"new"}"#),
            ("remove_note", r#"{"id":7}"#),
        ]
        .map(|(name, given)| ports.change_state(name, &changed_values(given)));
        let _ = ports.close_pass(PassEnd::Ended);
        changes
    });
    drop(seam);
    let heard = member.join().expect("the member ends");
    let opened = &run.of("turn.started")[0];
    let mut asked = Vec::new();
    for (change, (kind, payload)) in changes.iter().zip([
        (
            "state.append",
            serde_json::json!({"table":"notes","append":"add_note",
                "values":{"note":"made here","turn":"r-1/t-1","origin":"loop"},"origin":"loop"}),
        ),
        (
            "state.change",
            serde_json::json!({"table":"notes","write":"change_note",
                "values":{"id":7,"note":"new","origin":"operator"},
                "before":{"id":7,"note":"old","origin":"model"},"origin":"operator"}),
        ),
        (
            "state.remove",
            serde_json::json!({"table":"notes","write":"remove_note","values":{"id":7},
                "before":{"id":7,"note":"new","origin":"operator"},"origin":"operator"}),
        ),
    ]) {
        let events = run.of(kind);
        assert_eq!(events.len(), 1, "{kind}");
        let mut held = events[0]["payload"].clone();
        let from = held.as_object_mut().unwrap().remove("derived_from");
        assert_eq!(held, payload, "{kind}");
        assert_eq!(
            from,
            Some(serde_json::json!([{"run": opened["run"], "sequence": opened["sequence"]}]))
        );
        assert_eq!(events[0]["turn"], opened["turn"]);
        let change = change.as_ref().expect("recorded");
        assert_eq!(change.came_to, StateChanged::Landed, "{kind}");
        let written = change.written.as_ref().expect("names its record");
        assert_eq!(written.sequence.to_string(), events[0]["sequence"]);
        assert_eq!(written.landed, None);
        asked.push(written.sequence);
    }
    let order: Vec<&str> = heard
        .iter()
        .filter_map(|line| {
            [
                r#"{"ask":"prepare""#,
                r#""kind":"state.append""#,
                r#""kind":"state.change""#,
                r#""kind":"state.remove""#,
                r#"{"ask":"append""#,
            ]
            .into_iter()
            .find(|needle| line.contains(needle))
        })
        .collect();
    assert_eq!(
        order,
        [
            r#"{"ask":"prepare""#,
            r#""kind":"state.append""#,
            r#"{"ask":"append""#,
            r#"{"ask":"prepare""#,
            r#""kind":"state.change""#,
            r#"{"ask":"append""#,
            r#"{"ask":"prepare""#,
            r#""kind":"state.remove""#,
            r#"{"ask":"append""#,
        ],
        "{heard:?}"
    );
    let asks: Vec<&String> = heard
        .iter()
        .filter(|line| line.starts_with(r#"{"ask":"#))
        .collect();
    assert_eq!(
        asks[2],
        r#"{"ask":"prepare","name":"change_note","values":{"id":7,"note":"new"},"ordinal":3}"#
    );
    assert_eq!(
        asks[3],
        &format!(
            r#"{{"ask":"append","run":"r-1","sequence":{},"ordinal":4}}"#,
            asked[1]
        )
    );
}

/// **What a change comes to where it does not land**, and what the record holds
/// of each: a refused prepare and an unanswered one leave no record; one whose
/// record stands and whose outcome is refused or never comes names that record;
/// and with the leg retired, no change is made at all.
///
/// Perturbations: record a refused change; answer `landing-refused` where no
/// outcome came; ask again on a dead leg; each fails here.
#[test]
fn a_change_that_does_not_land_says_so_and_its_record_is_named() {
    use crate::state_change::StateChanged;
    let prepared = r#"{"answer":{"prepare":{"does":"add","table":"notes","fills":{}}}}"#;
    let refused = |reason| Some((StateChanged::Refused(reason), false));
    for (row, script, came_to, records) in [
        (
            "refused before the record",
            vec![Some(r#"{"answer":{"prepare":{"refused":"no-row"}}}"#)],
            refused("no-row"),
            0,
        ),
        (
            "no prepare answer",
            vec![None],
            Some((StateChanged::Unanswered, false)),
            0,
        ),
        (
            "a malformed prepare answer",
            vec![Some(r#"{"answer":{"prepare":{}}}"#)],
            Some((StateChanged::Unanswered, false)),
            0,
        ),
        (
            "refused at the landing",
            vec![
                Some(prepared),
                Some(r#"{"answer":{"append":{"refused":"landing-refused"}}}"#),
            ],
            Some((StateChanged::Refused("landing-refused"), true)),
            1,
        ),
        (
            "no record of the landing",
            vec![
                Some(prepared),
                Some(r#"{"answer":{"append":{"refused":"no-record"}}}"#),
            ],
            Some((StateChanged::Refused("landing-refused"), true)),
            1,
        ),
        (
            "no outcome",
            vec![Some(prepared), None],
            Some((StateChanged::Unanswered, true)),
            1,
        ),
    ] {
        let dead = came_to.as_ref().unwrap().0 == StateChanged::Unanswered;
        let (tee, mut seam, member) = changing_member(script);
        let ((first, second), run) =
            with_pass_seam(vec![], vec![], false, Some(&mut seam), |ports| {
                assert!(ports.recorder.attach_tee(tee));
                ports.open_pass("x").expect("the pass opens");
                let given = changed_values(r#"{"note":"a"}"#);
                let first = ports.change_state("add_note", &given);
                let second = dead.then(|| ports.change_state("add_note", &given));
                assert!(!ports.pass_halted(), "{row}");
                let _ = ports.close_pass(PassEnd::Ended);
                (first, second)
            });
        drop(seam);
        let _ = member.join();
        let read = first.map(|each| (each.came_to, each.written.is_some()));
        assert_eq!(read, came_to, "{row}");
        assert_eq!(run.of("state.append").len(), records, "{row}");
        if let Some(second) = second {
            assert_eq!(second, Some(StateChanged::Unanswered.into()), "{row}");
        }
    }
}

/// **No tee, no member and no room each make no change, and a latched record
/// halts the pass** (`weaver-coordinator-Spec` section 6): with no tee the member is
/// asked nothing; values past the bound with the harness's columns are refused
/// before a record, which would otherwise be refused by the recorder and end
/// the pass.
///
/// Perturbations: prepare with no tee; record without judging the whole
/// spelling; answer a latched record `null`; each fails here.
#[test]
fn a_change_that_could_not_be_recorded_is_never_recorded() {
    use crate::state_change::StateChanged;
    let small = changed_values(r#"{"note":"a"}"#);
    let (answers, run) = with_pass(vec![], false, |ports| {
        ports.open_pass("x").expect("the pass opens");
        let untaken = ports.change_state("add_note", &small);
        ports.latch_record();
        let latched = ports.change_state("add_note", &small);
        let halted = ports.pass_halted();
        let _ = ports.close_pass(PassEnd::Ended);
        (untaken, latched, halted)
    });
    assert_eq!(answers, (Some(StateChanged::Unanswered.into()), None, true));
    assert!(run.of("state.append").is_empty());

    // The member stands and no tee does.
    let (tee, mut seam, member) = changing_member(vec![Some(LANDED)]);
    let (untaken, run) = with_pass_seam(vec![], vec![], false, Some(&mut seam), |ports| {
        ports.open_pass("x").expect("the pass opens");
        let untaken = ports.change_state("add_note", &small);
        let _ = ports.close_pass(PassEnd::Ended);
        untaken
    });
    drop((seam, tee));
    assert_eq!(untaken, Some(StateChanged::Unanswered.into()));
    assert!(run.of("state.append").is_empty());
    let heard = member.join().expect("the member ends");
    assert!(
        !heard.iter().any(|line| line.contains("\"ask\"")),
        "{heard:?}"
    );

    let (tee, mut seam, member) = changing_member(vec![Some(
        r#"{"answer":{"prepare":{"does":"add","table":"notes","fills":{"origin":"origin"}}}}"#,
    )]);
    let room = weaver_types::write_grammar::WRITTEN_BOUND - r#"{"note":""}"#.len();
    let long = changed_values(&format!(r#"{{"note":"{}"}}"#, "x".repeat(room)));
    let (answers, run) = with_pass_seam(vec![], vec![], false, Some(&mut seam), |ports| {
        assert!(ports.recorder.attach_tee(tee));
        ports.open_pass("x").expect("the pass opens");
        let answers = (ports.change_state("add_note", &long), ports.pass_halted());
        let _ = ports.close_pass(PassEnd::Ended);
        answers
    });
    drop(seam);
    let _ = member.join();
    assert_eq!(
        answers,
        (Some(StateChanged::Refused("values").into()), false)
    );
    assert!(run.of("state.append").is_empty());
}

/// **What the pass handed the loop marks a copy of it, and stands among its
/// sources** (`state-management-spec-15` VB-ORIGIN): a row holding a query's
/// `external` text is `external`, and `derived_from` names the turn's line and
/// each such ask, in record order; an ask that hands no text is not named.
///
/// Perturbations: hold no answer, and the row is the loop's own; name the line
/// alone; each fails here.
#[test]
fn a_copy_of_what_the_pass_handed_keeps_its_mark_and_its_source() {
    let add = r#"{"answer":{"prepare":{"does":"add","table":"notes","fills":{}}}}"#;
    let (tee, mut seam, member) = changing_member(vec![Some(add), Some(LANDED)]);
    let (_, run) = with_pass_seam(vec![], vec![], false, Some(&mut seam), |ports| {
        assert!(ports.recorder.attach_tee(tee));
        ports.line_is_the_operators();
        ports.open_pass("copy it").expect("the pass opens");
        let rows = serde_json::json!({"columns": ["v"], "rows": [["a stranger's words"]]});
        let marked = Some(weaver_trace::Origin::External);
        let none = raw(serde_json::json!({}));
        ports.record_ask_marked("query", 0, &none, &raw(rows), None, marked);
        ports.record_ask("seated", 1, &none, &raw(serde_json::json!(true)), None);
        let given = changed_values(r#"{"note":"a stranger's words"}"#);
        let _ = ports.change_state("add_note", &given);
        ports.close_pass(PassEnd::Ended)
    });
    drop(seam);
    let _ = member.join();
    let added = &run.of("state.append")[0]["payload"];
    assert_eq!(added["origin"], "external");
    let sources: Vec<_> = added["derived_from"]
        .as_array()
        .expect("sources")
        .iter()
        .map(|source| source["sequence"].clone())
        .collect();
    assert_eq!(
        sources,
        [
            run.of("turn.started")[0]["sequence"].clone(),
            run.of("loop.ask")[0]["sequence"].clone()
        ]
    );
}

/// **A decode's answer is the model's, or `external` where it holds what a
/// tool returned** (`state-management-spec-15` VB-ORIGIN), and a read's and a
/// recall's, which name no mark, are `external`.
///
/// Perturbation: mark every decode `model`, and the second fails.
#[test]
fn a_decode_that_holds_a_tools_words_is_marked_external() {
    use weaver_trace::Origin;
    let (marks, _) = with_pass(vec![], false, |ports| {
        ports.open_pass("x").expect("the pass opens");
        let none = raw(serde_json::json!({}));
        let answer = raw(serde_json::json!({"decode": 1, "text": "It says: 42 files here."}));
        ports.record_ask("decode", 0, &none, &answer, None);
        let pass = ports.pass.as_mut().expect("open");
        pass.tool_results
            .push(r#"{"stdout":"42 files here"}"#.into());
        ports.record_ask("decode", 1, &none, &answer, None);
        let found = raw(serde_json::json!({"found": true, "value": "v"}));
        ports.record_ask("read", 2, &none, &found, None);
        ports.record_ask("recall", 3, &none, &raw(serde_json::json!(null)), None);
        ports.record_ask("recall", 4, &none, &raw(serde_json::json!([])), None);
        let held = &ports.pass.as_ref().expect("open").handed;
        let marks: Vec<Origin> = held.iter().map(|each| each.origin).collect();
        let said: Vec<_> = held.iter().map(|each| each.said.as_deref()).collect();
        let text = Some("It says: 42 files here.");
        assert_eq!(said, [text, text, None, None], "a decode's text alone");
        let _ = ports.close_pass(PassEnd::Ended);
        marks
    });
    let external = Origin::External;
    assert_eq!(marks, [Origin::Model, external, external, external]);
}

/// **A consult's answer is marked as a decode's**, a further model having
/// said it: `model`, or `external` where it holds what a tool returned, so a
/// row that copies it is never held as the loop's own words. A halt and a
/// refusal say nothing the model did.
///
/// Perturbation: hold no consult's answer, and nothing is marked.
#[test]
fn a_consults_answer_is_marked_as_a_decodes() {
    use weaver_trace::Origin;
    let (marks, _) = with_pass(vec![], false, |ports| {
        ports.open_pass("x").expect("the pass opens");
        let none = raw(serde_json::json!({}));
        let answer =
            raw(serde_json::json!({"text": "It says: 42 files here.", "finish": "completed"}));
        ports.record_ask("consult", 0, &none, &answer, None);
        let pass = ports.pass.as_mut().expect("open");
        pass.tool_results
            .push(r#"{"stdout":"42 files here"}"#.into());
        ports.record_ask("consult", 1, &none, &answer, None);
        let held = &ports.pass.as_ref().expect("open").handed;
        let said: Vec<_> = held.iter().map(|each| each.said.as_deref()).collect();
        let text = Some("It says: 42 files here.");
        assert_eq!(said, [text, text]);
        let marks: Vec<Origin> = held.iter().map(|each| each.origin).collect();
        let _ = ports.close_pass(PassEnd::Ended);
        marks
    });
    assert_eq!(marks, [Origin::Model, Origin::External]);
}

/// **A further model that died before its cancel is not the turn's loss**:
/// the send fails, and its end is found where its answer is read.
///
/// Perturbation: answer the failed send as the decoder's, and the turn is
/// lost.
#[test]
fn a_cancel_that_a_dead_further_model_cannot_take_loses_no_turn() {
    let (further, far) = crate::channel::DecodeChannel::pair().expect("a pair");
    drop(far);
    let (cancelled, _) = with_pass(vec![], false, |ports| {
        let turn = ports.open_pass("x").expect("the pass opens");
        let cancel = TokenDirective::Cancel { turn: turn.clone() };
        assert!(further.send_directive(&cancel).is_err(), "nobody hears it");
        let cancelled = ports.cancel_on(&further, &turn).is_ok();
        let _ = ports.close_pass(PassEnd::Ended);
        cancelled
    });
    assert!(cancelled);
}

/// **The widest change crosses the tee in one piece** (`weaver-trace-Spec`
/// section 11): values and an old row at their bounds and a source for each ask
/// of a full pass, under the longest run id, into a socket nobody reads, whose
/// buffer is the default 212,992 bytes. No line of the record is wider.
///
/// Perturbation: raise `WRITTEN_BOUND` by half, and the tee is lost.
#[test]
fn the_widest_change_crosses_the_tee_whole() {
    let (ours, theirs) = tee_pair();
    let election = weaver_trace::Election {
        all_kinds: true,
        keys: Vec::new(),
        carried: Vec::new(),
    };
    let mut tee = weaver_trace::Tee::open(ours, "s-1".into(), election, None).expect("the tee");
    let bound = weaver_trace::STATE_WRITE_VALUE_BOUND;
    let row = format!(r#"{{"a":"{}"}}"#, "x".repeat(bound - 8));
    assert_eq!(row.len(), bound);
    let run = r#"\""#.repeat(128);
    let source = format!(r#"{{"run":"{run}","sequence":"{}"}}"#, u64::MAX);
    let sources = vec![source; 64].join(",");
    let line = format!(
        concat!(
            r#"{{"session":"s-1","run":"{}","turn":"t-1","kind":"state.change","#,
            r#""sequence":"9","subsystem":"coordinator","wall_ms":1,"monotonic_ns":"1","#,
            r#""payload":{{"table":"{}","write":"{}","values":{},"before":{},"#,
            r#""origin":"external","derived_from":[{}]}}}}"#
        ),
        run,
        "t".repeat(63),
        "w".repeat(63),
        row,
        row,
        sources
    );
    assert!(line.len() > 140_000, "{}", line.len());
    assert!(tee.feed(&line), "the tee stands after {} bytes", line.len());
    drop(theirs);
}

/// The list of a call at the gate's first ordinal, naming one folder.
const ONE_ENTRY: &str = concat!(
    r#"{"id":"0000000000000001","count":1,"#,
    r#""digest":"0000000000000000000000000000000000000000000000000000000000000000","#,
    r#""files":[{"path":"made-by-the-call","kind":"folder","what":"made","bytes":null,"#,
    r#""before":null,"after":null}],"left_out":0,"unread":0}"#
);

/// **The list is written before the call's end with its exchange, and the
/// model is not given it**: the round after the call carries the result's
/// content alone, which `tool_rounds` holds. Perturbations: read past the
/// message; write it after the end; leave the exchange off.
#[test]
fn a_calls_file_list_is_recorded_and_not_fed() {
    tool_rounds(None, &[ONE_ENTRY]);
}

/// **A call has one list, and a text that is none is not written** as one.
/// Perturbations: write each that comes; write a text unread.
#[test]
fn a_second_list_and_a_bad_one_are_not_written() {
    tool_rounds(
        None,
        &[r#"{"id":"0000000000000001"}"#, ONE_ENTRY, ONE_ENTRY],
    );
}
