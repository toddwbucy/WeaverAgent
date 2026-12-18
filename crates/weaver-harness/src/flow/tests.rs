//! The flow reader against a socket pair standing in for the service.

use super::*;
use std::time::{Duration, Instant};

/// Takes until `want` lines have arrived or five seconds pass.
fn take_until(flow: &mut Flow, want: usize) -> Vec<FlowLine> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut taken = Vec::new();
    while taken.len() < want && Instant::now() < deadline {
        taken.extend(flow.take());
        std::thread::sleep(Duration::from_millis(5));
    }
    taken
}

/// **The two flow lines and a stray are read in order**, split across
/// writes as a stream may split them, and an overlong line is one stray
/// carrying its first bytes, its tail dropped up to its terminator.
#[test]
fn flow_lines_are_read_in_order_and_strays_named() {
    let (near, mut far) = UnixStream::pair().unwrap();
    let mut flow = Flow::start(near.as_fd()).unwrap();
    far.write_all(b"{\"hold\":{}}\n{\"go\"").unwrap();
    far.write_all(b":{}}\n{\"tail\":1}\nnot json\n").unwrap();
    let long = "x".repeat(FLOW_LINE_MAX * 3);
    far.write_all(format!("{long}\n{{\"hold\":{{}}}}\n").as_bytes())
        .unwrap();
    assert_eq!(
        take_until(&mut flow, 6),
        vec![
            FlowLine::Hold,
            FlowLine::Go,
            FlowLine::Stray("{\"tail\":1}".into()),
            FlowLine::Stray("not json".into()),
            FlowLine::Stray("x".repeat(FLOW_LINE_MAX)),
            FlowLine::Hold,
        ]
    );
}

/// **The reader touches no flag the recorder writes through**: its
/// duplicate is close-on-exec, and the open file description stays
/// blocking, so the writer's whole-line writes never meet `EAGAIN`.
#[test]
fn the_reader_leaves_the_description_blocking() {
    let (near, _far) = UnixStream::pair().unwrap();
    let flow = Flow::start(near.as_fd()).unwrap();
    let flags = nix::fcntl::fcntl(near.as_fd(), nix::fcntl::FcntlArg::F_GETFL).unwrap();
    assert!(
        !nix::fcntl::OFlag::from_bits_truncate(flags).contains(nix::fcntl::OFlag::O_NONBLOCK),
        "the description stays blocking"
    );
    drop(flow);
}

/// **The sink's end ends the reader and nothing else**: the wake stops
/// being offered once the far end closes, so the wait never spins on a
/// hangup, and dropping the reader returns.
#[test]
fn the_sinks_end_ends_the_reader() {
    let (near, far) = UnixStream::pair().unwrap();
    let mut flow = Flow::start(near.as_fd()).unwrap();
    assert!(flow.wake_fd().is_some());
    drop(far);
    let deadline = Instant::now() + Duration::from_secs(5);
    while flow.wake_fd().is_some() && Instant::now() < deadline {
        let _ = flow.take();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(flow.wake_fd().is_none(), "an ended reader is not polled");
    drop(flow);
}

/// **Dropping the reader ends its thread** while the service is silent and
/// the sink still open.
#[test]
fn dropping_the_reader_ends_its_thread() {
    let (near, _far) = UnixStream::pair().unwrap();
    let flow = Flow::start(near.as_fd()).unwrap();
    let started = Instant::now();
    drop(flow);
    assert!(started.elapsed() < Duration::from_secs(5));
}
