//! **Every act on an agent leaves a timed record for the agent's trace**, per
//! `weaver-admin-Spec` section 8 on the operator's word of 2026-12-11: this
//! crate composes the floor's `AdminActRecord` at each act's end, queues it in
//! the territory's `acts.ndjson` beside the act's final `admin.log` line, and a
//! serving or `Seeding` start step hands the oldest queued records to the
//! harness, which writes them after `load`. This crate links no trace crate:
//! the harness stays the trace's single writer.
//!
//! The clocks are read here: the act's start before the agent's root is
//! admitted, and its end directly before the final line.

use std::cell::RefCell;
use std::io::Read;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::rc::Rc;
use std::time::{Duration, Instant};

use weaver_types::admin_act::{
    ADMIN_ACT_BOUND, ActInput, AdminActRecord, HANDED_ACTS_BYTES, HANDED_ACTS_MAX, judge,
};
use weaver_types::{LifecycleAnswer, LifecycleRefusal};

/// The queue's name in the territory.
pub(crate) const QUEUE: &str = "acts.ndjson";

/// The replacement's temporary name in the territory, renamed over the queue.
const QUEUE_PARTIAL: &str = "acts.ndjson.partial";

/// Where the kernel spells its boot identifier.
const BOOT_ID: &str = "/proc/sys/kernel/random/boot_id";

/// How many times an appender reopens a queue a replacement renamed away
/// beneath it before it gives the record up as `unqueued`.
const REOPENS: usize = 8;

/// **How long the queue's lock is waited for.** An exclusive `flock` needs no
/// right to write, so any process that can read the queue can hold it, and a
/// wait with no end would hold every verb, and a load's run lock with it.
const LOCK_WAIT_SECS: u64 = 10;

/// How often a held lock is tried again.
const LOCK_POLL: Duration = Duration::from_millis(20);

/// **The act's start** (Spec section 8, the two clocks): its `act` drawn from
/// the operating system's randomness, the wall clock, the kernel's monotonic
/// clock and the kernel's boot identifier, read before the agent's root is
/// admitted. A draw that fails is carried as its reason, and the act's record
/// is then `unqueued` with it.
#[derive(Debug, Clone)]
pub(crate) struct ActStart {
    pub(crate) act: Result<String, String>,
    pub(crate) wall_ms: u64,
    pub(crate) monotonic_ns: Result<u64, String>,
    pub(crate) boot: Result<String, String>,
}

impl ActStart {
    /// Reads the start, and clears what an earlier act on this thread noted.
    pub(crate) fn draw() -> Self {
        CAPTURED.with(|captured| *captured.borrow_mut() = Captured::default());
        ActStart {
            act: crate::random::random_hex(8)
                .map_err(|e| format!("the act's identifier was not drawn: {e}")),
            wall_ms: wall_ms(),
            monotonic_ns: monotonic_ns(),
            boot: std::fs::read_to_string(BOOT_ID)
                .map(|id| id.trim().to_string())
                .map_err(|e| format!("the boot identifier did not read: {e}")),
        }
    }
}

/// **The act's end**, both clocks read directly before the final line.
#[derive(Debug, Clone)]
pub(crate) struct ActEnd {
    pub(crate) wall_ms: u64,
    pub(crate) monotonic_ns: Result<u64, String>,
}

impl ActEnd {
    pub(crate) fn read() -> Self {
        ActEnd {
            wall_ms: wall_ms(),
            monotonic_ns: monotonic_ns(),
        }
    }
}

/// **The act's duration in whole milliseconds, rounded down**, the
/// difference of its two monotonic readings, which a wall-clock step cannot
/// move. None where either reading failed, so no duration is measured from
/// the clock's origin.
pub(crate) fn elapsed_ms(start: &ActStart, end: &ActEnd) -> Option<u64> {
    let (Ok(started), Ok(ended)) = (&start.monotonic_ns, &end.monotonic_ns) else {
        return None;
    };
    Some(ended.saturating_sub(*started) / 1_000_000)
}

/// Milliseconds since the epoch.
pub(crate) fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The kernel's monotonic clock in nanoseconds, or why it did not read.
pub(crate) fn monotonic_ns() -> Result<u64, String> {
    let mut now = nix::libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: clock_gettime writes one timespec this frame owns.
    if unsafe { nix::libc::clock_gettime(nix::libc::CLOCK_MONOTONIC, &mut now) } != 0 {
        return Err(format!(
            "the monotonic clock did not read: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok((now.tv_sec as u64) * 1_000_000_000 + now.tv_nsec as u64)
}

/// The sha256 hex of `bytes`, lowercase.
pub(crate) fn digest(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    format!("{:x}", sha2::Sha256::digest(bytes))
}

/// One input by name, digest and length, never by value.
pub(crate) fn input(name: &str, bytes: &[u8]) -> ActInput {
    ActInput {
        name: name.into(),
        sha256: digest(bytes),
        bytes: bytes.len() as u64,
    }
}

/// What the act noted on its way that its end cannot read back: the
/// declaration as the inventory read it, and the run it stood or directed.
#[derive(Debug, Default)]
struct Captured {
    declaration: Option<ActInput>,
    run: Option<String>,
}

thread_local! {
    /// One act runs on one thread, the binary's main one and each test's own,
    /// so a thread's notes are its act's alone.
    static CAPTURED: RefCell<Captured> = RefCell::new(Captured::default());
}

/// Notes `agent.toml` as the inventory read it, the record's `declaration`.
pub(crate) fn note_declaration(bytes: &[u8]) {
    CAPTURED.with(|captured| captured.borrow_mut().declaration = Some(input("declaration", bytes)));
}

/// Notes the run the act stood or directed, the record's `run`.
pub(crate) fn note_run(run: &str) {
    CAPTURED.with(|captured| captured.borrow_mut().run = Some(run.to_string()));
}

/// The run this thread's act has noted so far, for a test of a verb's path.
#[cfg(test)]
pub(crate) fn noted_run() -> Option<String> {
    CAPTURED.with(|captured| captured.borrow().run.clone())
}

fn take_captured() -> Captured {
    CAPTURED.with(|captured| std::mem::take(&mut *captured.borrow_mut()))
}

/// **Standard input, tallied as the verb reads it**: the record's `stdin` is
/// the bytes the act read, by digest and length.
#[derive(Default)]
pub(crate) struct Tally {
    hasher: sha2::Sha256,
    bytes: u64,
}

impl Tally {
    /// The `stdin` input, absent where the act read nothing.
    pub(crate) fn input(tally: &Rc<RefCell<Tally>>) -> Option<ActInput> {
        use sha2::Digest as _;
        let tally = tally.borrow();
        (tally.bytes > 0).then(|| ActInput {
            name: "stdin".into(),
            sha256: format!("{:x}", tally.hasher.clone().finalize()),
            bytes: tally.bytes,
        })
    }
}

/// A reader whose every byte read is tallied.
pub(crate) struct Tallied<R> {
    inner: R,
    tally: Rc<RefCell<Tally>>,
}

impl<R> Tallied<R> {
    pub(crate) fn new(inner: R, tally: Rc<RefCell<Tally>>) -> Self {
        Tallied { inner, tally }
    }
}

impl<R: Read> Read for Tallied<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        use sha2::Digest as _;
        let n = self.inner.read(buf)?;
        let mut tally = self.tally.borrow_mut();
        tally.hasher.update(&buf[..n]);
        tally.bytes += n as u64;
        Ok(n)
    }
}

/// **The act's record** (`weaver-trace-Spec` section 3's members): `inputs`
/// the act's standard input and the declaration it read; `answer` or `refused` its outcome's word; `run` the run it stood or
/// directed, noted on the way or named by its answer; `save_point` the save
/// point it published or named, from its answer. Answers why it cannot be
/// composed: a clock that did not read, or a record past its bound or its
/// judgment.
#[allow(clippy::too_many_arguments)]
pub(crate) fn compose(
    verb: &str,
    command: String,
    uid: u32,
    start: &ActStart,
    end: &ActEnd,
    stdin: Option<ActInput>,
    outcome: &Result<LifecycleAnswer, LifecycleRefusal>,
) -> Result<AdminActRecord, String> {
    let captured = take_captured();
    let act = start.act.clone()?;
    let boot = start.boot.clone()?;
    let started_monotonic = start.monotonic_ns.clone()?;
    let ended_monotonic = end.monotonic_ns.clone()?;
    let (answer, refused) = match outcome {
        Ok(answer) => (Some(word(serde_json::to_value(answer))), None),
        Err(refusal) => (None, Some(word(serde_json::to_value(refusal)))),
    };
    let (answered_run, save_point) = match outcome {
        Ok(LifecycleAnswer::Left {
            save_point: Some(report),
            ..
        })
        | Ok(LifecycleAnswer::SavePointTaken { report }) => {
            (Some(report.run.0.clone()), Some(report.name.clone()))
        }
        Ok(LifecycleAnswer::RestoreNamed { name, .. }) => (None, Some(name.clone())),
        Ok(LifecycleAnswer::PromptSeeded { save_point, .. })
        | Ok(LifecycleAnswer::StateSeeded { save_point, .. })
        | Ok(LifecycleAnswer::TablesInstalled { save_point, .. }) => {
            (None, Some(save_point.clone()))
        }
        _ => (None, None),
    };
    let record = AdminActRecord {
        act,
        verb: verb.to_string(),
        command,
        uid,
        inputs: [stdin, captured.declaration]
            .into_iter()
            .flatten()
            .collect(),
        answer,
        refused,
        run: captured.run.or(answered_run),
        save_point,
        started_wall_ms: start.wall_ms,
        ended_wall_ms: end.wall_ms,
        started_monotonic_ns: started_monotonic.to_string(),
        ended_monotonic_ns: ended_monotonic.to_string(),
        boot,
    };
    let rendered = record.render();
    if rendered.len() > ADMIN_ACT_BOUND {
        return Err(format!(
            "the record is {} bytes, past its bound of {ADMIN_ACT_BOUND}",
            rendered.len()
        ));
    }
    judge(rendered.as_bytes()).map_err(|why| format!("the record fails its judgment: {why:?}"))?;
    Ok(record)
}

/// An answer's or refusal's `kind`, its word.
fn word(value: Result<serde_json::Value, serde_json::Error>) -> String {
    value
        .ok()
        .and_then(|value| value["kind"].as_str().map(str::to_string))
        .unwrap_or_default()
}

/// **What became of a record's queuing**, the final line's word where it was
/// not queued (Spec section 8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Queuing {
    Queued,
    /// Nothing of it stands in the queue.
    Unqueued(String),
    /// A failed write could not be undone: what it left may yet be handed.
    Unrestored {
        write: String,
        truncate: String,
    },
}

/// **Opens the queue as `admin.log` is opened** (Spec section 8): beneath the
/// territory's descriptor, created `0640` where absent, read and written for
/// appending, never through a link, non-blocking until judged a regular file
/// with one link, this crate's own, carrying no access entry beyond its mode,
/// then set to `owner` and `0640`. None where the descriptor opened has
/// already lost its last link, a replacement having renamed the queue away
/// between the open and the judgment, so the caller opens again. `hook`
/// runs at the two places a replacement can land, which a test uses.
fn open_queue(
    territory: BorrowedFd<'_>,
    owner: (u32, u32),
    hook: &mut dyn FnMut(Opening),
) -> Result<Option<std::fs::File>, String> {
    use nix::fcntl::OFlag;
    use std::os::unix::fs::MetadataExt;
    let fd = nix::fcntl::openat(
        territory,
        QUEUE,
        OFlag::O_RDWR
            | OFlag::O_APPEND
            | OFlag::O_CREAT
            | OFlag::O_NOFOLLOW
            | OFlag::O_NONBLOCK
            | OFlag::O_CLOEXEC,
        nix::sys::stat::Mode::from_bits_truncate(0o640),
    )
    .map_err(|e| format!("the queue does not open: {e}"))?;
    let file = std::fs::File::from(fd);
    hook(Opening::Opened);
    let metadata = file
        .metadata()
        .map_err(|e| format!("the queue does not stat: {e}"))?;
    if !metadata.is_file() {
        return Err("the queue is not a regular file".into());
    }
    if metadata.nlink() == 0 {
        return Ok(None);
    }
    if metadata.nlink() != 1 {
        return Err("the queue has more than one link".into());
    }
    if metadata.uid() != nix::unistd::geteuid().as_raw() {
        return Err("the queue is not this crate's own".into());
    }
    match crate::carries_access_entries_fd(file.as_fd()) {
        Ok(false) => {}
        Ok(true) => return Err("the queue carries an access entry beyond its mode".into()),
        Err(e) => return Err(format!("the queue's access entries do not read: {e}")),
    }
    std::os::unix::fs::fchown(&file, Some(owner.0), Some(owner.1))
        .map_err(|e| format!("the queue is not given its owner: {e}"))?;
    nix::sys::stat::fchmod(&file, nix::sys::stat::Mode::from_bits_truncate(0o640))
        .map_err(|e| format!("the queue is not given its mode: {e}"))?;
    let status = nix::fcntl::fcntl(&file, nix::fcntl::FcntlArg::F_GETFL)
        .map_err(|e| format!("the queue's flags do not read: {e}"))?;
    nix::fcntl::fcntl(
        &file,
        nix::fcntl::FcntlArg::F_SETFL(OFlag::from_bits_truncate(status) - OFlag::O_NONBLOCK),
    )
    .map_err(|e| format!("the queue's flags are not set: {e}"))?;
    Ok(Some(file))
}

/// Where in the queue's opening a test's hook runs: once the descriptor is
/// open and before it is judged, and once it is judged and before its lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opening {
    Opened,
    Judged,
}

/// **The queue opened and locked, its descriptor still naming the path**
/// (Spec section 8): an exclusive `flock` on the open descriptor, then the
/// device and inode of `fstat` matched against the path's `lstat`, and the
/// queue reopened and locked again where a replacement renamed it away. The
/// lock is released when the file drops. A lock not taken within `wait`, the
/// reopenings included, is not taken.
fn locked_queue(
    territory: BorrowedFd<'_>,
    owner: (u32, u32),
    wait: Duration,
) -> Result<std::fs::File, String> {
    locked_queue_with(territory, owner, wait, &mut |_| {})
}

/// [`locked_queue`], with the opening's `hook`.
fn locked_queue_with(
    territory: BorrowedFd<'_>,
    owner: (u32, u32),
    wait: Duration,
    hook: &mut dyn FnMut(Opening),
) -> Result<std::fs::File, String> {
    let deadline = Instant::now() + wait;
    for _ in 0..REOPENS {
        let Some(file) = open_queue(territory, owner, hook)? else {
            continue;
        };
        hook(Opening::Judged);
        loop {
            // SAFETY: flock on a descriptor this function owns.
            let request = nix::libc::LOCK_EX | nix::libc::LOCK_NB;
            if unsafe { nix::libc::flock(file.as_raw_fd(), request) } == 0 {
                break;
            }
            let error = std::io::Error::last_os_error();
            match error.kind() {
                std::io::ErrorKind::Interrupted => {}
                std::io::ErrorKind::WouldBlock if Instant::now() < deadline => {
                    std::thread::sleep(LOCK_POLL);
                }
                _ => return Err(format!("the queue's lock is not taken: {error}")),
            }
        }
        let held = nix::sys::stat::fstat(&file)
            .map_err(|e| format!("the locked queue does not stat: {e}"))?;
        match nix::sys::stat::fstatat(territory, QUEUE, nix::fcntl::AtFlags::AT_SYMLINK_NOFOLLOW) {
            Ok(named) if named.st_dev == held.st_dev && named.st_ino == held.st_ino => {
                return Ok(file);
            }
            Ok(_) | Err(nix::errno::Errno::ENOENT) => continue,
            Err(e) => return Err(format!("the queue's path does not stat: {e}")),
        }
    }
    Err("the queue was replaced beneath every reopening".into())
}

/// **Appends one record's line** (Spec section 8, the queue): under the lock,
/// the queue's length read, a line feed written first where the queue does not
/// end in one, and the line written in one `write`. A write that fails or
/// writes short is truncated back to the length read, `unqueued`, and where
/// the truncate fails too, `unrestored` with both reasons.
pub(crate) fn queue(territory: BorrowedFd<'_>, owner: (u32, u32), line: &str) -> Queuing {
    queue_within(territory, owner, line, Duration::from_secs(LOCK_WAIT_SECS))
}

/// [`queue`], waiting at most `wait` for the lock, which a test shortens.
fn queue_within(
    territory: BorrowedFd<'_>,
    owner: (u32, u32),
    line: &str,
    wait: Duration,
) -> Queuing {
    let file = match locked_queue(territory, owner, wait) {
        Ok(file) => file,
        Err(why) => return Queuing::Unqueued(why),
    };
    queue_into(&file, line, |file, bytes| nix::unistd::write(file, bytes))
}

/// [`queue`]'s write on the locked `file`, through `write`, which a test
/// replaces to fail or write short.
pub(crate) fn queue_into(
    file: &std::fs::File,
    line: &str,
    write: impl FnOnce(&std::fs::File, &[u8]) -> nix::Result<usize>,
) -> Queuing {
    let length = match file.metadata() {
        Ok(metadata) => metadata.len(),
        Err(e) => return Queuing::Unqueued(format!("the queue's length does not read: {e}")),
    };
    let mut last = [0u8; 1];
    let ended = length == 0
        || matches!(
            nix::sys::uio::pread(file, &mut last, (length - 1) as i64),
            Ok(1) if last[0] == b'\n'
        );
    let mut bytes = Vec::with_capacity(line.len() + 2);
    if !ended {
        bytes.push(b'\n');
    }
    bytes.extend_from_slice(line.as_bytes());
    bytes.push(b'\n');
    let why = match write(file, &bytes) {
        Ok(n) if n == bytes.len() => return Queuing::Queued,
        Ok(n) => format!("the queue took {n} of {} bytes", bytes.len()),
        Err(e) => format!("the queue's write failed: {e}"),
    };
    match file.set_len(length) {
        Ok(()) => Queuing::Unqueued(why),
        Err(e) => Queuing::Unrestored {
            write: why,
            truncate: format!("the queue was not truncated back: {e}"),
        },
    }
}

/// **What a start step hands** (Spec section 8, the handing): the queue's
/// length at the read, the oldest records that passed the judgment, at most
/// 256 and 1,048,832 bytes, in their canonical form, the lines that passed and
/// wait for a later enter, whether the read ended on a fragment, and the
/// lines that failed, by digest and length, to be logged `unhandled`.
#[derive(Debug, Default)]
pub(crate) struct Handing {
    pub(crate) noted: u64,
    pub(crate) handed: Vec<AdminActRecord>,
    pub(crate) canonical: String,
    pub(crate) kept: Vec<Vec<u8>>,
    pub(crate) fragment: bool,
    pub(crate) unhandled: Vec<(String, u64)>,
}

impl Handing {
    /// The enter's `acts`, absent where nothing is handed.
    pub(crate) fn named(&self) -> Option<weaver_types::HandedActs> {
        (!self.handed.is_empty()).then(|| weaver_types::HandedActs {
            sha256: digest(self.canonical.as_bytes()),
            count: self.handed.len() as u64,
        })
    }
}

/// **Reads the queue for a start step** (Spec section 8, the handing): under
/// the queue's lock, the queue read whole and its length noted, then the lock
/// released, so no act's append waits on a load. Each line is judged by the
/// floor; the records handed are each re-rendered in the floor's own form.
pub(crate) fn take_for_handing(
    territory: BorrowedFd<'_>,
    owner: (u32, u32),
) -> Result<Handing, String> {
    let bytes = {
        let mut file = locked_queue(territory, owner, Duration::from_secs(LOCK_WAIT_SECS))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|e| format!("the queue does not read: {e}"))?;
        bytes
    };
    Ok(hand_from(&bytes))
}

/// [`take_for_handing`]'s judgment of the bytes read.
pub(crate) fn hand_from(bytes: &[u8]) -> Handing {
    let mut handing = Handing {
        noted: bytes.len() as u64,
        fragment: !bytes.is_empty() && !bytes.ends_with(b"\n"),
        ..Handing::default()
    };
    if bytes.is_empty() {
        return handing;
    }
    let body = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    for line in body.split(|byte| *byte == b'\n') {
        let Ok(record) = judge(line) else {
            handing.unhandled.push((digest(line), line.len() as u64));
            continue;
        };
        let rendered = format!("{}\n", record.render());
        if (handing.handed.len() as u64) < HANDED_ACTS_MAX
            && (handing.canonical.len() + rendered.len()) as u64 <= HANDED_ACTS_BYTES
        {
            handing.canonical.push_str(&rendered);
            handing.handed.push(record);
        } else {
            handing.kept.push(line.to_vec());
        }
    }
    handing
}

/// **The handed records' sealed memfd** (`weaver-admin-coordinator-contract`
/// section 3): exactly their canonical form, close-on-exec, then sealed
/// against every write, growth and shrink and against further seals.
pub(crate) fn sealed_memfd(name: &std::ffi::CStr, bytes: &[u8]) -> Result<OwnedFd, String> {
    use nix::fcntl::{FcntlArg, SealFlag, fcntl};
    use nix::sys::memfd::{MFdFlags, memfd_create};
    let memfd = memfd_create(name, MFdFlags::MFD_CLOEXEC | MFdFlags::MFD_ALLOW_SEALING)
        .map_err(|e| format!("made: {e}"))?;
    let mut written = 0;
    while written < bytes.len() {
        match nix::unistd::write(&memfd, &bytes[written..]) {
            Ok(0) => return Err("written: no progress".into()),
            Ok(n) => written += n,
            Err(nix::Error::EINTR) => {}
            Err(e) => return Err(format!("written: {e}")),
        }
    }
    fcntl(
        &memfd,
        FcntlArg::F_ADD_SEALS(
            SealFlag::F_SEAL_WRITE
                | SealFlag::F_SEAL_GROW
                | SealFlag::F_SEAL_SHRINK
                | SealFlag::F_SEAL_SEAL,
        ),
    )
    .map_err(|e| format!("sealed: {e}"))?;
    Ok(memfd)
}

/// **The queue replaced once the enter answered `Ready`** (Spec section 8):
/// the queue's lock taken again, the bytes appended past the noted length
/// read, and a new queue written of the lines the first read did not hand
/// then those appended bytes, synced, renamed into place within the
/// territory and the territory synced, then the lock released. Lines that
/// failed the judgment are left out, so they are dropped here. Where the
/// first read ended on a fragment, the next append's leading line feed closed
/// it, and it is not carried as an empty line.
pub(crate) fn replace_after_ready(
    territory: BorrowedFd<'_>,
    owner: (u32, u32),
    handing: &Handing,
) -> Result<(), Unreplaced> {
    let held = locked_queue(territory, owner, Duration::from_secs(LOCK_WAIT_SECS))
        .map_err(Unreplaced::Kept)?;
    let length = held
        .metadata()
        .map_err(|e| Unreplaced::Kept(format!("the queue's length does not read: {e}")))?
        .len();
    if length < handing.noted {
        return Err(Unreplaced::Kept(format!(
            "the queue holds {length} bytes, fewer than the {} noted",
            handing.noted
        )));
    }
    let mut appended = vec![0u8; (length - handing.noted) as usize];
    let mut read = 0;
    while read < appended.len() {
        match nix::sys::uio::pread(
            &held,
            &mut appended[read..],
            (handing.noted + read as u64) as i64,
        ) {
            Ok(0) => return Err(Unreplaced::Kept("the queue ended early".into())),
            Ok(n) => read += n,
            Err(nix::Error::EINTR) => {}
            Err(e) => return Err(Unreplaced::Kept(format!("the queue does not read: {e}"))),
        }
    }
    let mut replaced = Vec::new();
    for line in &handing.kept {
        replaced.extend_from_slice(line);
        replaced.push(b'\n');
    }
    let tail = if handing.fragment {
        appended.strip_prefix(b"\n").unwrap_or(&appended)
    } else {
        &appended
    };
    replaced.extend_from_slice(tail);
    lay_queue(territory, owner, &replaced)?;
    drop(held);
    Ok(())
}

/// **Why the queue was not replaced, or not durably** (Spec section 8, the
/// handing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unreplaced {
    /// Nothing was renamed: the old queue stands, its handed records queued
    /// for the next enter.
    Kept(String),
    /// The new queue was renamed into place and is what the next read finds,
    /// but the territory's sync failed, so its durability is unconfirmed.
    Unsynced(String),
}

/// The new queue, written under its temporary name, given its owner and
/// `0640`, synced, renamed into place and the territory synced.
fn lay_queue(territory: BorrowedFd<'_>, owner: (u32, u32), bytes: &[u8]) -> Result<(), Unreplaced> {
    lay_queue_with(territory, owner, bytes, |territory| {
        nix::unistd::fsync(territory)
    })
}

/// [`lay_queue`], the territory synced through `sync`, which a test replaces
/// to fail.
fn lay_queue_with(
    territory: BorrowedFd<'_>,
    owner: (u32, u32),
    bytes: &[u8],
    sync: impl FnOnce(BorrowedFd<'_>) -> nix::Result<()>,
) -> Result<(), Unreplaced> {
    let renamed = rename_new_queue(territory, owner, bytes).map_err(Unreplaced::Kept)?;
    sync(renamed).map_err(|e| Unreplaced::Unsynced(format!("the territory is not synced: {e}")))
}

/// The new queue written, synced and renamed into place, answering the
/// territory to sync.
fn rename_new_queue<'a>(
    territory: BorrowedFd<'a>,
    owner: (u32, u32),
    bytes: &[u8],
) -> Result<BorrowedFd<'a>, String> {
    use nix::fcntl::OFlag;
    use std::io::Write as _;
    match nix::unistd::unlinkat(
        territory,
        QUEUE_PARTIAL,
        nix::unistd::UnlinkatFlags::NoRemoveDir,
    ) {
        Ok(()) | Err(nix::errno::Errno::ENOENT) => {}
        Err(e) => return Err(format!("a stale {QUEUE_PARTIAL} is not removed: {e}")),
    }
    let fd = nix::fcntl::openat(
        territory,
        QUEUE_PARTIAL,
        OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        nix::sys::stat::Mode::from_bits_truncate(0o640),
    )
    .map_err(|e| format!("the new queue does not open: {e}"))?;
    let mut file = std::fs::File::from(fd);
    std::os::unix::fs::fchown(&file, Some(owner.0), Some(owner.1))
        .map_err(|e| format!("the new queue is not given its owner: {e}"))?;
    nix::sys::stat::fchmod(&file, nix::sys::stat::Mode::from_bits_truncate(0o640))
        .map_err(|e| format!("the new queue is not given its mode: {e}"))?;
    file.write_all(bytes)
        .map_err(|e| format!("the new queue is not written: {e}"))?;
    file.sync_all()
        .map_err(|e| format!("the new queue is not synced: {e}"))?;
    nix::fcntl::renameat(territory, QUEUE_PARTIAL, territory, QUEUE)
        .map_err(|e| format!("the new queue is not renamed into place: {e}"))?;
    Ok(territory)
}

#[cfg(test)]
mod tests;
