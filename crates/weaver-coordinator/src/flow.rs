//! The service's two flow lines, read off the record's sink
//! (`weaver-coordinator-Spec` section 4, `weaver-admin-coordinator-contract`
//! section 5).
//!
//! The sink is a connection to the weaver-admin service's intake, and the
//! service sends on it only `{"hold":{}}` and `{"go":{}}`. **This crate reads
//! the sink on a thread of its own**: the thread holds its own close-on-exec
//! duplicate of the sink, reads with `MSG_DONTWAIT` so it never touches the
//! open file description's flags the recorder writes through, and hands each
//! line it reads to the serve loop over a channel, waking the loop's wait
//! through a socket pair. The serve loop keeps the flag and authors the
//! `fault` for a line that is neither, the record having one writer.
//!
//! **The sink's end** ends the thread. While the flag is clear, the next
//! record's write fails, which the record's latch meets; **while it is set,
//! service ends at the end itself** (section 4), since no `go` can follow it
//! and a held run writes no record that would meet the latch.

use std::io::{Read, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, Sender, channel};

/// The longest flow line kept whole. `{"hold":{}}` is eleven bytes, so a line
/// past this is no flow line: the fault carries this much of it and the rest
/// up to its terminator is read and dropped.
pub(crate) const FLOW_LINE_MAX: usize = 256;

/// One line the service sent on the sink.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FlowLine {
    Hold,
    Go,
    /// A line that is neither, or that does not parse: its first
    /// [`FLOW_LINE_MAX`] bytes, read lossily as text, for the fault.
    Stray(String),
}

/// The reader of a run's flow lines, dropped with the run.
pub(crate) struct Flow {
    lines: Receiver<FlowLine>,
    /// The wake's read end, nonblocking: one byte or more stands for one
    /// line or more waiting, and its end for the reader's.
    wake: UnixStream,
    /// Dropped to end the reader.
    stop: Option<UnixStream>,
    thread: Option<std::thread::JoinHandle<()>>,
    ended: bool,
}

impl Flow {
    /// Starts the reader over its own duplicate of `sink`, taken
    /// close-on-exec (`F_DUPFD_CLOEXEC`), so no organ the worker forks
    /// inherits it.
    pub(crate) fn start(sink: BorrowedFd<'_>) -> std::io::Result<Flow> {
        let sink = sink.try_clone_to_owned()?;
        let (wake, wake_write) = UnixStream::pair()?;
        wake.set_nonblocking(true)?;
        wake_write.set_nonblocking(true)?;
        let (stop, stop_watch) = UnixStream::pair()?;
        let (send, lines) = channel();
        let thread = std::thread::Builder::new()
            .name("weaver-flow".into())
            .spawn(move || read(sink, stop_watch, send, wake_write))?;
        Ok(Flow {
            lines,
            wake,
            stop: Some(stop),
            thread: Some(thread),
            ended: false,
        })
    }

    /// The descriptor the serve loop's wait polls, none once the reader has
    /// ended, so an ended reader's hangup cannot spin the wait.
    pub(crate) fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        (!self.ended).then(|| self.wake.as_fd())
    }

    /// Whether the reader has ended: the sink's end, read by a take.
    pub(crate) fn ended(&self) -> bool {
        self.ended
    }

    /// Every line read since the last take, in the order the service sent
    /// them. Never waits.
    pub(crate) fn take(&mut self) -> Vec<FlowLine> {
        let mut bytes = [0u8; 64];
        loop {
            match (&self.wake).read(&mut bytes) {
                Ok(0) => {
                    self.ended = true;
                    break;
                }
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        self.lines.try_iter().collect()
    }
}

impl Drop for Flow {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The reader's loop: the sink and the stop polled together, the sink read
/// without waiting, each whole line classified and sent, then the wake
/// written. It ends at the stop, the sink's end or its error, and at a serve
/// loop that has dropped the channel.
fn read(sink: OwnedFd, stop: UnixStream, send: Sender<FlowLine>, mut wake: UnixStream) {
    use nix::errno::Errno;
    use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
    use nix::sys::socket::{MsgFlags, recv};
    let mut pending: Vec<u8> = Vec::new();
    let mut overlong = false;
    let mut chunk = [0u8; 4096];
    loop {
        let mut fds = [
            PollFd::new(sink.as_fd(), PollFlags::POLLIN),
            PollFd::new(stop.as_fd(), PollFlags::POLLIN),
        ];
        match poll(&mut fds, PollTimeout::NONE) {
            Ok(_) => {}
            Err(Errno::EINTR) => continue,
            Err(_) => return,
        }
        if fds[1].revents().is_some_and(|revents| !revents.is_empty()) {
            return;
        }
        if fds[0].revents().is_none_or(|revents| revents.is_empty()) {
            continue;
        }
        let read = match recv(sink.as_raw_fd(), &mut chunk, MsgFlags::MSG_DONTWAIT) {
            Ok(0) => return,
            Ok(read) => read,
            Err(Errno::EAGAIN | Errno::EINTR) => continue,
            Err(_) => return,
        };
        let mut lines = Vec::new();
        for &byte in &chunk[..read] {
            if byte == b'\n' {
                if overlong {
                    overlong = false;
                } else {
                    lines.push(classify(&pending));
                }
                pending.clear();
            } else if !overlong {
                pending.push(byte);
                if pending.len() > FLOW_LINE_MAX {
                    lines.push(stray(&pending));
                    pending.clear();
                    overlong = true;
                }
            }
        }
        for line in lines {
            if send.send(line).is_err() {
                return;
            }
        }
        // A byte already waiting wakes the loop as well as a second would,
        // so a full wake is no loss.
        let _ = wake.write(&[1]);
    }
}

/// A whole line: `hold`, `go`, or a stray.
pub(crate) fn classify(line: &[u8]) -> FlowLine {
    let parsed: Option<serde_json::Value> = serde_json::from_slice(line).ok();
    let empty = || serde_json::Value::Object(serde_json::Map::new());
    let only = |tag: &str| {
        parsed
            .as_ref()
            .and_then(serde_json::Value::as_object)
            .is_some_and(|object| object.len() == 1 && object.get(tag) == Some(&empty()))
    };
    if only("hold") {
        FlowLine::Hold
    } else if only("go") {
        FlowLine::Go
    } else {
        stray(line)
    }
}

fn stray(line: &[u8]) -> FlowLine {
    FlowLine::Stray(String::from_utf8_lossy(&line[..line.len().min(FLOW_LINE_MAX)]).into_owned())
}

#[cfg(test)]
mod tests;
