//! **The dial to shell-con**, per `weaver-gate-Spec` section 8.2 and
//! `weaver-gate-shell-con-contract`: this crate holds shell-con's two tools,
//! `run_python` and `write_file`, and executes neither itself. It also has the
//! agent's files laid at the raise and saved on the coordinator loop's word.
//! Each of the three dials shell-con once, judges it by `SO_PEERCRED` before a
//! byte crosses, writes one request line and reads one answer line. A call
//! may send one cancel line between them, and its answer crosses as the
//! exchange's content, as sent. shell-con is told the number an answer must
//! fit and fits it, so one past its room is out of shape ([`fit`]). A call
//! that ran has one `files` line before its answer, which is handed on unread
//! and held to its own bound. Where
//! shell-con is lost, nothing is answered until shell-con's whole cgroup reads
//! empty, and the gate then ends: the files it held are gone.

use std::os::fd::{AsFd, AsRawFd};
use std::os::unix::net::UnixStream;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use serde_json::value::RawValue;
use weaver_types::{
    ExchangeId, FILES_BOUND_MS, FILES_LINE_BOUND, FilesOutcome, FilesWord, KillCause,
    RUN_PYTHON_TOOL, SHELL_CON_TOOLS, ShellConGrant, ToolExecution, ToolOutcome, WRITE_FILE_TOOL,
    echoed,
};

use super::cgroup::{self, Tools};
use super::fit::{self, Fitted, Rooms};
use super::{ContainmentSupervisor, ExecutionAnswer, ShellEnd, Supervision, Unanswered};

/// **How long past the clock the gate waits for a call's answer**, or past
/// the cancel where one was sent first (contract section 5): shell-con's own
/// ending takes at most 25 of these 29 seconds, 15 to kill and empty and 10
/// to compare the folder.
pub const ANSWER_WAIT: Duration = Duration::from_secs(29);

/// **The same for a save and a lay**, which compare nothing.
pub const FILES_ANSWER_WAIT: Duration = Duration::from_secs(20);

/// **The bound on the loss's kill**: shell-con's cgroup reads `populated 0`
/// within 10 seconds of the gate's write of its `cgroup.kill` (contract
/// section 7), so the call completes by the clock plus [`CALL_BOUND`].
pub const LOSS_BOUND: Duration = Duration::from_secs(10);

/// **Past the clock, when a call's answer is sent at the latest**: the wait,
/// the loss's kill, and a second in which the loss itself is answered
/// (contract section 5).
pub const CALL_BOUND: Duration = Duration::from_secs(40);

/// The room of the `files` line's object as the message renders it, its two
/// quotes taken from the bound. It is within every message.
const FILES_ROOM: usize = FILES_LINE_BOUND as usize - 2;
const _: () = assert!(FILES_ROOM <= fit::ROOM);

/// The words a lay may be refused with. A save's are [`FilesWord`]'s.
const LAY_WORDS: [&str; 6] = [
    "store_full",
    "store_failed",
    "list_missing",
    "list_damaged",
    "folder_full",
    "time_out",
];

/// **The gate's last line on standard error where shell-con is lost**, which
/// the worker reads as the gate's last word: it tells this death from any
/// other.
pub const LOST_LINE: &str = r#"{"fault":"shell_con_lost"}"#;

/// The answer line's room beyond the grant's `answer_bytes` (contract
/// section 4): the envelope's members.
const ANSWER_ENVELOPE: u64 = 1_024;

/// How long one wait on shell-con's connection lasts before the channel is
/// read for a cancel or an interrupt.
const SLICE: Duration = Duration::from_millis(10);

/// shell-con this load holds, from the raise that granted it.
struct Granted {
    grant: ShellConGrant,
    cgroup: &'static Tools,
}

static GRANTED: OnceLock<Granted> = OnceLock::new();

/// **Whether `name` is one of shell-con's two tools**, read from the floor.
pub fn is_shell_con_tool(name: &str) -> bool {
    SHELL_CON_TOOLS.contains(&name)
}

/// Why the raise refuses shell-con's grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantFault {
    /// The raise carries the grant and entry found nothing at descriptor 5:
    /// a lost shell-con's request could not be contained. `BoundaryUnverified`.
    NoHandle,
    /// The grant's `tools` is not one or two of shell-con's tools, each once.
    /// `ConfigInvalid` naming `tool-set`, the field admin authors it from.
    ToolsOutOfShape,
}

/// The grant judged at the raise, held until the bind succeeds.
#[derive(Debug)]
pub struct Prepared {
    grant: ShellConGrant,
    cgroup: &'static Tools,
}

/// **The raise judges shell-con's grant before the bind** (section 8.2):
/// its tools in shape, and the handle at descriptor 5 adopted at entry.
pub fn prepare(grant: ShellConGrant) -> Result<Prepared, GrantFault> {
    if !grant.tools_in_shape() {
        return Err(GrantFault::ToolsOutOfShape);
    }
    let cgroup = cgroup::shell_con_adopted().ok_or(GrantFault::NoHandle)?;
    Ok(Prepared { grant, cgroup })
}

/// **Holds shell-con's grant for the gate's life**, once the bind stands. A
/// second cannot arrive: the raise is answered once per process.
pub fn install(prepared: Prepared) {
    let _ = GRANTED.set(Granted {
        grant: prepared.grant,
        cgroup: prepared.cgroup,
    });
}

/// **shell-con's tools this gate holds**, in the floor's order: those the
/// grant names, and none where no shell-con is granted.
pub(super) fn granted() -> Vec<&'static str> {
    GRANTED.get().map_or_else(Vec::new, |held| {
        SHELL_CON_TOOLS
            .into_iter()
            .filter(|tool| held.grant.grants(tool))
            .collect()
    })
}

/// **One call of one of shell-con's tools**, answered with one of the
/// exchange's four contents, or unanswered where a loss cannot be contained.
pub(super) fn execute(
    execution: &ToolExecution,
    channel: &crate::channel::Channel,
    exchange: &ExchangeId,
    answered_tools: &std::collections::BTreeSet<u64>,
) -> Result<ExecutionAnswer, Unanswered> {
    let Some(granted) = GRANTED.get() else {
        return Ok(refused(format!(
            "no shell-con is granted to this agent - its declaration elects neither {RUN_PYTHON_TOOL} \
             nor {WRITE_FILE_TOOL}, so {} is not held",
            execution.name.0
        )));
    };
    Dial::of(&granted.grant, granted.cgroup).call(
        execution,
        Supervision::with_answered(channel, exchange, Some(answered_tools)),
        exchange,
    )
}

/// What a save of the agent's files came to, and whether it lost shell-con,
/// which ends the gate once the answer is sent.
#[derive(Debug)]
pub struct Saved {
    pub outcome: FilesOutcome,
    pub ends_gate: bool,
}

/// Why the files were not laid, which refuses the raise, and whether
/// shell-con is lost with it.
#[derive(Debug)]
pub struct LayRefused {
    pub word: String,
    pub detail: String,
    pub ends_gate: bool,
}

/// **The save of the agent's files** (section 8.2): one `save` to shell-con
/// and its one answer. `None` where no shell-con is granted.
pub fn save(
    channel: &crate::channel::Channel,
    exchange: &ExchangeId,
) -> Option<Result<Saved, Unanswered>> {
    let granted = GRANTED.get()?;
    Some(Dial::of(&granted.grant, granted.cgroup).save(channel, exchange))
}

/// **The lay of the agent's files**, before the gate binds its socket: the
/// list named, or an empty folder where none is.
pub fn lay(
    prepared: &Prepared,
    files: Option<&str>,
    channel: &crate::channel::Channel,
    exchange: &ExchangeId,
) -> Result<Result<(), LayRefused>, Unanswered> {
    Dial::of(&prepared.grant, prepared.cgroup).lay(files, channel, exchange)
}

/// What a wait on shell-con hears from the channel meanwhile: a cause that
/// ends a call, or the channel's own end.
type Heed<'a> = dyn FnMut(Duration) -> Result<Option<KillCause>, crate::channel::ChannelFault> + 'a;

/// **The wait of a save and of a lay reads the channel for its closing
/// alone**: neither is cancelled, and whatever else is queued stays for the
/// serve loop.
fn closing(
    channel: &crate::channel::Channel,
    slice: Duration,
) -> Result<Option<KillCause>, crate::channel::ChannelFault> {
    use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
    let mut fds = [PollFd::new(channel.as_fd(), PollFlags::empty())];
    let timeout = PollTimeout::try_from(slice).expect("the slice fits poll");
    let _ = poll(&mut fds, timeout);
    let gone = PollFlags::POLLHUP | PollFlags::POLLERR | PollFlags::POLLNVAL;
    if fds[0]
        .revents()
        .is_some_and(|events| events.intersects(gone))
    {
        return Err(crate::channel::ChannelFault::Closed);
    }
    Ok(None)
}

/// One line read from shell-con: the `files` line of a call that ran, as the
/// object's own text, or an answer.
pub(super) enum Read<T> {
    Files(String),
    Answer(T),
}

/// How a line is read, given the word of the cancel line sent.
type ReadLine<'a, T> = dyn Fn(&[u8], Option<&'static str>) -> Result<Read<T>, String> + 'a;

/// How a save's or a lay's answer line is read.
type ReadFiles<'a, T> = dyn Fn(&[u8]) -> Result<FilesEnd<T>, String> + 'a;

/// How a save's or a lay's exchange ended.
enum FilesEnd<T> {
    Done(T),
    /// shell-con's `errored`, a word the request may meet.
    Errored {
        word: String,
        detail: String,
    },
    /// shell-con is lost, contained.
    Lost(String),
}

/// One dial's facts: the grant, shell-con's cgroup, and the waits, which the
/// suite shortens.
pub(super) struct Dial<'a> {
    pub(super) grant: &'a ShellConGrant,
    pub(super) cgroup: &'a Tools,
    pub(super) answer_wait: Duration,
    /// [`Dial::answer_wait`] of a save and a lay.
    pub(super) files_wait: Duration,
    pub(super) loss_bound: Duration,
    /// The time a save or a lay has, as the clock is a call's.
    pub(super) files_bound: Duration,
}

/// How a call's exchange with shell-con ended without an answer to carry.
enum Ended {
    /// shell-con is lost, for the reason given (contract section 7).
    Lost(String),
    /// The channel to the coordinator loop failed while the call was held.
    Channel(crate::channel::ChannelFault),
}

/// Why the connect did not stand.
enum Unconnected {
    /// No shell-con accepted, nothing sent: a loss.
    Unreachable(String),
    /// The peer is not shell-con's uid, nothing sent.
    Untrusted,
    /// A cancel or an interrupt was heard first.
    Ended(KillCause),
    /// The channel to the coordinator loop failed.
    Channel(crate::channel::ChannelFault),
}

impl<'a> Dial<'a> {
    fn of(grant: &'a ShellConGrant, cgroup: &'a Tools) -> Self {
        Self {
            grant,
            cgroup,
            answer_wait: ANSWER_WAIT,
            files_wait: FILES_ANSWER_WAIT,
            loss_bound: LOSS_BOUND,
            files_bound: Duration::from_millis(FILES_BOUND_MS),
        }
    }

    pub(super) fn call(
        &self,
        execution: &ToolExecution,
        supervision: Supervision<'_>,
        exchange: &ExchangeId,
    ) -> Result<ExecutionAnswer, Unanswered> {
        let tool = execution.name.0.as_str();
        // **The gate's own refusals, before any dial**, in plain prose as the
        // shell's are, with nothing sent.
        if !self.grant.grants(tool) {
            return Ok(refused(format!(
                "{tool} is not elected for this agent - its declaration's tool-set leaves it out"
            )));
        }
        let ceiling = weaver_types::SHELL_CON_MAX_CLOCK_MS;
        if execution.clock_ms == 0 || execution.clock_ms > ceiling {
            return Ok(refused(format!(
                "the caller's clock of {}ms is outside shell-con's range of 1 to {ceiling}ms",
                execution.clock_ms
            )));
        }
        // **The call's `id` is its exchange's ordinal**, 16 lowercase hex
        // characters: unique within the load, and shell-con restarts with it.
        let id = format!("{:016x}", exchange.ordinal);
        let request = request_line(tool, &id, &execution.arguments, execution.clock_ms);
        let clock_end = Instant::now() + Duration::from_millis(execution.clock_ms);
        // **The call's deadline is the clock plus [`CALL_BOUND`]** (contract
        // section 5), the delivery bound its answer is sent within.
        let deadline = clock_end + CALL_BOUND;
        let answered = |outcome| {
            Ok(ExecutionAnswer {
                files: None,
                outcome,
                containment_deadline: Some(deadline),
                ends_gate: false,
            })
        };
        let mut supervision = supervision;
        let reached = self.reach(clock_end + self.answer_wait, &mut |slice| {
            supervision.wait(slice)
        });
        let stream = match reached {
            Ok(stream) => stream,
            Err(Unconnected::Unreachable(why)) => {
                return self.contain_loss(&id, &why, supervision, deadline);
            }
            Err(Unconnected::Untrusted) => {
                return answered(gate_errored(
                    &id,
                    "shell_con_untrusted",
                    "the peer at shell-con's socket is not shell-con's uid, and nothing was sent",
                ));
            }
            Err(Unconnected::Channel(fault)) => return Err(Unanswered::Channel(fault)),
            // **A cause heard before the connect ends the call**, nothing
            // sent and nothing run: `Killed` by the coordinator loop's own cause with
            // no partial, read through the same drain as any answer.
            Err(Unconnected::Ended(by)) => {
                let outcome = ToolOutcome::Killed { partial: None, by };
                return settled(outcome, supervision, Some(by), deadline);
            }
        };
        let mut cause = None;
        let ending = self.exchange_lines(
            &stream,
            &request,
            &id,
            clock_end,
            self.answer_wait,
            true,
            &mut |slice| supervision.wait(slice),
            &mut cause,
            &|line, sent| of_a_call(line, &id, sent, Rooms::of(self.grant.answer_bytes)),
        );
        drop(stream);
        // **A call that ran owes the `files` line, and no other answer has
        // one** (contract section 3).
        let ending = ending.and_then(|(files, outcome)| {
            let ran = matches!(
                outcome,
                ToolOutcome::Result { .. } | ToolOutcome::Killed { .. }
            );
            match (ran, files.is_some()) {
                (true, false) => Err(Ended::Lost(out_of_shape("no files line came before it"))),
                (false, true) => Err(Ended::Lost(out_of_shape(
                    "a files line came before an answer of a call that did not run",
                ))),
                _ => Ok((files, outcome)),
            }
        });
        let (files, outcome) = match ending {
            Ok(read) => {
                #[cfg(test)]
                tests::answer_read();
                read
            }
            Err(Ended::Channel(fault)) => return Err(Unanswered::Channel(fault)),
            Err(Ended::Lost(why)) => return self.contain_loss(&id, &why, supervision, deadline),
        };
        // **Controls already readable are read before the answer is chosen**,
        // as the shell's are, within the call's one deadline: an unload heard
        // after an unload's cancel line may still name flow_failure.
        settled(outcome, supervision, cause, deadline)
            .map(|answer| ExecutionAnswer { files, ..answer })
    }

    /// The save (section 8.2): its answer, or the loss.
    pub(super) fn save(
        &self,
        channel: &crate::channel::Channel,
        exchange: &ExchangeId,
    ) -> Result<Saved, Unanswered> {
        let id = format!("{:016x}", exchange.ordinal);
        let request = save_line(&id);
        let end = self.files_exchange(channel, &request, &|line| saved(line, &id))?;
        let failed = |word, detail| FilesOutcome::Failed { word, detail };
        Ok(match end {
            FilesEnd::Done(outcome) => Saved {
                outcome,
                ends_gate: false,
            },
            FilesEnd::Errored { word, detail } => Saved {
                // [`saved`] passes these three words alone.
                outcome: failed(save_word(&word).expect("a save's word"), detail),
                ends_gate: false,
            },
            FilesEnd::Lost(why) => Saved {
                outcome: failed(FilesWord::ShellConLost, why),
                ends_gate: true,
            },
        })
    }

    /// The lay (section 8.2): done, or the raise's refusal.
    pub(super) fn lay(
        &self,
        files: Option<&str>,
        channel: &crate::channel::Channel,
        exchange: &ExchangeId,
    ) -> Result<Result<(), LayRefused>, Unanswered> {
        let id = format!("{:016x}", exchange.ordinal);
        let request = lay_line(&id, files);
        let end = self.files_exchange(channel, &request, &|line| laid(line, &id))?;
        Ok(match end {
            FilesEnd::Done(()) => Ok(()),
            FilesEnd::Errored { word, detail } => Err(LayRefused {
                word,
                detail,
                ends_gate: false,
            }),
            FilesEnd::Lost(why) => Err(LayRefused {
                word: "shell_con_lost".to_string(),
                detail: why,
                ends_gate: true,
            }),
        })
    }

    /// **One exchange of a save or a lay**: the dial, the peer's judgment, the
    /// line out and the line in, and the loss, as a call has them. A peer that
    /// is not shell-con's uid is a loss here, shell-con not being at its
    /// socket to hold the files.
    fn files_exchange<T>(
        &self,
        channel: &crate::channel::Channel,
        request: &[u8],
        read: &ReadFiles<'_, T>,
    ) -> Result<FilesEnd<T>, Unanswered> {
        let end = Instant::now() + self.files_bound;
        let mut heed = |slice| closing(channel, slice);
        let ending = match self.reach(end + self.files_wait, &mut heed) {
            Ok(stream) => self
                .exchange_lines(
                    &stream,
                    request,
                    "",
                    end,
                    self.files_wait,
                    false,
                    &mut heed,
                    &mut None,
                    &|line, _| read(line).map(Read::Answer),
                )
                .map(|(_, end)| end),
            Err(Unconnected::Unreachable(why)) => Err(Ended::Lost(why)),
            Err(Unconnected::Untrusted) => Err(Ended::Lost(
                "the peer at shell-con's socket is not shell-con's uid, and nothing was sent"
                    .to_string(),
            )),
            Err(Unconnected::Channel(fault)) => Err(Ended::Channel(fault)),
            Err(Unconnected::Ended(_)) => unreachable!("nothing ends a save or a lay"),
        };
        match ending {
            Ok(end) => Ok(end),
            Err(Ended::Channel(fault)) => Err(Unanswered::Channel(fault)),
            Err(Ended::Lost(why)) => {
                if self.kill_lost(&why, std::thread::sleep) {
                    Ok(FilesEnd::Lost(why))
                } else {
                    Err(Unanswered::ShellConUncontained)
                }
            }
        }
    }

    /// The connect and the peer's judgment, **before a byte crosses**
    /// (contract section 1): the uid captured at shell-con's `listen`, against
    /// the grant's.
    fn reach(&self, until: Instant, heed: &mut Heed<'_>) -> Result<UnixStream, Unconnected> {
        let stream = self.connect(until, heed)?;
        let peer =
            nix::sys::socket::getsockopt(&stream, nix::sys::socket::sockopt::PeerCredentials);
        if !peer.is_ok_and(|credentials| credentials.uid() == self.grant.uid) {
            return Err(Unconnected::Untrusted);
        }
        Ok(stream)
    }

    /// **The connect, bounded** (section 8.2): non-blocking, retried while
    /// shell-con's backlog is full, until the clock plus the answer's wait, so a
    /// shell-con that never accepts is unreachable rather than a hung call.
    /// **Each retry waits on the channel**, so a cancel or an interrupt heard
    /// meanwhile ends the call at once rather than after the wait.
    fn connect(&self, until: Instant, heed: &mut Heed<'_>) -> Result<UnixStream, Unconnected> {
        use nix::errno::Errno;
        use nix::sys::socket::{AddressFamily, SockFlag, SockType, UnixAddr, connect, socket};
        let fd = socket(
            AddressFamily::Unix,
            SockType::Stream,
            SockFlag::SOCK_CLOEXEC | SockFlag::SOCK_NONBLOCK,
            None,
        )
        .map_err(|errno| {
            Unconnected::Unreachable(format!("no socket could be made for the dial: {errno}"))
        })?;
        let address = UnixAddr::new(&self.grant.socket).map_err(|errno| {
            Unconnected::Unreachable(format!(
                "shell-con's socket path is not an address: {errno}"
            ))
        })?;
        loop {
            match connect(fd.as_raw_fd(), &address) {
                Ok(()) => return Ok(UnixStream::from(fd)),
                Err(Errno::EAGAIN | Errno::EINTR) if Instant::now() < until => {
                    let slice = until.saturating_duration_since(Instant::now()).min(SLICE);
                    match heed(slice) {
                        Ok(Some(by)) => return Err(Unconnected::Ended(by)),
                        Ok(None) => {}
                        Err(fault) => return Err(Unconnected::Channel(fault)),
                    }
                }
                Err(Errno::EAGAIN) => {
                    return Err(Unconnected::Unreachable(format!(
                        "shell-con's socket accepted no connection within {} seconds past the clock",
                        self.answer_wait.as_secs_f64()
                    )));
                }
                Err(errno) => {
                    return Err(Unconnected::Unreachable(format!(
                        "no shell-con answered at its socket: {errno}"
                    )));
                }
            }
        }
    }

    /// The request out, at most one cancel out, and one answer in, read
    /// against the answer bound and the wait. Where `files_may`, one `files`
    /// line may come before the answer, held to its own bound.
    #[allow(clippy::too_many_arguments)]
    fn exchange_lines<T>(
        &self,
        stream: &UnixStream,
        request: &[u8],
        id: &str,
        clock_end: Instant,
        answer_wait: Duration,
        files_may: bool,
        heed: &mut Heed<'_>,
        cause: &mut Option<KillCause>,
        read: &ReadLine<'_, T>,
    ) -> Result<(Option<String>, T), Ended> {
        use nix::errno::Errno;
        use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
        use nix::sys::socket::{MsgFlags, recv, send};
        // **`send` and `recv` with `MSG_DONTWAIT`**, section 1's calls: the
        // connection's mode is never set, and `MSG_NOSIGNAL` keeps a shell-con
        // that shut its side from raising `SIGPIPE`.
        let fd = stream.as_fd();
        let bound = answer_bound(self.grant.answer_bytes);
        // A line that may be the `files` line is read to the greater bound,
        // and judged by its own once it is whole.
        let files_bound = FILES_LINE_BOUND + ANSWER_ENVELOPE;
        let mut files: Option<String> = None;
        let past_bound = || {
            Ended::Lost(format!(
                "shell-con's answer passed the answer bound of {bound} bytes"
            ))
        };
        let mut wait_until = clock_end + answer_wait;
        let mut out: Vec<u8> = request.to_vec();
        let mut written = 0usize;
        let mut write_open = true;
        let mut line: Vec<u8> = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        // The word of the cancel line sent, which a `killed` by `cancel` or
        // `unload` must match (section 8.2).
        let mut sent: Option<&'static str> = None;
        loop {
            let mut read_some = false;
            if write_open && written < out.len() {
                match send(
                    fd.as_raw_fd(),
                    &out[written..],
                    MsgFlags::MSG_DONTWAIT | MsgFlags::MSG_NOSIGNAL,
                ) {
                    Ok(n) => written += n,
                    Err(Errno::EAGAIN | Errno::EINTR) => {}
                    // shell-con shut its side: a refusal may already be on its way.
                    Err(_) => write_open = false,
                }
            }
            match recv(fd.as_raw_fd(), &mut chunk, MsgFlags::MSG_DONTWAIT) {
                Ok(0) => {
                    return Err(Ended::Lost(
                        "shell-con closed the connection before its answer".to_string(),
                    ));
                }
                Ok(n) => {
                    // **Only the new bytes are searched**, so the read stays
                    // linear toward the bound.
                    let mut from = line.len();
                    line.extend_from_slice(&chunk[..n]);
                    loop {
                        let limit = if files_may && files.is_none() {
                            bound.max(files_bound)
                        } else {
                            bound
                        };
                        let Some(offset) = line[from..].iter().position(|byte| *byte == b'\n')
                        else {
                            if line.len() as u64 > limit {
                                return Err(past_bound());
                            }
                            break;
                        };
                        let at = from + offset;
                        if at as u64 > limit {
                            return Err(past_bound());
                        }
                        match read(&line[..at], sent).map_err(Ended::Lost)? {
                            Read::Answer(_) if at as u64 > bound => return Err(past_bound()),
                            Read::Answer(answer) => return Ok((files, answer)),
                            Read::Files(_) if !files_may || files.is_some() => {
                                return Err(Ended::Lost(out_of_shape("a second files line")));
                            }
                            Read::Files(object) => files = Some(object),
                        }
                        line.drain(..=at);
                        from = 0;
                    }
                    read_some = true;
                }
                Err(Errno::EAGAIN | Errno::EINTR) => {}
                Err(error) => {
                    return Err(Ended::Lost(format!(
                        "the read of the answer failed: {error}"
                    )));
                }
            }
            let now = Instant::now();
            if now >= wait_until {
                return Err(Ended::Lost(format!(
                    "shell-con sent no answer within {} seconds past the clock or the cancel",
                    answer_wait.as_secs_f64()
                )));
            }
            // **The wait and the channel are read on every pass**, a pass that
            // read bytes skipping only the poll, so a shell-con that streams
            // cannot hold the clock or a cancel off.
            if !read_some {
                let mut interest = PollFlags::POLLIN;
                if write_open && written < out.len() {
                    interest |= PollFlags::POLLOUT;
                }
                let mut fds = [PollFd::new(fd, interest)];
                let slice = wait_until.saturating_duration_since(now).min(SLICE);
                let timeout = PollTimeout::try_from(slice).expect("the slice fits poll");
                let _ = poll(&mut fds, timeout);
            }
            match heed(Duration::ZERO) {
                Ok(Some(by)) => {
                    if cause.is_none() {
                        *cause = Some(by);
                        // **One cancel line, for any call** (contract section
                        // 5): `cancel`, or `unload` for the unload's interrupt
                        // and a flow failure alike. shell-con drops the one
                        // for a call that starts no program.
                        sent = Some(cancel_word(by));
                        out.extend_from_slice(&cancel_line(id, by));
                        wait_until = wait_until.min(Instant::now() + answer_wait);
                    } else if by == KillCause::FlowFailure && *cause == Some(KillCause::Unload) {
                        *cause = Some(by);
                    }
                }
                Ok(None) => {}
                Err(fault) => return Err(Ended::Channel(fault)),
            }
        }
    }

    /// **The loss** (contract section 7): shell-con's whole cgroup killed and
    /// read empty within the bound, and one line to the worker's log. `false`
    /// where it cannot be contained: nothing is then answered.
    fn kill_lost(&self, why: &str, progress: impl FnMut(Duration)) -> bool {
        let bound = Instant::now() + self.loss_bound;
        let contained =
            self.cgroup.kill().is_ok() && self.cgroup.wait_empty_until_with(bound, progress);
        let lost = if contained {
            "lost"
        } else {
            "lost_uncontained"
        };
        eprintln!("{}", serde_json::json!({"shell_con": lost, "detail": why}));
        contained
    }

    /// The loss met by a call: `shell_con_lost` once contained, the controls
    /// heard through the wait, and the gate ends after the answer.
    fn contain_loss(
        &self,
        id: &str,
        why: &str,
        supervision: Supervision<'_>,
        deadline: Instant,
    ) -> Result<ExecutionAnswer, Unanswered> {
        let mut supervisor = ContainmentSupervisor::new(supervision, Ok(None), deadline);
        if !self.kill_lost(why, |slice| supervisor.wait(slice)) {
            return Err(Unanswered::ShellConUncontained);
        }
        match supervisor.finish() {
            Ok(_) => Ok(ExecutionAnswer {
                files: None,
                outcome: gate_errored(id, "shell_con_lost", why),
                containment_deadline: Some(deadline),
                ends_gate: true,
            }),
            // Lost all the same, so the gate's last word says it.
            Err(ShellEnd::Channel(fault)) => Err(Unanswered::ShellConLost(Box::new(
                Unanswered::Channel(fault),
            ))),
            Err(ShellEnd::DeliveryBound { exchange, answer }) => Err(Unanswered::ShellConLost(
                Box::new(Unanswered::DeliveryBound { exchange, answer }),
            )),
            Err(_) => unreachable!("finish answers a channel end, a delivery bound or a cause"),
        }
    }
}

/// **The answer bound**: the grant's `answer_bytes` and 1 KiB (contract
/// section 4), one answer line as this crate reads it. An object that fits
/// its room is shorter than the number, so the rest holds its envelope.
pub(super) fn answer_bound(answer_bytes: u64) -> u64 {
    answer_bytes.saturating_add(ANSWER_ENVELOPE)
}

/// A refusal in this crate's own voice, nothing sent.
fn refused(reason: String) -> ExecutionAnswer {
    ExecutionAnswer {
        files: None,
        outcome: ToolOutcome::Refused {
            reason: fit::prose(reason),
        },
        containment_deadline: None,
        ends_gate: false,
    }
}

/// **The gate's own three words take shell-con's shape** (section 8.2):
/// `{"id","word","detail"}`, so the record reads every shell-con word one way.
/// They are this crate's own words, held to the least bound: a `detail` past
/// it keeps its start, on a whole character, and the bytes gone are counted
/// in `detail_dropped`, as shell-con's are. The other members are short, so
/// the object always fits; one that did not would still answer the call, `id`
/// `null` and `detail` a fixed text, and never end the gate.
fn gate_errored(id: &str, word: &'static str, detail: &str) -> ToolOutcome {
    let string = |text: &str| serde_json::Value::from(text).to_string();
    let object = |part: &str, gone: Option<usize>| {
        let count = gone.map_or_else(String::new, |gone| format!(",\"detail_dropped\":{gone}"));
        format!(
            "{{\"id\":{},\"word\":\"{word}\",\"detail\":{}{count}}}",
            string(id),
            string(part)
        )
    };
    let room = Rooms::LEAST.led;
    let fitted = Fitted::judged(object(detail, None), room).or_else(|| {
        let left = room.checked_sub(fit::rendered(&object("", Some(detail.len()))))?;
        let units = detail.chars().map(|c| (fit::cost_twice(c), c.len_utf8()));
        let kept = fit::keep(units, left).size;
        Fitted::judged(object(&detail[..kept], Some(detail.len() - kept)), room)
    });
    let detail = fitted.map_or_else(
        || {
            format!(
                "{{\"id\":null,\"word\":\"{word}\",\"detail\":\"the gate's own account of this \
                 did not fit an answer\"}}"
            )
        },
        Fitted::into_text,
    );
    ToolOutcome::Errored { detail }
}

/// The cancel line: `cancel` for the caller's cancel, `unload` for the
/// unload's interrupt and a flow failure alike.
fn cancel_word(by: KillCause) -> &'static str {
    if by == KillCause::Cancel {
        "cancel"
    } else {
        "unload"
    }
}

/// The cancel line for `by`, its word [`cancel_word`]'s.
fn cancel_line(id: &str, by: KillCause) -> Vec<u8> {
    let word = cancel_word(by);
    let mut line = serde_json::json!({"cancel": {"id": id, "by": word}})
        .to_string()
        .into_bytes();
    line.push(b'\n');
    line
}

/// **The request line** (section 8.2): the call as it came. `arguments` is
/// the model's own string, byte for byte once read back, and none of it is
/// parsed here: shell-con judges it.
pub(super) fn request_line(tool: &str, id: &str, arguments: &str, clock_ms: u64) -> Vec<u8> {
    let string = |text: &str| serde_json::Value::from(text).to_string();
    format!(
        "{{\"call\":{{\"id\":{},\"tool\":{},\"arguments\":{},\"timeout_ms\":{clock_ms}}}}}\n",
        string(id),
        string(tool),
        string(arguments)
    )
    .into_bytes()
}

/// **One JSON object's members, in order**, with the first key that repeats:
/// a map keeps the last of a repeated key, so a second `id` or `by` would
/// read past the shape check (section 8.2).
struct Members {
    members: Vec<(String, Box<RawValue>)>,
    repeated: Option<String>,
}

impl<'de> serde::Deserialize<'de> for Members {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = Members;
            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("one JSON object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Members, A::Error> {
                let mut members: Vec<(String, Box<RawValue>)> = Vec::new();
                let mut repeated = None;
                while let Some(key) = map.next_key::<String>()? {
                    let value = map.next_value::<Box<RawValue>>()?;
                    if repeated.is_none() && members.iter().any(|(seen, _)| *seen == key) {
                        repeated = Some(key.clone());
                    }
                    members.push((key, value));
                }
                Ok(Members { members, repeated })
            }
        }
        deserializer.deserialize_map(Visit)
    }
}

impl Members {
    /// The member `name`'s value, read as JSON.
    fn value(&self, name: &str) -> Option<serde_json::Value> {
        self.members
            .iter()
            .find(|(key, _)| key == name)
            .and_then(|(_, raw)| serde_json::from_str(raw.get()).ok())
    }
}

/// The `save` request (`weaver-gate-shell-con-contract` section 2).
pub(super) fn save_line(id: &str) -> Vec<u8> {
    let id = serde_json::Value::from(id);
    format!("{{\"save\":{{\"id\":{id},\"timeout_ms\":{FILES_BOUND_MS}}}}}\n").into_bytes()
}

/// The `lay` request, `list` `null` for an empty folder.
pub(super) fn lay_line(id: &str, list: Option<&str>) -> Vec<u8> {
    let id = serde_json::Value::from(id);
    let list = list.map_or(serde_json::Value::Null, serde_json::Value::from);
    format!("{{\"lay\":{{\"id\":{id},\"list\":{list},\"timeout_ms\":{FILES_BOUND_MS}}}}}\n")
        .into_bytes()
}

/// A save's word as the channel carries it. `shell_con_lost` is this crate's
/// own, never shell-con's.
fn save_word(word: &str) -> Option<FilesWord> {
    match serde_json::from_value(serde_json::Value::from(word)) {
        Ok(FilesWord::ShellConLost) | Err(_) => None,
        Ok(word) => Some(word),
    }
}

/// **A save's or a lay's answer read** as `done` or `errored`, the object
/// repeating the request's `id`. Anything else is a loss, a word the request
/// cannot meet among them.
fn files_answer<T>(
    line: &[u8],
    id: &str,
    done: &str,
    known: impl Fn(&str) -> bool,
    of: impl FnOnce(&Members) -> Option<T>,
) -> Result<FilesEnd<T>, String> {
    let (kind, fields, _) = answered(line)?;
    let text = |name: &str| match fields.value(name) {
        Some(serde_json::Value::String(text)) => Some(text),
        _ => None,
    };
    if text("id").as_deref() != Some(id) {
        return Err(out_of_shape("its id is not the request's"));
    }
    if kind == done {
        return of(&fields)
            .map(FilesEnd::Done)
            .ok_or_else(|| out_of_shape("a member is absent or out of kind"));
    }
    match (kind.as_str(), text("word"), text("detail")) {
        ("errored", Some(word), Some(detail)) if known(&word) => {
            Ok(FilesEnd::Errored { word, detail })
        }
        _ => Err(out_of_shape(
            "not the request's answer nor an error it may meet",
        )),
    }
}

/// `saved`: the list, a sha256, and its three counts.
fn saved(line: &[u8], id: &str) -> Result<FilesEnd<FilesOutcome>, String> {
    files_answer(
        line,
        id,
        "saved",
        |word| save_word(word).is_some(),
        |fields| {
            let count = |name: &str| fields.value(name)?.as_u64();
            let list = fields.value("list")?.as_str()?.to_string();
            Some(FilesOutcome::Saved {
                list: weaver_types::is_sha256_hex(&list).then_some(list)?,
                files: count("files")?,
                bytes: count("bytes")?,
                skipped: count("skipped")?,
            })
        },
    )
}

/// `laid`: its two counts, which this crate only reads for their shape.
fn laid(line: &[u8], id: &str) -> Result<FilesEnd<()>, String> {
    files_answer(
        line,
        id,
        "laid",
        |word| LAY_WORDS.contains(&word),
        |fields| {
            fields.value("files")?.as_u64()?;
            fields.value("bytes")?.as_u64()?;
            Some(())
        },
    )
}

fn out_of_shape(what: &str) -> String {
    format!("shell-con's answer is out of the contract's shape: {what}")
}

/// **One answer line's shape**: UTF-8, one member naming its kind, whose
/// value is an object, with no key repeated in either. Answers the kind, the
/// object's members and its own text.
fn answered(line: &[u8]) -> Result<(String, Members, Box<RawValue>), String> {
    let text = std::str::from_utf8(line).map_err(|_| out_of_shape("not UTF-8"))?;
    let outer: Members =
        serde_json::from_str(text).map_err(|_| out_of_shape("not one JSON object"))?;
    // A key the answer itself repeats is two members, refused here.
    let Ok([(kind, inner)]) = <[_; 1]>::try_from(outer.members) else {
        return Err(out_of_shape("not exactly one member"));
    };
    let fields: Members = serde_json::from_str(inner.get())
        .map_err(|_| out_of_shape("its member is not an object"))?;
    // The key is shell-con's own text, quoted within the echo bound: the
    // loss's reason crosses as an `Errored` and must fit its message.
    if let Some(key) = &fields.repeated {
        return Err(out_of_shape(&format!(
            "its object's key {} repeats",
            echoed(key)
        )));
    }
    Ok((kind, fields, inner))
}

/// **One line of a call's**: the `files` line, or the answer [`carried`].
fn of_a_call(
    line: &[u8],
    id: &str,
    sent: Option<&str>,
    rooms: Rooms,
) -> Result<Read<ToolOutcome>, String> {
    if answered(line).is_ok_and(|(kind, ..)| kind == "files") {
        files_line(line, id).map(Read::Files)
    } else {
        carried(line, id, sent, rooms).map(Read::Answer)
    }
}

/// **The `files` line's object, as its own text** (contract section 3): the
/// call's `id` and its bound are judged, and nothing else of it is read.
pub(super) fn files_line(line: &[u8], id: &str) -> Result<String, String> {
    let (_, fields, inner) = answered(line)?;
    if fields.value("id").as_ref().and_then(|own| own.as_str()) != Some(id) {
        return Err(out_of_shape("its files line's id is not the call's"));
    }
    Fitted::judged(inner.get(), FILES_ROOM)
        .map(Fitted::into_text)
        .ok_or_else(|| {
            out_of_shape(&format!(
                "its files line is past {FILES_LINE_BOUND} bytes as the message carries it"
            ))
        })
}

/// **shell-con's answer, carried** (section 8.2): one member naming its kind,
/// whose object repeats the call's `id` (a `refused` may carry `null`), with
/// no key repeated in either object, crossing as that object's own text where
/// it fits its room of `rooms`, from the grant's `answer_bytes`. `sent` is the
/// word of the cancel line this crate sent, if any. The line's shape is read,
/// never its content, and nothing of it is rebuilt or shortened. Anything
/// else is a loss.
pub(super) fn carried(
    line: &[u8],
    id: &str,
    sent: Option<&str>,
    rooms: Rooms,
) -> Result<ToolOutcome, String> {
    let (kind, fields, inner) = answered(line)?;
    // **A `refused` may carry `id` `null`** (contract section 3): shell-con
    // refuses a line it could not read an id from, and its `busy`,
    // `stopping`, `request_too_large` and `request_late` carry none. Each call
    // has its own connection, so a `null` is this call's.
    match (kind.as_str(), fields.value("id")) {
        (_, Some(serde_json::Value::String(own))) if own == id => {}
        ("refused", Some(serde_json::Value::Null)) => {}
        _ => return Err(out_of_shape("its id is not the call's")),
    }
    let word = || fields.value("word").is_some_and(|word| word.is_string());
    // The object as the exchange carries it, its own text. The coordinator loop sets
    // words of its own before every kind but a `result`.
    let own = |room: usize| {
        Fitted::judged(inner.get(), room)
            .map(Fitted::into_text)
            .ok_or_else(|| out_of_shape(&format!("it is past the answer's room of {room} bytes")))
    };
    match kind.as_str() {
        "result" => Ok(ToolOutcome::Result {
            content: own(rooms.result)?,
        }),
        "refused" if word() => Ok(ToolOutcome::Refused {
            reason: own(rooms.led)?,
        }),
        "errored" if word() => Ok(ToolOutcome::Errored {
            detail: own(rooms.led)?,
        }),
        "killed" => {
            // `by` is shell-con's, and a cancel's or an unload's word must be
            // the cancel line this crate sent. An `unload` stays `Unload`
            // here: [`upgrade`] alone names a flow failure, which the cancel
            // line cannot carry, whether the coordinator loop named it before the line
            // left or after. `memory` is shell-con's alone and stands whatever
            // line was sent: the program ended before shell-con acted on it.
            let by = match (fields.value("by"), sent) {
                (Some(serde_json::Value::String(by)), _) if by == "memory" => KillCause::Memory,
                (Some(serde_json::Value::String(by)), _) if by == "clock" => KillCause::Clock,
                (Some(serde_json::Value::String(by)), Some("cancel")) if by == "cancel" => {
                    KillCause::Cancel
                }
                (Some(serde_json::Value::String(by)), Some("unload")) if by == "unload" => {
                    KillCause::Unload
                }
                _ => {
                    return Err(out_of_shape(
                        "its by is not the clock, memory or the cancel line sent",
                    ));
                }
            };
            Ok(ToolOutcome::Killed {
                partial: Some(own(rooms.led)?),
                by,
            })
        }
        _ => Err(out_of_shape(
            "its kind is not result, refused, errored or killed",
        )),
    }
}

/// **The answer chosen after the controls already readable are drained**,
/// within the call's one deadline, as the shell's is: the cause the call held
/// may still become a flow failure there.
fn settled(
    outcome: ToolOutcome,
    supervision: Supervision<'_>,
    cause: Option<KillCause>,
    deadline: Instant,
) -> Result<ExecutionAnswer, Unanswered> {
    match ContainmentSupervisor::new(supervision, Ok(cause), deadline).finish() {
        Ok(by) => Ok(ExecutionAnswer {
            files: None,
            outcome: upgrade(outcome, by),
            containment_deadline: Some(deadline),
            ends_gate: false,
        }),
        Err(ShellEnd::Channel(fault)) => Err(Unanswered::Channel(fault)),
        Err(ShellEnd::DeliveryBound { exchange, answer }) => {
            Err(Unanswered::DeliveryBound { exchange, answer })
        }
        Err(_) => unreachable!("finish answers a channel end, a delivery bound or a cause"),
    }
}

/// A `killed` whose cause was an unload, upgraded where the coordinator loop named a
/// flow failure, before the cancel line left or after: the one place the
/// coordinator loop's own cause replaces shell-con's `unload`.
fn upgrade(outcome: ToolOutcome, by: Option<KillCause>) -> ToolOutcome {
    match (outcome, by) {
        (
            ToolOutcome::Killed {
                partial,
                by: KillCause::Unload,
            },
            Some(KillCause::FlowFailure),
        ) => ToolOutcome::Killed {
            partial,
            by: KillCause::FlowFailure,
        },
        (outcome, _) => outcome,
    }
}

#[cfg(test)]
mod tests;
