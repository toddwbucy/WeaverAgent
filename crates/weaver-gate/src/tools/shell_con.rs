//! **shell-con's execution**, per `weaver-gate-Spec` section 8.2 and
//! `weaver-gate-shell-con-contract`: this crate holds shell-con's two tools,
//! `run_python` and `write_file`, and executes neither itself. Each call dials
//! shell-con once, judges it by `SO_PEERCRED` before a byte crosses, writes
//! one request line, sends at most one cancel line, and reads one answer
//! line, which crosses as the exchange's content, as sent. shell-con is told
//! the number an answer must fit and fits it, so one past its room is out of
//! shape ([`fit`]). Where shell-con is lost, nothing is answered until the
//! shell-con's whole cgroup reads empty.

use std::os::fd::{AsFd, AsRawFd};
use std::os::unix::net::UnixStream;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::value::RawValue;
use weaver_types::{
    ExchangeId, KillCause, RUN_PYTHON_TOOL, SHELL_CON_TOOLS, ShellConGrant, ToolExecution,
    ToolOutcome, WRITE_FILE_TOOL, echoed,
};

use super::cgroup::{self, Tools};
use super::fit::{self, Fitted, Rooms};
use super::{ContainmentSupervisor, ExecutionAnswer, ShellEnd, Supervision, Unanswered};

/// **How long past the clock the gate waits for the answer**, or past the
/// cancel where one was sent first (contract section 5): shell-con's own
/// ending takes at most 15 of these 20 seconds.
pub const ANSWER_WAIT: Duration = Duration::from_secs(20);

/// **The bound on the loss's kill**: shell-con's cgroup reads `populated 0`
/// within 10 seconds of the gate's write of its `cgroup.kill` (contract
/// section 7), so the call completes by the clock plus the containment bound.
pub const LOSS_BOUND: Duration = Duration::from_secs(10);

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
    /// Latched at a loss: every later call of the load answers
    /// `shell_con_unreachable`, and shell-con is not dialled again.
    lost: AtomicBool,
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
        lost: AtomicBool::new(false),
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
    Dial {
        grant: &granted.grant,
        cgroup: granted.cgroup,
        lost: &granted.lost,
        answer_wait: ANSWER_WAIT,
        loss_bound: LOSS_BOUND,
    }
    .call(
        execution,
        Supervision::with_answered(channel, exchange, Some(answered_tools)),
        exchange,
    )
}

/// One dial's facts: the grant, shell-con's cgroup, the load's latch, and the
/// two waits, which the suite shortens.
pub(super) struct Dial<'a> {
    pub(super) grant: &'a ShellConGrant,
    pub(super) cgroup: &'a Tools,
    pub(super) lost: &'a AtomicBool,
    pub(super) answer_wait: Duration,
    pub(super) loss_bound: Duration,
}

/// How a call's exchange with shell-con ended without an answer to carry.
enum Ended {
    /// shell-con is lost, for the reason given (contract section 7).
    Lost(String),
    /// The channel to the harness failed while the call was held.
    Channel(crate::channel::ChannelFault),
}

/// Why the connect did not stand.
enum Unconnected {
    /// No shell-con accepted: `shell_con_unreachable`, nothing sent.
    Unreachable(String),
    /// A cancel or an interrupt was heard first.
    Ended(KillCause),
    /// The channel to the harness failed.
    Channel(crate::channel::ChannelFault),
}

impl Dial<'_> {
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
        let ceiling = weaver_types::state_flow::SHELL_CON_MAX_CLOCK_MS;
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
        // **The call's deadline is the clock plus the containment bound**
        // (contract section 5), the delivery bound its answer is sent within.
        let deadline = clock_end + cgroup::CONTAINMENT_BOUND;
        let answered = |outcome| {
            Ok(ExecutionAnswer {
                outcome,
                containment_deadline: Some(deadline),
            })
        };
        if self.lost.load(Ordering::SeqCst) {
            return answered(gate_errored(
                &id,
                "shell_con_unreachable",
                "shell-con was lost earlier in this load and is not stood again within it",
            ));
        }
        let mut supervision = supervision;
        let stream = match self.connect(clock_end + self.answer_wait, &mut supervision) {
            Ok(stream) => stream,
            Err(Unconnected::Unreachable(why)) => {
                return answered(gate_errored(&id, "shell_con_unreachable", &why));
            }
            Err(Unconnected::Channel(fault)) => return Err(Unanswered::Channel(fault)),
            // **A cause heard before the connect ends the call**, nothing
            // sent and nothing run: `Killed` by the harness's own cause with
            // no partial, read through the same drain as any answer.
            Err(Unconnected::Ended(by)) => {
                let outcome = ToolOutcome::Killed { partial: None, by };
                return settled(outcome, supervision, Some(by), deadline);
            }
        };
        // **The peer is judged before a byte crosses** (contract section 1):
        // the uid captured at shell-con's `listen`, against the grant's.
        let peer =
            nix::sys::socket::getsockopt(&stream, nix::sys::socket::sockopt::PeerCredentials);
        if !peer.is_ok_and(|credentials| credentials.uid() == self.grant.uid) {
            drop(stream);
            return answered(gate_errored(
                &id,
                "shell_con_untrusted",
                "the peer at shell-con's socket is not shell-con's uid, and nothing was sent",
            ));
        }
        let mut cause = None;
        let ending = self.exchange_lines(
            &stream,
            &request,
            &id,
            clock_end,
            &mut supervision,
            &mut cause,
        );
        drop(stream);
        let outcome = match ending {
            Ok(outcome) => {
                #[cfg(test)]
                tests::answer_read();
                outcome
            }
            Err(Ended::Channel(fault)) => return Err(Unanswered::Channel(fault)),
            Err(Ended::Lost(why)) => return self.contain_loss(&id, &why, supervision, deadline),
        };
        // **Controls already readable are read before the answer is chosen**,
        // as the shell's are, within the call's one deadline: an unload heard
        // after an unload's cancel line may still name flow_failure.
        settled(outcome, supervision, cause, deadline)
    }

    /// **The connect, bounded** (section 8.2): non-blocking, retried while
    /// shell-con's backlog is full, until the clock plus the answer's wait, so a
    /// shell-con that never accepts is unreachable rather than a hung call.
    /// Nothing has been sent, so its refusal is no loss. **Each retry waits on
    /// the channel**, so a cancel or an interrupt heard meanwhile ends the
    /// call at once rather than after the wait.
    fn connect(
        &self,
        until: Instant,
        supervision: &mut Supervision<'_>,
    ) -> Result<UnixStream, Unconnected> {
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
                    match supervision.wait(slice) {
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
    /// against the answer bound and the wait.
    #[allow(clippy::too_many_arguments)]
    fn exchange_lines(
        &self,
        stream: &UnixStream,
        request: &[u8],
        id: &str,
        clock_end: Instant,
        supervision: &mut Supervision<'_>,
        cause: &mut Option<KillCause>,
    ) -> Result<ToolOutcome, Ended> {
        use nix::errno::Errno;
        use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
        use nix::sys::socket::{MsgFlags, recv, send};
        // **`send` and `recv` with `MSG_DONTWAIT`**, section 1's calls: the
        // connection's mode is never set, and `MSG_NOSIGNAL` keeps a shell-con
        // that shut its side from raising `SIGPIPE`.
        let fd = stream.as_fd();
        let bound = answer_bound(self.grant.answer_bytes);
        let mut wait_until = clock_end + self.answer_wait;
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
                    let from = line.len();
                    line.extend_from_slice(&chunk[..n]);
                    if let Some(offset) = line[from..].iter().position(|byte| *byte == b'\n') {
                        let at = from + offset;
                        if at as u64 > bound {
                            return Err(Ended::Lost(format!(
                                "shell-con's answer passed the answer bound of {bound} bytes"
                            )));
                        }
                        let rooms = Rooms::of(self.grant.answer_bytes);
                        return carried(&line[..at], id, sent, rooms).map_err(Ended::Lost);
                    }
                    if line.len() as u64 > bound {
                        return Err(Ended::Lost(format!(
                            "shell-con's answer passed the answer bound of {bound} bytes"
                        )));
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
                    self.answer_wait.as_secs_f64()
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
            match supervision.wait(Duration::ZERO) {
                Ok(Some(by)) => {
                    if cause.is_none() {
                        *cause = Some(by);
                        // **One cancel line, for any call** (contract section
                        // 5): `cancel`, or `unload` for the unload's interrupt
                        // and a flow failure alike. shell-con drops the one
                        // for a call that starts no program.
                        sent = Some(cancel_word(by));
                        out.extend_from_slice(&cancel_line(id, by));
                        wait_until = wait_until.min(Instant::now() + self.answer_wait);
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
    /// read empty within the bound before `shell_con_lost` is answered, the latch
    /// set for the load, and one line to the worker's log. Where it cannot be
    /// contained the call is left unanswered and the gate exits.
    fn contain_loss(
        &self,
        id: &str,
        why: &str,
        supervision: Supervision<'_>,
        deadline: Instant,
    ) -> Result<ExecutionAnswer, Unanswered> {
        let bound = Instant::now() + self.loss_bound;
        let mut supervisor = ContainmentSupervisor::new(supervision, Ok(None), deadline);
        let contained = self.cgroup.kill().is_ok()
            && self
                .cgroup
                .wait_empty_until_with(bound, |slice| supervisor.wait(slice));
        if !contained {
            eprintln!(
                "{}",
                serde_json::json!({"shell_con": "lost_uncontained", "detail": why})
            );
            return Err(Unanswered::Uncontained);
        }
        self.lost.store(true, Ordering::SeqCst);
        eprintln!(
            "{}",
            serde_json::json!({"shell_con": "lost", "detail": why, "after": "every later call of this load answers shell_con_unreachable"})
        );
        match supervisor.finish() {
            Ok(_) => Ok(ExecutionAnswer {
                outcome: gate_errored(id, "shell_con_lost", why),
                containment_deadline: Some(deadline),
            }),
            Err(ShellEnd::Channel(fault)) => Err(Unanswered::Channel(fault)),
            Err(ShellEnd::DeliveryBound { exchange, answer }) => {
                Err(Unanswered::DeliveryBound { exchange, answer })
            }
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
        outcome: ToolOutcome::Refused {
            reason: fit::prose(reason),
        },
        containment_deadline: None,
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
    let out_of_shape =
        |what: &str| format!("shell-con's answer is out of the contract's shape: {what}");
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
    // The object as the exchange carries it, its own text. The harness sets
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
            // line cannot carry, whether the harness named it before the line
            // left or after.
            let by = match (fields.value("by"), sent) {
                (Some(serde_json::Value::String(by)), _) if by == "clock" => KillCause::Clock,
                (Some(serde_json::Value::String(by)), Some("cancel")) if by == "cancel" => {
                    KillCause::Cancel
                }
                (Some(serde_json::Value::String(by)), Some("unload")) if by == "unload" => {
                    KillCause::Unload
                }
                _ => {
                    return Err(out_of_shape(
                        "its by is not the clock or the cancel line sent",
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
            outcome: upgrade(outcome, by),
            containment_deadline: Some(deadline),
        }),
        Err(ShellEnd::Channel(fault)) => Err(Unanswered::Channel(fault)),
        Err(ShellEnd::DeliveryBound { exchange, answer }) => {
            Err(Unanswered::DeliveryBound { exchange, answer })
        }
        Err(_) => unreachable!("finish answers a channel end, a delivery bound or a cause"),
    }
}

/// A `killed` whose cause was an unload, upgraded where the harness named a
/// flow failure, before the cancel line left or after: the one place the
/// harness's own cause replaces shell-con's `unload`.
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
