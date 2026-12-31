//! **shell-con's execution**, per `weaver-gate-Spec` section 8.2 and
//! `weaver-gate-shell-con-contract`: this crate holds shell-con's two tools,
//! `run_python` and `write_file`, and executes neither itself. Each call dials
//! shell-con once, judges it by `SO_PEERCRED` before a byte crosses, writes
//! one request line, sends at most one cancel line, and reads one answer
//! line, which crosses as the exchange's content: as sent where it fits the
//! grant's `answer_bytes`, and otherwise with its captured streams cut to fit
//! ([`fit`]), or its one long text shortened ([`shortened`]). Where shell-con is lost, nothing is answered until the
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
use super::fit::{self, Fitted, Kept, Rooms};
use super::{ContainmentSupervisor, ExecutionAnswer, ShellEnd, Supervision, Unanswered};

/// **How long past the clock the gate waits for the answer**, or past the
/// cancel where one was sent first (contract section 5): shell-con's own
/// ending takes at most 15 of these 20 seconds.
pub const ANSWER_WAIT: Duration = Duration::from_secs(20);

/// **The bound on the loss's kill**: shell-con's cgroup reads `populated 0`
/// within 10 seconds of the gate's write of its `cgroup.kill` (contract
/// section 7), so the call completes by the clock plus the containment bound.
pub const LOSS_BOUND: Duration = Duration::from_secs(10);

/// The answer line's room beyond four times the capture bound (contract
/// section 4): the envelope's members.
const ANSWER_ENVELOPE: u64 = 64 * 1024;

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

/// **One call of `run_python` or `write_file`**, answered with one of the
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
        let request = match request_line(tool, &id, &execution.arguments, execution.clock_ms) {
            Ok(line) => line,
            Err(reason) => return Ok(refused(reason)),
        };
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
            tool,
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
        tool: &str,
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
        let bound = answer_bound(self.grant.capture_bytes);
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
                        // **One cancel line, for a `run_python` alone**
                        // (contract section 5): `cancel`, or `unload` for
                        // the unload's interrupt and a flow failure alike.
                        if tool == RUN_PYTHON_TOOL {
                            sent = Some(cancel_word(by));
                            out.extend_from_slice(&cancel_line(id, by));
                            wait_until = wait_until.min(Instant::now() + self.answer_wait);
                        }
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

/// **The answer bound**: four times the capture bound and 64 KiB (contract
/// section 4), one answer line as this crate reads it.
pub(super) fn answer_bound(capture_bytes: u64) -> u64 {
    capture_bytes
        .saturating_mul(4)
        .saturating_add(ANSWER_ENVELOPE)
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
/// They are this crate's own words, held to the least bound, `detail`
/// shortened as shell-con's is. The other members are short, so the object
/// always fits; one that did not would still answer the call, `id` `null` and
/// `detail` a fixed text, and never end the gate.
fn gate_errored(id: &str, word: &'static str, detail: &str) -> ToolOutcome {
    let own = format!(
        "{{\"id\":{},\"word\":{},\"detail\":{}}}",
        serde_json::Value::from(id),
        serde_json::Value::from(word),
        serde_json::Value::from(detail)
    );
    let detail = serde_json::from_str(&own)
        .map_err(|error| error.to_string())
        .and_then(|fields| fitted(&fields, &own, Rooms::LEAST.led, false))
        .map(Fitted::into_text)
        .unwrap_or_else(|_| {
            format!(
                "{{\"id\":null,\"word\":\"{word}\",\"detail\":\"the gate's own account of this \
                 did not fit an answer\"}}"
            )
        });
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

/// **The call's arguments become the request line** (section 8.2):
/// `run_python` takes `{"code"}` alone and `write_file` `{"path","content"}`,
/// the content's UTF-8 bytes carried as base64. A member missing, a member
/// not named, or a type that is not a string is this crate's refusal.
pub(super) fn request_line(
    tool: &str,
    id: &str,
    arguments: &str,
    clock_ms: u64,
) -> Result<Vec<u8>, String> {
    let Ok(serde_json::Value::Object(members)) = serde_json::from_str(arguments) else {
        return Err("the arguments are not one JSON object".to_string());
    };
    let named: &[&str] = if tool == RUN_PYTHON_TOOL {
        &["code"]
    } else {
        &["path", "content"]
    };
    // The member's name is the model's own text, so the refusal quotes it
    // within the echo bound, as every refusal that quotes a caller does.
    if let Some(stray) = members.keys().find(|key| !named.contains(&key.as_str())) {
        return Err(format!(
            "the arguments carry a member {tool} does not take: {}",
            echoed(stray)
        ));
    }
    let text = |key: &str| -> Result<&str, String> {
        members
            .get(key)
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| format!("the arguments carry no {key} string"))
    };
    let line = if tool == RUN_PYTHON_TOOL {
        serde_json::json!({"run_python": {"id": id, "code": text("code")?, "timeout_ms": clock_ms}})
    } else {
        serde_json::json!({"write_file": {
            "id": id,
            "path": text("path")?,
            "base64": base64(text("content")?.as_bytes()),
            "timeout_ms": clock_ms,
        }})
    };
    let mut line = line.to_string().into_bytes();
    line.push(b'\n');
    Ok(line)
}

/// Standard base64 with padding (RFC 4648 section 4).
pub(super) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18u32, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[((n >> shift) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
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
    /// Whether the object carries the member `name`.
    fn holds(&self, name: &str) -> bool {
        self.members.iter().any(|(key, _)| key == name)
    }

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
/// no key repeated in either object and no member of this crate's own names
/// ([`OWN_COUNTS`]), crossing as that object's own text where it fits its
/// room of `rooms`, from the grant's `answer_bytes` ([`fitted`]). `sent` is the
/// word of the cancel line this crate sent, if any. The line's shape is read,
/// and its content only where it must be cut to fit. Anything else is a loss.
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
    // These counts are this crate's alone to write ([`cut`], [`shortened`]):
    // one shell-con wrote would reach the reader as this crate's.
    if let Some(own) = OWN_COUNTS.into_iter().find(|own| fields.holds(own)) {
        return Err(out_of_shape(&format!(
            "its object carries {own}, which is the gate's to write"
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
    // The object as the exchange carries it. Only a `result` and a `killed`
    // hold streams, and the harness sets words of its own before every kind
    // but a `result`.
    let own = |room: usize, streams: bool| {
        fitted(&fields, inner.get(), room, streams)
            .map(Fitted::into_text)
            .map_err(|what| out_of_shape(&what))
    };
    match kind.as_str() {
        "result" => Ok(ToolOutcome::Result {
            content: own(rooms.result, true)?,
        }),
        "refused" if word() => Ok(ToolOutcome::Refused {
            reason: own(rooms.led, false)?,
        }),
        "errored" if word() => Ok(ToolOutcome::Errored {
            detail: own(rooms.led, false)?,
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
                partial: Some(own(rooms.led, true)?),
                by,
            })
        }
        _ => Err(out_of_shape(
            "its kind is not result, refused, errored or killed",
        )),
    }
}

/// **The answer's object as its room can hold it** (section 8.2, the
/// operator's approvals of 2026-12-24 and 2026-12-25). `own` is the object's
/// text as shell-con sent it. Where that fits `room` it crosses byte for
/// byte and is never rebuilt. Where it does not, a `run_python`'s `result` or
/// `killed` has its captured streams cut to fit ([`cut`]), and an answer with
/// one long text has that shortened ([`shortened`]): a `write_file`'s `result`
/// its `path`, and a `refused` or an `errored` its `detail`. An object that
/// still does not fit is out of shape: a loss.
fn fitted(fields: &Members, own: &str, room: usize, streams: bool) -> Result<Fitted, String> {
    if let Some(whole) = Fitted::judged(own, room) {
        return Ok(whole);
    }
    let within = if !streams {
        shortened(fields, &DETAIL, room)
    } else if fields.holds(PATH.member) {
        shortened(fields, &PATH, room)
    } else {
        cut(fields, room)
    };
    within.map_err(|what| format!("it is past the answer's room of {room} bytes, and {what}"))
}

/// The one long text of an answer that holds no stream.
struct Text {
    /// The member that carries it.
    member: &'static str,
    /// The member this crate adds after it where it is shortened: the bytes
    /// of the text that are gone.
    dropped: &'static str,
    /// Whether the text's end is kept, or its start.
    end: bool,
}

/// A `write_file`'s path, at most 1,024 bytes (contract section 2.2), which
/// the least bound cannot hold beside the answer's other members. Its end is
/// kept, the file's own name.
const PATH: Text = Text {
    member: "path",
    dropped: "path_dropped",
    end: true,
};

/// shell-con's `detail`, at most 1,024 bytes (`weaver-shell-con-Spec` section
/// 8), and this crate's own. Its start is kept, where a sentence says what
/// failed.
const DETAIL: Text = Text {
    member: "detail",
    dropped: "detail_dropped",
    end: false,
};

/// **The object with its one long text shortened to `room`** (section 8.2),
/// on a whole character, and the bytes gone counted in a member of this
/// crate's own right after it. A text that fits once the object is written
/// compactly is not shortened and gains no count. The count is costed at the
/// digits of the whole text's length, which no cut passes.
fn shortened(fields: &Members, text: &Text, room: usize) -> Result<Fitted, String> {
    let member = text.member;
    let Some(serde_json::Value::String(whole)) = fields.value(member) else {
        return Err(format!("it carries no {member} to shorten"));
    };
    let string = |part: &str| serde_json::Value::from(part).to_string();
    let compact = rebuilt(fields, &[(member, string(&whole))], None);
    if let Some(whole) = Fitted::judged(compact, room) {
        return Ok(whole);
    }
    let with = |part: &str, gone: usize| {
        let count = Added {
            after: member,
            member: text.dropped,
            count: gone as u64,
        };
        rebuilt(fields, &[(member, string(part))], Some(count))
    };
    let left = room
        .checked_sub(fit::rendered(&with("", whole.len())))
        .ok_or_else(|| format!("its other members leave its {member} no room"))?;
    let unit = |c: char| (fit::cost_twice(c), c.len_utf8());
    let part = if text.end {
        let kept = fit::keep(whole.chars().rev().map(unit), left);
        &whole[whole.len() - kept.size..]
    } else {
        &whole[..fit::keep(whole.chars().map(unit), left).size]
    };
    let own = with(part, whole.len() - part.len());
    // Held by the arithmetic above, and judged all the same, as [`cut`]'s is:
    // nothing leaves here past its room, which the answer's type holds.
    Fitted::judged(own, room).ok_or_else(|| format!("its shortened {member} does not fit either"))
}

/// One captured stream of a `result` or a `killed`, read only where the
/// answer is past its room.
struct Stream {
    /// The member that carries it: the plain one, or the `_base64` one.
    member: String,
    /// What that member holds: the stream's text, or its base64.
    text: String,
    base64: bool,
    /// The member that counts the stream's dropped bytes.
    count: &'static str,
    /// shell-con's count, where that member is a count.
    dropped: Option<u64>,
    /// Whether the cut keeps the stream's end: stderr's, since an error's
    /// last line is the one that matters. Stdout keeps its start.
    end: bool,
}

impl Stream {
    /// The stream `name` of `fields`, or none where the answer carries
    /// neither of its members. The two together, a member that is not a
    /// string, or a `_base64` that is not whole base64 groups cannot be cut.
    fn read(
        fields: &Members,
        name: &str,
        count: &'static str,
        end: bool,
    ) -> Result<Option<Self>, String> {
        let encoded = format!("{name}_base64");
        let (member, base64) = match (fields.holds(name), fields.holds(&encoded)) {
            (false, false) => return Ok(None),
            (true, true) => return Err(format!("it carries both {name} and {encoded}")),
            (true, false) => (name.to_string(), false),
            (false, true) => (encoded, true),
        };
        let Some(serde_json::Value::String(text)) = fields.value(&member) else {
            return Err(format!("its {member} is not a string"));
        };
        if base64 && !is_base64(&text) {
            return Err(format!("its {member} is not base64"));
        }
        Ok(Some(Self {
            member,
            text,
            base64,
            count,
            dropped: fields.value(count).and_then(|value| value.as_u64()),
            end,
        }))
    }

    /// **What `room` bytes of the message keep of the stream, the stream
    /// charged what its own cut adds to the object** ([`Stream::added`]). A
    /// plain stream is cut on a character, each costing what it takes
    /// escaped inside the object and again inside the message. A base64 one
    /// is cut on a group of four characters, which no escape touches, so
    /// what is kept stays base64: a start of whole groups, or an end of
    /// them, since the groups align from the start. None where the room
    /// holds no cut of the stream at all.
    fn kept(&self, room: usize) -> Option<Kept> {
        let unit = |c: char| (fit::cost_twice(c), c.len_utf8());
        if self.base64 {
            self.most(std::iter::repeat_n((4, 4), self.text.len() / 4), room)
        } else if self.end {
            self.most(self.text.chars().rev().map(unit), room)
        } else {
            self.most(self.text.chars().map(unit), room)
        }
    }

    /// **The most whole units, from the first, that fit `room`**: the whole
    /// stream where it fits, and otherwise the longest cut whose units and
    /// whose own additions together cost at most `room`. A unit is its cost
    /// and its size in the member's text.
    ///
    /// Every cut is judged, and the longest that fits is kept: keeping one
    /// more unit can shorten the count, so a cut may fit where a shorter one
    /// does not. The walk ends at the first unit that passes `room` by the
    /// units alone, since a cut adds bytes and never takes any away, so it
    /// reads at most `room` units of cost however long the stream is. What
    /// it answers costs at most `room`, and where it answers a cut, one more
    /// unit would not have fitted.
    fn most(&self, units: impl Iterator<Item = (usize, usize)>, room: usize) -> Option<Kept> {
        let mut longest = None;
        let (mut cost, mut size) = (0, 0);
        for (unit_cost, unit_size) in units {
            // Short of this unit, the stream is cut at `size`.
            let charged = cost + self.added(size);
            if charged <= room {
                longest = Some(Kept {
                    size,
                    cost: charged,
                    whole: false,
                });
            }
            cost += unit_cost;
            size += unit_size;
            if cost > room {
                return longest;
            }
        }
        Some(Kept {
            size,
            cost,
            whole: true,
        })
    }

    /// **What a cut that keeps `size` of the member's text adds to the
    /// object**, in the message's bytes: the digits the stream's count gains
    /// once the cut is added to it, and for stderr the member that counts
    /// what is gone from its start ([`DROPPED_BEFORE`]), which no stream
    /// that crosses whole carries. A sum is never shorter than its term, so
    /// the difference of the digits cannot pass below zero. The count the
    /// shell-con sent is costed in the frame as its own text, which is those
    /// digits: JSON writes a non-negative integer one way.
    fn added(&self, size: usize) -> usize {
        let gone = self.gone(size);
        let count = self.dropped.map_or(0, |dropped| {
            digits(dropped.saturating_add(gone)) - digits(dropped)
        });
        let before = if self.end {
            fit::rendered(BEFORE_OPENS) + digits(gone)
        } else {
            0
        };
        count + before
    }

    /// The kept part of the member's text: its first `size` bytes, or for
    /// stderr its last.
    fn part(&self, size: usize) -> &str {
        if self.end {
            &self.text[self.text.len() - size..]
        } else {
            &self.text[..size]
        }
    }

    /// The bytes of the program's output that `part` of the member's text
    /// holds: its own bytes, or the bytes its base64 decodes to.
    fn bytes(&self, part: &str) -> u64 {
        if self.base64 {
            let padding = part.bytes().rev().take_while(|byte| *byte == b'=').count();
            (part.len() / 4 * 3 - padding) as u64
        } else {
            part.len() as u64
        }
    }

    /// The bytes of the program's output that a cut keeping `size` of the
    /// member's text drops.
    fn gone(&self, size: usize) -> u64 {
        self.bytes(&self.text) - self.bytes(self.part(size))
    }
}

/// The decimal digits of `count`, as JSON writes it.
fn digits(count: u64) -> usize {
    count.checked_ilog10().map_or(1, |log| log as usize + 1)
}

/// The one spelling the two constants below are made of.
macro_rules! dropped_before {
    () => {
        "stderr_dropped_before"
    };
}

/// **The member this crate adds where it cuts stderr** (section 8.2,
/// contract section 3): the bytes of the program's output gone from the
/// start of the kept text. `stderr_dropped` is the total, shell-con's own
/// discard past its capture bound included, and that discard lies after the
/// text, so a reader needs this count to know the text's start is not the
/// stream's. Stdout has none: what it loses, by shell-con or by this
/// crate, lies after its kept start. shell-con never writes it, and
/// [`carried`] refuses an answer that does.
const DROPPED_BEFORE: &str = dropped_before!();

/// The members this crate alone writes into shell-con's object, each a
/// count of what its own cut dropped.
const OWN_COUNTS: [&str; 3] = [DROPPED_BEFORE, PATH.dropped, DETAIL.dropped];

/// [`DROPPED_BEFORE`] as the rebuilt object opens it, right after
/// `stderr_dropped`'s value: the comma, the quoted name and the colon. Its
/// digits follow.
const BEFORE_OPENS: &str = concat!(",\"", dropped_before!(), "\":");

/// Whether `text` is whole groups of standard base64 (RFC 4648 section 4),
/// at most two padding characters ending the last.
fn is_base64(text: &str) -> bool {
    let bytes = text.as_bytes();
    let padding = bytes
        .iter()
        .rev()
        .take(2)
        .take_while(|byte| **byte == b'=')
        .count();
    bytes.len().is_multiple_of(4)
        && bytes[..bytes.len() - padding]
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/'))
}

/// **A `result` or a `killed` past `room`, with its streams cut to fit**
/// (section 8.2): the object rebuilt with its members in the
/// shell-con's order, each member's value shell-con's own text but the streams
/// and the counts of the streams cut, and with the one member this crate
/// adds where it cuts stderr ([`DROPPED_BEFORE`]).
///
/// **The room is shared.** The object with both streams empty and both
/// counts as shell-con sent them is costed first, as the message renders
/// it. Of what is left each stream is sure of half, and takes what the other
/// does not use. **A stream that is cut pays from its own share for what its
/// cut adds to the object** ([`Stream::added`]), and keeps the most whole
/// units that fit its share so charged ([`Stream::most`]). So nothing is
/// held back for a count beyond the digits it is written with: an object
/// that fits once rebuilt has no stream cut, and where a stream is cut, the
/// room left unused is less than one more unit of a cut stream.
///
/// **Stdout keeps its start and stderr its end**, the end of what the
/// shell-con captured. **What is cut is added to the stream's `_dropped`**, in
/// bytes of the program's output, so kept and dropped together still count
/// what shell-con read.
///
/// The error is why the answer cannot be cut, for the loss's reason.
fn cut(fields: &Members, room: usize) -> Result<Fitted, String> {
    let stdout = Stream::read(fields, "stdout", "stdout_dropped", false)?;
    let stderr = Stream::read(fields, "stderr", "stderr_dropped", true)?;
    if stdout.is_none() && stderr.is_none() {
        return Err("it carries no stream to cut".to_string());
    }
    let string = |text: &str| serde_json::Value::from(text).to_string();
    let empty: Vec<_> = [&stdout, &stderr]
        .into_iter()
        .flatten()
        .map(|stream| (stream.member.as_str(), string("")))
        .collect();
    // No room for the streams, or none in a stream's share for what its own
    // cut adds: the object's other members are too long for any cut to fit.
    let no_room = || "its other members leave its streams no room".to_string();
    let frame = fit::rendered(&rebuilt(fields, &empty, None));
    let left = room.checked_sub(frame).ok_or_else(no_room)?;
    let kept = |stream: &Option<Stream>, room: usize| match stream {
        Some(stream) => stream.kept(room).ok_or_else(no_room),
        None => Ok(Kept::NOTHING),
    };
    let alone = kept(&stderr, left)?;
    let head = kept(&stdout, fit::head_room(left, &alone))?;
    let tail = kept(&stderr, left - head.cost)?;
    let mut cut = Vec::new();
    let mut before = None;
    for (stream, kept) in [(&stdout, &head), (&stderr, &tail)] {
        let Some(stream) = stream else { continue };
        cut.push((stream.member.as_str(), string(stream.part(kept.size))));
        if !kept.whole {
            let Some(dropped) = stream.dropped else {
                return Err(format!("its {} is not a count", stream.count));
            };
            let gone = stream.gone(kept.size);
            cut.push((stream.count, dropped.saturating_add(gone).to_string()));
            if stream.end {
                before = Some(Added {
                    after: stream.count,
                    member: DROPPED_BEFORE,
                    count: gone,
                });
            }
        }
    }
    let own = rebuilt(fields, &cut, before);
    // Held by the arithmetic above, and judged all the same: nothing leaves
    // here past its room, which the answer's type holds.
    Fitted::judged(own, room).ok_or_else(|| "its cut does not fit either".to_string())
}

/// A count of this crate's own that a rebuilt object gains, one of
/// [`OWN_COUNTS`], and the member it follows.
struct Added<'a> {
    after: &'a str,
    member: &'static str,
    count: u64,
}

/// The object of `fields` as text, its members in their order, each value
/// shell-con's own text but those `swaps` names, and with `added` where the
/// object gains a count.
fn rebuilt(fields: &Members, swaps: &[(&str, String)], added: Option<Added<'_>>) -> String {
    let mut own = String::from("{");
    for (index, (key, value)) in fields.members.iter().enumerate() {
        if index > 0 {
            own.push(',');
        }
        own.push_str(&serde_json::Value::from(key.as_str()).to_string());
        own.push(':');
        match swaps.iter().find(|(member, _)| member == key) {
            Some((_, swapped)) => own.push_str(swapped),
            None => own.push_str(value.get()),
        }
        if let Some(added) = added.as_ref().filter(|added| added.after == key) {
            own.push_str(&format!(",\"{}\":{}", added.member, added.count));
        }
    }
    own.push('}');
    own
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
