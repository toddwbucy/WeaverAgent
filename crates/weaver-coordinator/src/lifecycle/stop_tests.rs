//! Test-only: a loop that broke is replaced and the agent stays loaded
//! (`weaver-coordinator-loop-contract` sections 3.1 and 3.3, on the operator's
//! approval of 2026-12-28), over the real runner started by a launcher that lays
//! no walls, through the real enter and the serve loop's frame path.

use super::seated::{Entered, Seating, enter_over};
use super::*;
use std::time::{Duration, Instant};

const BREAKS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/loop-wires-breaks.py"
);

/// The run entered over a copy of the breaking wires, and the copy's folder.
fn entered(tag: &str) -> (Entered, crate::scratch::Scratch) {
    let dir = crate::scratch::dir(format!("weaver-stop-{tag}-{}", std::process::id()));
    let wires = dir.join("wires.py");
    std::fs::copy(BREAKS, &wires).expect("the wires copy");
    let entered = enter_over(Seating {
        wires: Some(&wires),
        ..Seating::default()
    });
    (entered, dir)
}

pub(super) fn run(entered: &mut Entered) -> &mut Run {
    match &mut entered.harness.state {
        ChannelState::Entered(run) => run,
        _ => panic!("the agent stays loaded"),
    }
}

pub(super) fn pid(entered: &mut Entered) -> nix::unistd::Pid {
    run(entered).loop_arm.as_ref().expect("a loop stands").pid()
}

/// Whether the process was reaped: this test's no more.
fn reaped(pid: nix::unistd::Pid) -> bool {
    nix::sys::wait::waitpid(pid, Some(nix::sys::wait::WaitPidFlag::WNOHANG))
        == Err(nix::errno::Errno::ECHILD)
}

/// Replaces the standing loop by one whose passes end at `pass`.
fn bound_the_pass(entered: &mut Entered, pass: Duration) {
    let launch = entered.harness.organs.loop_launch.clone().expect("launch");
    let run = run(entered);
    run.loop_arm.take().expect("a loop stands").kill();
    let wires = run.loop_wires.clone().expect("the wires");
    // SAFETY: started on this test's thread, and ended by the relay's break or
    // by `Entered`'s drop.
    let arm = unsafe {
        crate::loop_arm::LoopArm::start_bounded(
            &launch,
            &wires,
            crate::loop_relay::Bounds {
                pass,
                ..crate::loop_relay::Bounds::contract(run.loop_decodes)
            },
        )
    };
    run.loop_arm = Some(arm.expect("the bounded loop starts"));
}

/// One frame served through the gate's wake, and the line the dialer reads.
pub(super) fn say(entered: &mut Entered, ordinal: u64, text: &str) -> serde_json::Value {
    say_beside(entered, ordinal, text, &mut None)
}

/// [`say`], with admin's connection open beside the turn.
pub(super) fn say_beside(
    entered: &mut Entered,
    ordinal: u64,
    text: &str,
    admin: &mut Option<OrganChannel>,
) -> serde_json::Value {
    let line = serde_json::json!({ "text": text }).to_string();
    entered
        .gate
        .send(&OrganEnvelope {
            exchange: ExchangeId {
                opener: Opener::Gate,
                ordinal,
            },
            position: Position::Open,
            payload: weaver_types::Payload::Frame(weaver_types::TurnFrame::carry(line.as_bytes())),
        })
        .expect("the frame sends");
    entered
        .harness
        .serve_gate_wake(admin)
        .expect("service goes on");
    match entered.gate.recv().expect("the answer").payload {
        weaver_types::Payload::Frame(frame) => {
            serde_json::from_slice(&frame.octets().expect("decodes")).expect("a JSON line")
        }
        other => panic!("a frame answers a frame: {other:?}"),
    }
}

/// Admin's connection as the harness holds it, and a thread sending `directive`
/// on it after `wait`. The thread answers when it sent and what came back.
pub(super) type Admin = std::thread::JoinHandle<(Instant, Option<weaver_types::Payload>)>;

pub(super) fn dialed(
    wait: Duration,
    directive: LifecycleDirective,
) -> (Option<OrganChannel>, Admin) {
    let (verb, admin) = OrganChannel::pair().expect("admin pair");
    let admin = admin.into_channel();
    let sender = std::thread::spawn(move || {
        std::thread::sleep(wait);
        let sent = Instant::now();
        admin
            .send(&OrganEnvelope {
                exchange: test_exchange(),
                position: Position::Open,
                payload: weaver_types::Payload::Directive(directive),
            })
            .expect("the directive sends");
        (sent, admin.recv().ok().map(|answer| answer.payload))
    });
    (Some(verb), sender)
}

pub(super) fn stop() -> LifecycleDirective {
    LifecycleDirective::Stop {
        cause: weaver_types::Cause { uid: 1000 },
    }
}

pub(super) fn of<'a>(events: &'a [serde_json::Value], kind: &str) -> Vec<&'a serde_json::Value> {
    events.iter().filter(|e| e["kind"] == kind).collect()
}

pub(super) fn cases(events: &[serde_json::Value]) -> Vec<&str> {
    of(events, "fault")
        .iter()
        .map(|e| e["payload"]["case"].as_str().expect("a case"))
        .collect()
}

/// **A stop ends a loop that never answers, and the next message is served by a
/// fresh copy** of the same text: the dialer reads the operator's stop in well
/// under the pass's 10 s, the old runner is reaped, and the run goes on with one
/// `load` and no `unload` (weaver-analysis's first condition). The record holds
/// `loop_broken` directly before a close naming the stop.
///
/// Perturbations: leave the stopped pass its whole bound, and the time fails;
/// start no fresh copy after the turn, and the pid fails; end service on a
/// break, and the wake fails.
#[test]
fn a_stop_ends_a_silent_loop_and_a_fresh_copy_serves_the_next_message() {
    let (mut entered, _wires) = entered("silent");
    let old = pid(&mut entered);
    let (mut admin, stopper) = dialed(Duration::from_millis(200), stop());
    let answer = say_beside(&mut entered, 1, "hang", &mut admin);
    let answered = Instant::now();
    let (sent, stopped) = stopper.join().expect("the stopper");
    assert_eq!(answer["kind"], "stopped", "{answer}");
    assert_eq!(answer["reason"], "the operator stopped the turn");
    assert!(
        answered.duration_since(sent) < Duration::from_secs(4),
        "{:?}",
        answered.duration_since(sent)
    );
    assert!(
        matches!(
            stopped,
            Some(weaver_types::Payload::Answer(
                LifecycleAnswer::TurnAborted { .. }
            ))
        ),
        "{stopped:?}"
    );
    let fresh = pid(&mut entered);
    assert_ne!(fresh, old, "a fresh copy stands before the next message");
    assert!(reaped(old));

    let next = say(&mut entered, 2, "are you there?");
    assert_eq!(next["kind"], "answered", "{next}");
    assert_eq!(pid(&mut entered), fresh, "a healthy pass replaces nothing");
    let events = entered.events();
    assert_eq!(of(&events, "load").len(), 1);
    assert!(of(&events, "unload").is_empty());
    assert_eq!(cases(&events), ["loop_broken"]);
    let at = events.iter().position(|e| e["kind"] == "fault").unwrap();
    assert_eq!(events[at + 1]["kind"], "turn.closed");
    assert_eq!(events[at + 1]["payload"]["reason"], "directive");
    assert_eq!(events[at]["turn"], events[at + 1]["turn"]);
}

/// **A stop ends a loop that hangs after another halt too**: the decode was
/// refused, the loop runs on, and the stop still leaves it the stop's bound.
/// The turn's close stays the refusal's. Perturbation: cut the bound only where
/// the stop is what halted the pass, and the time fails.
#[test]
fn a_stop_ends_a_loop_that_hangs_after_a_refused_decode() {
    let (mut entered, _wires) = entered("refused-decode");
    let old = pid(&mut entered);
    let (mut admin, stopper) = dialed(Duration::from_millis(300), stop());
    let answer = say_beside(&mut entered, 1, "refused", &mut admin);
    let answered = Instant::now();
    // A turn that ended before the stop fails here and does not wait for good.
    drop(admin);
    let (sent, stopped) = stopper.join().expect("the stopper");
    assert_eq!(answer["kind"], "stopped", "{answer}");
    assert_eq!(answer["reason"], ADAPTER_REFUSED);
    assert!(answered.duration_since(sent) < Duration::from_secs(4));
    assert!(stopped.is_some(), "the stop is answered");
    assert!(reaped(old) && pid(&mut entered) != old);
    assert_eq!(cases(&entered.events()), ["loop_broken"]);
}

/// **A loop that breaks with nobody stopping it is answered and replaced**: the
/// pass's bound passes, the dialer reads that the loop failed, and the next
/// message is served. Perturbation: answer it as a lost channel, and the wake
/// ends service.
#[test]
fn a_loop_that_breaks_is_answered_and_replaced() {
    let (mut entered, _wires) = entered("breaks");
    bound_the_pass(&mut entered, Duration::from_millis(300));
    let old = pid(&mut entered);
    let answer = say(&mut entered, 1, "hang");
    assert_eq!(answer["kind"], "stopped", "{answer}");
    assert_eq!(answer["reason"], "the agent's loop failed");
    assert_eq!(answer["turn"], "t-1");
    assert!(reaped(old) && pid(&mut entered) != old);
    assert_eq!(say(&mut entered, 2, "still there?")["kind"], "answered");
    let events = entered.events();
    assert_eq!(cases(&events), ["loop_broken"]);
    assert_eq!(of(&events, "turn.closed")[0]["payload"]["reason"], "loop");
}

/// **A loop found dead between two turns costs the next message nothing**: a
/// turnless `loop_broken` says so before the turn opens, and a fresh copy serves
/// it. Perturbations: leave out the look, and the message is answered stopped;
/// leave out the fault, and the record is silent.
#[test]
fn a_loop_dead_between_two_turns_is_replaced_before_the_pass() {
    let (mut entered, _wires) = entered("dead");
    assert_eq!(say(&mut entered, 1, "one")["kind"], "answered");
    let old = pid(&mut entered);
    nix::sys::signal::kill(old, nix::sys::signal::Signal::SIGKILL).expect("the loop is killed");
    // Its end of file stands once it is gone, whoever reaps it.
    let gone = Instant::now() + Duration::from_secs(5);
    while run(&mut entered)
        .loop_arm
        .as_mut()
        .unwrap()
        .look()
        .is_none()
    {
        assert!(Instant::now() < gone, "the end of file never stood");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(say(&mut entered, 2, "two")["kind"], "answered");
    assert!(reaped(old) && pid(&mut entered) != old);
    let events = entered.events();
    assert_eq!(cases(&events), ["loop_broken"]);
    let at = events.iter().position(|e| e["kind"] == "fault").unwrap();
    assert!(events[at]["turn"].is_null(), "{}", events[at]);
    assert_eq!(events[at + 1]["kind"], "turn.started");
}

/// **A fresh copy that does not start leaves the agent loaded without a loop**:
/// the file is another text by then, as after an install during the run, and its
/// digest refuses it. The record names it once for the turn that broke and once
/// for each message after, each refused without a turn, and the first text back
/// in place is served again.
///
/// Perturbations: run whatever text stands, and the refusal fails; retry until
/// it starts, and the count of faults fails.
#[test]
fn a_fresh_copy_that_does_not_start_leaves_the_agent_loaded() {
    let (mut entered, wires) = entered("refused");
    bound_the_pass(&mut entered, Duration::from_millis(300));
    std::fs::write(
        wires.join("wires.py"),
        "def on_turn(board, text):\n    board.refuse()\n",
    )
    .expect("another text is installed");
    assert_eq!(
        say(&mut entered, 1, "hang")["reason"],
        "the agent's loop failed"
    );
    assert!(run(&mut entered).loop_arm.is_none());
    let refused = say(&mut entered, 2, "anyone?");
    assert_eq!(refused["kind"], "refused", "{refused}");
    assert_eq!(refused["reason"], "the agent's loop did not start");
    let events = entered.events();
    assert_eq!(
        cases(&events),
        ["loop_broken", "loop_not_started", "loop_not_started"]
    );
    let last = of(&events, "fault")[2];
    assert!(last["turn"].is_null());
    assert!(
        last["payload"]["account"]["reason"]
            .as_str()
            .is_some_and(|reason| !reason.is_empty()),
        "{last}"
    );
    assert_eq!(of(&events, "turn.started").len(), 1);

    std::fs::copy(BREAKS, wires.join("wires.py")).expect("the first text is back");
    assert_eq!(say(&mut entered, 3, "and now?")["kind"], "answered");
}

/// **A loop that breaks under a held leave is not replaced** (S4 of the
/// lifecycle table): the wind-down runs without a loop, so the turn is
/// answered, no copy starts, and the leave stands to be carried out.
/// Perturbation: start one whatever is held; the arm stands and this fails.
#[test]
fn a_break_under_a_held_leave_starts_no_fresh_copy() {
    let (mut entered, _wires) = entered("held");
    bound_the_pass(&mut entered, Duration::from_millis(800));
    let (mut admin, leaver) = dialed(
        Duration::from_millis(100),
        LifecycleDirective::Leave {
            cause: weaver_types::Cause { uid: 1000 },
            forced: false,
            rollback: false,
        },
    );
    let line = serde_json::json!({ "text": "hang" }).to_string();
    entered
        .harness
        .serve_turn(
            test_exchange(),
            weaver_types::TurnFrame::carry(line.as_bytes()),
            &mut admin,
        )
        .expect("service goes on to the leave");
    assert!(run(&mut entered).leave.is_some(), "the leave is held");
    assert!(run(&mut entered).loop_arm.is_none(), "no copy started");
    assert_eq!(cases(&entered.events()), ["loop_broken"]);
    // The leaver's wait ends with the harness's end, dropped here.
    run(&mut entered).leave = None;
    drop(admin);
    assert!(leaver.join().expect("the leaver").1.is_none());
}
