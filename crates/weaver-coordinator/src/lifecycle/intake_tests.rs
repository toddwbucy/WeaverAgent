//! **The record's sink is the service's intake** (`weaver-admin-coordinator-contract`
//! sections 5 and 6, `weaver-coordinator-Spec` sections 4 and 8): the enter takes
//! only a connected stream socket, and the service's hold is read at a turn's
//! start, the sink a socket pair whose far end writes as the weaver-admin
//! service does and frames arriving through a double gate.

use super::*;
use nix::poll::{PollFd, PollFlags, poll};
use nix::sys::socket::{
    AddressFamily, MsgFlags, SockFlag, SockType, recv as sock_recv, send as sock_send, socketpair,
};
use std::io::Write as _;
use std::os::fd::{AsFd, AsRawFd};

fn frame(ordinal: u64, text: &str) -> OrganEnvelope {
    OrganEnvelope {
        exchange: ExchangeId {
            opener: Opener::Gate,
            ordinal,
        },
        position: Position::Open,
        payload: weaver_types::Payload::Frame(weaver_types::TurnFrame::carry(
            format!("{{\"text\":\"{text}\"}}").as_bytes(),
        )),
    }
}

fn generated() -> Vec<u8> {
    serde_json::to_vec(&weaver_types::TokenAnswer::Generated(
        weaver_types::Generation {
            invalid_utf8: Vec::new(),
            unrecovered: vec![],
            content: vec![],
            emission: "a word".into(),
            finish: weaver_types::Finish::Completed,
            resident: 64,
            capacity: 4096,
            request: serde_json::value::RawValue::from_string(r#"{"rendered":"r"}"#.into())
                .unwrap(),
            measurement: serde_json::value::RawValue::from_string("{}".into()).unwrap(),
            scale: None,
            difference: None,
        },
    ))
    .unwrap()
}

/// Whether the gate's double has an answer waiting within `ms`.
fn answered_within(gate: &OrganChannel, ms: u16) -> bool {
    let mut fds = [PollFd::new(gate.as_fd(), PollFlags::POLLIN)];
    poll(&mut fds, ms).unwrap_or(0) > 0
}

/// **Whether the flow's reader has handed the serve loop its line**, within
/// 5 seconds: the flag already set, or the wake readable. A poll takes no
/// byte, so the next frame's look still applies the line. It replaces a
/// fixed sleep, which a starved reader could outlast (CodeRabbit on #844).
fn flow_ready(harness: &Coordinator) -> bool {
    let ChannelState::Entered(run) = &harness.state else {
        return false;
    };
    if run.service_held {
        return true;
    }
    let Some(wake) = run.flow.as_ref().and_then(|f| f.wake_fd()) else {
        return false;
    };
    let mut fds = [PollFd::new(wake, PollFlags::POLLIN)];
    poll(&mut fds, 5000u16).unwrap_or(0) > 0
}

/// **A hold arriving while a turn runs lets that turn close, and a frame
/// the gate admits while held waits until `go`** (`weaver-coordinator-Spec`
/// section 4). The SPU's double has the service send `hold` while it
/// generates the first turn, which still closes and is answered; the second
/// frame is admitted under the hold and answered nothing, held on the shelf;
/// then the service sends a line that is neither, which the flow's wake
/// authors as a `fault` while the shelf still waits, and `go`, read as a
/// third frame arrives: the held frame is served first and the third after
/// it, in arrival order.
///
/// Perturbations, each watched to fail: read no flag at a turn's start
/// (`service_holds` answering `false` after it applies the lines) and the
/// second frame is answered at once; let the shelf serve a frame while held
/// and the stray's wake serves it; serve a frame admitted after `go` at once
/// and the third is answered before the second.
#[test]
fn the_services_hold_is_read_at_a_turns_start() {
    let (mut run, _spare, sink_path) = entered_run_streaming(None);
    releasing_spu(&mut run);
    let mut service = crate::scratch::sink_service(&sink_path);
    let mut mid_turn = service.try_clone().expect("the service's end");
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    run.spu.as_mut().expect("the arm").decode = crate::channel::decode_from_owned(near);
    let decode_peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        for turn in 0..3 {
            match sock_recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()) {
                Ok(n) if n > 0 => {}
                _ => return turn,
            }
            if turn == 0 {
                mid_turn.write_all(b"{\"hold\":{}}\n").expect("hold");
            }
            let _ = sock_send(far.as_raw_fd(), &generated(), MsgFlags::empty());
        }
        3
    });
    let (gate_end, gate_peer) = OrganChannel::pair().expect("gate pair");
    run.gate = Some(GateChannel {
        channel: gate_end,
        pid: nix::unistd::Pid::from_raw(i32::MAX),
        last_word: crate::spawn::LastWord::quiet(),
        granted: crate::tools::GrantedTools::of(true, None),
    });
    let gate_peer = gate_peer.into_channel();
    let (echo, _echo_dir) = echo_arm();
    run.loop_arm = Some(echo);
    let (mut harness, _dir) = harness_entered(run);

    // The first turn: unheld at its start, it closes though the hold came
    // while it ran.
    gate_peer.send(&frame(1, "first")).expect("the frame sends");
    harness.serve_gate_wake(&mut None).expect("the wake serves");
    assert!(answered_within(&gate_peer, 1000), "a running turn closes");
    gate_peer.recv().expect("the first answer");
    assert!(flow_ready(&harness), "the flow's reader has the hold");

    // The second frame, admitted under the hold: no turn begins.
    gate_peer
        .send(&frame(2, "second"))
        .expect("the frame sends");
    harness.serve_gate_wake(&mut None).expect("the wake serves");
    assert!(
        !answered_within(&gate_peer, 300),
        "no turn begins while the service holds the agent"
    );
    let shelved = |harness: &Coordinator| match &harness.state {
        ChannelState::Entered(run) => run.held_frames.len(),
        _ => usize::MAX,
    };
    assert_eq!(shelved(&harness), 1, "the frame waits on the shelf");

    // A line that is neither: a fault, and the shelf still waits.
    service
        .write_all(b"{\"stray\":1}\n")
        .expect("the service writes");
    assert!(matches!(harness.wait(None), Ok(Wake::Flow)));
    harness.serve_flow_wake(&mut None).expect("the flow serves");
    assert!(
        !answered_within(&gate_peer, 300),
        "the shelf serves no frame while held"
    );
    assert_eq!(shelved(&harness), 1, "the frame still waits");

    // `go`, read before its wake is served, as a frame arrives: the held
    // frame is served first, then the new one, in arrival order.
    service
        .write_all(b"{\"go\":{}}\n")
        .expect("the service writes");
    assert!(matches!(harness.wait(None), Ok(Wake::Flow)));
    gate_peer.send(&frame(3, "third")).expect("the frame sends");
    harness.serve_gate_wake(&mut None).expect("the wake serves");
    let ordinals: Vec<u64> = (0..2)
        .map(|_| {
            assert!(answered_within(&gate_peer, 1000), "go serves the frames");
            gate_peer.recv().expect("an answer").exchange.ordinal
        })
        .collect();
    assert_eq!(ordinals, [2, 3], "served in arrival order");
    assert_eq!(shelved(&harness), 0);
    if let ChannelState::Entered(run) = &mut harness.state {
        run.recorder.drain().expect("drains");
    }
    let events: Vec<serde_json::Value> = crate::scratch::read_sink(&sink_path)
        .expect("the sink")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a record line"))
        .collect();
    drop(harness);
    assert_eq!(decode_peer.join().expect("the decode peer"), 3);
    let started: Vec<usize> = events
        .iter()
        .enumerate()
        .filter(|(_, e)| e["kind"] == "turn.started")
        .map(|(at, _)| at)
        .collect();
    assert_eq!(started.len(), 3, "three turns: {events:?}");
    let stray = events
        .iter()
        .position(|e| {
            e["kind"] == "fault" && e["payload"]["account"]["flow_line"] == "{\"stray\":1}"
        })
        .unwrap_or_else(|| panic!("the stray line is a fault: {events:?}"));
    assert!(
        stray < started[1],
        "the stray is authored before the held turn begins"
    );
}

/// **`go` alone serves the held frame** (`weaver-coordinator-Spec` section 4):
/// a frame shelved under the service's `hold` is answered when `go`'s wake
/// is served, with no new frame to carry it, so a held agent's waiting
/// client is answered once the service lets it go.
///
/// Perturbation, watched to fail: serve no shelf on the flow's wake, and the
/// held frame waits until another frame arrives.
#[test]
fn go_alone_serves_the_held_frame() {
    let (mut run, _spare, sink_path) = entered_run_streaming(None);
    releasing_spu(&mut run);
    let mut service = crate::scratch::sink_service(&sink_path);
    let mut mid_turn = service.try_clone().expect("the service's end");
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    run.spu.as_mut().expect("the arm").decode = crate::channel::decode_from_owned(near);
    let decode_peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        for turn in 0..2 {
            match sock_recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()) {
                Ok(n) if n > 0 => {}
                _ => return turn,
            }
            if turn == 0 {
                mid_turn.write_all(b"{\"hold\":{}}\n").expect("hold");
            }
            let _ = sock_send(far.as_raw_fd(), &generated(), MsgFlags::empty());
        }
        2
    });
    let (gate_end, gate_peer) = OrganChannel::pair().expect("gate pair");
    run.gate = Some(GateChannel {
        channel: gate_end,
        pid: nix::unistd::Pid::from_raw(i32::MAX),
        last_word: crate::spawn::LastWord::quiet(),
        granted: crate::tools::GrantedTools::of(true, None),
    });
    let gate_peer = gate_peer.into_channel();
    let (echo, _echo_dir) = echo_arm();
    run.loop_arm = Some(echo);
    let (mut harness, _dir) = harness_entered(run);

    gate_peer.send(&frame(1, "first")).expect("the frame sends");
    harness.serve_gate_wake(&mut None).expect("the wake serves");
    assert!(answered_within(&gate_peer, 1000), "the first turn closes");
    gate_peer.recv().expect("the first answer");
    assert!(flow_ready(&harness), "the flow's reader has the hold");

    gate_peer
        .send(&frame(2, "second"))
        .expect("the frame sends");
    harness.serve_gate_wake(&mut None).expect("the wake serves");
    assert!(
        !answered_within(&gate_peer, 300),
        "the frame waits under the hold"
    );

    // `go`, and no other frame: its wake alone serves the shelf.
    service
        .write_all(b"{\"go\":{}}\n")
        .expect("the service writes");
    assert!(matches!(harness.wait(None), Ok(Wake::Flow)));
    harness.serve_flow_wake(&mut None).expect("the flow serves");
    assert!(
        answered_within(&gate_peer, 1000),
        "go's wake serves the held frame"
    );
    assert_eq!(gate_peer.recv().expect("an answer").exchange.ordinal, 2);
    drop(harness);
    assert_eq!(decode_peer.join().expect("the decode peer"), 2);
}

/// **A held run whose sink ends ends service** (`weaver-coordinator-Spec`
/// section 4, CodeRabbit on #844): with the flag set no `go` can follow the
/// sink's end, and a held run writes no record that would meet the latch, so
/// the flow's wake that reads the end answers the fault, which the serve loop
/// unwinds. Perturbation: read the end as before, and the wake serves Ok, the
/// run standing held with its frame on the shelf.
#[test]
fn a_held_run_whose_sink_ends_ends_service() {
    let (mut run, _spare, sink_path) = entered_run_streaming(None);
    releasing_spu(&mut run);
    let service = crate::scratch::sink_service(&sink_path);
    let mut mid_turn = service.try_clone().expect("the service's end");
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("socketpair");
    run.spu.as_mut().expect("the arm").decode = crate::channel::decode_from_owned(near);
    let decode_peer = std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        match sock_recv(far.as_raw_fd(), &mut buf, MsgFlags::empty()) {
            Ok(n) if n > 0 => {}
            _ => return (0, far),
        }
        mid_turn.write_all(b"{\"hold\":{}}\n").expect("hold");
        let _ = sock_send(far.as_raw_fd(), &generated(), MsgFlags::empty());
        // Its end handed back and kept, so no hangup of the decode channel
        // wakes the wait below.
        (1, far)
    });
    let (gate_end, gate_peer) = OrganChannel::pair().expect("gate pair");
    run.gate = Some(GateChannel {
        channel: gate_end,
        pid: nix::unistd::Pid::from_raw(i32::MAX),
        last_word: crate::spawn::LastWord::quiet(),
        granted: crate::tools::GrantedTools::of(true, None),
    });
    let gate_peer = gate_peer.into_channel();
    let (echo, _echo_dir) = echo_arm();
    run.loop_arm = Some(echo);
    let (mut harness, _dir) = harness_entered(run);

    gate_peer.send(&frame(1, "first")).expect("the frame sends");
    harness.serve_gate_wake(&mut None).expect("the wake serves");
    assert!(answered_within(&gate_peer, 1000), "the first turn closes");
    gate_peer.recv().expect("the first answer");
    assert!(flow_ready(&harness), "the flow's reader has the hold");
    gate_peer
        .send(&frame(2, "second"))
        .expect("the frame sends");
    harness.serve_gate_wake(&mut None).expect("the wake serves");
    assert!(
        !answered_within(&gate_peer, 300),
        "the frame waits under the hold"
    );
    let (turns, _decode_far) = decode_peer.join().expect("the decode peer");
    assert_eq!(turns, 1);

    // The service goes, the agent still held: shut, not dropped, since a
    // mirror of the sink may hold the far end open.
    service
        .shutdown(std::net::Shutdown::Both)
        .expect("the service's end shuts");
    assert!(matches!(harness.wait(None), Ok(Wake::Flow)));
    assert!(
        matches!(
            harness.serve_flow_wake(&mut None),
            Err(ChannelFault::Closed)
        ),
        "the held run's service is gone"
    );
}

/// **The enter takes only a connected stream socket as the sink**
/// (`weaver-admin-coordinator-contract` section 6): a regular file, a pipe, a
/// datagram socket and a stream socket with no peer each refuse
/// `DescriptorsUnusable` before the load, the file left empty, while a
/// connected stream socket passes the check and reaches the load (here
/// refused after it, at the missing SPU), its flow lines' reader standing,
/// under the serving binding and the diagnostic one alike.
///
/// Perturbations, each watched to fail: drop the check and the file's row
/// reaches the load; start no reader and the serving row finds none; start
/// none for the diagnostic binding and its row finds none.
#[test]
fn a_sink_that_is_not_a_connected_stream_socket_refuses_before_the_load() {
    let dir = crate::scratch::dir(format!(
        "weaver-intake-check-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let file_path = dir.join("trace.ndjson");
    let (_reader, pipe) = std::io::pipe().expect("pipe");
    let (datagram, _datagram_far) = socketpair(
        AddressFamily::Unix,
        SockType::Datagram,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("a datagram pair");
    let unconnected = nix::sys::socket::socket(
        AddressFamily::Unix,
        SockType::Stream,
        SockFlag::SOCK_CLOEXEC,
        None,
    )
    .expect("a stream socket");
    let rows: Vec<(&str, OwnedFd)> = vec![
        (
            "a regular file",
            OwnedFd::from(std::fs::File::create(&file_path).expect("the file")),
        ),
        ("a pipe", OwnedFd::from(pipe)),
        ("a datagram socket", datagram),
        ("a stream socket with no peer", unconnected),
    ];
    // A refusal before the load leaves the harness as it was, so one
    // harness meets every row.
    let mut harness = loop_harness(&dir, some_launch());
    for (row, sink) in rows {
        match harness.enter(
            loop_enter(serving_binding(), Some(election())),
            Some(sink),
            None,
        ) {
            Err(EnterFailure::BeforeLoad(LifecycleRefusal::DescriptorsUnusable { word: None })) => {
            }
            Err(EnterFailure::BeforeLoad(other)) => panic!("{row}: refused otherwise: {other:?}"),
            Err(EnterFailure::AfterLoad(..)) => panic!("{row}: reached the load"),
            Ok(_) => panic!("{row}: served"),
        }
    }
    assert_eq!(
        std::fs::read_to_string(&file_path).expect("the file"),
        "",
        "nothing is authored into a sink the enter refused"
    );
    let stream_path = dir.join("stream.ndjson");
    match harness.enter(
        loop_enter(serving_binding(), Some(election())),
        Some(crate::scratch::mirrored_sink(&stream_path)),
        None,
    ) {
        Err(EnterFailure::AfterLoad(run, _)) => {
            assert!(run.flow.is_some(), "a serving run reads the flow lines");
        }
        Err(EnterFailure::BeforeLoad(refusal)) => {
            panic!("a connected stream socket refused before the load: {refusal:?}")
        }
        Ok(_) => panic!("served with no SPU"),
    }
    // Every binding's sink is the intake, the diagnostic one's too.
    match harness.enter(
        loop_enter(weaver_types::EnterBinding::Diagnostic, None),
        Some(crate::scratch::mirrored_sink(
            &dir.join("diagnostic.ndjson"),
        )),
        None,
    ) {
        Err(EnterFailure::AfterLoad(run, _)) => {
            assert!(run.flow.is_some(), "a diagnostic run reads the flow lines");
        }
        Err(EnterFailure::BeforeLoad(refusal)) => {
            panic!("a diagnostic enter refused before the load: {refusal:?}")
        }
        Ok(_) => panic!("served with no SPU"),
    }
}
