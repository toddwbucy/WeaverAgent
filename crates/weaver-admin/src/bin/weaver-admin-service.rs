//! The service, `weaver-admin-service`, per `weaver-admin-operator-contract`
//! section 8 and `weaver-admin-Spec` sections 1 and 2: admin's second binary,
//! kept standing by systemd under the weaver-admin account, which holds every
//! agent's sudo rule and is every agent's trace's custodian. It answers the
//! admin connector on one local socket. Version 1 carries four exchanges: the
//! grants, a verb, the trace from a position, and the agent's `admin.log`
//! lines. Version 2 adds two, the loop in and out on a control connection
//! (section 8.9): `install_loop` and `loop`, each run as a fixed root line,
//! and its grants name ten lines where version 1's name eight. Version 3
//! adds gate-con's enrollment (section 8.11): `gate_request` and
//! `gate_adopt`, each run as a fixed root line, the adopt framed as an
//! `install_loop` is at its own bound, and its grants name twelve. Version 4
//! adds the prompt and a previous state (section 8.12): `install_prompt`,
//! framed as an `install_loop` is and run as the verb `seed`, `prompt` and
//! `save_points`, run as `read-prompt` and `list-save-points` beside any run,
//! and `restore_named`, run as the verb `restore` with the save point on its
//! standard input, and its grants name fifteen. Version 5 adds the model's
//! check at pairing (section 8.13): `check_model`, a verb ask by the root
//! line `check-model`, and its grants name sixteen. Version 6 adds the
//! agent's state, seeded (section 8.14): `seed_state`, framed as an
//! `install_prompt` is at its own bound and run as the verb `seed` with the
//! state form's line, and its grants name the same sixteen. Version 7 adds
//! the run's time (section 8.15): `ran` and `fault` carry `started_ms` and
//! `elapsed_ms` after `verb`, `ended` is rendered at the asking connection's
//! version, and its grants name the same sixteen. Version 8 adds the schema
//! laid and Install state (section 8.16): `lay_schema`, framed at its own
//! bound with the schema's `version` and `origin` and run as the root line
//! `lay-schema`, and `install_state`, `seed_state` renamed and run as
//! `install-state`, which `install_prompt` also runs at version 8; its
//! grants name eighteen, `seed` staying among them as `install-state`'s
//! alias, which `seed_state` still runs. Version 9 adds three control asks
//! (sections 8.17 to 8.19): `held_turn`, run as `release-turn` or
//! `refuse-turn` by its answer with the held turn's line on standard input,
//! `install_tables`, framed as `install_state` is and run as
//! `install-tables` with the tables form's line, and `set_conversation`, run
//! as `set-conversation` with the setting's line; its grants name
//! twenty-two, and its `lay_schema` line asks that the schema declare
//! `routes`. Version 10 names the loop (section 8.9): `install_loop` carries
//! the loop's `name` and `max_decodes` on the root program's frame line,
//! `loop` reads one loop back by name, and `loops` lists every laid loop,
//! both run as `read-loop` with their one line on standard input, and
//! `remove_loop` removes one laid loop, run as `remove-loop` with its name's
//! line on standard input; its grants name twenty-three, `remove-loop` after
//! version 9's, and below it the unnamed `install_loop` and `loop` answer as
//! for the loop `default`. Version 11 replaces the trace connection with the
//! feed (section 8.5, module `feed`): the service takes each run's record from
//! an intake that root's uid alone opens, numbers and chains its lines, holds
//! them in RAM until the connector reports them taken, and sends them from the
//! number the connector names; `trace_full` sets the full-buffer setting and
//! the buffer's size, and its grants name the same twenty-three. At versions 1
//! to 10 a trace opening is refused `relay_unreachable`. Version 13 adds
//! `replay` (section 8.21), and version 14 `keep_save_points` (section 8.22),
//! run as `keep-save-points` with its one line on standard input; their
//! grants name twenty-four and twenty-five. Version 15 adds `fork` and
//! `end_fork` (section 8.23), run as `fork`, framed as a `replay` is, and
//! `end-fork`, and the side feed (section 8.5.6); its grants name
//! twenty-seven. It runs the
//! root program `weaver-admin` only through sudo, one fixed line per verb or
//! root line, and reads that line's grant with `sudo -n -l` in every request. It shares two
//! files with the root program, the name rule and the random source, and
//! links nothing else of it.
//!
//! **What systemd hands it**: the listening socket at descriptor 3, by socket
//! activation (`LISTEN_FDS=1`, `LISTEN_PID` its own), and one optional
//! argument, `--trace-buffer <bytes>`, the ceiling on each agent's buffer. On
//! `SIGTERM` it ends every open intake's run and waits up to 30 seconds for
//! the connector to take every line held. **It runs without
//! no-new-privs**, since sudo gains root by its set-user-id bit, and it
//! refuses to run as root, where every grant read would answer granted.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::fs::{FileExt, MetadataExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::Value;
use sha2::{Digest as _, Sha256};

#[path = "../name_rule.rs"]
mod name_rule;
#[path = "../random.rs"]
mod random;

#[path = "weaver-admin-service/feed.rs"]
mod feed;

const LISTENER_FD: RawFd = 3;

/// The contract version this service speaks, section 8.2, and every version
/// at or below it but [`UNSPOKEN`], each answered as it was written.
const VERSION: u64 = 15;

/// **Version 12 is written ahead of its code** (section 8.20), so an opening
/// that names it is refused as one past [`VERSION`] is (section 8.21).
const UNSPOKEN: u64 = 12;

/// The first version that speaks `replay` (section 8.21).
const REPLAY: u64 = 13;

/// The first version that speaks `keep_save_points` (section 8.22).
const KEEP: u64 = 14;

/// The first version that speaks a side feed's two purposes, `side-trace` and
/// `side-intake` (section 8.5.6), and the asks `fork` and `end_fork`
/// (section 8.23).
const SIDE: u64 = 15;

/// The first version whose `ran` and `fault` carry the run's time,
/// `started_ms` and `elapsed_ms` (section 8.15).
const TIMED: u64 = 7;

/// Every version spoken, a `version_unknown`'s `versions`.
fn versions() -> String {
    let spoken: Vec<String> = (1..=VERSION)
        .filter(|v| *v != UNSPOKEN)
        .map(|v| v.to_string())
        .collect();
    format!("[{}]", spoken.join(","))
}
const PURPOSES: [&str; 3] = ["control", "trace", "log"];

/// **The first version with the feed** (section 8.5): a trace opening below
/// it is refused `relay_unreachable`, and root's `intake` and the control ask
/// `trace_full` are of it.
const FEED: u64 = 11;

/// **Version 2's two root lines** (section 8.9), named after the eight in a
/// grants answer of a version 2 connection: the lines `install_loop` and
/// `loop` run. Neither is a verb of the `verb` ask.
const LOOP_LINES: [&str; 2] = ["install-loop", "read-loop"];

/// **Version 3's two root lines** (section 8.11), named after the loop's two
/// in a grants answer of a version 3 connection: the lines `gate_request` and
/// `gate_adopt` run. Neither is a verb of the `verb` ask.
const GATE_LINES: [&str; 2] = ["gate-request", "gate-adopt"];

/// **Version 4's three lines** (section 8.12), named after gate-con's two in
/// a grants answer of a version 4 connection: `seed`, which `install_prompt`
/// runs, and `read-prompt` and `list-save-points`, which `prompt` and
/// `save_points` run. `restore_named` runs the verb `restore`, among the
/// eight. None of the three is a verb of the `verb` ask.
const PROMPT_LINES: [&str; 3] = ["seed", "read-prompt", "list-save-points"];

/// **Version 5's one line** (section 8.13), named after the prompt's three
/// in a grants answer of a version 5 connection: `check-model`, which
/// `check_model` runs, one of machine A's runs as a verb's is. It is no verb
/// of the `verb` ask.
const CHECK_LINES: [&str; 1] = ["check-model"];

/// **Version 8's two lines** (section 8.16), named after `check-model` in a
/// grants answer of a version 8 connection: `lay-schema`, which `lay_schema`
/// runs, and `install-state`, which `install_state` and, at version 8,
/// `install_prompt` run. `seed` stays among version 4's lines as
/// `install-state`'s alias, which `seed_state` runs. Neither is a verb of the
/// `verb` ask.
const SCHEMA_LINES: [&str; 2] = ["lay-schema", "install-state"];

/// The first version that speaks the schema laid and Install state, and
/// whose `install_prompt` runs `install-state` (section 8.16).
const INSTALL_STATE: u64 = 8;

/// **Version 9's four lines** (sections 8.17 to 8.19), named after
/// `install-state` in a grants answer of a version 9 connection:
/// `release-turn` and `refuse-turn`, which `held_turn` runs by its answer,
/// `install-tables`, which `install_tables` runs, and `set-conversation`,
/// which `set_conversation` runs. None is a verb of the `verb` ask.
const CONTROL_LINES: [&str; 4] = [
    "release-turn",
    "refuse-turn",
    "install-tables",
    "set-conversation",
];

/// The first version that speaks the held turn, the nine tables installed
/// alone and a channel's conversation (sections 8.17 to 8.19), and whose
/// `lay_schema` line asks that the schema declare `routes` (section 8.16).
const CONTROL_ASKS: u64 = 9;

/// The first version that names the loop (section 8.9): `install_loop` and
/// `loop` carry `name`, `loops` lists the laid loops, and `remove_loop`
/// removes one.
const NAMED_LOOPS: u64 = 10;

/// **Version 10's one line** (section 8.9), named after version 9's four in
/// a grants answer of a version 10 connection: `remove-loop`, which
/// `remove_loop` runs, a verb's run of machine A (section 8.4), busy beside
/// any run but a `show` or a read. It is no verb of the `verb` ask.
const NAMED_LINES: [&str; 1] = ["remove-loop"];

/// **Version 13's one line** (section 8.21), named after `remove-loop` in a
/// grants answer of a version 13 connection: `replay`, which the ask of that
/// name runs, a verb's run of machine A. It is no verb of the `verb` ask.
const REPLAY_LINES: [&str; 1] = ["replay"];

/// **Version 14's one line** (section 8.22), named after `replay` in a grants
/// answer of a version 14 connection: `keep-save-points`, which
/// `keep_save_points` runs, a verb's run of machine A. It is no verb of the
/// `verb` ask.
const KEEP_LINES: [&str; 1] = ["keep-save-points"];

/// **Version 15's two lines** (section 8.23), named after `keep-save-points`
/// in a grants answer of a version 15 connection: `fork` and `end-fork`,
/// which the asks `fork` and `end_fork` run, each a verb's run of machine A.
/// Neither is a verb of the `verb` ask.
const FORK_LINES: [&str; 2] = [FORK, "end-fork"];

/// The root line that `fork` runs.
const FORK: &str = "fork";

/// `read-loop`'s line for the list, the `loops` ask's.
const LIST_LINE: &str = r#"{"list":{}}"#;

/// A held turn's `run` or `turn`, section 8.17: 1 to 256 bytes, no control
/// character.
const HOLD_PART_BOUND: usize = weaver_types::conversation::HOLD_PART_BOUND;

/// A `restore_named`'s save point, section 8.12: a published name or a
/// 64-hex digest, at most 255 bytes, the root program's bound on the name.
const SAVE_POINT_BOUND: usize = 255;

/// A `gate_adopt`'s bytes, section 8.11: 1 to 65536, the bound `gate-con
/// adopt` reads its answer within.
const GATE_FRAME_BOUND: usize = 65_536;

/// A frame's bytes, section 8.9: 1 to 262144, the root program's bound on
/// the wire file.
const FRAME_BOUND: usize = 262_144;

/// An `install_prompt`'s bytes, section 8.12: 1 to 32768 (#743), the prompt
/// bound counted raw. The root program counts it escaped as the enter
/// carries it, and judges the characters, which the service does not.
const PROMPT_FRAME_BOUND: usize = 32_768;

/// A `seed_state`'s bytes, section 8.14: 1 to 262144, the root program's
/// bound on the state form. The service judges neither the object nor the
/// digest.
const STATE_FRAME_BOUND: usize = 262_144;

/// A `lay_schema`'s bytes, section 8.16: 1 to 65536, the schema file's
/// bound. The service judges neither the digest nor the bytes.
const SCHEMA_FRAME_BOUND: usize = weaver_types::SCHEMA_FILE_BOUND;

/// The eight verbs, in the order a grants answer names them (section 8.3).
const VERBS: [&str; 8] = [
    "show",
    "validate",
    "load",
    "unload",
    "stop",
    "save-point",
    "restore",
    "force-unload",
];

/// Section 8.7's limits.
const LINE_BOUND: usize = 4096;
const CONTROL_PER_AGENT: usize = 8;
const CONNECTIONS: usize = 1024;
const OBJECT_BOUND: usize = 64 * 1024;
const STDERR_KEPT: usize = 16 * 1024;
const LOG_LINE_BOUND: usize = 8 * 1024;
const LOG_UNSENT: usize = 1024 * 1024;

/// The fixed places of the production service.
const SUDO: &str = "/usr/bin/sudo";
/// **The one base the service serves**: the root program it runs through
/// sudo reads only this one, sudo stripping `WEAVER_ADMIN_CONFIG`, so an agent
/// under another base is no agent here. `create-agent.sh` warns of it when it
/// makes one.
const DEFAULT_BASE: &str = "/etc/weaver/admin";
const CONNECTOR: &str = "weaver-admincon";
const CHILD_PATH: &str = "/usr/sbin:/usr/bin:/sbin:/bin";

/// **How long the service waits for a descendant that holds the root
/// program's output pipes after it exits.** The root program's own bytes are
/// in the pipe by its exit, so this bounds only a process it left holding the
/// pipe, never what it wrote.
const PIPE_DRAIN: Duration = Duration::from_secs(1);

/// Section 8.7's waits, fixed in production. The test constructor shortens
/// them.
#[derive(Clone, Copy)]
struct Timing {
    /// The opening line's arrival, from the connect: 10 seconds.
    opening: Duration,
    /// The log's judging, from the opening line: 8 seconds.
    judge_cut: Duration,
    /// A trace connection's `from`, from its `open`: 10 seconds (section 8.7).
    trace_from: Duration,
    /// A trace connection's first `idle` after anything it sent, after this
    /// long with nothing sent: [`EARLY_IDLE`] (section 8.5.3).
    early_idle: Duration,
    /// Each `idle` after that one, while still nothing is sent: 5 seconds
    /// (section 8.5.3).
    idle: Duration,
    /// The stop's wait for the connector to take every line held: 30 seconds
    /// (`weaver-admin-Spec` section 5).
    stop_wait: Duration,
    /// An intake's wait for the agent's run whose worker has closed to end
    /// before `busy` is answered: 5 seconds, inside the start step's 10 for
    /// its answer (section 8.2).
    intake_wait: Duration,
    /// A grant's read, or every read of a grants ask, from the ask: 10 seconds.
    grant: Duration,
    /// An `install_loop`'s or a `gate_adopt`'s bytes, from its line: 10
    /// seconds (sections 8.9 and 8.11).
    frame: Duration,
    /// A send on a control connection, written whole from its first byte:
    /// 10 seconds (section 8.7).
    send: Duration,
    /// A series' last byte, from its `started`: 120 seconds (section 8.20).
    series: Duration,
    /// An `install-loop`'s or a `gate-adopt`'s input, fed whole from the
    /// root program's start:
    /// 30 seconds, the root program's own bound on reading it (section 8.7).
    feed: Duration,
    /// How often a log connection looks at its file, inside section 8.6's 1 second.
    log_tick: Duration,
    /// How long a log connector may take no byte while 1 MiB stands unsent
    /// before it is one that does not read: section 8.6's 1 second, the
    /// most a line appended may wait to reach the connection.
    log_stall: Duration,
}

/// **How soon the service says that a reader has caught up.** A verb waits for
/// that word, so a person waits with it. It is longer than the time between the
/// lines of one act, so a running answer does not bring one after each line.
const EARLY_IDLE: Duration = Duration::from_millis(250);

const PRODUCTION: Timing = Timing {
    opening: Duration::from_secs(10),
    judge_cut: Duration::from_secs(8),
    trace_from: Duration::from_secs(10),
    early_idle: EARLY_IDLE,
    idle: Duration::from_secs(5),
    stop_wait: Duration::from_secs(30),
    intake_wait: Duration::from_secs(5),
    grant: Duration::from_secs(10),
    frame: Duration::from_secs(10),
    send: SEND_BOUND,
    series: Duration::from_secs(120),
    feed: Duration::from_secs(30),
    log_tick: Duration::from_millis(100),
    log_stall: Duration::from_secs(1),
};

/// A run machine A holds (section 8.8).
struct Run {
    id: String,
    verb: &'static str,
    started_ms: Option<u64>,
}

/// Machine A and the per-agent bounds, one per agent named at the service.
#[derive(Default)]
struct Agent {
    standing: Vec<Run>,
    /// The last final line of a run that ended, a `show` or a `read-loop`
    /// excepted, kept in both renderings (section 8.15).
    ended: Option<Ended>,
    control: usize,
    log_generation: u64,
    /// The agent's feed, its setting and size, its intake and its trace
    /// connection (section 8.5).
    trace: feed::Trace,
    /// The feed of the agent's forks (section 8.5.6), the same whole, with
    /// its own numbers, buffer, intake and connection.
    side: feed::Trace,
}

/// **A run's final line as each version renders it** (section 8.15): with
/// the run's time for a connection of version 7 or later, without it below.
struct Ended {
    timed: String,
    untimed: String,
}

impl Ended {
    fn at(&self, version: u64) -> &str {
        if version >= TIMED {
            &self.timed
        } else {
            &self.untimed
        }
    }
}

type Ids = Box<dyn Fn() -> std::io::Result<String> + Send + Sync>;
type Clock = Box<dyn Fn() -> u64 + Send + Sync>;
/// The whole milliseconds since a monotonic reading, rounded down.
type Elapsed = Box<dyn Fn(Instant) -> u64 + Send + Sync>;
type Job = Box<dyn FnOnce() + Send>;
/// Starts a named thread, or answers why the OS would not.
type Spawn = Box<dyn Fn(&'static str, Job) -> std::io::Result<()> + Send + Sync>;

fn spawn_thread(name: &'static str, job: Job) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(job)
        .map(|_| ())
}

struct Service {
    /// The sudo the service runs, `/usr/bin/sudo` in production.
    sudo: PathBuf,
    /// The root program's path as each agent's rule names it.
    admin: PathBuf,
    /// The base the agents' roots stand under.
    base: PathBuf,
    /// The owner the agent's root, its keys and its `admin.log` must have: root.
    root_owner: u32,
    /// The connector account's uid, which opens `control`, `trace` and `log`.
    connector_uid: u32,
    /// Root's uid, which opens `intake` alone (section 8.1): 0 in production.
    intake_uid: u32,
    /// The ceiling on every agent's buffer, `--trace-buffer` (section 8.5.2).
    ceiling: u64,
    /// The buffer's numbers, `feed::SIZES` in production.
    sizes: feed::Sizes,
    /// Woken at every change to a feed, its setting or its connections.
    changed: std::sync::Condvar,
    /// Set at `SIGTERM`: no intake opens after it.
    stopping: AtomicBool,
    /// The service's own uid, the weaver-admin account's, which section 8.6's
    /// `through_service` reads.
    own_uid: u32,
    /// Drawn at each start of the service's own (section 8.4).
    instance: String,
    timing: Timing,
    connections_bound: usize,
    /// The send buffer a log connection is set to: `None` in production,
    /// where the system's default stands. A test sets it, so how much the
    /// queue holds past the socket does not rest on the host's defaults.
    log_send_buffer: Option<usize>,
    /// The send buffer an intake is set to, as the log's: `None` in
    /// production. A test sets it small, so a worker that stops reading fills
    /// it with few flow lines.
    intake_send_buffer: Option<usize>,
    /// The send buffer a trace connection is set to, as the log's: `None` in
    /// production. A test sets it small, so a connector that stops reading
    /// leaves the sender inside a line.
    trace_send_buffer: Option<usize>,
    /// The send buffer a control connection is set to, as the log's: `None`
    /// in production. A test sets it, so whether a send can wait on its
    /// connector does not rest on the host's defaults.
    control_send_buffer: Option<usize>,
    ids: Ids,
    clock: Clock,
    /// How a run's `elapsed_ms` is read from its start (section 8.15): the
    /// service's own monotonic clock in production, a fixed value in a test.
    elapsed: Elapsed,
    /// How a drain worker is started, `spawn_thread` in production.
    spawn: Spawn,
    log: Mutex<Box<dyn Write + Send>>,
    agents: Mutex<HashMap<String, Agent>>,
    connections: AtomicUsize,
}

fn monotonic_ms_since(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn main() -> std::process::ExitCode {
    // **`SIGTERM` is blocked in every thread before any starts**, and one
    // thread takes it (`weaver-admin-Spec` section 5). A root program started
    // through sudo does not inherit the mask: the standard library empties it
    // in every child.
    let mut term = nix::sys::signal::SigSet::empty();
    term.add(nix::sys::signal::Signal::SIGTERM);
    if let Err(e) = term.thread_block() {
        eprintln!("weaver-admin-service: SIGTERM cannot be blocked: {e}");
        return std::process::ExitCode::FAILURE;
    }
    let listener = match take_listener() {
        Ok(listener) => listener,
        Err(detail) => {
            eprintln!("weaver-admin-service: {detail}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let service = match Service::production() {
        Ok(service) => service,
        Err(detail) => {
            eprintln!("weaver-admin-service: {detail}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let service = Arc::new(service);
    service.started();
    let stopping = Arc::clone(&service);
    let stopper = std::thread::Builder::new()
        .name("stop".into())
        .spawn(move || {
            while term.wait() != Ok(nix::sys::signal::Signal::SIGTERM) {}
            stopping.stop_intakes();
            stopping.finish_stop(stopping.timing.stop_wait);
        });
    if let Err(e) = stopper {
        eprintln!("weaver-admin-service: the stop's thread does not start: {e}");
        return std::process::ExitCode::FAILURE;
    }
    let error = serve(service, listener);
    eprintln!("weaver-admin-service: the socket stopped accepting: {error}");
    std::process::ExitCode::FAILURE
}

/// **The socket systemd made**, at descriptor 3, judged a listening Unix
/// stream socket and kept close-on-exec, so no root program inherits it.
fn take_listener() -> Result<UnixListener, String> {
    let pid = std::env::var("LISTEN_PID")
        .ok()
        .and_then(|v| v.parse::<u32>().ok());
    let fds = std::env::var("LISTEN_FDS").ok();
    if pid != Some(std::process::id()) || fds.as_deref() != Some("1") {
        return Err(
            "no socket is handed: LISTEN_PID and LISTEN_FDS=1 name none for this process".into(),
        );
    }
    // SAFETY: fcntl on a number this process may hold.
    let flags = unsafe { nix::libc::fcntl(LISTENER_FD, nix::libc::F_GETFD) };
    // SAFETY: as above, on a number that holds a descriptor.
    if flags == -1
        || unsafe {
            nix::libc::fcntl(
                LISTENER_FD,
                nix::libc::F_SETFD,
                flags | nix::libc::FD_CLOEXEC,
            )
        } == -1
    {
        return Err("descriptor 3 is not open".into());
    }
    // SAFETY: descriptor 3 is open, handed to this process, and owned by nothing else.
    let fd = unsafe { OwnedFd::from_raw_fd(LISTENER_FD) };
    use nix::sys::socket::{
        AddressFamily, SockType, SockaddrLike, UnixAddr, getsockname, getsockopt, sockopt,
    };
    let stream = getsockopt(&fd, sockopt::SockType).map(|t| t == SockType::Stream);
    let listening = getsockopt(&fd, sockopt::AcceptConn);
    let unix =
        getsockname::<UnixAddr>(fd.as_raw_fd()).map(|a| a.family() == Some(AddressFamily::Unix));
    match (stream, listening, unix) {
        (Ok(true), Ok(true), Ok(true)) => Ok(UnixListener::from(fd)),
        _ => Err("descriptor 3 is not a listening Unix stream socket".into()),
    }
}

impl Service {
    fn production() -> Result<Service, String> {
        let own_uid = nix::unistd::getuid().as_raw();
        if own_uid == 0 {
            return Err(
                "the service runs under the weaver-admin account, never as root, where every grant read answers granted"
                    .into(),
            );
        }
        let connector_uid = match nix::unistd::User::from_name(CONNECTOR) {
            Ok(Some(user)) => user.uid.as_raw(),
            _ => {
                return Err(format!(
                    "the admin connector's account {CONNECTOR} does not resolve"
                ));
            }
        };
        // **The root program's path is the one the rule names**:
        // `create-agent.sh` writes the rule with the resolved path of the
        // `weaver-admin` beside this binary, so the service resolves the same.
        let exe = std::env::current_exe().map_err(|e| format!("its own path is unread: {e}"))?;
        let beside = exe
            .parent()
            .ok_or("its own path has no directory")?
            .join("weaver-admin");
        let admin = std::fs::canonicalize(&beside).map_err(|e| {
            format!(
                "the root program {} does not resolve: {e}",
                beside.display()
            )
        })?;
        let instance = random::random_hex(8).map_err(|e| format!("no instance is drawn: {e}"))?;
        let args: Vec<String> = std::env::args().skip(1).collect();
        let ceiling = feed::ceiling_from(&args, feed::SIZES)?;
        Ok(Service {
            sudo: PathBuf::from(SUDO),
            admin,
            base: PathBuf::from(DEFAULT_BASE),
            root_owner: 0,
            connector_uid,
            intake_uid: 0,
            ceiling,
            sizes: feed::SIZES,
            changed: std::sync::Condvar::new(),
            stopping: AtomicBool::new(false),
            own_uid,
            instance,
            timing: PRODUCTION,
            connections_bound: CONNECTIONS,
            log_send_buffer: None,
            intake_send_buffer: None,
            trace_send_buffer: None,
            control_send_buffer: None,
            ids: Box::new(|| random::random_hex(8)),
            clock: Box::new(wall_ms),
            elapsed: Box::new(monotonic_ms_since),
            spawn: Box::new(spawn_thread),
            log: Mutex::new(Box::new(std::io::stderr())),
            agents: Mutex::new(HashMap::new()),
            connections: AtomicUsize::new(0),
        })
    }

    /// **The open-file limit the service runs under**, one `started` line at
    /// start: the unit sets `LimitNOFILE=8192:8192` (deploy/units), and a unit
    /// laid without that line shows here as the kernel's default, under which
    /// the 1024 connections of section 8.1 cannot all stand.
    fn started(&self) {
        let mut limit = nix::libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: getrlimit writes one rlimit into the struct it is handed.
        let read = unsafe { nix::libc::getrlimit(nix::libc::RLIMIT_NOFILE, &mut limit) } == 0;
        let named = |value: nix::libc::rlim_t| {
            if !read {
                js("unread")
            } else if value == nix::libc::RLIM_INFINITY {
                js("unlimited")
            } else {
                value.to_string()
            }
        };
        self.record(
            "started",
            &[
                ("nofile_soft", named(limit.rlim_cur)),
                ("nofile_hard", named(limit.rlim_max)),
            ],
        );
    }

    /// **The service's own log**: one JSON line per event, to its standard
    /// error, which the unit hands the journal. It names refused peers, keeps
    /// sudo's standard error for every grant read that did not answer granted,
    /// and holds one line per run with its principal (section 8.4).
    fn record(&self, event: &str, fields: &[(&str, String)]) {
        let mut pairs = vec![
            ("wall_ms", wall_ms().to_string()),
            ("actor", js("service")),
            ("event", js(event)),
        ];
        pairs.extend(fields.iter().map(|(k, v)| (*k, v.clone())));
        let mut line = object(&pairs);
        line.push('\n');
        if let Ok(mut log) = self.log.lock() {
            let _ = log.write_all(line.as_bytes());
            let _ = log.flush();
        }
    }

    /// The `open` line, naming the version the connection opened at.
    fn open_line(&self, version: u64) -> String {
        message(
            "open",
            &[
                ("version", version.to_string()),
                ("instance", js(&self.instance)),
            ],
        )
    }

    /// **An agent's entry is made only for an agent that exists**: one whose
    /// root stands as a folder under the base. A well-formed name of no agent
    /// is answered from an empty entry that is not kept, so it leaves nothing
    /// behind in the map.
    fn with_agent<T>(&self, agent: &str, f: impl FnOnce(&mut Agent) -> T) -> T {
        let mut agents = self.agents.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(entry) = agents.get_mut(agent) {
            return f(entry);
        }
        if self.agent_exists(agent) {
            return f(agents.entry(agent.to_string()).or_default());
        }
        f(&mut Agent::default())
    }

    fn agent_exists(&self, agent: &str) -> bool {
        std::fs::symlink_metadata(self.base.join(agent)).is_ok_and(|m| m.is_dir())
    }
}

// ---------------------------------------------------------------------------
// Lines
// ---------------------------------------------------------------------------

/// A string as JSON text.
fn js(text: &str) -> String {
    Value::from(text).to_string()
}

/// An object from members already rendered as JSON text, in the order given,
/// so every line the service sends has one byte form.
fn object(pairs: &[(&str, String)]) -> String {
    let body: Vec<String> = pairs
        .iter()
        .map(|(k, v)| format!("{}:{v}", js(k)))
        .collect();
    format!("{{{}}}", body.join(","))
}

/// An externally tagged message: `{"<tag>":{...}}`.
fn message(tag: &str, pairs: &[(&str, String)]) -> String {
    format!("{{{}:{}}}", js(tag), object(pairs))
}

/// A refusal of the service's own, section 8.2: always this line.
struct Refusal {
    word: &'static str,
    detail: String,
    extra: Option<(&'static str, String)>,
}

impl Refusal {
    fn new(word: &'static str, detail: impl Into<String>) -> Self {
        Refusal {
            word,
            detail: detail.into(),
            extra: None,
        }
    }

    fn line(&self) -> String {
        let mut pairs = vec![("word", js(self.word)), ("detail", js(&self.detail))];
        if let Some((k, v)) = &self.extra {
            pairs.push((k, v.clone()));
        }
        message("refused", &pairs)
    }
}

fn send(stream: &mut UnixStream, line: &str) -> std::io::Result<()> {
    let mut bytes = Vec::with_capacity(line.len() + 1);
    bytes.extend_from_slice(line.as_bytes());
    bytes.push(b'\n');
    stream.write_all(&bytes)
}

/// A send's bound, section 8.7: 10 seconds from its first byte.
const SEND_BOUND: Duration = Duration::from_secs(10);

/// **A send written whole within its bound, or the connection closed**
/// (section 8.7): a connector that stops reading holds its place no longer
/// than the bound, whatever the send's size.
fn write_within(stream: &mut UnixStream, bytes: &[u8], bound: Duration) -> std::io::Result<()> {
    let deadline = Instant::now() + bound;
    let mut rest = bytes;
    let written = loop {
        if rest.is_empty() {
            break Ok(());
        }
        let left = match deadline.checked_duration_since(Instant::now()) {
            Some(left) if !left.is_zero() => left,
            _ => break Err(std::io::ErrorKind::TimedOut.into()),
        };
        if let Err(e) = stream.set_write_timeout(Some(left)) {
            break Err(e);
        }
        match stream.write(rest) {
            Ok(0) => break Err(std::io::ErrorKind::WriteZero.into()),
            Ok(n) => rest = &rest[n..],
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => break Err(e),
        }
    };
    let _ = stream.set_write_timeout(None);
    if written.is_err() {
        let _ = stream.shutdown(std::net::Shutdown::Both);
    }
    written
}

/// One line, its newline added, written within `bound`.
fn send_within(stream: &mut UnixStream, line: &str, bound: Duration) -> std::io::Result<()> {
    let mut bytes = Vec::with_capacity(line.len() + 1);
    bytes.extend_from_slice(line.as_bytes());
    bytes.push(b'\n');
    write_within(stream, &bytes, bound)
}

/// Sends a refusal, within the send's bound, and closes the connection.
fn refuse(stream: UnixStream, refusal: Refusal) {
    refuse_within(stream, refusal, SEND_BOUND);
}

/// Sends a refusal within `bound`, a control connection's own, and closes
/// the connection.
fn refuse_within(mut stream: UnixStream, refusal: Refusal, bound: Duration) {
    let _ = send_within(&mut stream, &refusal.line(), bound);
    let _ = stream.shutdown(std::net::Shutdown::Both);
}

/// **Removes the whitespace outside strings** from one JSON value's text and
/// nothing else, so an object the root program printed travels as it printed
/// it, member order and number text kept, on one line.
fn compact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut inside, mut escaped) = (false, false);
    for c in text.chars() {
        if inside {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                inside = false;
            }
        } else if c == '"' {
            inside = true;
            out.push(c);
        } else if !matches!(c, ' ' | '\t' | '\n' | '\r') {
            out.push(c);
        }
    }
    out
}

enum LineError {
    TooLong,
    Late,
    Closed,
}

/// **One line of at most 4096 bytes with its newline**, from `pending` and
/// then the stream, by `deadline` where one is given. Bytes past the line stay
/// in `pending`.
fn read_line(
    stream: &mut UnixStream,
    pending: &mut Vec<u8>,
    deadline: Option<Instant>,
) -> Result<Vec<u8>, LineError> {
    loop {
        if let Some(at) = pending.iter().position(|b| *b == b'\n') {
            if at + 1 > LINE_BOUND {
                return Err(LineError::TooLong);
            }
            let mut line: Vec<u8> = pending.drain(..=at).collect();
            line.pop();
            return Ok(line);
        }
        if pending.len() >= LINE_BOUND {
            return Err(LineError::TooLong);
        }
        let wait = match deadline {
            None => None,
            Some(at) => match at.checked_duration_since(Instant::now()) {
                Some(left) if !left.is_zero() => Some(left),
                _ => return Err(LineError::Late),
            },
        };
        if stream.set_read_timeout(wait).is_err() {
            return Err(LineError::Closed);
        }
        let mut chunk = [0_u8; LINE_BOUND];
        match stream.read(&mut chunk) {
            Ok(0) => return Err(LineError::Closed),
            Ok(n) => pending.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e)
                if deadline.is_some()
                    && matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
            {
                return Err(LineError::Late);
            }
            Err(_) => return Err(LineError::Closed),
        }
    }
}

// ---------------------------------------------------------------------------
// Admission and the opening line
// ---------------------------------------------------------------------------

fn peer_uid(stream: &UnixStream) -> Option<u32> {
    nix::sys::socket::getsockopt(stream, nix::sys::socket::sockopt::PeerCredentials)
        .ok()
        .map(|c| c.uid())
}

/// A connection's place in the service's bound of section 8.1.
struct Slot(Arc<Service>);

impl Slot {
    fn take(service: &Arc<Service>) -> Option<Slot> {
        service
            .connections
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                (n < service.connections_bound).then_some(n + 1)
            })
            .ok()
            .map(|_| Slot(Arc::clone(service)))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.connections.fetch_sub(1, Ordering::SeqCst);
    }
}

/// **The accept loop**: the peer judged by its uid before any byte is read
/// or sent, then the service's bound, then a thread per connection.
fn serve(service: Arc<Service>, listener: UnixListener) -> std::io::Error {
    loop {
        let stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::Interrupted | std::io::ErrorKind::ConnectionAborted
                ) =>
            {
                continue;
            }
            Err(e)
                if matches!(
                    e.raw_os_error(),
                    Some(
                        nix::libc::EMFILE
                            | nix::libc::ENFILE
                            | nix::libc::ENOBUFS
                            | nix::libc::ENOMEM
                    )
                ) =>
            {
                service.record("accept_refused", &[("detail", js(&e.to_string()))]);
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return e,
        };
        let peer = match peer_uid(&stream) {
            Some(uid) if uid == service.connector_uid || uid == service.intake_uid => Peer {
                connector: uid == service.connector_uid,
                root: uid == service.intake_uid,
            },
            Some(uid) => {
                service.record("refused_peer", &[("peer_uid", uid.to_string())]);
                continue;
            }
            None => {
                service.record(
                    "refused_peer",
                    &[("detail", js("its credentials are unread"))],
                );
                continue;
            }
        };
        let Some(slot) = Slot::take(&service) else {
            refuse(
                stream,
                Refusal::new("full", "the service holds its bound of connections"),
            );
            continue;
        };
        let accepted = Instant::now();
        let spawned = std::thread::Builder::new()
            .name("connection".into())
            .spawn(move || {
                let service = Arc::clone(&slot.0);
                connection(&service, stream, accepted, peer);
                drop(slot);
            });
        if let Err(e) = spawned {
            service.record("thread_refused", &[("detail", js(&e.to_string()))]);
        }
    }
}

/// **Who the peer is** (section 8.1): the connector's uid opens `control`,
/// `trace` and `log`, root's opens `intake` alone. A test's one uid is both.
#[derive(Clone, Copy)]
struct Peer {
    connector: bool,
    root: bool,
}

impl Peer {
    /// The purposes this peer may open at `version`.
    fn purposes(self, version: u64) -> Vec<&'static str> {
        let mut list = Vec::new();
        if self.connector {
            list.extend(PURPOSES);
            if version >= SIDE {
                list.push("side-trace");
            }
        }
        if self.root && version >= FEED {
            list.push("intake");
            if version >= SIDE {
                list.push("side-intake");
            }
        }
        list
    }
}

struct Opening {
    purpose: &'static str,
    agent: String,
    version: u64,
}

/// **The opening line judged**, section 8.2, in the order of its table:
/// shape and version, then a version above this one, then the purpose, then
/// the name. Each uid's opening of another's purpose is `purpose_unknown`
/// (section 8.1), its `purposes` the peer's own at the version named.
fn judge_opening(line: &[u8], peer: Peer) -> Result<Opening, Refusal> {
    let malformed = |detail: &str| Refusal::new("opening_malformed", detail);
    let value: Value =
        serde_json::from_slice(line).map_err(|_| malformed("the line does not parse"))?;
    let Value::Object(top) = value else {
        return Err(malformed("the line is not an object"));
    };
    let body = match (top.len(), top.get("weaver_admin")) {
        (1, Some(Value::Object(body))) => body,
        _ => return Err(malformed("the line's one member is not weaver_admin")),
    };
    let version = body
        .get("version")
        .and_then(Value::as_u64)
        .filter(|v| *v >= 1)
        .ok_or_else(|| malformed("the version is not a positive integer"))?;
    let purpose = body
        .get("purpose")
        .and_then(Value::as_str)
        .ok_or_else(|| malformed("the line lacks its purpose"))?;
    let agent = body
        .get("agent")
        .and_then(Value::as_str)
        .ok_or_else(|| malformed("the line lacks its agent"))?;
    if version > VERSION || version == UNSPOKEN {
        let mut refusal = Refusal::new(
            "version_unknown",
            format!("this service speaks versions 1 to {VERSION} but {UNSPOKEN}"),
        );
        refusal.extra = Some(("versions", versions()));
        return Err(refusal);
    }
    let purposes = peer.purposes(version);
    let Some(purpose) = purposes.iter().copied().find(|p| *p == purpose) else {
        let mut refusal = Refusal::new(
            "purpose_unknown",
            format!("the purpose is not one of version {version}'s"),
        );
        let list: Vec<String> = purposes.iter().map(|p| js(p)).collect();
        refusal.extra = Some(("purposes", format!("[{}]", list.join(","))));
        return Err(refusal);
    };
    if !name_rule::well_formed(agent) {
        return Err(Refusal::new(
            "name_refused",
            "the name fails the root program's rule",
        ));
    }
    Ok(Opening {
        purpose,
        agent: agent.to_string(),
        version,
    })
}

fn connection(service: &Arc<Service>, mut stream: UnixStream, accepted: Instant, peer: Peer) {
    let mut pending = Vec::new();
    let line = match read_line(
        &mut stream,
        &mut pending,
        Some(accepted + service.timing.opening),
    ) {
        Ok(line) => line,
        Err(LineError::Late) => {
            return refuse(
                stream,
                Refusal::new(
                    "opening_late",
                    "no complete line within 10 seconds of the connect",
                ),
            );
        }
        Err(LineError::TooLong) => {
            return refuse(
                stream,
                Refusal::new("opening_malformed", "the line is past 4096 bytes"),
            );
        }
        Err(LineError::Closed) => {
            return refuse(
                stream,
                Refusal::new("opening_malformed", "the line ends without a newline"),
            );
        }
    };
    let arrived = Instant::now();
    let opening = match judge_opening(&line, peer) {
        Ok(opening) => opening,
        Err(refusal) => return refuse(stream, refusal),
    };
    let _ = stream.set_read_timeout(None);
    let at = |which| feed::At {
        agent: &opening.agent,
        which,
    };
    match opening.purpose {
        "control" => control(service, stream, &opening.agent, opening.version, pending),
        "log" => log(
            service,
            stream,
            &opening.agent,
            opening.version,
            pending,
            arrived,
        ),
        "intake" => feed::intake(
            service,
            stream,
            at(feed::Which::Own),
            opening.version,
            pending,
        ),
        "side-intake" => feed::intake(
            service,
            stream,
            at(feed::Which::Side),
            opening.version,
            pending,
        ),
        "side-trace" => feed::trace(
            service,
            stream,
            at(feed::Which::Side),
            opening.version,
            pending,
        ),
        _ if opening.version >= FEED => feed::trace(
            service,
            stream,
            at(feed::Which::Own),
            opening.version,
            pending,
        ),
        _ => refuse(
            stream,
            Refusal::new(
                "relay_unreachable",
                "the relay is retired: the trace is the feed of version 11",
            ),
        ),
    }
}

// ---------------------------------------------------------------------------
// The agent's root
// ---------------------------------------------------------------------------

/// Opens a path without following a link at its last component.
fn open_nofollow(path: &Path, extra: nix::libc::c_int) -> std::io::Result<std::fs::File> {
    let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes())
        .map_err(std::io::Error::other)?;
    let flags = nix::libc::O_RDONLY | nix::libc::O_NOFOLLOW | nix::libc::O_CLOEXEC | extra;
    // SAFETY: open with a NUL-terminated path.
    let fd = unsafe { nix::libc::open(c_path.as_ptr(), flags) };
    if fd == -1 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: the number was just opened and is owned by nothing else.
    Ok(std::fs::File::from(unsafe { OwnedFd::from_raw_fd(fd) }))
}

impl Service {
    /// **One key of the agent's root**, `<base>/<agent>/<key>`, read only from
    /// a root and a file that are root's and that no other principal can
    /// write, as the root program admits a root (`weaver-admin-Spec` section
    /// 9): a value names where the service dials and what it reads.
    fn agent_key(&self, agent: &str, key: &str) -> Result<PathBuf, String> {
        let root = self.base.join(agent);
        let held = |m: &std::fs::Metadata| m.uid() == self.root_owner && m.mode() & 0o022 == 0;
        match std::fs::symlink_metadata(&root) {
            Ok(m) if m.is_dir() && held(&m) => {}
            Ok(_) => {
                return Err(format!(
                    "the agent's root {} is not root's alone",
                    root.display()
                ));
            }
            Err(e) => {
                return Err(format!(
                    "the agent's root {} is unread: {e}",
                    root.display()
                ));
            }
        }
        let path = root.join(key);
        let mut file =
            open_nofollow(&path, 0).map_err(|e| format!("{} is unread: {e}", path.display()))?;
        let meta = file
            .metadata()
            .map_err(|e| format!("{} is unread: {e}", path.display()))?;
        if !meta.is_file() || !held(&meta) {
            return Err(format!("{} is not root's alone", path.display()));
        }
        let mut text = String::new();
        (&mut file)
            .take(LINE_BOUND as u64)
            .read_to_string(&mut text)
            .map_err(|e| format!("{} is unread: {e}", path.display()))?;
        // **Trimmed as the root program trims its keys** (`main.rs`,
        // `load_service_config_from`), so the two name one path.
        let value = PathBuf::from(text.trim());
        if value.is_absolute() {
            Ok(value)
        } else {
            Err(format!("{} names no absolute path", path.display()))
        }
    }
}

// ---------------------------------------------------------------------------
// Control: the grants, a verb, the run
// ---------------------------------------------------------------------------

enum Ask {
    Grants,
    Verb {
        verb: &'static str,
        principal: String,
    },
    Run,
    /// Version 2's `install_loop`, version 3's `gate_adopt`, version 4's
    /// `install_prompt`, version 6's `seed_state` or version 8's
    /// `install_state` or `lay_schema`: the frame's line judged, its bytes to
    /// come, for the root line `line`, `form` what else the root program's
    /// line names.
    Framed {
        line: &'static str,
        length: usize,
        sha256: String,
        principal: String,
        form: FrameForm,
    },
    /// Version 2's `loop`, version 3's `gate_request`, version 4's
    /// `prompt` or `save_points`, or version 5's `check_model`: the root line
    /// `line`, a verb ask in everything else.
    RootLine {
        line: &'static str,
        principal: String,
    },
    /// Version 4's `restore_named`, the verb `restore` with the one line
    /// `{"save_point":"<value>"}`, version 9's `held_turn`, the line of its
    /// answer with `{"run":"<run>","turn":"<turn>"}`, or version 9's
    /// `set_conversation`, `set-conversation` with
    /// `{"channel":P,"conversation":"<c>"}`: the root line `line`, its
    /// standard input the one line `said` and the end of input.
    Lined {
        line: &'static str,
        said: String,
        principal: String,
    },
    /// Version 13's `replay` (section 8.21) or version 15's `fork` (section
    /// 8.23): the root line `line`, its standard input the line `said`, then
    /// `frames` frames as the connector sends them, one at a time.
    Series {
        line: &'static str,
        said: String,
        frames: u64,
        principal: String,
    },
    /// Version 11's `trace_full` (section 8.5.4): the setting and the size
    /// asked, each optional, the size judged against the ceiling where the
    /// ceiling is known. It runs no root line, and no grant names it.
    TraceFull {
        on_full: Option<feed::OnFull>,
        buffer: Option<Value>,
    },
}

/// **What the root program's frame line names beside the count and the
/// digest** (sections 8.9, 8.14 and 8.16).
#[derive(Debug, Clone, PartialEq, Eq)]
enum FrameForm {
    /// `{"length":N,"sha256":"<hex>"}` alone.
    Plain,
    /// `,"form":"state"`, the state form of sections 8.14 and 8.16.
    State,
    /// `,"form":"schema","version":V,"origin":"<string>"`, a `lay_schema`'s,
    /// then `,"routes":"required"` where the connection is of version 9 or
    /// later (section 8.16).
    Schema {
        version: u64,
        origin: String,
        routes: bool,
    },
    /// `,"form":"tables"`, an `install_tables`'s (section 8.18).
    Tables,
    /// `,"name":"<name>"` then, where the ask named one,
    /// `,"max_decodes":C`, an `install_loop`'s (section 8.9, version 10).
    Loop {
        name: String,
        max_decodes: Option<u64>,
    },
}

impl FrameForm {
    /// The members the root program's line carries after the digest.
    fn members(&self) -> String {
        match self {
            FrameForm::Plain => String::new(),
            FrameForm::State => r#","form":"state""#.into(),
            FrameForm::Schema {
                version,
                origin,
                routes,
            } => {
                format!(
                    r#","form":"schema","version":{version},"origin":{}{}"#,
                    js(origin),
                    if *routes {
                        r#","routes":"required""#
                    } else {
                        ""
                    }
                )
            }
            FrameForm::Tables => r#","form":"tables""#.into(),
            FrameForm::Loop { name, max_decodes } => {
                let mut members = format!(r#","name":{}"#, js(name));
                if let Some(cap) = max_decodes {
                    members.push_str(&format!(r#","max_decodes":{cap}"#));
                }
                members
            }
        }
    }
}

/// An ask judged: one that closes the connection, or one that leaves it standing.
enum Judged {
    Close(Refusal),
    Stand(Refusal),
}

/// **A principal is a claim for the record** (section 8.4): judged for its
/// shape alone, rendered for the service's own log, and passed nowhere else.
fn judge_principal(value: Option<&Value>) -> Option<String> {
    let Some(Value::Object(p)) = value else {
        return None;
    };
    match (p.get("kind").and_then(Value::as_str), p.len()) {
        (Some("server"), 1) => Some(object(&[("kind", js("server"))])),
        (Some("person"), 2) => {
            let id = p.get("person_id").and_then(Value::as_str)?;
            let hex = id.strip_prefix("pe-")?;
            (hex.len() == 16
                && hex
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
            .then(|| object(&[("kind", js("person")), ("person_id", js(id))]))
        }
        _ => None,
    }
}

/// **Whether every object in `line` names each member once**, at any depth,
/// for a line that already parsed: each key read as JSON, escapes decoded,
/// so `"\u0061nswer"` is `answer`, where `serde_json`'s parse keeps the last
/// of two.
fn members_once(line: &[u8]) -> bool {
    // One entry per open container: an object's names, or none for an array.
    let mut open: Vec<Option<std::collections::HashSet<String>>> = Vec::new();
    let mut key_next = false;
    let mut at = 0;
    while let Some(&byte) = line.get(at) {
        match byte {
            b'{' => {
                open.push(Some(std::collections::HashSet::new()));
                key_next = true;
            }
            b'[' => {
                open.push(None);
                key_next = false;
            }
            b'}' | b']' => {
                open.pop();
                key_next = false;
            }
            b',' => key_next = matches!(open.last(), Some(Some(_))),
            b'"' => {
                let mut end = at + 1;
                loop {
                    match line.get(end) {
                        Some(b'"') => break,
                        Some(b'\\') => end += 2,
                        Some(_) => end += 1,
                        None => return false,
                    }
                }
                if key_next {
                    let Ok(name) = serde_json::from_slice::<String>(&line[at..=end]) else {
                        return false;
                    };
                    let Some(Some(names)) = open.last_mut() else {
                        return false;
                    };
                    if !names.insert(name) {
                        return false;
                    }
                    key_next = false;
                }
                at = end;
            }
            _ => {}
        }
        at += 1;
    }
    true
}

/// 64 lowercase hex characters, a frame's `sha256` (section 8.9).
fn hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// **An ask judged at the version its connection opened at**, section 8.2:
/// an ask whose body names `length` is malformed but an `install_loop` at
/// version 2 or later, a `gate_adopt` at version 3 or later, an
/// `install_prompt` at version 4 or later, a `seed_state` at version 6 or
/// later and an `install_state` or a `lay_schema` at version 8 or later, and
/// an ask of a later version is unknown, `check_model` among them below
/// version 5, `seed_state` below version 6 and the two of version 8 below
/// it.
fn judge_ask(line: &[u8], version: u64) -> Result<Ask, Judged> {
    let malformed = |detail: &str| Judged::Close(Refusal::new("ask_malformed", detail));
    let value: Value =
        serde_json::from_slice(line).map_err(|_| malformed("the line does not parse"))?;
    let Value::Object(top) = value else {
        return Err(malformed("the line is not an object"));
    };
    let (tag, body) = match top.iter().next() {
        Some((tag, Value::Object(body))) if top.len() == 1 => (tag.as_str(), body),
        _ => return Err(malformed("the line is not one member naming an ask")),
    };
    // **Every ask names each member once** (section 8.2, #833): the parse
    // above keeps the last of two, so `{"answer":"refuse","answer":"release"}`
    // would run the second, and `{"name":"evil","name":"triage"}` would read
    // `triage`.
    if !members_once(line) {
        return Err(malformed("the line names a member twice"));
    }
    let loop_asks = version >= 2;
    let gate_asks = version >= 3;
    let prompt_asks = version >= 4;
    let check_asks = version >= 5;
    let state_asks = version >= 6;
    let schema_asks = version >= INSTALL_STATE;
    let control_asks = version >= CONTROL_ASKS;
    let named_loops = version >= NAMED_LOOPS;
    let framed = (loop_asks && tag == "install_loop")
        || (gate_asks && tag == "gate_adopt")
        || (prompt_asks && tag == "install_prompt")
        || (state_asks && tag == "seed_state")
        || (schema_asks && (tag == "install_state" || tag == "lay_schema"))
        || (control_asks && tag == "install_tables");
    if body.contains_key("length") && !framed {
        return Err(malformed(match version {
            1 => "an ask naming length is not of version 1",
            2 => "an ask naming length is an install_loop alone",
            3 => "an ask naming length is an install_loop or a gate_adopt alone",
            4 | 5 => {
                "an ask naming length is an install_loop, a gate_adopt or an install_prompt alone"
            }
            6 | 7 => {
                "an ask naming length is an install_loop, a gate_adopt, an install_prompt or a seed_state alone"
            }
            8 => {
                "an ask naming length is an install_loop, a gate_adopt, an install_prompt, a seed_state, an install_state or a lay_schema alone"
            }
            _ => {
                "an ask naming length is an install_loop, a gate_adopt, an install_prompt, a seed_state, an install_state, a lay_schema or an install_tables alone"
            }
        }));
    }
    match tag {
        "grants" => Ok(Ask::Grants),
        "run" => Ok(Ask::Run),
        // **A line that frames nothing closes the connection** (sections
        // 8.9 and 8.11, `judge_frame`), since what follows it can no longer
        // be told from a line.
        // **At version 10 an install names its loop and may name its cap**
        // (section 8.9); below it the loop is `default` at the default cap.
        "install_loop" if loop_asks => {
            let ask = judge_frame(body, "install-loop", FRAME_BOUND)?;
            let form = if named_loops {
                FrameForm::Loop {
                    name: judge_loop_name(body)?,
                    max_decodes: match body.get("max_decodes") {
                        None => None,
                        Some(cap) => Some(
                            cap.as_u64()
                                .filter(|cap| weaver_types::laid_loop::decodes_admitted(*cap))
                                .ok_or_else(|| {
                                    malformed(
                                        "the loop's max_decodes is not an integer from 1 to 63",
                                    )
                                })?,
                        ),
                    },
                }
            } else {
                FrameForm::Loop {
                    name: weaver_types::laid_loop::DEFAULT_NAME.into(),
                    max_decodes: None,
                }
            };
            Ok(with_form(ask, form))
        }
        "gate_adopt" if gate_asks => judge_frame(body, "gate-adopt", GATE_FRAME_BOUND),
        // **At version 8 `install_prompt` runs `install-state`**, `seed`
        // renamed (section 8.16), and below it the `seed` line as written.
        "install_prompt" if prompt_asks => judge_frame(
            body,
            if schema_asks { "install-state" } else { "seed" },
            PROMPT_FRAME_BOUND,
        ),
        // **`seed_state` is the verb `seed` with the state form's line**
        // (section 8.14): the frame judged alone, the object carried
        // untouched to the root program, which judges it. At version 8 it is
        // `install_state`'s alias, still on the `seed` line (section 8.16).
        "seed_state" if state_asks => {
            judge_frame(body, "seed", STATE_FRAME_BOUND).map(|ask| with_form(ask, FrameForm::State))
        }
        // **`install_state` is `seed_state` renamed** (section 8.16): the same
        // frame and bound, run on `install-state`.
        "install_state" if schema_asks => judge_frame(body, "install-state", STATE_FRAME_BOUND)
            .map(|ask| with_form(ask, FrameForm::State)),
        // **`lay_schema` frames the schema file** (section 8.16) at its own
        // bound, with `version` and `origin` under `[state-schema]`'s rules.
        "lay_schema" if schema_asks => {
            let version = body
                .get("version")
                .and_then(Value::as_u64)
                .filter(|v| weaver_types::schema_version_admitted(*v))
                .ok_or_else(|| {
                    malformed("the frame's version is not an integer from 1 to 2^63 - 1")
                })?;
            let origin = body
                .get("origin")
                .and_then(Value::as_str)
                .filter(|o| weaver_types::origin_admitted(o))
                .ok_or_else(|| {
                    malformed("the frame's origin is not 1 to 255 printable ASCII bytes")
                })?
                .to_string();
            judge_frame(body, "lay-schema", SCHEMA_FRAME_BOUND).map(|ask| {
                with_form(
                    ask,
                    FrameForm::Schema {
                        version,
                        origin,
                        routes: control_asks,
                    },
                )
            })
        }
        // **`install_tables` is `install_state`'s frame carrying tables
        // only** (section 8.18), at the state form's bound, run on
        // `install-tables` with the tables form's line.
        "install_tables" if control_asks => judge_frame(body, "install-tables", STATE_FRAME_BOUND)
            .map(|ask| with_form(ask, FrameForm::Tables)),
        // **`held_turn` runs the line of its answer** (section 8.17), the
        // held turn's run and turn on standard input, the principal left out.
        "held_turn" if control_asks => {
            let principal = judge_principal(body.get("principal"))
                .ok_or_else(|| malformed("the principal is not of its shape"))?;
            let line = match body.get("answer").and_then(Value::as_str) {
                Some("release") => "release-turn",
                Some("refuse") => "refuse-turn",
                _ => return Err(malformed("the answer is not release or refuse")),
            };
            let part = |name: &str| {
                body.get(name)
                    .and_then(Value::as_str)
                    .filter(|s| judge_hold_part(s))
                    .ok_or_else(|| {
                        malformed(&format!(
                            "the {name} is not a string of 1 to {HOLD_PART_BOUND} bytes without a control character"
                        ))
                    })
            };
            let (run, turn) = (part("run")?, part("turn")?);
            Ok(Ask::Lined {
                line,
                said: object(&[("run", js(run)), ("turn", js(turn))]),
                principal,
            })
        }
        // **`set_conversation` runs `set-conversation`** (section 8.19), the
        // channel and its conversation, or `null`, on standard input.
        "set_conversation" if control_asks => {
            let principal = judge_principal(body.get("principal"))
                .ok_or_else(|| malformed("the principal is not of its shape"))?;
            let channel = body
                .get("channel")
                .and_then(Value::as_u64)
                .filter(|c| *c <= weaver_types::conversation::CHANNEL_MAX)
                .ok_or_else(|| {
                    malformed("the channel is not an integer from 0 to 9007199254740991")
                })?;
            let conversation = match body.get("conversation") {
                Some(Value::Null) => "null".to_string(),
                Some(Value::String(c)) if weaver_types::conversation::name_admitted(c) => js(c),
                _ => {
                    return Err(malformed(
                        "the conversation is not null or 1 to 64 bytes of ASCII letters, digits, ., _ and -",
                    ));
                }
            };
            Ok(Ask::Lined {
                line: "set-conversation",
                said: object(&[
                    ("channel", channel.to_string()),
                    ("conversation", conversation),
                ]),
                principal,
            })
        }
        // **`keep_save_points` runs `keep-save-points`** (section 8.22): the
        // number, one mark or one mark lifted, spelled again as the root
        // program takes it, on its standard input.
        "keep_save_points" if version >= KEEP => {
            let principal = judge_principal(body.get("principal"))
                .ok_or_else(|| malformed("the principal is not of its shape"))?;
            let mut asked = body.clone();
            asked.remove("principal");
            let asked = serde_json::from_value(Value::Object(asked))
                .ok()
                .filter(weaver_types::kept::KeepAsk::admitted)
                .ok_or_else(|| {
                    malformed(
                        "the ask is not one of keep, 1 to 1000, mark and unmark, each a save point's sha256 and its owner",
                    )
                })?;
            Ok(Ask::Lined {
                line: "keep-save-points",
                said: serde_json::to_string(&asked).expect("the floor's words render"),
                principal,
            })
        }
        "prompt" | "save_points" if prompt_asks => {
            let principal = judge_principal(body.get("principal"))
                .ok_or_else(|| malformed("the principal is not of its shape"))?;
            Ok(Ask::RootLine {
                line: if tag == "prompt" {
                    "read-prompt"
                } else {
                    "list-save-points"
                },
                principal,
            })
        }
        "restore_named" if prompt_asks => {
            let principal = judge_principal(body.get("principal"))
                .ok_or_else(|| malformed("the principal is not of its shape"))?;
            let save_point = body
                .get("save_point")
                .and_then(Value::as_str)
                .filter(|s| judge_save_point(s))
                .ok_or_else(|| malformed("the save point is not of its shape"))?;
            Ok(Ask::Lined {
                line: "restore",
                said: object(&[("save_point", js(save_point))]),
                principal,
            })
        }
        // **`loop` reads one loop back by name** (section 8.9, version 10),
        // `default` below it, its name on `read-loop`'s standard input.
        "loop" if loop_asks => {
            let principal = judge_principal(body.get("principal"))
                .ok_or_else(|| malformed("the principal is not of its shape"))?;
            let name = if named_loops {
                judge_loop_name(body)?
            } else {
                weaver_types::laid_loop::DEFAULT_NAME.into()
            };
            Ok(Ask::Lined {
                line: "read-loop",
                said: object(&[("name", js(&name))]),
                principal,
            })
        }
        // **`remove_loop` removes one laid loop** (section 8.9, version 10),
        // run as the line `remove-loop` with the loop's name on its standard
        // input, under its own grant; a verb's run of machine A.
        "remove_loop" if named_loops => {
            let principal = judge_principal(body.get("principal"))
                .ok_or_else(|| malformed("the principal is not of its shape"))?;
            let name = judge_loop_name(body)?;
            Ok(Ask::Lined {
                line: "remove-loop",
                said: object(&[("name", js(&name))]),
                principal,
            })
        }
        // **`loops` lists the laid loops** (section 8.9, version 10), run as
        // `read-loop` with the list's line, under its grant.
        "loops" if named_loops => {
            let principal = judge_principal(body.get("principal"))
                .ok_or_else(|| malformed("the principal is not of its shape"))?;
            Ok(Ask::Lined {
                line: "read-loop",
                said: LIST_LINE.into(),
                principal,
            })
        }
        // **`trace_full` reads or sets the agent's trace setting and size**
        // (section 8.5.4, version 11): `on_full`, `buffer`, both or neither.
        "trace_full" if version >= FEED => {
            if body.keys().any(|k| k != "on_full" && k != "buffer") {
                return Err(malformed(
                    "the trace_full names a member other than on_full and buffer",
                ));
            }
            let on_full = match body.get("on_full") {
                None => None,
                Some(word) => Some(
                    word.as_str()
                        .and_then(feed::OnFull::from_word)
                        .ok_or_else(|| malformed("the on_full is not hold or mark_gap"))?,
                ),
            };
            Ok(Ask::TraceFull {
                on_full,
                buffer: body.get("buffer").cloned(),
            })
        }
        "check_model" if check_asks => {
            let principal = judge_principal(body.get("principal"))
                .ok_or_else(|| malformed("the principal is not of its shape"))?;
            Ok(Ask::RootLine {
                line: "check-model",
                principal,
            })
        }
        "replay" if version >= REPLAY => judge_replay(body, "replay"),
        "fork" if version >= SIDE => judge_replay(body, FORK),
        "end_fork" if version >= SIDE => {
            if body.keys().any(|k| k != "principal") {
                return Err(malformed(
                    "the end_fork names a member other than the principal",
                ));
            }
            let principal = judge_principal(body.get("principal"))
                .ok_or_else(|| malformed("the principal is not of its shape"))?;
            Ok(Ask::RootLine {
                line: "end-fork",
                principal,
            })
        }
        "gate_request" if gate_asks => {
            let principal = judge_principal(body.get("principal"))
                .ok_or_else(|| malformed("the principal is not of its shape"))?;
            Ok(Ask::RootLine {
                line: "gate-request",
                principal,
            })
        }
        "verb" => {
            let principal = judge_principal(body.get("principal"))
                .ok_or_else(|| malformed("the principal is not of its shape"))?;
            let Some(name) = body.get("verb").and_then(Value::as_str) else {
                return Err(malformed("the verb is not named"));
            };
            match VERBS.iter().find(|v| **v == name) {
                Some(verb) => Ok(Ask::Verb { verb, principal }),
                None => Err(Judged::Stand(Refusal::new(
                    "verb_unknown",
                    "the verb is not one of the eight",
                ))),
            }
        }
        _ => Err(Judged::Stand(Refusal::new(
            "ask_unknown",
            format!("the ask is not one of version {version}'s"),
        ))),
    }
}

/// **A `restore_named`'s save point of its shape** (section 8.12): a name of
/// 1 to 255 bytes, no `/`, `"`, `\` or control character, and neither `.`
/// nor `..`, exactly as the root program's `restore` reads one
/// (`restore_input.rs`), which judges it again against the manifest, so a
/// name the service writes always reaches the root program unescaped. A
/// 64-hex digest is such a name.
fn judge_save_point(text: &str) -> bool {
    (1..=SAVE_POINT_BOUND).contains(&text.len())
        && text != "."
        && text != ".."
        && !text
            .chars()
            .any(|c| c == '/' || c == '"' || c == '\\' || c.is_control())
}

/// **A held turn's `run` or `turn` of its shape** (section 8.17): 1 to 256
/// bytes and no control character, as the root program reads it.
fn judge_hold_part(text: &str) -> bool {
    (1..=HOLD_PART_BOUND).contains(&text.len()) && !text.chars().any(char::is_control)
}

/// **A loop's name in an ask's body** (section 8.9, version 10): 1 to 64
/// bytes of `a` to `z`, `0` to `9` and `-`, else `ask_malformed`.
fn judge_loop_name(body: &serde_json::Map<String, Value>) -> Result<String, Judged> {
    body.get("name")
        .and_then(Value::as_str)
        .filter(|name| weaver_types::laid_loop::name_admitted(name))
        .map(str::to_string)
        .ok_or_else(|| {
            Judged::Close(Refusal::new(
                "ask_malformed",
                "the loop's name is not 1 to 64 bytes of a to z, 0 to 9 and -, other than wires",
            ))
        })
}

/// A framed ask given the form its root line names.
fn with_form(ask: Ask, form: FrameForm) -> Ask {
    match ask {
        Ask::Framed {
            line,
            length,
            sha256,
            principal,
            ..
        } => Ask::Framed {
            line,
            length,
            sha256,
            principal,
            form,
        },
        other => other,
    }
}

/// **A `replay`'s line judged** (section 8.21): the principal taken off it,
/// what is left is the root program's first line, by the one reader of that
/// line's shape and ranges, and is written on as that reader spells it. A
/// `go_on` that is an object is the root program's to refuse.
///
/// **A `fork`'s is the same line** (section 8.23), its `go_on` always an
/// object, and the root line it runs says which of the two it is.
fn judge_replay(
    body: &serde_json::Map<String, Value>,
    root_line: &'static str,
) -> Result<Ask, Judged> {
    let malformed = |detail: String| Judged::Close(Refusal::new("ask_malformed", detail));
    let mut line = body.clone();
    let principal = judge_principal(line.remove("principal").as_ref())
        .ok_or_else(|| malformed("the principal is not of its shape".into()))?;
    if line.insert("form".into(), "replay".into()).is_some() {
        return Err(malformed(format!("the {root_line} names a member form")));
    }
    let read = weaver_types::replay_stream::ReplayLine::read(&Value::Object(line).to_string())
        .map_err(|why| malformed(format!("the {root_line} is not of its shape: {why}")))?;
    if root_line == FORK && !read.go_on.is_object() {
        return Err(malformed("the fork's go_on is not an object".into()));
    }
    let said = serde_json::to_string(&read)
        .map_err(|why| malformed(format!("the {root_line} does not spell: {why}")))?;
    Ok(Ask::Series {
        line: root_line,
        said,
        frames: read.frames,
        principal,
    })
}

/// **A frame's line of an open series** (section 8.20, step 3): exactly its
/// number, which must be `expected`, its length and its digest, each once.
fn judge_series_frame(line: &[u8], expected: u64) -> Result<(usize, String), Refusal> {
    let malformed = |detail: String| Refusal::new("ask_malformed", detail);
    let shape = || malformed(format!("frame {expected}'s line is not of its shape"));
    let Ok(Value::Object(top)) = serde_json::from_slice::<Value>(line) else {
        return Err(shape());
    };
    let frame = match top.get("frame") {
        Some(Value::Object(frame)) if top.len() == 1 && frame.len() == 3 && members_once(line) => {
            frame
        }
        _ => return Err(shape()),
    };
    let n = frame.get("n").and_then(Value::as_u64).ok_or_else(shape)?;
    if n != expected {
        return Err(malformed(format!(
            "the frame's n is {n} where {expected} is due"
        )));
    }
    let length = frame
        .get("length")
        .and_then(Value::as_u64)
        .filter(|length| (1..=FRAME_BOUND as u64).contains(length))
        .ok_or_else(|| {
            malformed(format!(
                "the frame's length is not an integer from 1 to {FRAME_BOUND}"
            ))
        })?;
    let sha256 = frame
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|text| hex64(text))
        .ok_or_else(|| malformed("the frame's sha256 is not 64 lowercase hex characters".into()))?;
    Ok((length as usize, sha256.to_string()))
}

/// **A frame's line judged** (sections 8.9 and 8.11), for the root line
/// `line` at its own `bound`: **a line that frames nothing closes the
/// connection**, since what follows it can no longer be told from a line.
fn judge_frame(
    body: &serde_json::Map<String, Value>,
    line: &'static str,
    bound: usize,
) -> Result<Ask, Judged> {
    let malformed = |detail: String| Judged::Close(Refusal::new("ask_malformed", detail));
    let length = body
        .get("length")
        .and_then(Value::as_u64)
        .filter(|n| (1..=bound as u64).contains(n))
        .ok_or_else(|| {
            malformed(format!(
                "the frame's length is not an integer from 1 to {bound}"
            ))
        })?;
    let sha256 = body
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|s| hex64(s))
        .ok_or_else(|| malformed("the frame's sha256 is not 64 lowercase hex characters".into()))?;
    let principal = judge_principal(body.get("principal"))
        .ok_or_else(|| malformed("the principal is not of its shape".into()))?;
    Ok(Ask::Framed {
        line,
        length: length as usize,
        sha256: sha256.to_string(),
        principal,
        form: FrameForm::Plain,
    })
}

/// The control connection's place in its agent's bound of 8.
/// A name of no agent holds no place: its connections are bounded by the
/// service's 1024 alone, and its slot counts nothing.
struct ControlSlot<'a> {
    service: &'a Service,
    agent: &'a str,
    counted: bool,
}

impl Drop for ControlSlot<'_> {
    fn drop(&mut self) {
        if self.counted {
            self.service
                .with_agent(self.agent, |a| a.control = a.control.saturating_sub(1));
        }
    }
}

fn control(
    service: &Arc<Service>,
    mut stream: UnixStream,
    agent: &str,
    version: u64,
    mut pending: Vec<u8>,
) {
    let bound = service.timing.send;
    if let Some(size) = service.control_send_buffer {
        let _ = nix::sys::socket::setsockopt(&stream, nix::sys::socket::sockopt::SndBuf, &size);
    }
    let counted = service.agent_exists(agent);
    let admitted = !counted
        || service.with_agent(agent, |a| {
            (a.control < CONTROL_PER_AGENT)
                .then(|| a.control += 1)
                .is_some()
        });
    if !admitted {
        return refuse_within(
            stream,
            Refusal::new("full", "8 control connections stand for this agent"),
            bound,
        );
    }
    let _slot = ControlSlot {
        service,
        agent,
        counted,
    };
    if send_within(&mut stream, &service.open_line(version), bound).is_err() {
        return;
    }
    loop {
        let line = match read_line(&mut stream, &mut pending, None) {
            Ok(line) => line,
            Err(LineError::TooLong) => {
                return refuse_within(
                    stream,
                    Refusal::new("ask_malformed", "the line is past 4096 bytes"),
                    bound,
                );
            }
            Err(_) => return,
        };
        let asked = Instant::now();
        let ask = match judge_ask(&line, version) {
            Ok(ask) => ask,
            Err(Judged::Close(refusal)) => return refuse_within(stream, refusal, bound),
            Err(Judged::Stand(refusal)) => {
                if send_within(&mut stream, &refusal.line(), bound).is_err() {
                    return;
                }
                continue;
            }
        };
        let flow = match ask {
            Ask::Run => {
                match send_within(&mut stream, &service.run_answer(agent, version), bound) {
                    Ok(()) => Flow::Stands,
                    Err(_) => Flow::Ends,
                }
            }
            // **A `trace_full` is answered at once** (section 8.5.4): for a
            // name of no agent it is `agent_unknown`, since the service holds
            // no setting for a name it keeps no entry for, and an answer
            // would name a setting in force for nothing; a `buffer` outside
            // the floor and the ceiling is `buffer_refused`, naming the
            // ceiling. Either changes nothing, and the connection stands.
            Ask::TraceFull { .. } if !service.agent_exists(agent) => {
                let line = Refusal::new("agent_unknown", "no agent of this name stands").line();
                match send_within(&mut stream, &line, bound) {
                    Ok(()) => Flow::Stands,
                    Err(_) => Flow::Ends,
                }
            }
            Ask::TraceFull { on_full, buffer } => {
                let size = match buffer {
                    None => Some(None),
                    Some(size) => size
                        .as_u64()
                        .filter(|b| (service.sizes.floor..=service.ceiling).contains(b))
                        .map(Some),
                };
                let line = match size {
                    Some(size) => service.trace_full(agent, on_full, size),
                    None => {
                        let mut refusal = Refusal::new(
                            "buffer_refused",
                            format!(
                                "the buffer is not an integer from {} to the ceiling",
                                service.sizes.floor
                            ),
                        );
                        refusal.extra = Some(("ceiling", service.ceiling.to_string()));
                        refusal.line()
                    }
                };
                match send_within(&mut stream, &line, bound) {
                    Ok(()) => Flow::Stands,
                    Err(_) => Flow::Ends,
                }
            }
            Ask::Grants => {
                let (tx, rx) = mpsc::channel();
                let (svc, name) = (Arc::clone(service), agent.to_string());
                std::thread::spawn(move || {
                    let _ = tx.send(svc.grants(&name, version, asked));
                });
                match outstanding(&mut stream, &pending, &rx) {
                    Waited::Got(line) => match send_within(&mut stream, &line, bound) {
                        Ok(()) => Flow::Stands,
                        Err(_) => Flow::Ends,
                    },
                    Waited::Outstanding => Flow::Outstanding,
                    Waited::Closed => Flow::Ends,
                }
            }
            Ask::Verb { verb, principal } => asked_run(
                service,
                &mut stream,
                &pending,
                agent,
                verb,
                principal,
                asked,
                Input::None,
                version,
            ),
            Ask::RootLine { line, principal } => asked_run(
                service,
                &mut stream,
                &pending,
                agent,
                line,
                principal,
                asked,
                Input::None,
                version,
            ),
            Ask::Series {
                line,
                said,
                frames,
                principal,
            } => asked_series(
                service,
                &mut stream,
                &mut pending,
                agent,
                line,
                principal,
                asked,
                (format!("{said}\n").into_bytes(), frames),
                version,
            ),
            // **A `restore_named` is the verb `restore`** (section 8.12), a
            // `held_turn` the line of its answer (section 8.17) and a
            // `set_conversation` the line `set-conversation` (section 8.19):
            // the standard input the one line the ask said, then the end of
            // input, the principal left out.
            Ask::Lined {
                line,
                said,
                principal,
            } => asked_run(
                service,
                &mut stream,
                &pending,
                agent,
                line,
                principal,
                asked,
                Input::Whole(format!("{said}\n").into_bytes()),
                version,
            ),
            // **The ask arrives with its last byte** (sections 8.9, 8.11,
            // 8.12 and 8.14, K10), an `install_loop`'s, a `gate_adopt`'s, an
            // `install_prompt`'s or a `seed_state`'s: every
            // byte up to the frame's length is the frame's and none is a
            // line, and the grant's 10 seconds run from the last byte. The
            // root program is handed exactly the frame's two values and the
            // bytes, the principal left out, and a `seed_state`'s line names
            // the state form.
            Ask::Framed {
                line,
                length,
                sha256,
                principal,
                form,
            } => match read_frame(
                &mut stream,
                &mut pending,
                length,
                asked + service.timing.frame,
            ) {
                Err(FrameError::Late) => {
                    return refuse_within(
                        stream,
                        Refusal::new(
                            "ask_malformed",
                            "the frame's bytes did not all arrive within 10 seconds of its line",
                        ),
                        bound,
                    );
                }
                Err(FrameError::Closed) => return,
                // **A byte past the frame is a line sent while the ask is
                // outstanding**, refused before the grant's read, so a
                // refused ask runs no `sudo -n -l`.
                Ok(_) if !pending.is_empty() || byte_waiting(&stream) => Flow::Outstanding,
                Ok(bytes) => {
                    let header = format!(
                        "{{\"length\":{length},\"sha256\":\"{sha256}\"{}}}\n",
                        form.members()
                    );
                    let mut input = Vec::with_capacity(header.len() + bytes.len());
                    input.extend_from_slice(header.as_bytes());
                    input.extend_from_slice(&bytes);
                    drop(bytes);
                    asked_run(
                        service,
                        &mut stream,
                        &pending,
                        agent,
                        line,
                        principal,
                        Instant::now(),
                        Input::Whole(input),
                        version,
                    )
                }
            },
        };
        match flow {
            Flow::Stands => {}
            Flow::Ends => return,
            Flow::Outstanding => return refuse_outstanding(stream, bound),
            Flow::Refused(refusal) => return refuse_within(stream, refusal, bound),
        }
    }
}

/// What a control connection does after an ask's exchange.
enum Flow {
    Stands,
    Ends,
    /// A line arrived while the ask was outstanding.
    Outstanding,
    /// A series' frame was out of order, out of shape or late (section 8.20).
    Refused(Refusal),
}

/// The root program's standard input, as a run is given it.
enum Input {
    None,
    /// All of it, then its end.
    Whole(Vec<u8>),
    /// A line, then each piece as it comes, and the end once no more can.
    /// How each write went, the line's first, is said on `fed`.
    Series {
        line: Vec<u8>,
        pieces: mpsc::Receiver<Vec<u8>>,
        fed: mpsc::Sender<std::io::Result<()>>,
    },
}

/// A run asked: its own thread's events, and the flag that says the
/// connection closed before the run was taken.
struct Asked {
    events: mpsc::Receiver<Event>,
    closed: Arc<AtomicBool>,
}

/// **A run's thread begun**: its grant read and its run carried there while
/// the connection is watched. An error is the exchange's end.
#[allow(clippy::too_many_arguments)]
fn begin_run(
    service: &Arc<Service>,
    stream: &mut UnixStream,
    agent: &str,
    verb: &'static str,
    principal: String,
    asked: Instant,
    input: Input,
    version: u64,
) -> Result<Asked, Flow> {
    let watch = match stream.try_clone() {
        Ok(watch) => watch,
        Err(e) => {
            let refusal = Refusal::new(
                "not_started",
                format!("the connection could not be watched, so nothing ran: {e}"),
            );
            return Err(
                match send_within(stream, &refusal.line(), service.timing.send) {
                    Ok(()) => Flow::Stands,
                    Err(_) => Flow::Ends,
                },
            );
        }
    };
    let closed = Arc::new(AtomicBool::new(false));
    let (tx, events) = mpsc::channel();
    let (svc, name, flag) = (Arc::clone(service), agent.to_string(), Arc::clone(&closed));
    std::thread::spawn(move || {
        svc.verb(
            &name,
            verb,
            &principal,
            asked,
            (&flag, watch),
            input,
            version,
            &tx,
        )
    });
    Ok(Asked { events, closed })
}

/// **A run asked on a control connection** (sections 8.4, 8.9, 8.11 and
/// 8.12): a verb, or the root line of an `install_loop`, a `loop`, a
/// `gate_request`, a `gate_adopt`, an `install_prompt`, a `prompt`, a
/// `save_points` or a `restore_named`, and what it says carried to the
/// connector.
#[allow(clippy::too_many_arguments)]
fn asked_run(
    service: &Arc<Service>,
    stream: &mut UnixStream,
    pending: &[u8],
    agent: &str,
    verb: &'static str,
    principal: String,
    asked: Instant,
    input: Input,
    version: u64,
) -> Flow {
    match begin_run(
        service, stream, agent, verb, principal, asked, input, version,
    ) {
        Ok(run) => carry(service, stream, pending, &run),
        Err(flow) => flow,
    }
}

/// **A run's lines carried to the connector up to its final one**, the
/// connection watched meanwhile (section 8.4).
fn carry(service: &Service, stream: &mut UnixStream, pending: &[u8], run: &Asked) -> Flow {
    loop {
        match outstanding(stream, pending, &run.events) {
            Waited::Got(Event::Started(line)) => {
                if send_within(stream, &line, service.timing.send).is_err() {
                    return Flow::Ends;
                }
            }
            Waited::Got(Event::Final(line)) => {
                return match send_within(stream, &line, service.timing.send) {
                    Ok(()) => Flow::Stands,
                    Err(_) => Flow::Ends,
                };
            }
            // **A frame is sent whole or not at all** (S9): its line, then
            // the bytes, in one write.
            Waited::Got(Event::Framed(line, bytes)) => {
                let mut all = Vec::with_capacity(line.len() + 1 + bytes.len());
                all.extend_from_slice(line.as_bytes());
                all.push(b'\n');
                all.extend_from_slice(&bytes);
                return match write_within(stream, &all, service.timing.send) {
                    Ok(()) => Flow::Stands,
                    Err(_) => Flow::Ends,
                };
            }
            Waited::Outstanding => {
                run.closed.store(true, Ordering::SeqCst);
                return Flow::Outstanding;
            }
            Waited::Closed => {
                run.closed.store(true, Ordering::SeqCst);
                return Flow::Ends;
            }
        }
    }
}

/// **A series asked** (section 8.20, steps 2 to 6): the run is taken and
/// started on the ask's line alone, and each frame is then read, written to
/// the root program and answered `fed` before the next is read, so the
/// service holds one frame and no more.
///
/// **Whatever ends the frames early ends the root program's input**, since
/// `pieces` goes with this function: a frame late or out of shape, the
/// connector gone, or a write the root program did not take. The root
/// program then refuses what it holds, before it takes a lock.
#[allow(clippy::too_many_arguments)]
fn asked_series(
    service: &Arc<Service>,
    stream: &mut UnixStream,
    pending: &mut Vec<u8>,
    agent: &str,
    verb: &'static str,
    principal: String,
    asked: Instant,
    (line, frames): (Vec<u8>, u64),
    version: u64,
) -> Flow {
    let (pieces, taken) = mpsc::channel();
    let (say, fed) = mpsc::channel();
    let input = Input::Series {
        line,
        pieces: taken,
        fed: say,
    };
    let run = match begin_run(
        service, stream, agent, verb, principal, asked, input, version,
    ) {
        Ok(run) => run,
        Err(flow) => return flow,
    };
    let bound = service.timing.send;
    match outstanding(stream, pending, &run.events) {
        Waited::Got(Event::Started(line)) => {
            if send_within(stream, &line, bound).is_err() {
                return Flow::Ends;
            }
        }
        // Refused before it started: no frame was sent.
        Waited::Got(Event::Final(line)) => {
            return match send_within(stream, &line, bound) {
                Ok(()) => Flow::Stands,
                Err(_) => Flow::Ends,
            };
        }
        Waited::Got(Event::Framed(..)) => return Flow::Ends,
        Waited::Outstanding => {
            run.closed.store(true, Ordering::SeqCst);
            return Flow::Outstanding;
        }
        Waited::Closed => {
            run.closed.store(true, Ordering::SeqCst);
            return Flow::Ends;
        }
    }
    let whole = Instant::now() + service.timing.series;
    // The root program ended before its input did: its answer goes in place
    // of the `fed` the connector waits for, and the connection closes, since
    // a frame's bytes may be on their way.
    let early = |stream: &mut UnixStream, line: &str| {
        let _ = send_within(stream, line, bound);
        Flow::Ends
    };
    match written(&fed, &run.events) {
        Written::Taken => {}
        Written::Answered(line) => return early(stream, &line),
        Written::Failed => return Flow::Ends,
    }
    for n in 1..=frames {
        let late = |what: &str| {
            Flow::Refused(Refusal::new(
                "ask_malformed",
                format!("frame {n}'s {what} did not arrive within its bound"),
            ))
        };
        let by = whole.min(Instant::now() + service.timing.frame);
        let line = match series_read(stream, pending, &run.events, by, Wanted::Line) {
            Came::Got(line) => line,
            Came::Answered(line) => return early(stream, &line),
            Came::Late => return late("line"),
            Came::TooLong => {
                return Flow::Refused(Refusal::new("ask_malformed", "the line is past 4096 bytes"));
            }
            Came::Closed => return Flow::Ends,
        };
        let (length, sha256) = match judge_series_frame(&line, n) {
            Ok(judged) => judged,
            Err(refusal) => return Flow::Refused(refusal),
        };
        let by = whole.min(Instant::now() + service.timing.frame);
        let bytes = match series_read(stream, pending, &run.events, by, Wanted::Bytes(length)) {
            Came::Got(bytes) => bytes,
            Came::Answered(line) => return early(stream, &line),
            Came::Late => return late("bytes"),
            Came::TooLong | Came::Closed => return Flow::Ends,
        };
        let mut piece =
            format!("{{\"length\":{length},\"sha256\":\"{sha256}\",\"frame\":{n}}}\n").into_bytes();
        piece.extend_from_slice(&bytes);
        drop(bytes);
        // A feed that ended has said why on `fed`, or its run has.
        let _ = pieces.send(piece);
        match written(&fed, &run.events) {
            Written::Taken => {}
            Written::Answered(line) => return early(stream, &line),
            Written::Failed => return Flow::Ends,
        }
        let line = message("fed", &[("n", n.to_string())]);
        if send_within(stream, &line, bound).is_err() {
            return Flow::Ends;
        }
    }
    // **The end of the root program's input**, after the last frame.
    drop(pieces);
    carry(service, stream, pending, &run)
}

/// How a piece of a series went to the root program.
enum Written {
    Taken,
    /// The run ended instead, and this is its final line.
    Answered(String),
    /// It was not taken within its bound.
    Failed,
}

/// **The next write's outcome.** A root program that ended closes its input,
/// so a write that fails for that waits for the run's final line, which says
/// why. The write is looked at first: one that was taken is told so, though
/// the answer stands already.
fn written(fed: &mpsc::Receiver<std::io::Result<()>>, events: &mpsc::Receiver<Event>) -> Written {
    let mut ended = false;
    loop {
        if ended {
            return match events.recv() {
                Ok(Event::Final(line)) => Written::Answered(line),
                _ => Written::Failed,
            };
        }
        match fed.recv_timeout(Duration::from_millis(20)) {
            Ok(Ok(())) => return Written::Taken,
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::BrokenPipe => ended = true,
            Ok(Err(_)) => return Written::Failed,
            // The feed ends with its run, whose final line follows.
            Err(mpsc::RecvTimeoutError::Disconnected) => ended = true,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

/// What a series reads next of the connection.
enum Wanted {
    Line,
    Bytes(usize),
}

enum Came {
    Got(Vec<u8>),
    /// The run's final line came first.
    Answered(String),
    Late,
    TooLong,
    Closed,
}

/// **A line, or a frame's bytes, by `by`**, the run watched meanwhile, since
/// the root program may answer before its input ends. Bytes past what is
/// wanted stay in `pending`.
fn series_read(
    stream: &mut UnixStream,
    pending: &mut Vec<u8>,
    events: &mpsc::Receiver<Event>,
    by: Instant,
    wanted: Wanted,
) -> Came {
    loop {
        let take = match wanted {
            Wanted::Bytes(length) => (pending.len() >= length).then_some(length),
            Wanted::Line => match pending.iter().position(|b| *b == b'\n') {
                Some(at) if at + 1 > LINE_BOUND => return Came::TooLong,
                None if pending.len() >= LINE_BOUND => return Came::TooLong,
                at => at.map(|at| at + 1),
            },
        };
        if let Some(take) = take {
            let rest = pending.split_off(take);
            let mut got = std::mem::replace(pending, rest);
            if matches!(wanted, Wanted::Line) {
                got.pop();
            }
            return Came::Got(got);
        }
        match events.try_recv() {
            Ok(Event::Final(line)) => return Came::Answered(line),
            Ok(_) | Err(mpsc::TryRecvError::Disconnected) => return Came::Closed,
            Err(mpsc::TryRecvError::Empty) => {}
        }
        // One read never outlasts the bound, or bytes past it would be taken.
        let left = by.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Came::Late;
        }
        let room = match wanted {
            Wanted::Line => LINE_BOUND,
            Wanted::Bytes(length) => (length - pending.len()).min(64 * 1024),
        };
        let mut chunk = vec![0_u8; room];
        if stream
            .set_read_timeout(Some(left.min(Duration::from_millis(20))))
            .is_err()
        {
            return Came::Closed;
        }
        let read = stream.read(&mut chunk);
        let _ = stream.set_read_timeout(None);
        match read {
            Ok(0) => return Came::Closed,
            Ok(n) => pending.extend_from_slice(&chunk[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::Interrupted
                ) => {}
            Err(_) => return Came::Closed,
        }
    }
}

enum FrameError {
    Late,
    Closed,
}

/// **A frame's bytes**, an `install_loop`'s, a `gate_adopt`'s or an
/// `install_prompt`'s, exactly `length` of them, from `pending` and then the
/// stream, by `deadline` (sections 8.9, 8.11 and 8.12). Bytes past them stay in
/// `pending`, where they are a line sent while the ask is outstanding.
fn read_frame(
    stream: &mut UnixStream,
    pending: &mut Vec<u8>,
    length: usize,
    deadline: Instant,
) -> Result<Vec<u8>, FrameError> {
    while pending.len() < length {
        let left = match deadline.checked_duration_since(Instant::now()) {
            Some(left) if !left.is_zero() => left,
            _ => return Err(FrameError::Late),
        };
        if stream.set_read_timeout(Some(left)).is_err() {
            return Err(FrameError::Closed);
        }
        let mut chunk = vec![0_u8; (length - pending.len()).min(64 * 1024)];
        match stream.read(&mut chunk) {
            Ok(0) => return Err(FrameError::Closed),
            Ok(n) => pending.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                return Err(FrameError::Late);
            }
            Err(_) => return Err(FrameError::Closed),
        }
    }
    let _ = stream.set_read_timeout(None);
    // **The frame takes the buffer that held it**, and what follows it gets
    // a fresh one, so no connection keeps a frame's capacity past its ask.
    let rest = pending.split_off(length);
    Ok(std::mem::replace(pending, rest))
}

fn refuse_outstanding(stream: UnixStream, bound: Duration) {
    refuse_within(
        stream,
        Refusal::new(
            "ask_outstanding",
            "a line arrived while an ask is outstanding",
        ),
        bound,
    );
}

enum Waited<T> {
    Got(T),
    Outstanding,
    Closed,
}

/// **While an ask is outstanding**, the connection is watched as well as the
/// work: a byte from the connector is a line sent while an ask is outstanding
/// (section 8.4), and its close is the close of K3 to K6. Bytes already
/// pending past the ask's line are the same. **A byte already readable when
/// the work answers was sent before that answer was**, so it is a line sent
/// while the ask was outstanding too, and it is refused rather than read as
/// the next ask.
fn outstanding<T>(stream: &mut UnixStream, pending: &[u8], rx: &mpsc::Receiver<T>) -> Waited<T> {
    if !pending.is_empty() {
        return Waited::Outstanding;
    }
    loop {
        match rx.try_recv() {
            Ok(_) if byte_waiting(stream) => return Waited::Outstanding,
            Ok(got) => return Waited::Got(got),
            Err(mpsc::TryRecvError::Disconnected) => return Waited::Closed,
            Err(mpsc::TryRecvError::Empty) => {}
        }
        let mut fd = nix::libc::pollfd {
            fd: stream.as_raw_fd(),
            events: nix::libc::POLLIN,
            revents: 0,
        };
        // SAFETY: poll on one pollfd this frame owns, for a descriptor it borrows.
        match unsafe { nix::libc::poll(&mut fd, 1, 20) } {
            0 => continue,
            -1 if nix::errno::Errno::last() == nix::errno::Errno::EINTR => continue,
            -1 => return Waited::Closed,
            _ => {}
        }
        let mut byte = [0_u8; 1];
        let _ = stream.set_read_timeout(Some(Duration::from_millis(1)));
        let read = stream.read(&mut byte);
        let _ = stream.set_read_timeout(None);
        match read {
            Ok(0) => return Waited::Closed,
            Ok(_) => return Waited::Outstanding,
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::Interrupted
                ) => {}
            Err(_) => return Waited::Closed,
        }
    }
}

/// What a peek that does not wait finds on the connection.
enum Peek {
    Byte,
    /// The connector's close, or an error.
    Closed,
    Nothing,
}

fn peek(stream: &UnixStream) -> Peek {
    let mut byte = [0_u8; 1];
    loop {
        // SAFETY: a peek of at most one byte into a buffer this frame owns, on
        // a descriptor it borrows.
        let n = unsafe {
            nix::libc::recv(
                stream.as_raw_fd(),
                byte.as_mut_ptr().cast(),
                1,
                nix::libc::MSG_PEEK | nix::libc::MSG_DONTWAIT,
            )
        };
        return match n {
            1.. => Peek::Byte,
            0 => Peek::Closed,
            _ => match nix::errno::Errno::last() {
                nix::errno::Errno::EINTR => continue,
                nix::errno::Errno::EAGAIN => Peek::Nothing,
                _ => Peek::Closed,
            },
        };
    }
}

/// **A byte from the connector stands unread now.** A close, an error or
/// nothing waiting is not a byte.
fn byte_waiting(stream: &UnixStream) -> bool {
    matches!(peek(stream), Peek::Byte)
}

enum Event {
    Started(String),
    Final(String),
    /// A `loop` frame: its line, then exactly the bytes it names.
    Framed(String, Vec<u8>),
}

/// **The connection's state now**, read before a run is taken (section 8.4,
/// S4). Only a peek that would block is a standing connection: one that
/// finds the connector's close, a byte sent while the ask is outstanding, or
/// an error is not.
fn still_open(stream: &UnixStream) -> bool {
    let mut byte = [0_u8; 1];
    loop {
        // SAFETY: a peek of at most one byte into a buffer this frame owns, on
        // a descriptor it borrows.
        let n = unsafe {
            nix::libc::recv(
                stream.as_raw_fd(),
                byte.as_mut_ptr().cast(),
                1,
                nix::libc::MSG_PEEK | nix::libc::MSG_DONTWAIT,
            )
        };
        if n != -1 {
            return false;
        }
        match nix::errno::Errno::last() {
            nix::errno::Errno::EINTR => continue,
            nix::errno::Errno::EAGAIN => return true,
            _ => return false,
        }
    }
}

enum Grant {
    Granted,
    NotGranted,
    Unread(String),
}

enum Bounded {
    Exited(ExitStatus, String),
    NotStarted(String),
    Late(String),
}

/// The kept head of a stream and its whole length.
#[derive(Default)]
struct Kept {
    bytes: Vec<u8>,
    total: usize,
}

/// Reads a pipe to its end, keeping its first `keep` bytes and counting all.
fn drain(mut pipe: impl Read, keep: usize, into: Arc<Mutex<Kept>>, done: mpsc::Sender<()>) {
    let mut chunk = [0_u8; 8192];
    loop {
        match pipe.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let mut kept = into.lock().unwrap_or_else(|p| p.into_inner());
                let room = keep.saturating_sub(kept.bytes.len()).min(n);
                kept.bytes.extend_from_slice(&chunk[..room]);
                kept.total += n;
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    let _ = done.send(());
}

/// **sudo's end, by `deadline`**, looked at between `pause`s: an end seen
/// at or past the deadline is late, as one not yet come is, so a pause that
/// runs past the deadline never turns a late exit into an answer (section
/// 8.4: none within 10 seconds of the ask is `grant_unread`). The standard
/// error is collected only after the end is judged in time.
fn by_deadline(
    child: &mut std::process::Child,
    deadline: Instant,
    kept: &Arc<Mutex<Kept>>,
    drained: &mpsc::Receiver<()>,
    pause: impl Fn(),
) -> Bounded {
    let said = |kept: &Arc<Mutex<Kept>>| {
        let kept = kept.lock().unwrap_or_else(|p| p.into_inner());
        String::from_utf8_lossy(&kept.bytes).into_owned()
    };
    loop {
        match child.try_wait() {
            Ok(Some(_)) if Instant::now() >= deadline => break Bounded::Late(said(kept)),
            Ok(Some(status)) => {
                // What sudo said is collected within the deadline too, so a
                // descendant holding the pipe spends none of the next read's
                // time.
                let left = deadline.saturating_duration_since(Instant::now());
                let _ = drained.recv_timeout(left.min(PIPE_DRAIN));
                break Bounded::Exited(status, said(kept));
            }
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                // **What sudo said before the deadline is kept**: the bytes
                // drained so far, without waiting for a descendant that may
                // hold the pipe.
                break Bounded::Late(said(kept));
            }
            Ok(None) => pause(),
            Err(e) => break Bounded::NotStarted(e.to_string()),
        }
    }
}

fn child_command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .env_clear()
        .env("PATH", CHILD_PATH)
        .stdin(Stdio::null());
    command
}

/// **The root program's input written within `bound`**, then closed: the
/// pipe is set non-blocking and each write waits for room by `poll` up to the
/// deadline, so a reader that never reads ends the write rather than holding
/// it.
fn feed_within(
    stdin: &mut std::process::ChildStdin,
    bytes: &[u8],
    bound: Duration,
) -> std::io::Result<()> {
    use nix::fcntl::{FcntlArg, OFlag, fcntl};
    let deadline = Instant::now() + bound;
    let flags = fcntl(&*stdin, FcntlArg::F_GETFL).map_err(std::io::Error::from)?;
    fcntl(
        &*stdin,
        FcntlArg::F_SETFL(OFlag::from_bits_retain(flags) | OFlag::O_NONBLOCK),
    )
    .map_err(std::io::Error::from)?;
    let mut rest = bytes;
    while !rest.is_empty() {
        match stdin.write(rest) {
            Ok(0) => return Err(std::io::ErrorKind::WriteZero.into()),
            Ok(n) => rest = &rest[n..],
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "the input was not taken within its bound",
                    ));
                }
                let mut fd = nix::libc::pollfd {
                    fd: stdin.as_raw_fd(),
                    events: nix::libc::POLLOUT,
                    revents: 0,
                };
                let millis = left.as_millis().clamp(1, i32::MAX as u128) as i32;
                // SAFETY: poll on one pollfd this frame owns, for a descriptor
                // it borrows.
                let _ = unsafe { nix::libc::poll(&mut fd, 1, millis) };
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// **A series' pieces written as they come** (section 8.20): `line`, then
/// each of `pieces`, each write's outcome said on `fed`. It ends where a write
/// fails, where the sender of the pieces is gone, which is the end of the root
/// program's input, and where the root program has ended.
fn feed_series(
    stdin: &mut std::process::ChildStdin,
    line: Vec<u8>,
    pieces: &mpsc::Receiver<Vec<u8>>,
    fed: &mpsc::Sender<std::io::Result<()>>,
    bound: Duration,
    over: &AtomicBool,
) -> std::io::Result<()> {
    let mut piece = line;
    loop {
        if let Err(e) = feed_within(stdin, &piece, bound) {
            let _ = fed.send(Err(std::io::Error::new(e.kind(), e.to_string())));
            return Err(e);
        }
        let _ = fed.send(Ok(()));
        piece = loop {
            match pieces.recv_timeout(Duration::from_millis(20)) {
                Ok(piece) => break piece,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
                Err(mpsc::RecvTimeoutError::Timeout) if over.load(Ordering::SeqCst) => {
                    return Ok(());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        };
    }
}

/// **A run that machine A does not hold** (section 8.8): a `show`, a
/// `read-loop`, a `read-prompt` or a `list-save-points`, each starting
/// beside any run, never listed in `standing` and never kept as `ended`.
fn beside(verb: &str) -> bool {
    matches!(
        verb,
        "show" | "read-loop" | "read-prompt" | "list-save-points"
    )
}

impl Service {
    /// **A drain worker reserved before its child starts**: the thread
    /// stands before any pipe exists and drains the one pipe it is sent, so a
    /// thread the OS will not start refuses before sudo runs, never after,
    /// where the child would stand unreaped and its run held. A worker sent no
    /// pipe ends without draining.
    fn reserve_drain(
        &self,
        name: &'static str,
        keep: usize,
        into: &Arc<Mutex<Kept>>,
        done: mpsc::Sender<()>,
    ) -> std::io::Result<mpsc::Sender<Box<dyn Read + Send>>> {
        let (pipe_tx, pipe_rx) = mpsc::channel::<Box<dyn Read + Send>>();
        let into = Arc::clone(into);
        (self.spawn)(
            name,
            Box::new(move || {
                if let Ok(pipe) = pipe_rx.recv() {
                    drain(pipe, keep, into, done);
                }
            }),
        )?;
        Ok(pipe_tx)
    }

    /// **One grant's read**, section 8.4: `sudo -n -l` on the exact fixed
    /// line, run as the service's own account, by `deadline`. Exit 0 is
    /// granted, exit 1 is not, anything else is unread. sudo's standard error
    /// goes to the service's own log for every read that did not answer
    /// granted.
    fn read_grant(&self, agent: &str, verb: &str, deadline: Instant) -> Grant {
        let mut command = child_command(&self.sudo);
        command
            .arg("-n")
            .arg("-l")
            .arg(&self.admin)
            .arg(verb)
            .arg(agent);
        command.stdout(Stdio::null()).stderr(Stdio::piped());
        let kept = Arc::new(Mutex::new(Kept::default()));
        let (done, drained) = mpsc::channel();
        let answer = match self.reserve_drain("grant-stderr", STDERR_KEPT, &kept, done) {
            Err(e) => Bounded::NotStarted(format!("its standard error could not be read: {e}")),
            Ok(stderr) => match command.spawn() {
                Err(e) => Bounded::NotStarted(e.to_string()),
                Ok(mut child) => {
                    if let Some(pipe) = child.stderr.take() {
                        let _ = stderr.send(Box::new(pipe));
                    }
                    drop(stderr);
                    by_deadline(&mut child, deadline, &kept, &drained, || {
                        std::thread::sleep(Duration::from_millis(5))
                    })
                }
            },
        };
        let (grant, exit, stderr) = match answer {
            Bounded::Exited(status, stderr) => match status.code() {
                Some(0) => return Grant::Granted,
                Some(1) => (Grant::NotGranted, "1".to_string(), stderr),
                Some(code) => (
                    Grant::Unread(format!("the read exited {code}")),
                    code.to_string(),
                    stderr,
                ),
                None => (
                    Grant::Unread("the read ended by a signal".into()),
                    js("signal"),
                    stderr,
                ),
            },
            Bounded::NotStarted(e) => (
                Grant::Unread(format!("the read did not start: {e}")),
                js("not started"),
                e,
            ),
            Bounded::Late(stderr) => (
                Grant::Unread("the read did not answer within 10 seconds of the ask".into()),
                js("late"),
                stderr,
            ),
        };
        self.record(
            "grant_read",
            &[
                ("agent", js(agent)),
                ("verb", js(verb)),
                ("exit", exit),
                ("stderr", js(&stderr)),
            ],
        );
        grant
    }

    /// **The grants ask**, section 8.3: the reads of the version opened, the
    /// eight, at version 2 the loop's two lines after them, at version 3
    /// gate-con's two after those, at version 4 the prompt's three after
    /// those, at version 5 `check-model` after those, at version 8
    /// `lay-schema` and `install-state` after it, and at version 9
    /// `release-turn`, `refuse-turn`, `install-tables` and `set-conversation`
    /// after those, at version 10 `remove-loop` after those, at version 13
    /// `replay`, at version 14 `keep-save-points` and at version 15 `fork`
    /// and `end-fork` after those, all by 10 seconds from the ask, or
    /// `grants_unread`, never a shorter list.
    fn grants(&self, agent: &str, version: u64, asked: Instant) -> String {
        let deadline = asked + self.timing.grant;
        let mut granted = Vec::new();
        let loop_lines: &[&str] = if version >= 2 { &LOOP_LINES } else { &[] };
        let gate_lines: &[&str] = if version >= 3 { &GATE_LINES } else { &[] };
        let prompt_lines: &[&str] = if version >= 4 { &PROMPT_LINES } else { &[] };
        let check_lines: &[&str] = if version >= 5 { &CHECK_LINES } else { &[] };
        let schema_lines: &[&str] = if version >= INSTALL_STATE {
            &SCHEMA_LINES
        } else {
            &[]
        };
        let control_lines: &[&str] = if version >= CONTROL_ASKS {
            &CONTROL_LINES
        } else {
            &[]
        };
        let named_lines: &[&str] = if version >= NAMED_LOOPS {
            &NAMED_LINES
        } else {
            &[]
        };
        let keep_lines: &[&str] = if version >= KEEP { &KEEP_LINES } else { &[] };
        let fork_lines: &[&str] = if version >= SIDE { &FORK_LINES } else { &[] };
        let replay_lines: &[&str] = if version >= REPLAY {
            &REPLAY_LINES
        } else {
            &[]
        };
        for verb in VERBS
            .iter()
            .chain(loop_lines)
            .chain(gate_lines)
            .chain(prompt_lines)
            .chain(check_lines)
            .chain(schema_lines)
            .chain(control_lines)
            .chain(named_lines)
            .chain(replay_lines)
            .chain(keep_lines)
            .chain(fork_lines)
        {
            match self.read_grant(agent, verb, deadline) {
                Grant::Granted => granted.push(js(verb)),
                Grant::NotGranted => {}
                Grant::Unread(detail) => return Refusal::new("grants_unread", detail).line(),
            }
        }
        message("grants", &[("verbs", format!("[{}]", granted.join(",")))])
    }

    /// The `run` ask's answer, machine A read (section 8.4).
    fn run_answer(&self, agent: &str, version: u64) -> String {
        self.with_agent(agent, |a| {
            let standing: Vec<String> = a
                .standing
                .iter()
                .map(|r| {
                    object(&[
                        ("run", js(&r.id)),
                        ("verb", js(r.verb)),
                        (
                            "started_ms",
                            r.started_ms.map_or("null".into(), |ms| ms.to_string()),
                        ),
                    ])
                })
                .collect();
            message(
                "run",
                &[
                    ("instance", js(&self.instance)),
                    ("standing", format!("[{}]", standing.join(","))),
                    (
                        "ended",
                        a.ended
                            .as_ref()
                            .map_or_else(|| "null".into(), |e| e.at(version).to_string()),
                    ),
                ],
            )
        })
    }

    /// **Machine A takes a run**, section 8.8: a `show`, a `read-loop`, a
    /// `read-prompt` or a `list-save-points` beside anything and held by
    /// nothing, a `force-unload` beside a lone `unload`, any other verb, an
    /// `install-loop`, a `gate-request`, a `gate-adopt` and a `seed` among
    /// them, only where none stands. The id is drawn here, before the root program starts.
    fn take_run(&self, agent: &str, verb: &'static str) -> Result<String, Refusal> {
        self.with_agent(agent, |a| {
            if !beside(verb) {
                let admits = match a.standing.as_slice() {
                    [] => true,
                    [only] => only.verb == "unload" && verb == "force-unload",
                    _ => false,
                };
                if !admits {
                    let mut refusal = Refusal::new("busy", "another run of the agent stands");
                    refusal.extra = Some(("run", js(&a.standing[0].id)));
                    return Err(refusal);
                }
            }
            // **A fork needs its feed heard and clear** (section 8.23): read
            // with machine A, so a refused one runs no root line.
            if verb == FORK {
                a.side.admits_a_fork()?;
            }
            let id = (self.ids)()
                .map_err(|e| Refusal::new("not_started", format!("no run id is drawn: {e}")))?;
            if !beside(verb) {
                a.standing.push(Run {
                    id: id.clone(),
                    verb,
                    started_ms: None,
                });
            }
            Ok(id)
        })
    }

    /// **A verb ask**, section 8.4: the grant read in the request, then
    /// machine A, then the root program through sudo, carried to its end
    /// whether or not the connection stands. Sections 8.9's and 8.11's asks
    /// run here by their root lines: `install-loop` and `gate-adopt` with
    /// `input` as the root program's standard input, `read-loop`, whose
    /// answer is a frame, and `gate-request`. Section 8.12's run here too:
    /// `seed` and `restore` with their input, `read-prompt`, whose answer is
    /// a frame, and `list-save-points`.
    #[allow(clippy::too_many_arguments)]
    fn verb(
        &self,
        agent: &str,
        verb: &'static str,
        principal: &str,
        asked: Instant,
        (closed, watch): (&AtomicBool, UnixStream),
        input: Input,
        version: u64,
        tx: &mpsc::Sender<Event>,
    ) {
        let refused = |refusal: Refusal| {
            let _ = tx.send(Event::Final(refusal.line()));
        };
        // **What a `read-loop` was asked** (section 8.9, version 10), the
        // list or one loop by name, read from the line the service handed
        // it, its answer judged against what was asked. Below version 10 the
        // line names `default`.
        let said = match &input {
            Input::Whole(bytes) => weaver_types::laid_loop::read_loop_line(bytes).ok(),
            Input::None | Input::Series { .. } => None,
        };
        let loop_asked = match said {
            Some(asked) => asked,
            None => weaver_types::laid_loop::LoopRead::Named(
                weaver_types::laid_loop::DEFAULT_NAME.into(),
            ),
        };
        match self.read_grant(agent, verb, asked + self.timing.grant) {
            Grant::Granted => {}
            Grant::NotGranted => {
                let detail = if LOOP_LINES.contains(&verb)
                    || GATE_LINES.contains(&verb)
                    || PROMPT_LINES.contains(&verb)
                    || CHECK_LINES.contains(&verb)
                    || SCHEMA_LINES.contains(&verb)
                    || CONTROL_LINES.contains(&verb)
                    || NAMED_LINES.contains(&verb)
                    || REPLAY_LINES.contains(&verb)
                    || KEEP_LINES.contains(&verb)
                    || FORK_LINES.contains(&verb)
                {
                    format!("the grant read of the root line {verb} answers not granted")
                } else {
                    "the verb's grant read answers not granted".into()
                };
                return refused(Refusal::new("not_granted", detail));
            }
            Grant::Unread(detail) => return refused(Refusal::new("grant_unread", detail)),
        }
        // **A close before the read answers starts nothing**: the flag the
        // control thread sets, and the connection's own state read now, so a
        // close the control thread has not yet seen starts nothing either.
        // **The clone is dropped once read**, so it never holds the
        // connection open past the control thread's own close.
        let standing = !closed.load(Ordering::SeqCst) && still_open(&watch);
        drop(watch);
        if !standing {
            return;
        }
        let id = match self.take_run(agent, verb) {
            Ok(id) => id,
            Err(refusal) => return refused(refusal),
        };
        let not_started = |detail: String| {
            self.with_agent(agent, |a| a.standing.retain(|r| r.id != id));
            self.record_run(&id, agent, verb, principal, "not_started");
            refused(Refusal::new("not_started", detail));
        };
        // **Both drains, and the feed of an input, stand before sudo
        // starts**, so a thread the OS will not start leaves nothing running
        // and nothing held. A `read-loop`'s output is kept to its header's
        // bound, the frame's and one byte past, so bytes past the count are
        // seen, and a `read-prompt`'s alike.
        let out_keep = if verb == "read-loop" || verb == "read-prompt" {
            LINE_BOUND + FRAME_BOUND + 1
        } else {
            OBJECT_BOUND + 1
        };
        let out = Arc::new(Mutex::new(Kept::default()));
        let err = Arc::new(Mutex::new(Kept::default()));
        let (done, finished) = mpsc::channel();
        let over = Arc::new(AtomicBool::new(false));
        let reserved = self
            .reserve_drain("run-stdout", out_keep, &out, done.clone())
            .and_then(|o| {
                Ok((
                    o,
                    self.reserve_drain("run-stderr", STDERR_KEPT, &err, done.clone())?,
                ))
            })
            .and_then(|(o, e)| {
                let feed = match input {
                    Input::None => None,
                    input => Some(self.reserve_feed(input, self.timing.feed, &over)?),
                };
                Ok((o, e, feed))
            });
        drop(done);
        let (out_pipe, err_pipe, feed) = match reserved {
            Ok(pipes) => pipes,
            Err(e) => {
                return not_started(format!(
                    "the root program's output or input could not be served, so nothing ran: {e}"
                ));
            }
        };
        let (feed, fed) = match feed {
            Some((feed, fed)) => (Some(feed), Some(fed)),
            None => (None, None),
        };
        let mut command = child_command(&self.sudo);
        command.arg("-n").arg(&self.admin).arg(verb).arg(agent);
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        if feed.is_some() {
            command.stdin(Stdio::piped());
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(e) => {
                return not_started(format!(
                    "sudo could not be started on the root program's line: {e}"
                ));
            }
        };
        let started_ms = (self.clock)();
        let started_at = Instant::now();
        self.with_agent(agent, |a| {
            if let Some(run) = a.standing.iter_mut().find(|r| r.id == id) {
                run.started_ms = Some(started_ms);
            }
        });
        let _ = tx.send(Event::Started(message("started", &[("run", js(&id))])));
        // **The frame reaches the root program only now**, after the grant
        // answered granted and sudo started (S9), and its end of input
        // follows the bytes.
        if let (Some(feed), Some(stdin)) = (feed, child.stdin.take()) {
            let _ = feed.send(stdin);
        }
        if let Some(pipe) = child.stdout.take() {
            let _ = out_pipe.send(Box::new(pipe));
        }
        if let Some(pipe) = child.stderr.take() {
            let _ = err_pipe.send(Box::new(pipe));
        }
        drop((out_pipe, err_pipe));
        let status = child.wait().ok();
        // A series' feed still waiting for a frame ends with its reader.
        over.store(true, Ordering::SeqCst);
        // **The run's end is read here** (section 8.15): its duration on the
        // monotonic clock from the moment `started` names.
        let elapsed_ms = (self.elapsed)(started_at);
        let until = Instant::now() + PIPE_DRAIN;
        for _ in 0..2 {
            let left = until.saturating_duration_since(Instant::now());
            if finished.recv_timeout(left).is_err() {
                break;
            }
        }
        // **The feed is joined with the run.** Its own bound ends it, so the
        // join waits for its end, and a write that failed is logged, but for
        // the root program closing its input early, whose answer is the
        // authority on why.
        if let Some(fed) = fed {
            let failed = match fed.recv_timeout(self.timing.feed + PIPE_DRAIN) {
                Ok(Err(e)) if e.kind() != std::io::ErrorKind::BrokenPipe => Some(e.to_string()),
                Err(mpsc::RecvTimeoutError::Timeout) => Some("the feed did not end".into()),
                _ => None,
            };
            if let Some(detail) = failed {
                self.record(
                    "feed_failed",
                    &[
                        ("run", js(&id)),
                        ("agent", js(agent)),
                        ("detail", js(&detail)),
                    ],
                );
            }
        }
        let out = std::mem::take(&mut *out.lock().unwrap_or_else(|p| p.into_inner()));
        let err = std::mem::take(&mut *err.lock().unwrap_or_else(|p| p.into_inner()));
        // **Each answer is rendered both ways** (section 8.15): with the
        // run's time, which `ended` keeps and a connection of version 7 or
        // later is sent, and without it, for an older connection.
        let answer = |time: Option<(u64, u64)>| {
            if verb == "read-loop" {
                loop_answer(&id, verb, status, &out, &err, time, (&loop_asked, version))
            } else if verb == "read-prompt" {
                prompt_answer(&id, verb, status, &out, &err, time)
            } else {
                let (line, outcome) = final_line(&id, verb, status, &out, &err, time);
                (Event::Final(line), outcome)
            }
        };
        let (timed, outcome) = answer(Some((started_ms, elapsed_ms)));
        let (untimed, _) = answer(None);
        // A run machine A holds ends in a final line, the frame being a
        // `read-loop`'s or a `read-prompt`'s alone, both held by nothing.
        if !beside(verb)
            && let (Event::Final(timed), Event::Final(untimed)) = (&timed, &untimed)
        {
            self.with_agent(agent, |a| {
                a.standing.retain(|r| r.id != id);
                a.ended = Some(Ended {
                    timed: timed.clone(),
                    untimed: untimed.clone(),
                });
            });
        }
        self.record_run(&id, agent, verb, principal, &outcome);
        let _ = tx.send(if version >= TIMED { timed } else { untimed });
    }

    /// **A feed reserved before its child starts**, as a drain is: the
    /// thread stands before sudo runs and writes the input to the one
    /// standard input it is sent, within `bound` of receiving it, then closes
    /// it, the root program's end of input, and says how the write ended on
    /// the second channel, which the run joins. A process holding the input
    /// unread holds the thread no longer than the bound.
    ///
    /// **A series is fed piece by piece**, each within the bound, until no
    /// more can come or `over` says that the root program has ended.
    #[allow(clippy::type_complexity)]
    fn reserve_feed(
        &self,
        input: Input,
        bound: Duration,
        over: &Arc<AtomicBool>,
    ) -> std::io::Result<(
        mpsc::Sender<std::process::ChildStdin>,
        mpsc::Receiver<std::io::Result<()>>,
    )> {
        let (tx, rx) = mpsc::channel::<std::process::ChildStdin>();
        let (fed_tx, fed_rx) = mpsc::channel();
        let over = Arc::clone(over);
        (self.spawn)(
            "run-stdin",
            Box::new(move || {
                let Ok(mut stdin) = rx.recv() else { return };
                let written = match input {
                    Input::None => Ok(()),
                    Input::Whole(bytes) => feed_within(&mut stdin, &bytes, bound),
                    Input::Series { line, pieces, fed } => {
                        feed_series(&mut stdin, line, &pieces, &fed, bound, &over)
                    }
                };
                drop(stdin);
                let _ = fed_tx.send(written);
            }),
        )?;
        Ok((tx, fed_rx))
    }

    fn record_run(&self, id: &str, agent: &str, verb: &str, principal: &str, outcome: &str) {
        self.record(
            "run",
            &[
                ("run", js(id)),
                ("agent", js(agent)),
                ("verb", js(verb)),
                ("principal", principal.to_string()),
                ("outcome", js(outcome)),
            ],
        );
    }
}

/// **The members a `ran` or a `fault` opens with**: the run and the verb,
/// then, where `time` is given, `started_ms` and `elapsed_ms` (section 8.15).
fn final_members(id: &str, verb: &str, time: Option<(u64, u64)>) -> Vec<(&'static str, String)> {
    let mut members = vec![("run", js(id)), ("verb", js(verb))];
    if let Some((started_ms, elapsed_ms)) = time {
        members.push(("started_ms", started_ms.to_string()));
        members.push(("elapsed_ms", elapsed_ms.to_string()));
    }
    members
}

/// **A `fault`**, section 8.4, its run's time where `time` is given.
fn fault_line(id: &str, verb: &str, time: Option<(u64, u64)>, detail: &str) -> String {
    let mut members = final_members(id, verb, time);
    members.push(("detail", js(detail)));
    message("fault", &members)
}

/// **The run's final line**, section 8.4: `ran` where the root program
/// exited 0 or 1 with one JSON object of at most 64 KiB in UTF-8, carried as
/// it printed it, else `fault`. Returns the line and the outcome for the
/// service's own log.
fn final_line(
    id: &str,
    verb: &str,
    status: Option<ExitStatus>,
    out: &Kept,
    err: &Kept,
    time: Option<(u64, u64)>,
) -> (String, String) {
    let fault = |detail: String| {
        let line = fault_line(id, verb, time, &detail);
        (line, format!("fault: {detail}"))
    };
    let code = match status.map(|s| (s.code(), std::os::unix::process::ExitStatusExt::signal(&s))) {
        Some((Some(code), _)) => code,
        Some((None, Some(signal))) => {
            return fault(format!("the root program ended by signal {signal}"));
        }
        _ => return fault("the root program's end is unread".into()),
    };
    if code != 0 && code != 1 {
        return fault(format!("the root program exited {code}"));
    }
    if out.total > OBJECT_BOUND {
        return fault("its standard output is past 64 KiB".into());
    }
    let Ok(text) = std::str::from_utf8(&out.bytes) else {
        return fault("its standard output is not UTF-8".into());
    };
    let mut values = serde_json::Deserializer::from_str(text).into_iter::<Value>();
    match (values.next(), values.next()) {
        (None, _) => return fault("its standard output carries no object".into()),
        (Some(Err(_)), _) => return fault("its standard output is not one JSON object".into()),
        (Some(Ok(_)), Some(_)) => {
            return fault("its standard output carries more than one value".into());
        }
        (Some(Ok(_)), None) => {}
    }
    if !text.trim_start().starts_with('{') {
        return fault("its standard output carries no object".into());
    }
    let stderr = String::from_utf8_lossy(&err.bytes);
    let mut members = final_members(id, verb, time);
    members.extend([
        ("exit_code", code.to_string()),
        ("answer", compact(text)),
        ("stderr", js(&stderr)),
        ("stderr_cut", (err.total > STDERR_KEPT).to_string()),
    ]);
    let line = message("ran", &members);
    (line, format!("ran, exit {code}"))
}

/// **A `read-loop`'s final line**, section 8.9: at exit 0, a `loop_laid`
/// header and exactly the bytes it names, their count and sha256 agreeing,
/// sent as the `loop` frame, which names the loop and its cap at version 10;
/// `no_loop` alone, sent as `loop` `none`; or, where the list was asked,
/// `loops_listed`, at most eight loops in name order with no bytes after,
/// sent as `loops`. A refusal at exit 1 travels as `ran`, and any other end,
/// a header that disagrees with what follows it or answers another ask than
/// the one asked included, is a `fault`.
fn loop_answer(
    id: &str,
    verb: &str,
    status: Option<ExitStatus>,
    out: &Kept,
    err: &Kept,
    time: Option<(u64, u64)>,
    (asked, version): (&weaver_types::laid_loop::LoopRead, u64),
) -> (Event, String) {
    let listing = matches!(asked, weaver_types::laid_loop::LoopRead::List);
    if status.and_then(|s| s.code()) != Some(0) {
        let (line, outcome) = final_line(id, verb, status, out, err, time);
        return (Event::Final(line), outcome);
    }
    let fault = |detail: &str| {
        let line = fault_line(id, verb, time, detail);
        (Event::Final(line), format!("fault: {detail}"))
    };
    if out.total > out.bytes.len() {
        return fault("its standard output is past a header and 262144 bytes");
    }
    let Some(at) = out.bytes.iter().take(LINE_BOUND).position(|b| *b == b'\n') else {
        return fault("its header is past 4096 bytes or ends without a newline");
    };
    let (head, rest) = (&out.bytes[..at], &out.bytes[at + 1..]);
    let Ok(Value::Object(header)) = serde_json::from_slice::<Value>(head) else {
        return fault("its header is not one JSON object");
    };
    let kind = header.get("kind").and_then(Value::as_str);
    if listing != (kind == Some("loops_listed"))
        && matches!(kind, Some("no_loop" | "loop_laid" | "loops_listed"))
    {
        return fault("its answer is not the one its ask asked");
    }
    let name_of = |value: Option<&Value>| {
        value
            .and_then(Value::as_str)
            .filter(|name| weaver_types::laid_loop::name_admitted(name))
            .map(str::to_string)
    };
    let cap_of = |value: Option<&Value>| {
        value
            .and_then(Value::as_u64)
            .filter(|cap| weaver_types::laid_loop::decodes_admitted(*cap))
    };
    match kind {
        Some("no_loop") => {
            if header.len() != 1 {
                return fault("its no_loop carries a member past its kind");
            }
            if !rest.is_empty() {
                return fault("bytes follow its no_loop");
            }
            (
                Event::Final(message("loop", &[("none", "{}".into())])),
                "ran, no loop".into(),
            )
        }
        Some("loop_laid") => {
            if header.len() != 6 {
                return fault("its loop_laid header carries other than its five members");
            }
            let sha256 = header
                .get("sha256")
                .and_then(Value::as_str)
                .filter(|s| hex64(s));
            let count = header
                .get("bytes")
                .and_then(Value::as_u64)
                .filter(|n| (1..=FRAME_BOUND as u64).contains(n));
            let laid = header
                .get("laid")
                .and_then(Value::as_str)
                .filter(|l| utc_second(l));
            let name = name_of(header.get("name"));
            let cap = cap_of(header.get("max_decodes"));
            let (Some(sha256), Some(count), Some(laid), Some(name), Some(cap)) =
                (sha256, count, laid, name, cap)
            else {
                return fault("its header is of another shape");
            };
            // **The loop read is the one asked** (the planning seat's review
            // of 2026-12-17 on #834): a header naming another is a fault,
            // never sent as the asked loop.
            if *asked != weaver_types::laid_loop::LoopRead::Named(name.clone()) {
                return fault("its loop_laid names another loop than the one asked");
            }
            if rest.len() as u64 != count {
                return fault("the bytes are not the count its header names");
            }
            if format!("{:x}", Sha256::digest(rest)) != sha256 {
                return fault("the bytes' sha256 is not the one its header names");
            }
            let mut members = vec![
                ("length", count.to_string()),
                ("sha256", js(sha256)),
                ("laid", js(laid)),
            ];
            // **An older connection's frame keeps its three members** (the
            // planning seat's answer of 2026-12-17): it asked for `default`.
            if version >= NAMED_LOOPS {
                members.push(("name", js(&name)));
                members.push(("max_decodes", cap.to_string()));
            }
            let line = message("loop", &members);
            (Event::Framed(line, rest.to_vec()), "ran, loop sent".into())
        }
        Some("loops_listed") => {
            if header.len() != 2 || !rest.is_empty() {
                return fault("its loops_listed carries other than its loops, or bytes follow it");
            }
            let Some(Value::Array(loops)) = header.get("loops") else {
                return fault("its loops_listed names no list");
            };
            if loops.len() > weaver_types::laid_loop::LOOPS_LAID {
                return fault("its loops_listed names more than eight loops");
            }
            let mut listed = Vec::with_capacity(loops.len());
            let mut last: Option<String> = None;
            for one in loops {
                let Value::Object(one) = one else {
                    return fault("its loops_listed holds other than objects");
                };
                let name = name_of(one.get("name"));
                let sha256 = one
                    .get("sha256")
                    .and_then(Value::as_str)
                    .filter(|s| hex64(s));
                let count = one
                    .get("bytes")
                    .and_then(Value::as_u64)
                    .filter(|n| (1..=FRAME_BOUND as u64).contains(n));
                let laid = one
                    .get("laid")
                    .and_then(Value::as_str)
                    .filter(|l| utc_second(l));
                let cap = cap_of(one.get("max_decodes"));
                let (5, Some(name), Some(sha256), Some(count), Some(laid), Some(cap)) =
                    (one.len(), name, sha256, count, laid, cap)
                else {
                    return fault("a loop its loops_listed names is of another shape");
                };
                if last.as_ref().is_some_and(|last| *last >= name) {
                    return fault("its loops_listed is not in name order");
                }
                listed.push(object(&[
                    ("name", js(&name)),
                    ("sha256", js(sha256)),
                    ("bytes", count.to_string()),
                    ("laid", js(laid)),
                    ("max_decodes", cap.to_string()),
                ]));
                last = Some(name);
            }
            (
                Event::Final(format!("{{\"loops\":[{}]}}", listed.join(","))),
                "ran, loops listed".into(),
            )
        }
        _ => fault("its answer is neither loop_laid, no_loop nor loops_listed"),
    }
}

/// **A `read-prompt`'s final line**, section 8.12: at exit 0, a
/// `prompt_held` header and exactly the bytes it names, their count and
/// sha256 agreeing, sent as the `prompt` frame; `no_prompt` alone, sent as
/// `prompt` `none`; `prompt_unkept` naming its sha256 and save point, sent as
/// `prompt` `unkept`; or `prompt_unknown` naming its save point, sent as
/// `prompt` `unknown`. A refusal at exit 1 travels as `ran`, and any other
/// end, a header that disagrees with what follows it included, is a `fault`.
fn prompt_answer(
    id: &str,
    verb: &str,
    status: Option<ExitStatus>,
    out: &Kept,
    err: &Kept,
    time: Option<(u64, u64)>,
) -> (Event, String) {
    if status.and_then(|s| s.code()) != Some(0) {
        let (line, outcome) = final_line(id, verb, status, out, err, time);
        return (Event::Final(line), outcome);
    }
    let fault = |detail: &str| {
        let line = fault_line(id, verb, time, detail);
        (Event::Final(line), format!("fault: {detail}"))
    };
    if out.total > out.bytes.len() {
        return fault("its standard output is past a header and 262144 bytes");
    }
    let Some(at) = out.bytes.iter().take(LINE_BOUND).position(|b| *b == b'\n') else {
        return fault("its header is past 4096 bytes or ends without a newline");
    };
    let (head, rest) = (&out.bytes[..at], &out.bytes[at + 1..]);
    let Ok(Value::Object(header)) = serde_json::from_slice::<Value>(head) else {
        return fault("its header is not one JSON object");
    };
    let sha256 = header
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|s| hex64(s));
    let save_point = header
        .get("save_point")
        .and_then(Value::as_str)
        .filter(|s| judge_save_point(s));
    let kind = header.get("kind").and_then(Value::as_str);
    if kind != Some("prompt_held") && !rest.is_empty() {
        return fault("bytes follow an answer that carries none");
    }
    let shaped = |members: usize| header.len() == members;
    match kind {
        Some("no_prompt") if shaped(1) => (
            Event::Final(message("prompt", &[("none", "{}".into())])),
            "ran, no prompt".into(),
        ),
        Some("prompt_unkept") if shaped(3) => {
            let (Some(sha256), Some(save_point)) = (sha256, save_point) else {
                return fault("its prompt_unkept is of another shape");
            };
            let unkept = object(&[("sha256", js(sha256)), ("save_point", js(save_point))]);
            (
                Event::Final(message("prompt", &[("unkept", unkept)])),
                "ran, prompt unkept".into(),
            )
        }
        Some("prompt_unknown") if shaped(2) => {
            let Some(save_point) = save_point else {
                return fault("its prompt_unknown is of another shape");
            };
            let unknown = object(&[("save_point", js(save_point))]);
            (
                Event::Final(message("prompt", &[("unknown", unknown)])),
                "ran, prompt unknown".into(),
            )
        }
        Some("prompt_held") if shaped(4) => {
            let count = header
                .get("bytes")
                .and_then(Value::as_u64)
                .filter(|n| (1..=FRAME_BOUND as u64).contains(n));
            let (Some(sha256), Some(count), Some(save_point)) = (sha256, count, save_point) else {
                return fault("its header is of another shape");
            };
            if rest.len() as u64 != count {
                return fault("the bytes are not the count its header names");
            }
            if format!("{:x}", Sha256::digest(rest)) != sha256 {
                return fault("the bytes' sha256 is not the one its header names");
            }
            let line = message(
                "prompt",
                &[
                    ("length", count.to_string()),
                    ("sha256", js(sha256)),
                    ("save_point", js(save_point)),
                ],
            );
            (
                Event::Framed(line, rest.to_vec()),
                "ran, prompt sent".into(),
            )
        }
        Some("no_prompt" | "prompt_unkept" | "prompt_unknown" | "prompt_held") => {
            fault("its answer carries other members than its kind's")
        }
        _ => {
            fault("its answer is none of prompt_held, no_prompt, prompt_unkept and prompt_unknown")
        }
    }
}

/// `YYYY-MM-DDTHH:MM:SSZ`, a time in UTC to the second (section 8.9's
/// `laid`): its layout, and each field in its range, the day within the
/// days its month has in that year (Gregorian leap years), as the root
/// program's calendar writes no other.
fn utc_second(text: &str) -> bool {
    let b = text.as_bytes();
    let layout = b.len() == 20
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            19 => *c == b'Z',
            _ => c.is_ascii_digit(),
        });
    let field = |at: usize| u32::from(b[at] - b'0') * 10 + u32::from(b[at + 1] - b'0');
    let days_in = |year: u32, month: u32| match month {
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => 31,
    };
    layout
        && (1..=12).contains(&field(5))
        && (1..=days_in(field(0) * 100 + field(2), field(5))).contains(&field(8))
        && field(11) < 24
        && field(14) < 60
        && field(17) < 60
}

// ---------------------------------------------------------------------------
// The log
// ---------------------------------------------------------------------------

/// The extended attribute look of the root program's log check: an entry
/// beyond the mode refuses.
fn carries_access_entries(file: &std::fs::File) -> bool {
    for name in [c"system.posix_acl_access", c"system.posix_acl_default"] {
        // SAFETY: a size query with no buffer, on a descriptor this frame
        // borrows and a NUL-terminated name.
        let size = unsafe {
            nix::libc::fgetxattr(file.as_raw_fd(), name.as_ptr(), std::ptr::null_mut(), 0)
        };
        if size >= 0 {
            return true;
        }
        match nix::errno::Errno::last() {
            nix::errno::Errno::ENODATA | nix::errno::Errno::EOPNOTSUPP => {}
            _ => return true,
        }
    }
    false
}

impl Service {
    /// **The log judged**, section 8.6 and `weaver-admin-Spec` section 8:
    /// opened without following a link and non-blocking, a regular file with
    /// one link, root's, and carrying no access entry beyond its mode.
    fn judge_log(&self, path: &Path) -> Result<std::fs::File, String> {
        let file = open_nofollow(path, nix::libc::O_NONBLOCK)
            .map_err(|e| format!("{} is unread: {e}", path.display()))?;
        let meta = file
            .metadata()
            .map_err(|e| format!("{} is unread: {e}", path.display()))?;
        if !meta.is_file() {
            return Err(format!("{} is not a regular file", path.display()));
        }
        if meta.nlink() != 1 {
            return Err(format!("{} has a second link", path.display()));
        }
        if meta.uid() != self.root_owner {
            return Err(format!("{} is not root's", path.display()));
        }
        if carries_access_entries(&file) {
            return Err(format!(
                "{} carries an access entry beyond its mode",
                path.display()
            ));
        }
        Ok(file)
    }

    fn log_path(&self, agent: &str) -> Result<PathBuf, String> {
        Ok(self.agent_key(agent, "territory")?.join("admin.log"))
    }
}

/// **One appended line as its message**, section 8.6.
fn log_message(own_uid: u32, bytes: &[u8]) -> String {
    if bytes.len() > LOG_LINE_BOUND {
        return message("log", &[("oversized", bytes.len().to_string())]);
    }
    if let Ok(text) = std::str::from_utf8(bytes)
        && let Ok(Value::Object(line)) = serde_json::from_str::<Value>(text)
    {
        // The line's `uid` alone (section 8.6): the relay's lines, judged
        // by their `peer_uid`, retired with the relay.
        let through = line.get("uid").and_then(Value::as_u64) == Some(u64::from(own_uid));
        return message(
            "log",
            &[
                ("line", compact(text)),
                ("through_service", through.to_string()),
            ],
        );
    }
    message(
        "log",
        &[
            ("text", js(&String::from_utf8_lossy(bytes))),
            ("through_service", "false".into()),
        ],
    )
}

/// The lines of a file read as it grows: complete lines become messages, a
/// line past 8 KiB is counted and never kept, and where the reading starts
/// inside a line, its rest is skipped.
#[derive(Default)]
struct Lines {
    partial: Vec<u8>,
    oversized: Option<usize>,
    skipping: bool,
}

impl Lines {
    /// **Takes lines while the messages queued stand below `limit`**, so what
    /// is read is bounded by the messages it makes and not by its raw bytes:
    /// a line whose message is six times its length is read no further ahead
    /// than a JSON line. Answers the bytes taken, each piece whole.
    fn take(&mut self, own_uid: u32, bytes: &[u8], out: &mut Vec<u8>, limit: usize) -> usize {
        let mut taken = 0;
        for piece in bytes.split_inclusive(|b| *b == b'\n') {
            if out.len() >= limit {
                break;
            }
            taken += piece.len();
            let (body, complete) = match piece.strip_suffix(b"\n") {
                Some(body) => (body, true),
                None => (piece, false),
            };
            if self.skipping {
                self.skipping = !complete;
                continue;
            }
            if let Some(length) = self.oversized.as_mut() {
                *length += body.len();
            } else if self.partial.len() + body.len() > LOG_LINE_BOUND {
                self.oversized = Some(self.partial.len() + body.len());
                self.partial.clear();
            } else {
                self.partial.extend_from_slice(body);
            }
            if complete {
                let line = match self.oversized.take() {
                    Some(length) => message("log", &[("oversized", length.to_string())]),
                    None => log_message(own_uid, &self.partial),
                };
                out.extend_from_slice(line.as_bytes());
                out.push(b'\n');
                self.partial.clear();
            }
        }
        taken
    }
}

/// How many bytes before the reading point a log connection keeps.
const BEFORE_KEPT: usize = 64;

/// The last bytes a log connection read, ending at its offset.
#[derive(Default)]
struct Before(Vec<u8>);

impl Before {
    /// The bytes before `offset`, at most `BEFORE_KEPT`, read from the file.
    fn read(file: &std::fs::File, offset: u64) -> Before {
        let n = offset.min(BEFORE_KEPT as u64) as usize;
        let mut bytes = vec![0_u8; n];
        match file.read_exact_at(&mut bytes, offset - n as u64) {
            Ok(()) => Before(bytes),
            Err(_) => Before::default(),
        }
    }

    fn extend(&mut self, taken: &[u8]) {
        self.0.extend_from_slice(taken);
        let excess = self.0.len().saturating_sub(BEFORE_KEPT);
        self.0.drain(..excess);
    }

    /// **The file still holds the bytes read before `offset`**. A read that
    /// fails is not a change: the length and the identity checks judge it.
    fn stands(&self, file: &std::fs::File, offset: u64) -> bool {
        if self.0.is_empty() || offset < self.0.len() as u64 {
            return true;
        }
        let mut now = vec![0_u8; self.0.len()];
        match file.read_exact_at(&mut now, offset - self.0.len() as u64) {
            Ok(()) => now == self.0,
            Err(_) => true,
        }
    }
}

/// **Whether the log's length ends inside a line**, read off the history
/// kept before it: the last byte kept is not a newline. `None` where the
/// length is past 0 and no byte before it could be read, a boundary that
/// nothing verifies, so the log does not open on it.
fn boundary(before: &Before, start: u64) -> Option<bool> {
    match before.0.last() {
        Some(last) => Some(*last != b'\n'),
        None if start == 0 => Some(false),
        None => None,
    }
}

/// **One read at `offset`, kept only where the history before it still
/// stands after the read** (#667's review, section 8.6): a writer that cuts
/// and regrows the file between the tick's check and this read would hand over
/// the new file's bytes at the old offset, and the prefix would be lost with
/// no `truncated`. `None` is that rewrite: nothing is taken from the read.
fn read_kept(
    file: &std::fs::File,
    offset: u64,
    before: &Before,
    chunk: &mut [u8],
) -> std::io::Result<Option<usize>> {
    let n = file.read_at(chunk, offset)?;
    if n > 0 && !kept_after(file, offset, before) {
        return Ok(None);
    }
    Ok(Some(n))
}

/// **The history still stands after a read**: the bytes before the offset are
/// those read, read again here, where a read that fails or comes up short is
/// a rewrite. `Before::stands` reads a failed read as no change, for the
/// tick's own check, where the length check judges a shorter file. Here a
/// file cut below the offset after the read, at any moment before this read
/// of the history, is a rewrite of what was just read (#667's review). With
/// no history kept, the file must still reach the offset.
fn kept_after(file: &std::fs::File, offset: u64, before: &Before) -> bool {
    let kept = before.0.len() as u64;
    if kept == 0 || offset < kept {
        return file.metadata().is_ok_and(|m| m.len() >= offset);
    }
    let mut now = vec![0_u8; before.0.len()];
    match file.read_exact_at(&mut now, offset - kept) {
        Ok(()) => now == before.0,
        Err(_) => false,
    }
}

fn log(
    service: &Arc<Service>,
    mut stream: UnixStream,
    agent: &str,
    version: u64,
    pending: Vec<u8>,
    arrived: Instant,
) {
    let unread = |detail: String| Refusal::new("log_unread", detail);
    if let Some(size) = service.log_send_buffer {
        let _ = nix::sys::socket::setsockopt(&stream, nix::sys::socket::sockopt::SndBuf, &size);
    }
    let path = match service.log_path(agent) {
        Ok(path) => path,
        Err(detail) => return refuse(stream, unread(detail)),
    };
    let file = match service.judge_log(&path) {
        Ok(file) => file,
        Err(detail) => return refuse(stream, unread(detail)),
    };
    if arrived.elapsed() > service.timing.judge_cut {
        return refuse(
            stream,
            unread("the log was not judged within 8 seconds".into()),
        );
    }
    // **Lines appended from the length read just before `open` is answered**
    // (section 8.6): a line appended after `open` is always carried, and one
    // appended in the moment between this read and the send may be carried
    // too, since nothing the service can read separates the two without the
    // writer. A length that ends inside a line marks that line's rest to be
    // skipped.
    let start = match file.metadata() {
        Ok(meta) => meta.len(),
        Err(e) => return refuse(stream, unread(format!("{} is unread: {e}", path.display()))),
    };
    // The bytes before the length, read with it, so a cut between this read
    // and the first look is seen, and the line boundary is read off those
    // same bytes (#667's second review), never off a read of its own that a
    // cut and regrow between the two could answer otherwise.
    let before = Before::read(&file, start);
    let Some(inside_a_line) = boundary(&before, start) else {
        return refuse(
            stream,
            unread(format!(
                "{} is unread: the bytes before its length could not be read",
                path.display()
            )),
        );
    };
    if send(&mut stream, &service.open_line(version)).is_err() {
        return;
    }
    // **The newer connection replaces the older only once it has opened**:
    // one that closed before `open`, or whose byte past its opening line
    // stands unread by now, in `pending` or on the socket, closes no tail that
    // stands.
    match (pending.is_empty(), peek(&stream)) {
        (false, _) | (true, Peek::Byte) => {
            return refuse(
                stream,
                Refusal::new("ask_malformed", "a byte arrived on a log connection"),
            );
        }
        (true, Peek::Closed) => return,
        (true, Peek::Nothing) => {}
    }
    let generation = service.with_agent(agent, |a| {
        a.log_generation += 1;
        a.log_generation
    });
    tail(
        service,
        stream,
        (agent, generation),
        &path,
        file,
        (start, inside_a_line, before),
    );
}

/// **The log's lines as appended**, from `open`, with no history: the file
/// looked at every tick for a newer connection, a byte from the connector, a
/// replacement, a truncation and new bytes, and what is queued written as the
/// connector takes it.
fn tail(
    service: &Arc<Service>,
    mut stream: UnixStream,
    (agent, generation): (&str, u64),
    path: &Path,
    mut file: std::fs::File,
    (start, inside_a_line, mut before): (u64, bool, Before),
) {
    let identity = |m: &std::fs::Metadata| (m.dev(), m.ino());
    let Ok(meta) = file.metadata() else { return };
    let mut offset = start;
    let mut ident = identity(&meta);
    // **The bytes just before the reading point** (`before`), kept to see a
    // truncation the length alone hides: a file cut and grown past the offset
    // between two looks is the same inode and no shorter, but the bytes before
    // the offset are no longer the ones read.
    let mut lines = Lines {
        skipping: inside_a_line,
        ..Lines::default()
    };
    let mut unsent: Vec<u8> = Vec::new();
    let mut mid_line = false;
    // When the connector last took a byte, or the queue last stood below
    // 1 MiB: the stall is measured only while 1 MiB stands (section 8.6).
    let mut took = Instant::now();
    if stream.set_nonblocking(true).is_err() {
        return;
    }
    let discontinuity = |kind: &str, out: &mut Vec<u8>| {
        out.extend_from_slice(message("log", &[("discontinuity", js(kind))]).as_bytes());
        out.push(b'\n');
    };
    loop {
        if service.with_agent(agent, |a| a.log_generation) != generation {
            return;
        }
        let mut byte = [0_u8; 64];
        match stream.read(&mut byte) {
            Ok(0) => return,
            Ok(_) => {
                if !mid_line {
                    let _ = stream.write(
                        format!(
                            "{}\n",
                            Refusal::new("ask_malformed", "a byte arrived on a log connection")
                                .line()
                        )
                        .as_bytes(),
                    );
                }
                return;
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                ) => {}
            Err(_) => return,
        }
        let same = std::fs::symlink_metadata(path)
            .map(|m| identity(&m) == ident)
            .unwrap_or(false);
        if !same {
            match service.judge_log(path) {
                Ok(newer) => {
                    file = newer;
                    let Ok(m) = file.metadata() else { return };
                    ident = identity(&m);
                    offset = 0;
                    before = Before::default();
                    lines = Lines::default();
                    discontinuity("replaced", &mut unsent);
                }
                Err(_) => return,
            }
        }
        let Ok(len) = file.metadata().map(|m| m.len()) else {
            return;
        };
        if len < offset || !before.stands(&file, offset) {
            offset = 0;
            before = Before::default();
            lines = Lines::default();
            discontinuity("truncated", &mut unsent);
        }
        let mut chunk = vec![0_u8; 64 * 1024];
        while offset < len && unsent.len() < LOG_UNSENT {
            let want = ((len - offset) as usize).min(chunk.len());
            match read_kept(&file, offset, &before, &mut chunk[..want]) {
                Ok(None) => {
                    offset = 0;
                    before = Before::default();
                    lines = Lines::default();
                    discontinuity("truncated", &mut unsent);
                    break;
                }
                Ok(Some(0)) => break,
                Ok(Some(n)) => {
                    let taken = lines.take(service.own_uid, &chunk[..n], &mut unsent, LOG_UNSENT);
                    before.extend(&chunk[..taken]);
                    offset += taken as u64;
                    if taken < n {
                        break;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return,
            }
        }
        while !unsent.is_empty() {
            match stream.write(&unsent) {
                Ok(0) => return,
                Ok(n) => {
                    mid_line = unsent[n - 1] != b'\n';
                    unsent.drain(..n);
                    took = Instant::now();
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return,
            }
        }
        // **The stall starts when the queue reaches 1 MiB** (#667's second
        // review): a pause while less stands unsent is not counted, so a
        // later burst that fills the queue gives the connector its whole
        // second from that moment.
        if unsent.len() < LOG_UNSENT {
            took = Instant::now();
        }
        // **The close measures the connector, not the read** (section 8.6):
        // the service's own read fills the queue to 1 MiB after any backlog,
        // so 1 MiB standing is not enough. The connector must also have taken
        // no byte for 1 second, past which a line appended cannot reach it
        // within section 8.6's 1 second. A connector that pauses and reads
        // again is not closed.
        if unsent.len() >= LOG_UNSENT && took.elapsed() >= service.timing.log_stall {
            // **Best effort**: the refusal goes only where the connection
            // takes it whole after the line it is in.
            let behind = format!(
                "{}\n",
                Refusal::new("log_behind", "1 MiB stands unsent").line()
            );
            let rest = if mid_line {
                unsent
                    .iter()
                    .position(|b| *b == b'\n')
                    .map(|at| &unsent[..=at])
            } else {
                Some(&unsent[..0])
            };
            if let Some(rest) = rest
                && stream.write(rest).ok() == Some(rest.len())
            {
                let _ = stream.write(behind.as_bytes());
            }
            return;
        }
        std::thread::sleep(service.timing.log_tick);
    }
}

#[cfg(test)]
#[path = "weaver-admin-service/tests.rs"]
mod tests;
