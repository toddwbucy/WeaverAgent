//! Test-only: what an accept on the coordination listener may meet
//! (`weaver-coordinator-Spec` section 2.3).

use super::*;
use crate::channel::ACCEPT_PAUSE;
use crate::failure::ChannelFault;
use nix::errno::Errno;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use std::os::fd::{AsFd, OwnedFd};
use std::time::{Duration, Instant};

const SHORTAGES: [Errno; 4] = [Errno::EMFILE, Errno::ENFILE, Errno::ENOBUFS, Errno::ENOMEM];

/// One caller, which waits in the backlog for as long as it is held.
fn dial(directory: &crate::scratch::Scratch) -> OwnedFd {
    use nix::sys::socket::{AddressFamily, SockFlag, SockType, UnixAddr, connect, socket};
    use std::os::fd::AsRawFd;
    let fd = socket(
        AddressFamily::Unix,
        SockType::SeqPacket,
        SockFlag::SOCK_CLOEXEC,
        None,
    )
    .expect("socket");
    let path = UnixAddr::new(&directory.0.join("c.sock")).expect("address");
    connect(fd.as_raw_fd(), &path).expect("connect");
    fd
}

fn plant(listener: &CoordinationListener, errors: impl IntoIterator<Item = Errno>) {
    listener.script().errors.borrow_mut().extend(errors);
}

/// Whether the caller was taken: root's is, and any other is refused at the
/// credential, which no accept reads before it has the connection.
fn taken(answer: Result<Option<OrganChannel>, ChannelFault>) -> bool {
    match answer {
        Ok(Some(_)) => nix::unistd::getuid().is_root(),
        Err(ChannelFault::WrongPeer { uid }) => uid == nix::unistd::getuid().as_raw(),
        _ => false,
    }
}

fn ready_within(listener: &CoordinationListener, wait: Duration) -> bool {
    let wait = PollTimeout::try_from(wait).expect("a short wait");
    poll(
        &mut [PollFd::new(listener.as_fd(), PollFlags::POLLIN)],
        wait,
    )
    .expect("polls")
        > 0
}

/// A coordinator loop that serves `run` at `coordination`.
fn serving(coordination: CoordinationListener, run: Run) -> Coordinator {
    Coordinator {
        coordination,
        organs: OrganBinaries {
            loop_launch: None,
            classify: None,
            spu: "/nonexistent".into(),
            gate: "/nonexistent".into(),
        },
        parameters: OrganParameters::default(),
        state: ChannelState::Entered(Box::new(run)),
        composer: Some(weaver_trace::LoopIdentity::compiled("test")),
    }
}

/// **A shortage leaves the caller waiting and takes it after the pause**, each
/// of the four, and a sweep meanwhile finds nobody and does not wait.
///
/// Perturbations: read the shortage as the listener's end, and the first
/// accept is a fault; make no pause, and the listener is ready at once; drop
/// the caller after the pause, and it is not taken.
#[test]
fn a_shortage_is_waited_out_and_the_caller_is_taken() {
    for short in SHORTAGES {
        let (listener, directory) = test_listener();
        plant(&listener, [short]);
        let _caller = dial(&directory);
        let since = Instant::now();
        assert!(matches!(listener.accept_root(), Ok(None)), "{short}");
        let ready = ready_within(&listener, Duration::ZERO);
        let swept = listener.try_accept_root();
        // A machine that took the whole pause to get here says nothing of the
        // pause, and its sweep may have taken the caller already.
        if since.elapsed() < ACCEPT_PAUSE {
            assert!(!ready, "{short}: no pause");
            assert!(matches!(swept, Ok(None)), "{short}: {swept:?}");
            assert_eq!(listener.script().tried.get(), 1, "{short}: too soon");
        }
        let answer = match swept {
            Ok(None) => {
                assert!(ready_within(&listener, Duration::from_secs(10)), "{short}");
                listener.accept_root()
            }
            swept => swept,
        };
        assert!(taken(answer), "{short}: the caller waits");
    }
}

/// **A caller that went away is passed over for the next**, and with no next
/// the accept answers at once and does not block.
///
/// Perturbations: read it as the listener's end; try again with nobody there,
/// and the last accept never returns.
#[test]
fn a_caller_that_went_away_gives_way_to_the_next() {
    let (listener, directory) = test_listener();
    plant(&listener, [Errno::ECONNABORTED]);
    let caller = dial(&directory);
    assert!(taken(listener.accept_root()), "the next is taken");
    drop(caller);
    plant(&listener, [Errno::ECONNABORTED]);
    let (say, said) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = say.send(matches!(listener.accept_root(), Ok(None)));
    });
    assert_eq!(said.recv_timeout(Duration::from_secs(10)), Ok(true));
}

/// **A pause whose caller is gone does not block the accept after it.**
///
/// Perturbation: accept after a pause with no look at the socket, and it
/// waits for a caller that nobody sent.
#[test]
fn an_accept_after_a_pause_with_nobody_there_returns() {
    let (listener, _directory) = test_listener();
    plant(&listener, [Errno::EMFILE]);
    assert!(matches!(listener.accept_root(), Ok(None)));
    let (say, said) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = say.send(matches!(listener.accept_root(), Ok(None)));
    });
    assert_eq!(said.recv_timeout(Duration::from_secs(10)), Ok(true));
}

/// **A shortage that lasts neither spins nor keeps the run from its work**:
/// in half a second with a caller waiting, the accept is tried a few times
/// alone, and what the gate says meanwhile is served.
///
/// Perturbations: let the waits poll the socket through the pause, and the
/// tries are thousands; sleep in the accept, and the gate waits its turn.
#[test]
fn a_shortage_that_lasts_neither_spins_nor_starves_the_gate() {
    let (mut run, _spare, _sink) = entered_run(None);
    let (decode, _decode_peer) = DecodeChannel::pair().expect("decode pair");
    run.spu.as_mut().unwrap().decode = decode;
    let (gate, gate_peer) = OrganChannel::pair().expect("gate pair");
    run.gate = Some(GateChannel {
        channel: gate,
        pid: nix::unistd::Pid::from_raw(1),
        last_word: crate::spawn::LastWord::quiet(),
        granted: crate::tools::GrantedTools::of(true, None),
    });
    let gate_peer = gate_peer.into_channel();
    let (coordination, directory) = test_listener();
    plant(&coordination, std::iter::repeat_n(Errno::ENFILE, 100_000));
    let _caller = dial(&directory);
    let harness = serving(coordination, run);

    assert!(matches!(harness.wait(None), Ok(Wake::Listener)));
    assert!(matches!(harness.coordination.accept_root(), Ok(None)));
    gate_peer
        .send(&OrganEnvelope {
            exchange: ExchangeId {
                opener: Opener::Gate,
                ordinal: 7,
            },
            position: Position::Open,
            payload: weaver_types::Payload::Fault(crate::authorship::harness_report(
                weaver_types::FaultCase::ClientConnectionFailedMidTurn,
                "{}",
            )),
        })
        .expect("the gate's report sends");
    // The listener stands before the gate in the wait, so only a listener that
    // is left alone lets the gate be heard. A slow machine may meet the end of
    // a pause first, and goes round again.
    let started = Instant::now();
    loop {
        match harness.wait(None) {
            Ok(Wake::Gate) => break,
            Ok(Wake::Listener) => {
                assert!(matches!(harness.coordination.accept_root(), Ok(None)));
            }
            _ => panic!("the gate's report is due"),
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the caller that waits keeps the gate from being heard"
        );
    }
    let ChannelState::Entered(run) = &harness.state else {
        panic!("the run stands");
    };
    run.gate.as_ref().unwrap().channel.recv().expect("read");

    let before = harness.coordination.script().tried.get();
    let asked = Instant::now();
    while asked.elapsed() < Duration::from_millis(500) {
        assert!(matches!(harness.wait(None), Ok(Wake::Listener)));
        assert!(matches!(harness.coordination.accept_root(), Ok(None)));
    }
    let tried = harness.coordination.script().tried.get() - before;
    assert!((1..=6).contains(&tried), "{tried} tries in half a second");
}

/// **The serving loop goes on over every shortage and ends on an error of the
/// listener itself**, the run unwound and the fault its record's last.
///
/// Perturbations: end the loop at a shortage, and the script is not used up;
/// pass over an error of the listener, and the loop never ends.
#[test]
fn the_loop_outlives_a_shortage_and_ends_with_the_listener() {
    for ending in [Errno::EBADF, Errno::EINVAL, Errno::ENOTSOCK] {
        let (mut run, _spare, sink) = entered_run(None);
        let (decode, _decode_peer) = DecodeChannel::pair().expect("decode pair");
        run.spu.as_mut().unwrap().decode = decode;
        let (coordination, directory) = test_listener();
        plant(&coordination, [Errno::ECONNABORTED]);
        plant(&coordination, SHORTAGES);
        plant(&coordination, [ending]);
        let _caller = dial(&directory);
        let harness = serving(coordination, run);
        let started = Instant::now();
        let (say, said) = std::sync::mpsc::channel();
        std::thread::spawn(move || say.send(harness.serve_loop(None).map(|_| ())));
        let ended = said
            .recv_timeout(Duration::from_secs(20))
            .expect("the loop ends with its listener");
        assert!(matches!(ended, Err(ChannelFault::Closed)), "{ended:?}");
        assert!(
            started.elapsed() >= Duration::from_millis(390),
            "{ending}: four pauses first, and it ended after {:?}",
            started.elapsed()
        );
        let record = std::fs::read_to_string(&sink.0).expect("the record reads");
        assert!(record.contains("listener_lost"), "{ending}: {record}");
    }
}
