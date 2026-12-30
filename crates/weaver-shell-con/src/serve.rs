//! **The serve loop** (`weaver-shell-con-Spec` section 5, contract section 11):
//! one thread, one `poll` over the listener, the connection it serves, the
//! request's two pipes, `request/cgroup.events` and a `signalfd` holding
//! `SIGTERM`. The states are the contract's, R0 to R4.

use std::io::Write;
use std::os::fd::{AsFd, OwnedFd};
use std::process::ExitStatus;
use std::time::{Duration, Instant};

use nix::errno::Errno;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::signal::{SigSet, Signal};
use nix::sys::signalfd::{SfdFlags, SignalFd};
use nix::sys::socket::{SockFlag, accept4, getsockopt, sockopt::PeerCredentials};

use crate::files::Files;
use crate::fit::Line;
use crate::lines::{
    Answer, By, Capture, Ended, Fault, Head, REQUEST_BOUND, Refusal, Request, Tail, parse_cancel,
    parse_request,
};
use crate::list::Sha;
use crate::picture::{COMPARE, COMPARE_AT_UNLOAD, Changes};
use crate::report::{self, Tally};
use crate::start::{Program, Standing, log_line};

/// R1's wait for the request line, from the accept (contract section 5).
pub const LATE: Duration = Duration::from_secs(10);
/// R3's bound: the kill's write to the end of the emptying (contract section 3).
pub const CONTAIN: Duration = Duration::from_secs(15);
/// **The loop's slice while a request runs**: the leader's end is read by a
/// wait that does not block, at least this often, as no descriptor of the
/// loop's marks it.
pub const SLICE: Duration = Duration::from_millis(10);
/// The bound on sending one answer, its `files` line with it: the gate reads
/// until 30 seconds past the clock (contract section 5), so a gate that reads
/// nothing for this long has gone.
const SEND: Duration = Duration::from_secs(10);
/// What one read takes.
const CHUNK: usize = 64 << 10;
/// A cancel line past this many bytes is no cancel, and is dropped.
const CANCEL_BOUND: usize = 4 << 10;

/// What the loop does after a connection.
enum Next {
    Serve,
    Exit(u8),
}

/// How a program's request ended.
enum End {
    Leader(ExitStatus, Instant),
    Clock,
    Cancel(By),
    Unload,
    Gone,
}

fn timeout(left: Duration) -> PollTimeout {
    let ms = left.as_millis().clamp(1, i32::MAX as u128) as i32;
    PollTimeout::try_from(ms).unwrap_or(PollTimeout::MAX)
}

fn readable(fd: &PollFd<'_>) -> bool {
    fd.revents().is_some_and(|events| {
        events.intersects(PollFlags::POLLIN | PollFlags::POLLHUP | PollFlags::POLLERR)
    })
}

/// One read without blocking: `Some(0)` at the end, `None` where nothing waits.
fn read_some(fd: &OwnedFd, buffer: &mut [u8]) -> Result<Option<usize>, Errno> {
    match nix::unistd::read(fd, buffer) {
        Ok(n) => Ok(Some(n)),
        Err(Errno::EAGAIN | Errno::EINTR) => Ok(None),
        Err(errno) => Err(errno),
    }
}

/// One read of a pipe into its capture; `false` at its end. **One chunk a
/// wake, never until empty**: a request whose writers keep the pipe full would
/// otherwise hold the loop in the read, past its clock, its cancel, the
/// leader's end and the unload's `SIGTERM`, which are judged between wakes.
fn drain_some(pipe: &OwnedFd, capture: &mut dyn Capture, bound: u64, buffer: &mut [u8]) -> bool {
    match read_some(pipe, buffer) {
        Ok(Some(0)) | Err(_) => false,
        Ok(Some(n)) => {
            capture.take(&buffer[..n], bound);
            true
        }
        Ok(None) => true,
    }
}

/// The first cancel line on a running request's connection (section 6): read
/// once, then every byte after it is dropped.
struct CancelLine {
    buffer: Vec<u8>,
    done: bool,
}

impl CancelLine {
    fn feed(&mut self, bytes: &[u8], id: &str) -> Option<By> {
        if self.done {
            return None;
        }
        self.buffer.extend_from_slice(bytes);
        if let Some(at) = self.buffer.iter().position(|b| *b == b'\n') {
            self.done = true;
            return parse_cancel(&self.buffer[..at], id);
        }
        if self.buffer.len() > CANCEL_BOUND {
            self.done = true;
        }
        None
    }
}

/// **One connection accepted and judged by `SO_PEERCRED` before a byte is
/// read or written** (I6): a uid other than the agent's is closed with
/// nothing sent. `None` where nothing waits or it was not admitted.
fn admit(standing: &Standing) -> Option<OwnedFd> {
    let fd = accept4(
        std::os::fd::AsRawFd::as_raw_fd(&standing.listener),
        SockFlag::SOCK_CLOEXEC | SockFlag::SOCK_NONBLOCK,
    )
    .ok()?;
    // SAFETY: a fresh descriptor accept4 returned, owned from here.
    let fd = unsafe { <OwnedFd as std::os::fd::FromRawFd>::from_raw_fd(fd) };
    let peer = getsockopt(&fd, PeerCredentials).ok()?;
    (peer.uid() == standing.vector.agent_uid).then_some(fd)
}

/// **`busy` to every admitted connection while one is served** (R1 to R3),
/// the state unchanged.
fn turn_away(standing: &Standing) {
    let mut tries = 0;
    while tries < 64 {
        tries += 1;
        let Some(conn) = admit(standing) else {
            // A peer not admitted is closed; one more may wait behind it.
            if nix::poll::poll(
                &mut [PollFd::new(standing.listener.as_fd(), PollFlags::POLLIN)],
                PollTimeout::ZERO,
            )
            .unwrap_or(0)
                == 0
            {
                return;
            }
            continue;
        };
        let busy = Answer::refused(None, Refusal::Busy, "a request is being served");
        if let Some(line) = busy.line(standing.vector.answer_bytes) {
            let _ = nix::unistd::write(&conn, line.bytes());
        }
    }
}

/// The comparison's time after a call that ended so.
fn compare_time(answer: &Answer) -> Duration {
    match answer {
        Answer::Killed { by: By::Unload, .. } => COMPARE_AT_UNLOAD,
        _ => COMPARE,
    }
}

struct Server<'a> {
    standing: &'a Standing,
    signals: SignalFd,
    files: Files,
    log: &'a mut dyn Write,
}

impl Server<'_> {
    /// `SIGTERM` read from the `signalfd`.
    fn term(&self) -> bool {
        let mut term = false;
        while let Ok(Some(info)) = self.signals.read_signal() {
            term |= info.ssi_signo == Signal::SIGTERM as u32;
        }
        term
    }

    /// [`turn_away`], with nothing of the loop's but the standing.
    fn turn_away(&self) {
        turn_away(self.standing);
    }

    /// The answer's line, judged to the room of the bound shell-con was told.
    fn judged(&self, answer: &Answer) -> Option<Line> {
        answer.line(self.standing.vector.answer_bytes)
    }

    /// **R4**: the one answer line, then the close. An answer no cut fits is
    /// not sent, and the gate takes the close as a loss.
    fn send(&self, conn: OwnedFd, answer: &Answer) {
        if let Some(line) = self.judged(answer) {
            self.write(conn, line.bytes());
        }
    }

    /// **R4 of a call that ran**: the `files` line, then the answer line, which
    /// carries its counts. Where either does not fit, neither is sent.
    fn send_ran(&mut self, conn: OwnedFd, id: &str, answer: &Answer, changes: &Changes) {
        if let Some(why) = &changes.cut {
            log_line(
                self.log,
                &format!("weaver-shell-con: the comparison stopped: {why}"),
            );
        }
        let bound = self.standing.vector.answer_bytes;
        let files = report::line(id, changes);
        let line = answer.line_counted(bound, Some(Tally::of(changes)));
        if let (Some(files), Some(line)) = (files, line) {
            self.write(conn, &[files.bytes(), line.bytes()].concat());
        }
    }

    /// Write `rest` whole within [`SEND`], then close.
    fn write(&self, conn: OwnedFd, mut rest: &[u8]) {
        let deadline = Instant::now() + SEND;
        while !rest.is_empty() {
            match nix::unistd::write(&conn, rest) {
                Ok(n) => rest = &rest[n..],
                Err(Errno::EAGAIN | Errno::EINTR) => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return;
                    }
                    let _ = poll(
                        &mut [PollFd::new(conn.as_fd(), PollFlags::POLLOUT)],
                        timeout(left),
                    );
                }
                Err(_) => return,
            }
        }
    }

    fn end(&mut self, code: u8, reason: &str) -> u8 {
        log_line(self.log, &format!("weaver-shell-con: end {reason}"));
        let _ = nix::unistd::unlinkat(
            &self.standing.folders.serve,
            "shell-con.sock",
            nix::unistd::UnlinkatFlags::NoRemoveDir,
        );
        code
    }

    /// **R1**: at most one request line within 10 seconds of the accept, then
    /// its judgment, and a `write_file`, a lay or a save carried out here.
    fn connection(&mut self, conn: OwnedFd) -> Next {
        let deadline = Instant::now() + LATE;
        let bound = REQUEST_BOUND;
        let mut buffer: Vec<u8> = Vec::new();
        let mut chunk = vec![0u8; CHUNK];
        let (line, rest) = loop {
            if let Some(at) = buffer.iter().position(|b| *b == b'\n') {
                let rest = buffer.split_off(at + 1);
                buffer.pop();
                break (buffer, rest);
            }
            if buffer.len() > bound {
                let detail = format!("the line passes the request bound of {bound} bytes");
                self.send(
                    conn,
                    &Answer::refused(None, Refusal::RequestTooLarge, detail),
                );
                return Next::Serve;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                let detail = "no request line within 10 seconds of the connect";
                self.send(conn, &Answer::refused(None, Refusal::RequestLate, detail));
                return Next::Serve;
            }
            let mut fds = [
                PollFd::new(conn.as_fd(), PollFlags::POLLIN),
                PollFd::new(self.standing.listener.as_fd(), PollFlags::POLLIN),
                PollFd::new(self.signals.as_fd(), PollFlags::POLLIN),
            ];
            if poll(&mut fds, timeout(left)).is_err() {
                continue;
            }
            let (conn_ready, listener_ready, signal_ready) =
                (readable(&fds[0]), readable(&fds[1]), readable(&fds[2]));
            if signal_ready && self.term() {
                self.send(
                    conn,
                    &Answer::refused(None, Refusal::Stopping, "shell-con is stopping"),
                );
                return Next::Exit(self.end(0, "stopping"));
            }
            if listener_ready {
                self.turn_away();
            }
            if conn_ready {
                let room = (bound + 1 - buffer.len().min(bound)).min(CHUNK);
                match read_some(&conn, &mut chunk[..room]) {
                    Ok(Some(0)) | Err(_) => return Next::Serve,
                    Ok(Some(n)) => buffer.extend_from_slice(&chunk[..n]),
                    Ok(None) => {}
                }
            }
        };
        if line.len() > bound {
            let detail = format!("the line passes the request bound of {bound} bytes");
            self.send(
                conn,
                &Answer::refused(None, Refusal::RequestTooLarge, detail),
            );
            return Next::Serve;
        }
        let standing = self.standing;
        let clock_max_ms = standing.vector.clock_max_ms();
        let (program, writes) = (standing.program.as_ref(), standing.vector.writes);
        match parse_request(&line, clock_max_ms, program, writes) {
            Err(answer) => self.send(conn, &answer),
            Ok(Request::Lay {
                id,
                list,
                timeout_ms,
            }) => self.lay(conn, &id, list, timeout_ms),
            Ok(request) if !self.files.laid() => {
                let detail = "the folder has not been laid";
                let answer = Answer::refused(Some(request.id()), Refusal::NotLaid, detail);
                self.send(conn, &answer);
            }
            Ok(Request::Save { id, timeout_ms }) => self.save(conn, &id, timeout_ms),
            Ok(Request::WriteFile {
                id,
                path,
                bytes,
                timeout_ms,
            }) => {
                let deadline = Instant::now() + Duration::from_millis(timeout_ms);
                let answer = crate::write::write_file(
                    &self.standing.folders.work,
                    &id,
                    &path,
                    &bytes,
                    deadline,
                );
                // **A write that ran has its list**, one of its own path
                // alone; a refusal and an error changed nothing and have
                // none.
                if matches!(answer, Answer::Wrote { .. } | Answer::Killed { .. }) {
                    let work = &self.standing.folders.work;
                    let changes = self.files.compare_path(work, &path);
                    self.send_ran(conn, &id, &answer, &changes);
                } else {
                    self.send(conn, &answer);
                }
            }
            Ok(Request::Program {
                id,
                program,
                code,
                timeout_ms,
            }) => return self.run(conn, program, &id, &code, timeout_ms, rest),
        }
        Next::Serve
    }

    /// **The lay** (section 5): no program has run, since a call before it is
    /// refused. **The store is tidied before the answer**, within the lay's own
    /// time: a call that waited for it could pass the gate's wait, and that
    /// ends the run. A tidying that did not finish fails no lay.
    fn lay(&mut self, conn: OwnedFd, id: &str, list: Option<Sha>, timeout_ms: u64) {
        if self.files.laid() {
            let detail = "the folder was laid before";
            let answer = Answer::refused(Some(id), Refusal::AlreadyLaid, detail);
            return self.send(conn, &answer);
        }
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let folders = &self.standing.folders;
        match self.files.lay(&folders.work, list, deadline) {
            Ok(laid) => {
                self.files.tidy(false, deadline, self.log);
                self.files.tell(&folders.serve, self.log);
                let answer = Answer::Laid {
                    id: id.to_string(),
                    files: laid.files,
                    bytes: laid.bytes,
                };
                self.send(conn, &answer);
            }
            Err(failure) => {
                let answer = Answer::errored(id, Fault::Files(failure.word), failure.detail);
                self.send(conn, &answer);
            }
        }
    }

    /// **The save** (section 5). **No program runs while it reads the folder**:
    /// this is the one thread that starts one, and [`Server::contain`] has seen
    /// `request/` empty, or ended shell-con, before [`Server::run`] returns. A
    /// client that goes away meanwhile is met at the send, and a `SIGTERM`
    /// by the loop after it.
    fn save(&mut self, conn: OwnedFd, id: &str, timeout_ms: u64) {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let folders = &self.standing.folders;
        let answer = match self.files.save(&folders.work, deadline, self.log) {
            Ok(saved) => {
                self.files.tell(&folders.serve, self.log);
                Answer::Saved {
                    id: id.to_string(),
                    list: saved.list,
                    files: saved.files,
                    bytes: saved.bytes,
                    skipped: saved.skipped,
                }
            }
            Err(failure) => Answer::errored(id, Fault::Files(failure.word), failure.detail),
        };
        self.send(conn, &answer);
    }

    /// **R2 to R4 for one program's request.**
    fn run(
        &mut self,
        conn: OwnedFd,
        program: &Program,
        id: &str,
        code: &str,
        timeout_ms: u64,
        rest: Vec<u8>,
    ) -> Next {
        let capture_bound = self.standing.vector.answer_bytes;
        // The kills for memory before the program, which the count after it
        // is read against. With no count nothing runs: a kill would go unsaid.
        let Some(kills) = self.standing.cgroup.oom_kills() else {
            let detail = "request/memory.events does not read".to_string();
            self.send(conn, &Answer::errored(id, Fault::CgroupFailed, detail));
            return Next::Serve;
        };
        let mut running = match crate::run::spawn(self.standing, program, code) {
            Ok(running) => running,
            Err((fault, detail)) => {
                if self
                    .contain(None, &mut Head::default(), &mut Tail::default())
                    .is_none()
                {
                    return Next::Exit(self.end(1, "containment"));
                }
                self.send(conn, &Answer::errored(id, fault, detail));
                return Next::Serve;
            }
        };
        let clock = running.started + Duration::from_millis(timeout_ms);
        let (mut stdout, mut stderr) = (Head::default(), Tail::default());
        let (mut stdout_open, mut stderr_open) = (true, true);
        let mut cancel = CancelLine {
            buffer: Vec::new(),
            done: false,
        };
        let mut stopping = false;
        let mut pending = Some(rest);
        let mut chunk = vec![0u8; CHUNK];
        let end = loop {
            if let Some(rest) = pending.take()
                && let Some(by) = cancel.feed(&rest, id)
            {
                break End::Cancel(by);
            }
            if let Ok(Some(status)) = running.child.try_wait() {
                break End::Leader(status, Instant::now());
            }
            let now = Instant::now();
            if now >= clock {
                break End::Clock;
            }
            let left = (clock - now).min(SLICE);
            let mut fds = vec![
                PollFd::new(self.signals.as_fd(), PollFlags::POLLIN),
                PollFd::new(self.standing.listener.as_fd(), PollFlags::POLLIN),
                PollFd::new(conn.as_fd(), PollFlags::POLLIN),
            ];
            let first_pipe = fds.len();
            if stdout_open {
                fds.push(PollFd::new(running.stdout.as_fd(), PollFlags::POLLIN));
            }
            if stderr_open {
                fds.push(PollFd::new(running.stderr.as_fd(), PollFlags::POLLIN));
            }
            if poll(&mut fds, timeout(left)).is_err() {
                continue;
            }
            let ready: Vec<bool> = fds.iter().map(readable).collect();
            drop(fds);
            if ready[0] && self.term() {
                stopping = true;
                break End::Unload;
            }
            if ready[1] {
                self.turn_away();
            }
            let mut at = first_pipe;
            if stdout_open {
                if ready[at] {
                    stdout_open =
                        drain_some(&running.stdout, &mut stdout, capture_bound, &mut chunk);
                }
                at += 1;
            }
            if stderr_open && ready[at] {
                stderr_open = drain_some(&running.stderr, &mut stderr, capture_bound, &mut chunk);
            }
            if ready[2] {
                match read_some(&conn, &mut chunk) {
                    Ok(Some(0)) | Err(_) => break End::Gone,
                    Ok(Some(n)) => pending = Some(chunk[..n].to_vec()),
                    Ok(None) => {}
                }
            }
        };
        let Some(emptied) = self.contain(Some(&mut running), &mut stdout, &mut stderr) else {
            return Next::Exit(self.end(1, "containment"));
        };
        let wall = |at: Instant| at.saturating_duration_since(running.started).as_millis() as u64;
        let killed = |by: By, stdout: Head, stderr: Tail| Answer::Killed {
            id: id.to_string(),
            by,
            stdout,
            stderr,
            wall_ms: wall(emptied),
        };
        // **A word shell-con acted on stands.** The count is read once
        // `request/` is empty, and `memory` stands over the leader's own exit
        // or signal alone: a kill the clock, a cancel or the unload came
        // before is theirs.
        let answer = match end {
            End::Leader(status, at) => {
                use std::os::unix::process::ExitStatusExt;
                let ended = match (status.code(), status.signal()) {
                    (Some(code), _) => Ended::Exit(code),
                    (None, Some(signal)) => Ended::Signal(signal),
                    (None, None) => Ended::Exit(-1),
                };
                let Some(now) = self.standing.cgroup.oom_kills() else {
                    log_line(
                        self.log,
                        "weaver-shell-con: request/memory.events did not read",
                    );
                    return Next::Exit(self.end(1, "containment"));
                };
                if now > kills {
                    Some(killed(By::Memory, stdout, stderr))
                } else {
                    Some(Answer::Ran {
                        id: id.to_string(),
                        ended,
                        stdout,
                        stderr,
                        wall_ms: wall(at),
                    })
                }
            }
            End::Clock => Some(killed(By::Clock, stdout, stderr)),
            End::Cancel(by) => Some(killed(by, stdout, stderr)),
            End::Unload => Some(killed(By::Unload, stdout, stderr)),
            End::Gone => None,
        };
        // **The folder is read again where there is an answer to carry what
        // changed.** With none, the changes stand for the next call's list.
        if let Some(answer) = answer {
            let standing = self.standing;
            let changes =
                self.files
                    .compare(&standing.folders.work, compare_time(&answer), &mut || {
                        turn_away(standing)
                    });
            self.send_ran(conn, id, &answer, &changes);
        }
        if stopping {
            return Next::Exit(self.end(0, "stopping"));
        }
        Next::Serve
    }

    /// **R3, at every end** (contract section 3): `request/` killed, its
    /// `populated 0` awaited, the leader reaped, both pipes read to their end,
    /// and `/tmp` and `/dev/shm` emptied, all within 15 seconds of the kill's
    /// write. Answers when the cgroup read empty, or `None` where any of it
    /// failed or passed the bound: shell-con then exits 1 with the request
    /// unanswered (I2, I7).
    fn contain(
        &mut self,
        running: Option<&mut crate::run::Running>,
        stdout: &mut Head,
        stderr: &mut Tail,
    ) -> Option<Instant> {
        let deadline = Instant::now() + CONTAIN;
        let cgroup = &self.standing.cgroup;
        if let Err(errno) = cgroup.kill() {
            log_line(
                self.log,
                &format!("weaver-shell-con: the kill of request/ failed: {errno}"),
            );
            return None;
        }
        let emptied = loop {
            if cgroup.populated() == Some(false) {
                break Instant::now();
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                log_line(
                    self.log,
                    "weaver-shell-con: request/ was not empty within 15 seconds",
                );
                return None;
            }
            let mut fds = [
                PollFd::new(cgroup.events(), PollFlags::POLLPRI),
                PollFd::new(self.standing.listener.as_fd(), PollFlags::POLLIN),
            ];
            let _ = poll(&mut fds, timeout(left.min(SLICE)));
            if readable(&fds[1]) {
                self.turn_away();
            }
        };
        if let Some(running) = running {
            let _ = running.child.wait();
            let bound = self.standing.vector.answer_bytes;
            let mut buffer = vec![0u8; CHUNK];
            let pipes: [(&OwnedFd, &mut dyn Capture); 2] =
                [(&running.stdout, stdout), (&running.stderr, stderr)];
            for (pipe, capture) in pipes {
                while drain_some(pipe, capture, bound, &mut buffer) {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        log_line(
                            self.log,
                            "weaver-shell-con: a pipe did not end within 15 seconds",
                        );
                        return None;
                    }
                    let _ = poll(
                        &mut [PollFd::new(pipe.as_fd(), PollFlags::POLLIN)],
                        timeout(left),
                    );
                }
            }
        }
        for folder in [&self.standing.folders.tmp, &self.standing.folders.shm] {
            if let Err(why) = crate::empty::empty(folder, deadline) {
                log_line(self.log, &format!("weaver-shell-con: {why}"));
                return None;
            }
        }
        Some(emptied)
    }
}

/// The signals the loop's `signalfd` holds: `SIGTERM`.
pub fn signals() -> SigSet {
    let mut mask = SigSet::empty();
    mask.add(Signal::SIGTERM);
    mask
}

/// **The loop, R0**, after `ready`, `SIGTERM` already blocked. Answers the
/// exit status.
pub fn serve(standing: Standing, files: Files, log: &mut dyn Write) -> u8 {
    let signals = SignalFd::with_flags(&signals(), SfdFlags::SFD_NONBLOCK | SfdFlags::SFD_CLOEXEC);
    let signals = match signals {
        Ok(signals) => signals,
        Err(errno) => {
            log_line(log, &format!("weaver-shell-con: end signalfd: {errno}"));
            return 1;
        }
    };
    let mut server = Server {
        standing: &standing,
        signals,
        files,
        log,
    };
    loop {
        let mut fds = [
            PollFd::new(server.standing.listener.as_fd(), PollFlags::POLLIN),
            PollFd::new(server.signals.as_fd(), PollFlags::POLLIN),
        ];
        match poll(&mut fds, PollTimeout::NONE) {
            Ok(_) => {}
            Err(Errno::EINTR) => continue,
            Err(errno) => {
                let reason = format!("poll: {errno}");
                return server.end(1, &reason);
            }
        }
        let (listener_ready, signal_ready) = (readable(&fds[0]), readable(&fds[1]));
        if signal_ready && server.term() {
            return server.end(0, "stopping");
        }
        if listener_ready && let Some(conn) = admit(server.standing) {
            match server.connection(conn) {
                Next::Serve => {}
                Next::Exit(code) => return code,
            }
        }
    }
}

#[cfg(test)]
mod tests;
