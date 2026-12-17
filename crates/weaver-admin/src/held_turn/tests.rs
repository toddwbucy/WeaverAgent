//! Test-only: `release-turn` and `refuse-turn`, per `weaver-admin-Spec`
//! section 4 (the held turn) and `weaver-admin-operator-contract` section 8.17.

use super::*;
use nix::sys::socket::{AddressFamily, MsgFlags, SockFlag, SockType, recv, send, socketpair};
use std::os::fd::AsRawFd;
use weaver_types::OrganEnvelope;

/// A fake worker on one end of a pair: it reads one directive, asserts it is
/// `expected`, and answers with `close` applied to the right close, or sends
/// nothing where `close` is `None`.
fn worker(
    expected: LifecycleDirective,
    close: Option<fn(&mut OrganEnvelope)>,
) -> (
    Coordination,
    std::thread::JoinHandle<()>,
    std::sync::mpsc::Sender<()>,
) {
    let (release, released) = std::sync::mpsc::channel::<()>();
    let (end, peer) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .unwrap();
    let handle = std::thread::spawn(move || {
        let mut bytes = vec![0; weaver_types::MAX_ENVELOPE_BYTES];
        let n = recv(peer.as_raw_fd(), &mut bytes, MsgFlags::empty()).unwrap();
        let request: OrganEnvelope = serde_json::from_slice(&bytes[..n]).unwrap();
        assert_eq!(request.payload, Payload::Directive(expected));
        let Some(close) = close else {
            // Hold the end open until the call returns, answering nothing,
            // so the silent case meets the bound and never a closed peer.
            let _ = released.recv();
            return;
        };
        let mut answer = OrganEnvelope {
            exchange: request.exchange,
            position: Position::Close,
            payload: Payload::Refusal(LifecycleRefusal::Malformed),
        };
        close(&mut answer);
        let bytes = serde_json::to_vec(&answer).unwrap();
        send(peer.as_raw_fd(), &bytes, MsgFlags::MSG_NOSIGNAL).unwrap();
    });
    (Coordination::adopt(end), handle, release)
}

fn held(answer: HoldAnswer) -> LifecycleDirective {
    LifecycleDirective::HeldTurn {
        answer,
        run: "r-1".into(),
        turn: "7".into(),
        uid: 73,
    }
}

type Close = Option<fn(&mut OrganEnvelope)>;

/// **The seventh exchange carries the answer back as section 8.17 says**:
/// `TurnReleased` or `TurnRefused` naming the asked run and turn; `NotHeld`
/// from `NotHeld` and from `OutOfOrder`, naming the asked run and turn; an
/// answer naming another run or another turn, the other answer's kind
/// whichever was asked, another exchange or any other close refuses
/// `Malformed`; no close within the bound is `Unanswered`.
///
/// Perturbations: drop the run-and-turn comparison, and the answer naming
/// another turn passes; compare the turn alone, and the answer naming
/// another run passes; drop the asked answer's comparison, and the release
/// answering a refuse passes; carry `OutOfOrder` through, and the
/// leave-pending case answers `OutOfOrder`.
#[test]
fn the_held_turns_answer_is_carried_back_or_refused() {
    let released = || LifecycleAnswer::TurnReleased {
        run: "r-1".into(),
        turn: "7".into(),
    };
    let not_held = || {
        Err(LifecycleRefusal::NotHeld {
            run: "r-1".into(),
            turn: "7".into(),
        })
    };
    let cases: Vec<(
        &str,
        HoldAnswer,
        Close,
        Result<LifecycleAnswer, LifecycleRefusal>,
    )> = vec![
        (
            "released",
            HoldAnswer::Release,
            Some(|e| {
                e.payload = Payload::Answer(LifecycleAnswer::TurnReleased {
                    run: "r-1".into(),
                    turn: "7".into(),
                })
            }),
            Ok(released()),
        ),
        (
            "refused",
            HoldAnswer::Refuse,
            Some(|e| {
                e.payload = Payload::Answer(LifecycleAnswer::TurnRefused {
                    run: "r-1".into(),
                    turn: "7".into(),
                })
            }),
            Ok(LifecycleAnswer::TurnRefused {
                run: "r-1".into(),
                turn: "7".into(),
            }),
        ),
        (
            "not held",
            HoldAnswer::Release,
            Some(|e| {
                e.payload = Payload::Refusal(LifecycleRefusal::NotHeld {
                    run: "r-1".into(),
                    turn: "7".into(),
                })
            }),
            not_held(),
        ),
        (
            "leave pending",
            HoldAnswer::Refuse,
            Some(|e| e.payload = Payload::Refusal(LifecycleRefusal::OutOfOrder)),
            not_held(),
        ),
        (
            "another turn",
            HoldAnswer::Release,
            Some(|e| {
                e.payload = Payload::Answer(LifecycleAnswer::TurnReleased {
                    run: "r-1".into(),
                    turn: "8".into(),
                })
            }),
            Err(LifecycleRefusal::Malformed),
        ),
        (
            "the other answer",
            HoldAnswer::Release,
            Some(|e| {
                e.payload = Payload::Answer(LifecycleAnswer::TurnRefused {
                    run: "r-1".into(),
                    turn: "7".into(),
                })
            }),
            Err(LifecycleRefusal::Malformed),
        ),
        (
            "the other answer, a refuse asked",
            HoldAnswer::Refuse,
            Some(|e| {
                e.payload = Payload::Answer(LifecycleAnswer::TurnReleased {
                    run: "r-1".into(),
                    turn: "7".into(),
                })
            }),
            Err(LifecycleRefusal::Malformed),
        ),
        (
            "another run",
            HoldAnswer::Release,
            Some(|e| {
                e.payload = Payload::Answer(LifecycleAnswer::TurnReleased {
                    run: "r-2".into(),
                    turn: "7".into(),
                })
            }),
            Err(LifecycleRefusal::Malformed),
        ),
        (
            "another exchange",
            HoldAnswer::Release,
            Some(|e| {
                e.exchange.ordinal += 1;
                e.payload = Payload::Answer(LifecycleAnswer::TurnReleased {
                    run: "r-1".into(),
                    turn: "7".into(),
                })
            }),
            Err(LifecycleRefusal::Malformed),
        ),
        (
            "another refusal",
            HoldAnswer::Release,
            Some(|_| {}),
            Err(LifecycleRefusal::Malformed),
        ),
        (
            "silent",
            HoldAnswer::Release,
            None,
            Err(LifecycleRefusal::Unanswered),
        ),
    ];
    for (name, answer, close, expected) in cases {
        // A case that answers is judged by its answer, under a generous bound
        // it must return well inside; only the silent case meets a short one.
        let answers = close.is_some();
        let (mut channel, handle, release) = worker(held(answer), close);
        let bound = if answers {
            std::time::Duration::from_secs(10)
        } else {
            std::time::Duration::from_millis(100)
        };
        let started = std::time::Instant::now();
        let result = ask(&mut channel, answer, "r-1".into(), "7".into(), 73, bound);
        let took = started.elapsed();
        drop(release);
        assert_eq!(result, expected, "{name}");
        if answers {
            assert!(
                took < bound / 2,
                "{name}: judged by the bound, not the answer"
            );
        }
        handle.join().unwrap();
    }
}

/// **The line is read exactly, before anything is dialed**: a held turn's
/// one line answers its run and turn, and an input out of shape refuses
/// `HoldAnswerRefused` naming the part that failed.
#[test]
fn the_line_names_the_held_turn_or_refuses_naming_its_part() {
    assert_eq!(
        read("release-turn", &b"{\"run\":\"r-1\",\"turn\":\"7\"}\n"[..]),
        Ok(("r-1".to_string(), "7".to_string()))
    );
    for (input, cause) in [
        (&b""[..], HoldInput::Input),
        (b"{\"run\":\"r-1\"}", HoldInput::Input),
        (b"{\"run\":\"\",\"turn\":\"7\"}", HoldInput::Run),
        (b"{\"run\":\"r-1\",\"turn\":\"\\u0007\"}", HoldInput::Turn),
    ] {
        assert_eq!(
            read("refuse-turn", input),
            Err(LifecycleRefusal::HoldAnswerRefused { cause }),
            "{}",
            String::from_utf8_lossy(input)
        );
    }
    let long = vec![b' '; weaver_types::conversation::HOLD_INPUT_BOUND + 1];
    assert_eq!(
        read("release-turn", &long[..]),
        Err(LifecycleRefusal::HoldAnswerRefused {
            cause: HoldInput::Input
        })
    );
}
