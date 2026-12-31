//! Delivery uses the completed execution's original bound, never another wait.
use super::interrupt_tests::{assert_no_peer_answer, fill_answer_socket};
use super::tests::{assert_wait_delay_consumed, delay_next_wait_until, exchange, pair};
use super::*;
use std::time::{Duration, Instant};

fn answer(deadline: Instant) -> ExecutionAnswer {
    ExecutionAnswer {
        files: None,
        outcome: ToolOutcome::Result {
            content: "contained result".into(),
        },
        containment_deadline: Some(deadline),
        ends_gate: false,
    }
}

fn misplaced(peer: &Channel) -> ExchangeId {
    let mut foreign = exchange();
    foreign.ordinal += 1;
    peer.send(&OrganEnvelope {
        exchange: foreign.clone(),
        position: Position::Open,
        payload: Payload::ToolCancel,
    })
    .unwrap();
    foreign
}

fn drain_pressure(peer: &Channel, filled: usize) {
    for _ in 0..filled {
        assert_eq!(peer.recv().unwrap().payload, Payload::ToolCancel);
    }
    assert_no_peer_answer(peer);
}

#[test]
fn an_expired_first_send_is_nondelivery_even_when_the_socket_is_writable() {
    let (gate, peer) = pair();
    let result = send_answer(
        &gate,
        &exchange(),
        answer(Instant::now() - Duration::from_secs(1)),
        &BTreeSet::new(),
    );
    assert!(matches!(result, Err(Unanswered::DeliveryBound {
        exchange: failed, answer: UndeliveredAnswer::ToolAnswer,
    }) if failed == exchange()));
    assert_no_peer_answer(&peer);
}

#[test]
fn an_unsent_refusal_at_containment_finish_names_its_exchange_and_original_bound() {
    let (gate, peer) = pair();
    let filled = fill_answer_socket(&gate);
    let foreign = misplaced(&peer);
    let active = exchange();
    let deadline = Instant::now() + Duration::from_millis(40);
    let mut supervisor = ContainmentSupervisor::new(
        Supervision::new(&gate, &active),
        Ok(Some(KillCause::Unload)),
        deadline,
    );
    supervisor.wait(Duration::ZERO);
    assert!(supervisor.supervision.pending_refusal.is_some());
    let result = supervisor.finish();
    assert!(matches!(result, Err(ShellEnd::DeliveryBound {
        exchange: failed, answer: UndeliveredAnswer::OutOfOrder,
    }) if failed == foreign));
    assert!(Instant::now() >= deadline);
    drain_pressure(&peer, filled);
}

#[test]
fn an_expired_first_refusal_send_is_nondelivery_even_when_the_socket_is_writable() {
    let (gate, peer) = pair();
    let foreign = misplaced(&peer);
    let active = exchange();
    let deadline = Instant::now() - Duration::from_secs(1);
    let mut supervisor = ContainmentSupervisor::new(
        Supervision::new(&gate, &active),
        Ok(Some(KillCause::Unload)),
        deadline,
    );
    // Receiving the misplaced control creates the exact refusal; its first
    // send has not happened, although the opposite direction is writable.
    supervisor.wait(Duration::ZERO);
    assert!(supervisor.supervision.pending_refusal.is_some());
    let result = supervisor.finish();
    assert!(matches!(result, Err(ShellEnd::DeliveryBound {
        exchange: failed, answer: UndeliveredAnswer::OutOfOrder,
    }) if failed == foreign));
    assert_no_peer_answer(&peer);
}

#[test]
fn a_refusal_queued_during_answer_delivery_expires_without_sending_the_tool_answer() {
    let (gate, peer) = pair();
    let filled = fill_answer_socket(&gate);
    let foreign = misplaced(&peer);
    let deadline = Instant::now() + Duration::from_millis(40);
    let result = send_answer(&gate, &exchange(), answer(deadline), &BTreeSet::new());
    assert!(matches!(result, Err(Unanswered::DeliveryBound {
        exchange: failed, answer: UndeliveredAnswer::OutOfOrder,
    }) if failed == foreign));
    assert!(Instant::now() >= deadline);
    drain_pressure(&peer, filled);
}

#[test]
fn observed_peer_teardown_remains_closed_during_answer_delivery_and_pending_refusal() {
    let (gate, peer) = pair();
    drop(peer);
    let result = send_answer(
        &gate,
        &exchange(),
        answer(Instant::now() + Duration::from_secs(1)),
        &BTreeSet::new(),
    );
    assert!(matches!(
        result,
        Err(Unanswered::Channel(ChannelFault::Closed))
    ));

    let (gate, peer) = pair();
    fill_answer_socket(&gate);
    misplaced(&peer);
    let active = exchange();
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut supervisor = ContainmentSupervisor::new(
        Supervision::new(&gate, &active),
        Ok(Some(KillCause::Unload)),
        deadline,
    );
    supervisor.wait(Duration::ZERO);
    assert!(supervisor.supervision.pending_refusal.is_some());
    drop(peer);
    let result = supervisor.finish();
    assert!(matches!(
        result,
        Err(ShellEnd::Channel(ChannelFault::Closed))
    ));
}

#[test]
fn a_terminal_send_rechecks_the_original_bound_after_its_zero_time_wait() {
    let (gate, peer) = pair();
    let deadline = Instant::now() + Duration::from_millis(100);
    delay_next_wait_until(deadline + Duration::from_millis(1));
    let result = send_answer(&gate, &exchange(), answer(deadline), &BTreeSet::new());
    assert_wait_delay_consumed();
    assert!(matches!(result, Err(Unanswered::DeliveryBound {
        exchange: failed, answer: UndeliveredAnswer::ToolAnswer,
    }) if failed == exchange()));
    assert_no_peer_answer(&peer);
}

#[test]
fn a_retained_refusal_rechecks_the_original_bound_after_writable_poll() {
    let (gate, peer) = pair();
    let foreign = misplaced(&peer);
    let active = exchange();
    let deadline = Instant::now() + Duration::from_millis(100);
    let mut supervisor = ContainmentSupervisor::new(
        Supervision::new(&gate, &active),
        Ok(Some(KillCause::Unload)),
        deadline,
    );
    supervisor.wait(Duration::ZERO);
    assert!(supervisor.supervision.pending_refusal.is_some());
    delay_next_wait_until(deadline + Duration::from_millis(1));
    let result = supervisor.finish();
    assert_wait_delay_consumed();
    assert!(matches!(result, Err(ShellEnd::DeliveryBound {
        exchange: failed, answer: UndeliveredAnswer::OutOfOrder,
    }) if failed == foreign));
    assert_no_peer_answer(&peer);
}

#[test]
fn peer_closure_observed_by_a_wait_keeps_its_identity_when_that_wait_crosses_the_bound() {
    let (gate, peer) = pair();
    drop(peer);
    let deadline = Instant::now() + Duration::from_millis(100);
    delay_next_wait_until(deadline + Duration::from_millis(1));
    let result = send_answer(&gate, &exchange(), answer(deadline), &BTreeSet::new());
    assert_wait_delay_consumed();
    assert!(matches!(
        result,
        Err(Unanswered::Channel(ChannelFault::Closed))
    ));

    let (gate, peer) = pair();
    misplaced(&peer);
    let active = exchange();
    let deadline = Instant::now() + Duration::from_millis(100);
    let mut supervisor = ContainmentSupervisor::new(
        Supervision::new(&gate, &active),
        Ok(Some(KillCause::Unload)),
        deadline,
    );
    supervisor.wait(Duration::ZERO);
    assert!(supervisor.supervision.pending_refusal.is_some());
    drop(peer);
    delay_next_wait_until(deadline + Duration::from_millis(1));
    let result = supervisor.finish();
    assert_wait_delay_consumed();
    assert!(matches!(
        result,
        Err(ShellEnd::Channel(ChannelFault::Closed))
    ));
}

/// A failed assertion or a protective mutant must not leave the real child.
/// Its cleanup is bounded even if the host cannot reap a killed process.
struct ReapChild(std::process::Child);

impl Drop for ReapChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let end = Instant::now() + Duration::from_secs(2);
        loop {
            match self.0.try_wait() {
                Ok(Some(_)) | Err(_) => break,
                Ok(None) if Instant::now() >= end => break,
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    }
}

#[test]
fn a_retained_refusal_cannot_cross_the_original_bound_during_leader_reap() {
    let (gate, peer) = pair();
    let foreign = misplaced(&peer);
    let active = exchange();
    let deadline = Instant::now() + Duration::from_millis(100);
    let mut supervisor = ContainmentSupervisor::new(
        Supervision::new(&gate, &active),
        Ok(Some(KillCause::Unload)),
        deadline,
    );
    supervisor.wait(Duration::ZERO);
    let retained = supervisor.supervision.pending_refusal.clone().unwrap();
    let mut child = ReapChild(
        std::process::Command::new("/bin/sleep")
            .arg("60")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap(),
    );
    assert!(child.0.try_wait().unwrap().is_none());
    // reap_within progresses the channel even before its first nonblocking
    // child check. Force that actual zero-time wait past the shared deadline.
    delay_next_wait_until(deadline + Duration::from_millis(1));
    assert!(reap_supervised(&mut child.0, &mut supervisor).is_none());
    assert_wait_delay_consumed();
    assert!(Instant::now() >= deadline);
    assert_eq!(
        supervisor.supervision.pending_refusal.as_ref(),
        Some(&retained)
    );
    assert_no_peer_answer(&peer);
    assert!(matches!(supervisor.finish(), Err(ShellEnd::DeliveryBound {
        exchange: failed, answer: UndeliveredAnswer::OutOfOrder,
    }) if failed == foreign));
}

// The containment constructor requires the original Instant. Its wait accepts
// no optional override, even if production bypasses reap_supervised later.
const _: fn(
    Supervision<'static>,
    Result<Option<KillCause>, ShellEnd>,
    Instant,
) -> ContainmentSupervisor<'static> = ContainmentSupervisor::<'static>::new;
const _: fn(&mut ContainmentSupervisor<'static>, Duration) = ContainmentSupervisor::<'static>::wait;

std::thread_local! {
    static DELAY_PRODUCTION_REAP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static PRODUCTION_REAP_SEEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A timing-only hook in run_in_home, after actual empty-group confirmation.
/// It changes no deadline, channel result, child status or refusal ownership.
pub(super) fn reap_entered(deadline: Instant) {
    DELAY_PRODUCTION_REAP.with(|slot| {
        if slot.replace(false) {
            PRODUCTION_REAP_SEEN.with(|seen| seen.set(true));
            delay_next_wait_until(deadline + Duration::from_millis(1));
        }
    });
}

#[test]
fn a_preexecution_answer_without_a_containment_interval_preserves_control_delivery() {
    let (gate, peer) = pair();
    let foreign = misplaced(&peer);
    let outcome = ToolOutcome::Refused {
        reason: "nothing was started".into(),
    };
    send_answer(
        &gate,
        &exchange(),
        ExecutionAnswer {
            files: None,
            outcome: outcome.clone(),
            containment_deadline: None,
            ends_gate: false,
        },
        &BTreeSet::new(),
    )
    .unwrap();
    assert_eq!(
        peer.recv().unwrap(),
        OrganEnvelope {
            exchange: foreign,
            position: Position::Close,
            payload: Payload::Refusal(LifecycleRefusal::OutOfOrder),
        }
    );
    assert_eq!(
        peer.recv().unwrap(),
        OrganEnvelope {
            exchange: exchange(),
            position: Position::Close,
            payload: Payload::ToolAnswer(outcome),
        }
    );
    assert_no_peer_answer(&peer);
}

#[test]
#[ignore = "runs a shell: needs a delegated cgroup scope"]
fn production_leader_reap_cannot_bypass_its_retained_refusal_deadline() {
    use super::tests::{ScratchTools, bare};
    use std::sync::mpsc::sync_channel;
    let scratch = ScratchTools::new();
    let (gate, peer) = pair();
    let (entered, waiting) = sync_channel(1);
    let (release, released) = sync_channel(1);
    let (answer, answered) = sync_channel(1);
    let execution = ToolExecution {
        name: weaver_types::ToolName(SHELL_NAME.into()),
        arguments: serde_json::json!({"command": "printf completed"}).to_string(),
        clock_ms: 2_000,
    };
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            super::interrupt_tests::hold_next_containment(entered, released);
            DELAY_PRODUCTION_REAP.with(|slot| slot.set(true));
            let result = execute_answer_in(
                &execution,
                &gate,
                &exchange(),
                &scratch.tools,
                &bare(),
                None,
            );
            PRODUCTION_REAP_SEEN
                .with(|seen| assert!(seen.get(), "actual run_in_home reap stage was reached"));
            assert_wait_delay_consumed();
            answer.send(result).unwrap();
        });
        waiting
            .recv_timeout(Duration::from_secs(5))
            .expect("actual shell kill reached containment");
        // Ensure the next production empty observation completes in its first
        // iteration: its zero-time channel progress queues the refusal but
        // cannot flush it before the production leader-reap stage.
        assert!(scratch.tools.wait_empty(Duration::from_secs(5)));
        let foreign = misplaced(&peer);
        release.send(()).unwrap();
        let result = answered
            .recv_timeout(cgroup::CONTAINMENT_BOUND + Duration::from_secs(5))
            .expect("one original containment interval ends the execution");
        assert!(matches!(result, Err(Unanswered::DeliveryBound {
            exchange: failed, answer: UndeliveredAnswer::OutOfOrder,
        }) if failed == foreign));
        assert_no_peer_answer(&peer);
        worker.join().unwrap();
        assert_eq!(scratch.tools.populated(), Some(false));
    });
}

// --- The answer cut to its message (the operator's approval of 2026-12-24) -------
//
// Plain tests: the captures are built here and no shell runs, so the cut is
// watched without a delegated scope. The shell's own instruments
// (`tools/tests.rs`) still read the markers off a real run.

use super::fit::tests::assert_sends;

/// **The answer leaves on the real channel and arrives as it was answered**,
/// through `send_answer`, the path every answer takes.
pub(super) fn assert_delivers(outcome: ToolOutcome) {
    let (gate, harness) = pair();
    let answer = ExecutionAnswer {
        files: None,
        outcome: outcome.clone(),
        containment_deadline: None,
        ends_gate: false,
    };
    send_answer(&gate, &exchange(), answer, &BTreeSet::new()).expect("the answer is sent");
    let arrived = harness.recv().expect("the harness reads one message");
    assert_eq!(arrived.payload, Payload::ToolAnswer(outcome));
}

fn captured(bytes: &[u8], truncated: bool) -> Drained {
    Drained {
        bytes: bytes.to_vec(),
        truncated,
    }
}

/// The bytes `text` takes in the message, by `serde_json` itself.
fn in_the_message(text: &str) -> usize {
    serde_json::to_string(text).expect("a string renders").len() - 2
}

/// **Every answer the shell can make of two captures sends**: a result with
/// no exit account and with each account, the longest included, and a
/// killed partial under every cause. Each result keeps its account as its
/// last line. Answers the result with no account.
fn answers(out: &Drained, err: &Drained) -> String {
    for account in [
        "exit status: 7",
        "exit status: -2147483648",
        "exit status: killed by signal",
    ] {
        let content = accounted(out, err, Some(account.to_string()), fit::ROOM);
        assert!(in_the_message(&content) <= fit::ROOM);
        assert!(
            content == account || content.ends_with(&format!("\n{account}")),
            "the account is the last line"
        );
        let outcome = ToolOutcome::Result { content };
        assert_sends(&outcome);
        assert_delivers(outcome);
    }
    let partial = joined(out, err, fit::ROOM);
    assert!(in_the_message(&partial) <= fit::ROOM);
    let outcome = ToolOutcome::Killed {
        partial: (!partial.is_empty()).then_some(partial),
        by: KillCause::Unload,
    };
    assert_sends(&outcome);
    assert_delivers(outcome);

    let content = accounted(out, err, None, fit::ROOM);
    assert!(in_the_message(&content) <= fit::ROOM);
    let outcome = ToolOutcome::Result {
        content: content.clone(),
    };
    assert_sends(&outcome);
    assert_delivers(outcome);
    content
}

/// **What fits is laid out as the two streams alone**, the shape a short
/// command has always had, and the exit account and the empty answer keep
/// theirs. **The fit is exact**: text that renders at exactly the room is
/// whole, with no marker's reserve taken from it, and one byte more is cut.
///
/// Perturbation: mark every answer, and the short ones change; cost the
/// markers before judging the fit, and the exact text is cut.
#[test]
fn an_answer_that_fits_is_the_two_streams_alone() {
    // Two streams and the frame between them, at exactly the room: a line
    // feed, two bytes in the message, and the eight of `stderr: `.
    let full = captured(&[b'o'; SHELL_OUTPUT_BOUND], false);
    let rest = fit::ROOM - SHELL_OUTPUT_BOUND - 2 - 8;
    let exact = joined(&full, &captured(&vec![b'e'; rest], false), fit::ROOM);
    assert_eq!(
        exact,
        format!(
            "{}\nstderr: {}",
            "o".repeat(SHELL_OUTPUT_BOUND),
            "e".repeat(rest)
        )
    );
    assert_eq!(in_the_message(&exact), fit::ROOM);
    assert_sends(&ToolOutcome::Killed {
        partial: Some(exact),
        by: KillCause::Unload,
    });
    let past = joined(&full, &captured(&vec![b'e'; rest + 1], false), fit::ROOM);
    assert!(past.contains("\n[stdout cut: ") || past.contains("\n[stderr cut: "));
    assert!(in_the_message(&past) <= fit::ROOM);

    let none = captured(b"", false);
    let out = captured(b"done\n", false);
    let err = captured(b"warned\n", false);
    assert_eq!(answers(&out, &none), "done\n");
    assert_eq!(answers(&none, &err), "stderr: warned\n");
    assert_eq!(answers(&out, &err), "done\n\nstderr: warned\n");
    assert_eq!(answers(&none, &none), "(no output)");
    assert_eq!(
        accounted(&out, &err, Some("exit status: 7".to_string()), fit::ROOM),
        "done\n\nstderr: warned\n\nexit status: 7"
    );
    assert_eq!(
        accounted(&none, &none, Some("exit status: 7".to_string()), fit::ROOM),
        "exit status: 7"
    );
    assert_eq!(joined(&none, &none, fit::ROOM), "");
    // Invalid UTF-8 is replaced as it always was.
    let invalid = captured(b"a\xffb\xe2\x82c", false);
    assert_eq!(
        answers(&invalid, &invalid),
        format!(
            "{0}\nstderr: {0}",
            String::from_utf8_lossy(b"a\xffb\xe2\x82c")
        )
    );
}

/// **A capture within its bound that renders past the message is cut by
/// what it costs there**: 32 KiB of line feeds or of quotes, two bytes each
/// in the message, and of a control byte, six. Stdout keeps its start, and
/// the line after it counts what was dropped.
///
/// Perturbation: cut at the capture bound's raw bytes, as before, and none
/// of the three sends; charge each character one byte, the same.
#[test]
fn a_capture_that_renders_past_the_message_is_cut_by_its_cost() {
    let none = captured(b"", false);
    let frame = in_the_message("x\n[stdout cut: 32768 bytes dropped]");
    for (byte, cost) in [(b'\n', 2), (b'"', 2), (1u8, 6)] {
        let out = captured(&[byte; SHELL_OUTPUT_BOUND], false);
        let kept = (fit::ROOM - frame) / cost;
        assert!(kept < SHELL_OUTPUT_BOUND);
        assert_eq!(
            answers(&out, &none),
            format!(
                "{}\n[stdout cut: {} bytes dropped]",
                char::from(byte).to_string().repeat(kept),
                SHELL_OUTPUT_BOUND - kept
            ),
            "byte {byte}"
        );
    }
}

/// **Invalid UTF-8 is measured after its replacement and counted in the
/// command's own bytes**: a lone invalid byte and a cut-short sequence of
/// two each cross as one U+FFFD, three bytes in the message, and the marker
/// counts the one byte or the two that each dropped character stood for.
///
/// Perturbation: charge each character the raw bytes it stands for, and
/// the first does not send; count the replaced text's bytes as dropped, and
/// the counts are wrong.
#[test]
fn invalid_utf8_is_measured_replaced_and_counted_raw() {
    let none = captured(b"", false);
    let out = captured(&[0xff; SHELL_OUTPUT_BOUND], false);
    let frame = in_the_message("x\n[stdout cut: 32768 bytes dropped]");
    let kept = (fit::ROOM - frame) / 3;
    assert_eq!(
        answers(&out, &none),
        format!(
            "{}\n[stdout cut: {} bytes dropped]",
            "\u{fffd}".repeat(kept),
            SHELL_OUTPUT_BOUND - kept
        )
    );

    // Two bytes to a character, in both streams, so both are cut.
    let pairs = captured(&[0xe2, 0x82].repeat(SHELL_OUTPUT_BOUND / 2), false);
    let frame = in_the_message(
        "x\n[stdout cut: 32768 bytes dropped]\n[stderr cut: 32768 bytes dropped before this]\nstderr: ",
    );
    let room = fit::ROOM - frame;
    let head = room / 2 / 3;
    let tail = (room - head * 3) / 3;
    assert_eq!(
        answers(&pairs, &pairs),
        format!(
            "{}\n[stdout cut: {} bytes dropped]\n[stderr cut: {} bytes dropped before this]\nstderr: {}",
            "\u{fffd}".repeat(head),
            SHELL_OUTPUT_BOUND - head * 2,
            SHELL_OUTPUT_BOUND - tail * 2,
            "\u{fffd}".repeat(tail),
        )
    );
}

/// **Both streams full: stdout keeps its start and stderr its end, each
/// sure of half the room**, and where the drain discarded more the markers
/// say so without a count they do not have.
///
/// Perturbation: keep stderr's start, and its last line is gone; cut the
/// joined text at one bound, as before, and stderr is gone whole.
#[test]
fn both_streams_full_keep_a_start_and_an_end() {
    let fill = |first: &str, last: &str, with: u8| {
        let mut bytes = first.as_bytes().to_vec();
        bytes.resize(SHELL_OUTPUT_BOUND - last.len(), with);
        bytes.extend_from_slice(last.as_bytes());
        bytes
    };
    let out = fill("first line of stdout\n", "last line of stdout\n", b'o');
    let err = fill("sh: first complaint\n", "sh: the last complaint\n", b'e');
    let text = |bytes: &[u8]| String::from_utf8(bytes.to_vec()).expect("UTF-8");

    // The drain kept everything: both counts are exact.
    let frame = in_the_message(
        "x\n[stdout cut: 32768 bytes dropped]\n[stderr cut: 32768 bytes dropped before this]\nstderr: ",
    );
    let room = fit::ROOM - frame;
    // Each line feed among the kept bytes takes two bytes of the room.
    let head = room / 2 - 1;
    let tail = room - (head + 1) - 1;
    let content = answers(&captured(&out, false), &captured(&err, false));
    assert_eq!(
        content,
        format!(
            "{}\n[stdout cut: {} bytes dropped]\n[stderr cut: {} bytes dropped before this]\nstderr: {}",
            text(&out[..head]),
            SHELL_OUTPUT_BOUND - head,
            SHELL_OUTPUT_BOUND - tail,
            text(&err[SHELL_OUTPUT_BOUND - tail..]),
        )
    );
    assert!(content.starts_with("first line of stdout\n"));
    assert!(content.ends_with("sh: the last complaint\n"));
    assert!(!content.contains("last line of stdout") && !content.contains("first complaint"));

    // The drain discarded more of each: stdout's count is a floor, and
    // stderr says more followed what was captured.
    let frame = in_the_message(
        "x\n[stdout cut: more than 32768 bytes dropped]\n[stderr cut: 32768 bytes dropped before this]\nstderr: \n[stderr cut: more bytes dropped after this]",
    );
    let room = fit::ROOM - frame;
    let head = room / 2 - 1;
    let tail = room - (head + 1) - 1;
    assert_eq!(
        answers(&captured(&out, true), &captured(&err, true)),
        format!(
            "{}\n[stdout cut: more than {} bytes dropped]\n[stderr cut: {} bytes dropped before this]\nstderr: {}\n[stderr cut: more bytes dropped after this]",
            text(&out[..head]),
            SHELL_OUTPUT_BOUND - head,
            SHELL_OUTPUT_BOUND - tail,
            text(&err[SHELL_OUTPUT_BOUND - tail..]),
        )
    );
}

/// **Stderr alone keeps its end**, the line before it counting what was
/// dropped, and **a stream the drain cut short says so though the answer
/// fits**: nothing more is cut, and the marker stays true without a count.
///
/// Perturbation: keep stderr's start, and the error's last line is gone;
/// drop the drain's marker where the text fits, and a capture cut at its
/// bound reads as whole.
#[test]
fn stderr_alone_keeps_its_end_and_the_drains_cut_is_marked() {
    let none = captured(b"", false);
    let last = "ValueError: the last line\n";
    let mut err = vec![b'\n'; SHELL_OUTPUT_BOUND - last.len()];
    err.extend_from_slice(last.as_bytes());
    let frame = in_the_message("[stderr cut: 32768 bytes dropped before this]\nstderr: ");
    // The last line takes its bytes and one more for its line feed, and
    // each line feed before it two.
    let feeds = (fit::ROOM - frame - (last.len() + 1)) / 2;
    assert_eq!(
        answers(&none, &captured(&err, false)),
        format!(
            "[stderr cut: {} bytes dropped before this]\nstderr: {}{last}",
            SHELL_OUTPUT_BOUND - feeds - last.len(),
            "\n".repeat(feeds),
        )
    );

    let full = [b'x'; SHELL_OUTPUT_BOUND];
    assert_eq!(
        answers(&captured(&full, true), &none),
        format!(
            "{}\n[stdout cut: more bytes dropped after this]",
            "x".repeat(SHELL_OUTPUT_BOUND)
        )
    );
    assert_eq!(
        answers(&none, &captured(b"eee", true)),
        "stderr: eee\n[stderr cut: more bytes dropped after this]"
    );
}

/// **A stream takes what the other does not use**: a short stderr crosses
/// whole and unmarked beside a stdout that is cut, and a short stdout
/// beside a stderr that is cut, the long one taking the rest of the room.
///
/// Perturbation: give each stream half and no more, and the long stream
/// keeps half as much.
#[test]
fn a_short_stream_crosses_whole_beside_a_long_one() {
    let short = "sh: nope: not found\n";
    let long = captured(&[b'"'; SHELL_OUTPUT_BOUND], false);
    let frame = in_the_message(
        "x\n[stdout cut: 32768 bytes dropped]\n[stderr cut: 32768 bytes dropped before this]\nstderr: ",
    );
    let kept = (fit::ROOM - frame - in_the_message(short)) / 2;
    assert!(kept > SHELL_OUTPUT_BOUND * 9 / 10);
    assert_eq!(
        answers(&long, &captured(short.as_bytes(), false)),
        format!(
            "{}\n[stdout cut: {} bytes dropped]\nstderr: {short}",
            "\"".repeat(kept),
            SHELL_OUTPUT_BOUND - kept
        )
    );
    assert_eq!(
        answers(&captured(short.as_bytes(), false), &long),
        format!(
            "{short}\n[stderr cut: {} bytes dropped before this]\nstderr: {}",
            SHELL_OUTPUT_BOUND - kept,
            "\"".repeat(kept),
        )
    );
}

/// **The worst the two captures can render still answers, with its exit
/// account, and a killed partial cut under `unload` still sends once
/// `send_answer` names the flow failure**: both streams full of a control
/// byte, six times their size in the message.
///
/// Perturbation: take the account's room after the cut and not before, and
/// the result with an account renders past the bound; size the reserve
/// with `unload`'s own word, and the upgraded partial does.
#[test]
fn the_worst_captures_answer_with_their_account_and_after_the_upgrade() {
    let worst = captured(&[1u8; SHELL_OUTPUT_BOUND], true);
    let content = answers(&worst, &worst);
    // The room is used: the frame's reserve is the only slack.
    assert!(in_the_message(&content) + 64 > fit::ROOM);
    let account = "exit status: killed by signal".to_string();
    let content = accounted(&worst, &worst, Some(account), fit::ROOM);
    assert!(in_the_message(&content) + 64 > fit::ROOM);
    assert!(in_the_message(&content) <= fit::ROOM);

    let partial = joined(&worst, &worst, fit::ROOM);
    let (gate, harness) = pair();
    harness
        .send(&OrganEnvelope {
            exchange: exchange(),
            position: Position::Continue,
            payload: Payload::ToolInterrupt {
                by: KillCause::FlowFailure,
            },
        })
        .expect("the interrupt is sent");
    let answer = ExecutionAnswer {
        files: None,
        outcome: ToolOutcome::Killed {
            partial: Some(partial.clone()),
            by: KillCause::Unload,
        },
        containment_deadline: None,
        ends_gate: false,
    };
    send_answer(&gate, &exchange(), answer, &BTreeSet::new()).expect("the answer is sent");
    assert_eq!(
        harness.recv().expect("one message").payload,
        Payload::ToolAnswer(ToolOutcome::Killed {
            partial: Some(partial),
            by: KillCause::FlowFailure,
        })
    );
}

// --- The answer held to the grant's number (the operator's approval of 2026-12-25) ---

/// The numbers the grant's bound is watched at: both ends and the default.
const NUMBERS: [u64; 3] = [1_024, 16_384, 61_440];

/// The bytes the answer takes as the JSON string the number counts, with the
/// longest words the harness may set before it where `led`.
fn as_counted(text: &str, led: bool) -> usize {
    in_the_message(text)
        + 2
        + if led {
            weaver_types::TOOL_ANSWER_LEAD
        } else {
            0
        }
}

/// **The model is given at most the grant's number of the shell's answer**
/// (`weaver-gate-Spec` section 8): at both ends of the range and the default,
/// for a result with no account and with the longest, and for a killed
/// partial under the harness's own words, of stdout alone, stderr alone and
/// both, over plain, escaped and multibyte text, the drain's cut said or not.
/// A cut answer wastes under 64 bytes of it. Multibyte text is cut on a
/// character, so no replacement stands in what was whole.
///
/// Perturbations: fit the answer to the message's room, and every number
/// under it fails; leave the harness's words out of a partial's room, and the
/// partials fail; cost a character its raw bytes, and the escaped rows fail.
#[test]
fn the_shells_answer_is_held_to_the_grants_number() {
    let none = captured(b"", false);
    for number in NUMBERS {
        let rooms = fit::Rooms::of(number);
        let number = usize::try_from(number).unwrap();
        for unit in ["x", "\n", "\"", "\\", "\u{1}", "\u{e9}", "\u{1f600}"] {
            let whole = unit.repeat(SHELL_OUTPUT_BOUND / unit.len());
            for truncated in [false, true] {
                let full = captured(whole.as_bytes(), truncated);
                for (out, err) in [(&full, &none), (&none, &full), (&full, &full)] {
                    let account = Some("exit status: killed by signal".to_string());
                    let mut answered = vec![
                        (accounted(out, err, None, rooms.result), false),
                        (accounted(out, err, account, rooms.result), false),
                        (joined(out, err, rooms.led), true),
                    ];
                    for (text, led) in answered.drain(..) {
                        let counted = as_counted(&text, led);
                        assert!(
                            counted <= number,
                            "{counted} of {number}: {unit:?} {truncated} {led}"
                        );
                        assert!(!text.contains('\u{fffd}'), "{unit:?} was split");
                        if !text.contains(&whole) {
                            assert!(
                                counted + 64 > number,
                                "{counted} of {number}: {unit:?} {truncated} {led}"
                            );
                        }
                    }
                }
            }
        }
    }
}

/// **A traceback's last line is kept at the least number**, beside a stdout
/// that fills its half (`weaver-gate-Spec` section 8): in a result with its
/// exit account and in a killed partial, stderr keeps at least its last 370
/// rendered bytes whether or not the drain cut it too.
///
/// Perturbations: keep stderr's start, and the line is gone; give stdout the
/// whole room, and it is too.
#[test]
fn a_tracebacks_last_line_is_kept_at_the_least_number() {
    let last = "ValueError: could not convert string to float: 'seven'";
    let frame = "  File \"/home/agent/solution.py\", line 7, in <module>\n";
    let mut trace = frame.repeat(600);
    trace.truncate(SHELL_OUTPUT_BOUND - last.len());
    trace.push_str(last);
    let rooms = fit::Rooms::LEAST;
    for truncated in [false, true] {
        let out = captured(&[b'o'; SHELL_OUTPUT_BOUND], truncated);
        let err = captured(trace.as_bytes(), truncated);
        for text in [
            accounted(&out, &err, Some("exit status: 1".into()), rooms.result),
            joined(&out, &err, rooms.led),
        ] {
            let (_, kept) = text.split_once("\nstderr: ").expect("stderr is shown");
            let (kept, _) = kept
                .split_once(last)
                .unwrap_or_else(|| panic!("the last line is kept: {text}"));
            assert!(
                in_the_message(kept) + in_the_message(last) >= 370,
                "{}: {text}",
                in_the_message(kept) + last.len()
            );
        }
    }
}

/// **A text past its room is never answered** (`weaver-gate-Spec` section
/// 8), at both ends of the range and the default, a result against its room
/// and a partial against the smaller one. [`joined`] holds every capture
/// within the room, so no command reaches this judgment and it is driven here
/// with texts no cut makes: one byte past the room, and one whose raw length
/// is inside it and whose rendering is not. A text of exactly the room is
/// answered as it stands. What is said in its place is within the least
/// number, and the cut of this crate's own words leaves it whole.
///
/// Perturbations: answer the result, or the partial, unjudged, judge the raw
/// length, or judge against the message's room, and this fails; lengthen the
/// words past the least room, and it fails at every number.
#[test]
fn a_text_past_the_room_is_never_answered() {
    let least = usize::try_from(weaver_types::TOOL_ANSWER_BYTES.1).unwrap();
    let past = |room: usize| ["x".repeat(room + 1), "\n".repeat(room / 2 + 1)];
    let killed = |partial: String, by, room| match killed_answer(partial, by, room) {
        ShellEnd::Killed { partial, by } => (partial, by),
        end => panic!("a kill keeps its case: {end:?}"),
    };
    for number in NUMBERS {
        let rooms = fit::Rooms::of(number);
        let exact = "x".repeat(rooms.result);
        assert_eq!(
            result_answer(exact.clone(), rooms.result).expect("the room itself fits"),
            exact
        );
        for text in past(rooms.result) {
            let end = result_answer(text, rooms.result).expect_err("past the room is no result");
            let ShellEnd::Errored { detail } = &end else {
                panic!("the machinery's word: {end:?}");
            };
            assert_eq!(detail, CUT_PAST_ROOM);
            assert_eq!(fit::prose(detail.clone()), CUT_PAST_ROOM, "answered whole");
            assert!(as_counted(detail, true) <= least);
            assert_sends(&end.into_outcome());
        }

        let exact = "x".repeat(rooms.led);
        assert_eq!(
            killed(exact.clone(), KillCause::Clock, rooms.led),
            (Some(exact), KillCause::Clock)
        );
        for text in past(rooms.led) {
            let (partial, by) = killed(text, KillCause::Unload, rooms.led);
            assert_eq!(by, KillCause::Unload, "and its cause");
            let said = partial.clone().expect("the drop is said");
            assert_eq!(said, format!("[{CUT_PAST_ROOM}]"));
            assert!(as_counted(&said, true) <= least);
            assert_sends(&ToolOutcome::Killed { partial, by });
        }
        assert_eq!(
            killed(String::new(), KillCause::Clock, rooms.led),
            (None, KillCause::Clock),
            "no output is no partial"
        );
    }
}

/// A folder holding the three files the gate reaches its `tools/` cgroup by,
/// reading unpopulated. It takes the shell's move and the kill, and neither
/// does anything, so a command here must end by itself or by the leader's own
/// kill.
struct PlainTools {
    path: std::path::PathBuf,
    tools: Tools,
}

impl PlainTools {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("weaver-gate-plain-{}-{name}", std::process::id()));
        std::fs::create_dir(&path).expect("the plain folder is made");
        for (file, text) in [
            ("cgroup.procs", ""),
            ("cgroup.kill", ""),
            ("cgroup.events", "populated 0\n"),
        ] {
            std::fs::write(path.join(file), text).expect("its file is made");
        }
        let dir = std::fs::File::open(&path).expect("the plain folder opens");
        Self {
            path,
            tools: Tools::from_owned(dir.into()),
        }
    }
}

impl Drop for PlainTools {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// **The shell's path answers what the judgment says** (`weaver-gate-Spec`
/// section 8): a real command through the call, lent a room of 8 bytes. The
/// cut's own markers do not fit it, so what the cut answers is past the room
/// and the judgment is what stands between it and the answer. A result is
/// `Errored` and a kill by the clock keeps its cause. In the message's own
/// room the same command answers its output, so the room alone turned it.
///
/// Perturbations: answer the call's result as `Ok(accounted(..))`, or its
/// kill with the partial as it was cut, and a case fails.
#[test]
fn the_shells_path_answers_nothing_past_its_room() {
    let stand_in = PlainTools::new("past-the-room");
    let run = |command: &str, clock_ms: u64, room: usize| {
        let (gate, _peer) = pair();
        let mut shell = super::tests::bare();
        shell.rooms = fit::Rooms {
            result: room,
            led: room,
        };
        execute_inner(
            &ToolExecution {
                name: weaver_types::ToolName(SHELL_NAME.into()),
                arguments: serde_json::json!({ "command": command }).to_string(),
                clock_ms,
            },
            Supervision::new(&gate, &exchange()),
            &stand_in.tools,
            &shell,
            &mut None,
        )
        .unwrap_or_else(ShellEnd::into_outcome)
    };
    let printed = "printf 'more than eight bytes'";
    assert_eq!(
        run(printed, 20_000, fit::ROOM),
        ToolOutcome::Result {
            content: "more than eight bytes".into()
        }
    );
    for (command, what) in [
        (printed.to_string(), "a success"),
        (format!("{printed}; exit 7"), "a failure, its account held"),
        (format!("{printed} >&2"), "stderr alone"),
    ] {
        assert_eq!(
            run(&command, 20_000, 8),
            ToolOutcome::Errored {
                detail: CUT_PAST_ROOM.into()
            },
            "{what}"
        );
    }
    assert_eq!(
        run(&format!("{printed}; exec sleep 60"), 3_000, 8),
        ToolOutcome::Killed {
            partial: Some(format!("[{CUT_PAST_ROOM}]")),
            by: KillCause::Clock
        }
    );
}
