//! conforms: admin-sink-path-dies-at-open-site
//! conforms: admin-cloexec-atomic-at-creation
//!
//! The record's sink, per `weaver-admin-Spec` section 5: a connection to the
//! weaver-admin service's intake, opened by the start step as root before it
//! forks the worker, **close-on-exec at the socket call itself**.
//!
//! **One open site, and the path dies at it.** The service's socket is named
//! in this module alone and the connected `OwnedFd` is what travels, so no
//! other module holds the path for a run and the worker never sees one.

use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

use weaver_types::{AgentName, LifecycleRefusal};

/// The service's socket, `weaver-admin-Spec` section 5 step 1, which its
/// socket unit stands.
const SERVICE_SOCKET: &str = "/run/weaver-admin.sock";

/// The surface version the intake opens at (`weaver-admin-operator-contract`
/// section 8.5).
const INTAKE_VERSION: u64 = 11;

/// What an intake is opened as: its purpose, and the version that has it.
struct Intake {
    purpose: &'static str,
    version: u64,
}

const REAL: Intake = Intake {
    purpose: "intake",
    version: INTAKE_VERSION,
};
const SIDE: Intake = Intake {
    purpose: "side-intake",
    version: 15,
};

/// The bound on the service's answer, section 5 step 2.
const ANSWER_BOUND: Duration = Duration::from_secs(10);

/// The longest answer line read, its newline counted, as
/// `weaver-admin-operator-contract` section 8.2 bounds every answer. The
/// service's `open` and `refused` lines are far shorter, so a line past this
/// is out of shape rather than an answer.
const ANSWER_LINE_MAX: usize = 4096;

/// Why the intake did not open, every one of them refusing the load
/// `DescriptorsUnusable` (section 5): no run starts without its custodian.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Unopened {
    /// No socket stands, or the connection was refused.
    NoService(String),
    /// The service answered `refused`, naming its word: `busy`, `stopping`
    /// or `buffer_full` (`weaver-admin-operator-contract` section 8.2).
    Refused(String),
    /// No whole answer line within the bound, or the service closed first.
    NoAnswer,
    /// A line that is neither `open` at this version nor `refused`.
    OutOfShape,
}

/// **Opens the record's intake for `agent`**, per Spec section 5: connects
/// to the service's socket, sends the opening line, and reads the answer
/// within 10 seconds. On `open` the connected socket is the sink the start
/// step hands the worker; anything else refuses the load
/// `DescriptorsUnusable`, the refusal naming the service and, where it
/// answered `refused`, the service's word.
pub fn open(agent: &AgentName) -> Result<OwnedFd, LifecycleRefusal> {
    opened(open_at(Path::new(SERVICE_SOCKET), agent, ANSWER_BOUND))
}

/// **Opens a side run's intake** (Spec section 4.3), which the service feeds to
/// the agent's side readers alone.
pub fn open_side(agent: &AgentName) -> Result<OwnedFd, LifecycleRefusal> {
    #[cfg(test)]
    if let Some(sink) = TEST_SIDE_SINK.with(|sink| sink.borrow_mut().take()) {
        return Ok(sink);
    }
    opened(open_for(
        Path::new(SERVICE_SOCKET),
        agent,
        &SIDE,
        ANSWER_BOUND,
    ))
}

// #118: a test-only hook, kept beside the production code it observes: the side
// intake a test's fork is given.
#[cfg(test)]
thread_local! {
    pub(crate) static TEST_SIDE_SINK: std::cell::RefCell<Option<OwnedFd>> =
        const { std::cell::RefCell::new(None) };
}

/// An opened intake, or why it is not, said on standard error.
fn opened(intake: Result<OwnedFd, Unopened>) -> Result<OwnedFd, LifecycleRefusal> {
    intake.map_err(|unopened| {
        match &unopened {
            Unopened::NoService(why) => diag!(
                "weaver-admin: the weaver-admin service at {SERVICE_SOCKET} did not take the \
                 record's intake ({why}), so no run starts without its custodian"
            ),
            Unopened::Refused(word) => diag!(
                "weaver-admin: the weaver-admin service refused the record's intake: {word:?}"
            ),
            Unopened::NoAnswer => diag!(
                "weaver-admin: the weaver-admin service gave the record's intake no answer \
                 within {} seconds",
                ANSWER_BOUND.as_secs()
            ),
            Unopened::OutOfShape => diag!(
                "weaver-admin: the weaver-admin service answered the record's intake out of shape"
            ),
        }
        LifecycleRefusal::DescriptorsUnusable
    })
}

/// [`open`] at a named socket and bound, so a test can stand a service.
///
/// **The answer is read a byte at a time** and nothing past its terminator
/// is taken: where the agent's buffer is past its mark, the service sends
/// `hold` directly after `open` (section 5, its buffer), and that line is the
/// worker's to read. The bound's timeouts are cleared before the socket is
/// handed on, so the worker's writes and reads meet none.
pub(crate) fn open_at(
    socket: &Path,
    agent: &AgentName,
    bound: Duration,
) -> Result<OwnedFd, Unopened> {
    open_for(socket, agent, &REAL, bound)
}

fn open_for(
    socket: &Path,
    agent: &AgentName,
    intake: &Intake,
    bound: Duration,
) -> Result<OwnedFd, Unopened> {
    let deadline = Instant::now() + bound;
    let stream = connect(socket, bound)?;
    exchange(stream, agent, intake, deadline)
}

/// The opening line sent and the answer judged on a connected stream, by
/// `deadline`.
///
/// **The answer is read even where the opening could not be written**: a
/// service past a bound of `weaver-admin-operator-contract` section 8.1 sends
/// `refused` `full` before it reads the opening line and closes, so the write
/// may fail while the service's word waits to be read. A socket the opening
/// did not reach is never handed on.
fn exchange(
    mut stream: UnixStream,
    agent: &AgentName,
    intake: &Intake,
    deadline: Instant,
) -> Result<OwnedFd, Unopened> {
    let opening = format!(
        "{{\"weaver_admin\":{{\"version\":{},\"purpose\":\"{}\",\"agent\":{}}}}}\n",
        intake.version,
        intake.purpose,
        serde_json::Value::from(agent.0.as_str())
    );
    stream
        .set_write_timeout(Some(left(deadline)?))
        .map_err(|_| Unopened::NoAnswer)?;
    let wrote = stream.write_all(opening.as_bytes()).is_ok();
    let line = read_line(&mut stream, deadline)?;
    judge(&line, intake.version)?;
    if !wrote {
        return Err(Unopened::NoAnswer);
    }
    stream
        .set_read_timeout(None)
        .and_then(|()| stream.set_write_timeout(None))
        .map_err(|_| Unopened::NoAnswer)?;
    Ok(OwnedFd::from(stream))
}

/// **The connection, close-on-exec at the socket call and bounded**: a
/// service that has stopped taking connections fills its listen backlog, and
/// an unbounded connect would wait on it for ever holding the run lock, so
/// the send timeout, which a Unix stream connect waits under, is set to the
/// bound before the connect. A connect that waits it out is no answer.
fn connect(socket: &Path, bound: Duration) -> Result<UnixStream, Unopened> {
    use nix::errno::Errno;
    use nix::sys::socket::{AddressFamily, SockFlag, SockType, UnixAddr, setsockopt, sockopt};
    let fd = nix::sys::socket::socket(
        AddressFamily::Unix,
        SockType::Stream,
        SockFlag::SOCK_CLOEXEC,
        None,
    )
    .map_err(|errno| Unopened::NoService(errno.desc().to_string()))?;
    let timeout = nix::sys::time::TimeVal::new(
        bound.as_secs().try_into().unwrap_or(i64::MAX),
        bound.subsec_micros().into(),
    );
    setsockopt(&fd, sockopt::SendTimeout, &timeout)
        .map_err(|errno| Unopened::NoService(errno.desc().to_string()))?;
    let address =
        UnixAddr::new(socket).map_err(|errno| Unopened::NoService(errno.desc().to_string()))?;
    loop {
        match nix::sys::socket::connect(std::os::fd::AsRawFd::as_raw_fd(&fd), &address) {
            Ok(()) => return Ok(UnixStream::from(fd)),
            Err(Errno::EINTR) => {}
            Err(Errno::EAGAIN) => return Err(Unopened::NoAnswer),
            Err(errno) => return Err(Unopened::NoService(errno.desc().to_string())),
        }
    }
}

/// The time left before `deadline`, none left being no answer.
fn left(deadline: Instant) -> Result<Duration, Unopened> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|left| !left.is_zero())
        .ok_or(Unopened::NoAnswer)
}

/// One answer line, its terminator consumed and nothing after it.
fn read_line(stream: &mut UnixStream, deadline: Instant) -> Result<Vec<u8>, Unopened> {
    let mut line = Vec::new();
    loop {
        stream
            .set_read_timeout(Some(left(deadline)?))
            .map_err(|_| Unopened::NoAnswer)?;
        let mut byte = [0u8; 1];
        match stream.read(&mut byte) {
            Ok(0) => return Err(Unopened::NoAnswer),
            Ok(_) if byte[0] == b'\n' => return Ok(line),
            // At most `ANSWER_LINE_MAX` bytes with the newline (section 8.2).
            Ok(_) if line.len() + 1 >= ANSWER_LINE_MAX => return Err(Unopened::OutOfShape),
            Ok(_) => line.push(byte[0]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return Err(Unopened::NoAnswer),
        }
    }
}

/// The answer judged against the version asked at: `{"open":{"version":11,"instance":"<16 hex>"}}` opens,
/// `{"refused":{"word":...}}` refuses naming the word, and nothing else is
/// an answer.
fn judge(line: &[u8], version: u64) -> Result<(), Unopened> {
    use serde_json::Value;
    let value: Value = serde_json::from_slice(line).map_err(|_| Unopened::OutOfShape)?;
    let object = value
        .as_object()
        .filter(|object| object.len() == 1)
        .ok_or(Unopened::OutOfShape)?;
    if let Some(open) = object.get("open") {
        let answered = open.get("version").and_then(Value::as_u64);
        let instance = open.get("instance").and_then(Value::as_str);
        let hex16 = |text: &str| text.len() == 16 && text.bytes().all(|b| b.is_ascii_hexdigit());
        return match (answered, instance) {
            (Some(at), Some(instance)) if at == version && hex16(instance) => Ok(()),
            _ => Err(Unopened::OutOfShape),
        };
    }
    if let Some(refused) = object.get("refused") {
        let word = refused
            .get("word")
            .and_then(Value::as_str)
            .ok_or(Unopened::OutOfShape)?;
        return Err(Unopened::Refused(word.to_string()));
    }
    Err(Unopened::OutOfShape)
}

#[cfg(test)]
mod tests;
