//! **The agent's cgroup**, per `weaver-admin-Spec` section 6.1 (#111): the
//! state table's rows that admin owns, as pure functions transcribed row for
//! row, and the primitives that act on a cgroup, each beneath a directory
//! descriptor and never by path.
//!
//! The rows are the start step's judgment, each step of the run end with its
//! success and its failure, the record's judgment at a later verb, and the
//! ownership rule (a cgroup is the record's run's, never the marker's). The
//! worker's and the gate's rows live in their own crates, which carry their
//! own small copy of the kill and the wait: no organ links another, and the
//! floor does no OS work (the Planner's ruling of 2026-10-14 on the plan).
//!
//! The verbs meet them through `agent_cgroup`.

use std::io::{Read, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use nix::errno::Errno;
use nix::fcntl::{AtFlags, OFlag, openat};
use nix::sys::stat::{Mode, fchmod, fstat, mkdirat};
use nix::unistd::{Gid, Uid, UnlinkatFlags, fchownat, unlinkat};

// ------------------------------------------------------------- the election

/// **The containment bound**, the floor's `CONTAINMENT_BOUND_MS`: how long a
/// waiter waits for `populated 0` after a `cgroup.kill`, each waiter from its
/// own first kill.
pub const CONTAINMENT_BOUND: Duration = Duration::from_millis(weaver_types::CONTAINMENT_BOUND_MS);

/// How often a wait reads `cgroup.events`.
const WAIT_SLICE: Duration = Duration::from_millis(10);

/// **The one deadline poll** every wait here takes (6.1): `done` read at
/// once and then every `slice` until it answers true or `deadline` passes,
/// with one last read at the deadline. Answers whether it answered true.
pub fn poll_until(deadline: Instant, slice: Duration, mut done: impl FnMut() -> bool) -> bool {
    loop {
        if done() {
            return true;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return false;
        }
        std::thread::sleep(slice.min(remaining));
    }
}

/// The mount of the unified hierarchy.
pub const CGROUP_ROOT: &str = "/sys/fs/cgroup";

/// Every directory the start step makes is this mode, set by `fchmod`
/// whatever the umask (6.1, the modes).
pub const DIRECTORY_MODE: u32 = 0o755;

/// The leaves and the inner cgroup beneath the agent's, deepest first, the
/// order the run end removes them in.
pub const LAYOUT_DEEPEST_FIRST: [&str; 4] =
    ["worker/run", "worker/tools", "worker", "constituents"];

/// **shell-con's cgroup, deepest first** (6.1), made beside `worker/` where
/// shell-con is elected and removed with the rest where it stands.
pub const SHELL_CON_DEEPEST_FIRST: [&str; 3] =
    ["shell-con/request", "shell-con/serve", "shell-con"];

/// shell-con's cgroup beneath the agent's, and the leaf it serves from,
/// which the run end's signal reads (6.1, shell-con's signal).
pub const SHELL_CON: &str = "shell-con";
pub const SHELL_CON_SERVE: &str = "serve";

/// The three `cgroup.procs` shell-con's account owns (6.1): the one write
/// the kernel needs to move a child from `serve/` into `request/`.
pub const SHELL_CON_PROCS: [&str; 3] = [
    "shell-con/cgroup.procs",
    "shell-con/serve/cgroup.procs",
    "shell-con/request/cgroup.procs",
];

/// `request/cgroup.kill`: shell-con's account's, grouped to the agent's
/// group, so shell-con and the gate each end a request (6.1).
pub const REQUEST_KILL: (&str, u32) = ("shell-con/request/cgroup.kill", 0o660);

/// `shell-con/cgroup.kill`: root's, grouped to the agent's group, so the gate
/// ends shell-con whole and shell-con's account cannot (6.1).
pub const SHELL_CON_KILL: (&str, u32) = ("shell-con/cgroup.kill", 0o620);

/// **The start step's own leaf**, beneath the scope beside the agent's cgroup,
/// where shell-con is elected: the kernel enables a controller for the
/// children of a cgroup only where that cgroup holds no process (6.1, the
/// memory limit).
pub const START_LEAF: &str = "start";

/// What `request/`'s limit leaves of `shell-con/`'s for shell-con itself.
pub const REQUEST_ROOM: u64 = 256 << 20;

/// **Who the layout's delegated files go to** (6.1): the agent's account,
/// and shell-con's where shell-con is elected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owners {
    pub uid: u32,
    pub gid: u32,
    pub shell_con: Option<ShellConOwner>,
}

/// shell-con's account, its uid and its own group, and the limit on the
/// memory of its cgroup, `memory-bytes` as resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellConOwner {
    pub uid: u32,
    pub gid: u32,
    pub memory_bytes: u64,
}

impl From<(u32, u32)> for Owners {
    fn from((uid, gid): (u32, u32)) -> Self {
        Owners {
            uid,
            gid,
            shell_con: None,
        }
    }
}

/// The three files delegated to the agent's account (6.1, C3).
pub const DELEGATED_FILES: [&str; 3] = [
    "worker/cgroup.procs",
    "worker/tools/cgroup.procs",
    "worker/tools/cgroup.kill",
];

/// The record's name in the run directory, and the temporary it is written
/// through.
pub const RECORD: &str = "cgroup";
pub const RECORD_TEMPORARY: &str = ".cgroup.tmp";

// ------------------------------------------------------------- the states

/// What stands where the start step would make the agent's cgroup, or where
/// a record names one: its `mkdir` meeting `EEXIST`, or the record's path
/// opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Absent,
    /// Root's and `populated 0`.
    Empty,
    /// Root's and populated.
    Populated,
    /// Not root's.
    NotRoots,
    /// Root's, its `cgroup.events` giving no populated reading while its
    /// path does not read absent: the opened cgroup, another directory there,
    /// or the path not opening (6.1, the start's rows for no populated
    /// reading, #521). Never read as populated, empty or absent.
    Unread,
}

// ------------------------------------------------------------- the start step

/// The facts the start step judges, in the order it reads them (6.1, the
/// floor and the start's rows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartFacts {
    pub run_lock_held: bool,
    pub cgroup2: bool,
    pub delegated: bool,
    /// The scope's cgroup, the files delegated with it and every cgroup
    /// above it root's (#166's guard): no account but root can move a
    /// process out of the agent's cgroup.
    pub scope_roots: bool,
    /// At the deterministic path, the scope's cgroup plus `weaver-<agent>/`.
    pub at_path: Standing,
    /// What the record names, where one stands.
    pub recorded: RecordAtStart,
}

/// The record at the start: none, one that does not read, one naming a
/// cgroup absent at its path, one naming another cgroup there (another
/// device and inode), or the recorded cgroup itself and what stands there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordAtStart {
    None,
    Unreadable,
    Absent,
    Other,
    Same(Standing),
}

/// The start step's answer before it forks any constituent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartAction {
    /// Make the agent's cgroup afresh (A0).
    Make,
    /// Remove the empty cgroup standing, with any record, then make afresh
    /// (A1).
    RemoveThenMake,
    /// Remove a stale record, its recorded path absent (A0), then make
    /// afresh: the record goes before the `mkdir`, so a load that dies
    /// before its own record's write leaves no record naming a cgroup gone.
    RemoveRecordThenMake,
    Refuse(StartRefusal),
}

/// Why the start step refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartRefusal {
    /// `AgentRunning`, at the run lock, before the cgroup is looked at (A2,
    /// or A4 with the lock held).
    RunLockHeld,
    /// `BoundaryUnverified`: no `cgroup2` mount.
    NoCgroup2,
    /// `BoundaryUnverified`: the scope's cgroup carries no delegate mark.
    NotDelegated,
    /// `BoundaryUnverified`: the scope's cgroup, a file delegated with it,
    /// or a cgroup above it is not root's (#166's guard).
    ScopeNotRoots,
    /// `BoundaryUnverified`: a cgroup standing that is not root's.
    NotRoots,
    /// `BoundaryUnverified`: a cgroup standing whose `cgroup.events` gives
    /// no populated reading (#521), before leftovers are judged.
    Unread,
    /// `BoundaryUnverified`: a record that does not read, or a cgroup at the
    /// recorded path with another device and inode, acting on nothing.
    RecordUnverified,
    /// `AgentRunning`: an ended run's leftovers (A3, or A4 with the lock
    /// free), killing nothing (I8).
    Leftovers,
}

/// **The start step's judgment**, 6.1's start rows, in their order: the run
/// lock first (section 3), then the floor's mount and delegate mark before
/// any `mkdir`, then what stands at the path or the record.
pub fn start_judgment(facts: StartFacts) -> StartAction {
    if facts.run_lock_held {
        return StartAction::Refuse(StartRefusal::RunLockHeld);
    }
    if !facts.cgroup2 {
        return StartAction::Refuse(StartRefusal::NoCgroup2);
    }
    if !facts.delegated {
        return StartAction::Refuse(StartRefusal::NotDelegated);
    }
    if !facts.scope_roots {
        return StartAction::Refuse(StartRefusal::ScopeNotRoots);
    }
    // A record naming a cgroup absent at its path is A0, already removed:
    // the record is stale, and is removed before the `mkdir` (the row for a
    // recorded path absent), so a load dying before its own record's write
    // leaves no record naming the path with the old identity.
    let recorded = match facts.recorded {
        RecordAtStart::None | RecordAtStart::Absent => Standing::Absent,
        RecordAtStart::Same(standing) => standing,
        RecordAtStart::Unreadable | RecordAtStart::Other => {
            return StartAction::Refuse(StartRefusal::RecordUnverified);
        }
    };
    match (facts.at_path, recorded) {
        (Standing::NotRoots, _) | (_, Standing::NotRoots) => {
            StartAction::Refuse(StartRefusal::NotRoots)
        }
        // A failed read is neither leftovers nor emptiness (#521): unverified,
        // as a cgroup not root's is, before leftovers are judged.
        (Standing::Unread, _) | (_, Standing::Unread) => StartAction::Refuse(StartRefusal::Unread),
        (Standing::Populated, _) | (_, Standing::Populated) => {
            StartAction::Refuse(StartRefusal::Leftovers)
        }
        (Standing::Empty, _) | (_, Standing::Empty) => StartAction::RemoveThenMake,
        // A recorded cgroup read absent, at the record's open or since it
        // (#521), leaves the record stale.
        (Standing::Absent, Standing::Absent)
            if matches!(
                facts.recorded,
                RecordAtStart::Absent | RecordAtStart::Same(Standing::Absent)
            ) =>
        {
            StartAction::RemoveRecordThenMake
        }
        (Standing::Absent, Standing::Absent) => StartAction::Make,
    }
}

/// The step of the start that made the cgroup, and what it found: a
/// `cgroup.kill` in what it made (the floor's third question), and the
/// `fchmod`, owner and record writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MadeStep {
    /// The `mkdir` of the agent's own cgroup, `weaver-<agent>/`, failing
    /// other than with `EEXIST` (the floor's third question: the scope
    /// admits no child root makes), or what it made not root's.
    CgroupMade(bool),
    /// The `mkdir` of `constituents/`, `worker/`, `run/` or `tools/`.
    LayoutMade(bool),
    KillFilePresent(bool),
    ModesSet(bool),
    OwnersSet(bool),
    /// Where shell-con is elected: the start step's step aside, the memory
    /// controller enabled and the limits written and read back.
    MemoryLimited(bool),
    RecordWritten(bool),
}

/// After the `mkdir`: go on, or refuse `BoundaryUnverified`, removing what
/// was made and standing nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MadeAction {
    GoOn,
    RemoveAndRefuse,
}

/// 6.1's rows for the floor's `mkdir` and `cgroup.kill` and the start's
/// layout, `fchmod`, owner and record writes: each failure removes what the
/// start made and refuses `BoundaryUnverified`.
pub fn made_judgment(step: MadeStep) -> MadeAction {
    match step {
        MadeStep::CgroupMade(true)
        | MadeStep::LayoutMade(true)
        | MadeStep::KillFilePresent(true)
        | MadeStep::ModesSet(true)
        | MadeStep::OwnersSet(true)
        | MadeStep::MemoryLimited(true)
        | MadeStep::RecordWritten(true) => MadeAction::GoOn,
        MadeStep::CgroupMade(false)
        | MadeStep::LayoutMade(false)
        | MadeStep::KillFilePresent(false)
        | MadeStep::ModesSet(false)
        | MadeStep::OwnersSet(false)
        | MadeStep::MemoryLimited(false)
        | MadeStep::RecordWritten(false) => MadeAction::RemoveAndRefuse,
    }
}

// ------------------------------------------------------------- ownership

/// **Ownership is the record's, never the marker's** (6.1): a run end ends
/// only the cgroup its record names as made for the run being concluded,
/// judged by the record's run and identity: the run is the concluded one,
/// and the cgroup at the recorded path is the recorded one. A rollback passes
/// its own load's run, which made the cgroup.
pub fn owns(record_run: &str, concluded_run: &str, at: RecordedAt) -> bool {
    record_run == concluded_run && at == RecordedAt::Same
}

// ------------------------------------------------------------- the record

/// What a later verb finds at the recorded path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordedAt {
    /// The record does not read, or names anything but a `weaver-<agent>`
    /// directory on the `cgroup2` mount.
    Unreadable,
    /// Nothing at the recorded path.
    Absent,
    /// The cgroup the record names, its device and inode the recorded ones.
    Same,
    /// A cgroup with another device and inode.
    Other,
}

/// A later verb's answer to its record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordAction {
    /// The recorded cgroup is the one to act on.
    Proceed,
    /// Absent is A0, already removed: remove the stale record and go on,
    /// acting on nothing there.
    RemoveStaleAndGoOn,
    /// `BoundaryUnverified`, naming the record or both identities, acting on
    /// nothing.
    Refuse,
}

/// 6.1's rows for a later verb's record.
pub fn record_judgment(found: RecordedAt) -> RecordAction {
    match found {
        RecordedAt::Same => RecordAction::Proceed,
        RecordedAt::Absent => RecordAction::RemoveStaleAndGoOn,
        RecordedAt::Unreadable | RecordedAt::Other => RecordAction::Refuse,
    }
}

// ------------------------------------------------------------- the run end

/// One step of the run end, with whether it succeeded (6.1, the run end and
/// its failures, a rollback's included).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunEndStep {
    /// The write of `cgroup.kill` on the agent's cgroup.
    Kill { written: bool },
    /// The pinned fallback over the agent's cgroup and its descendants,
    /// repeated within the bound until it empties, where the write failed.
    /// It is its own wait, so it goes on to the removal or refuses.
    Fallback { emptied: bool },
    /// The wait for `populated 0` within the bound.
    Wait { emptied: bool },
    /// The removal, deepest first, `ENOENT` read as removed.
    Remove { removed: bool },
    /// The record's removal.
    RemoveRecord { removed: bool },
}

/// What the run end does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunEndAction {
    Fallback,
    Wait,
    Remove,
    RemoveRecord,
    /// The run end is done: publish, write the marker and answer.
    Conclude,
    /// The record's removal failed: say it in `admin.log`, refuse nothing,
    /// and conclude. The next verb reads the absent path as A0.
    LogAndConclude,
    /// `WorkerWouldNotExit`, naming the pids: nothing published, no marker.
    RefuseWorkerWouldNotExit,
    /// `BoundaryUnverified`, naming the cgroup: its record kept, nothing
    /// published, no marker.
    RefuseBoundaryUnverified,
}

/// **The run end's rows**, each step's success and failure, 6.1.
pub fn run_end_next(step: RunEndStep) -> RunEndAction {
    match step {
        RunEndStep::Kill { written: true } => RunEndAction::Wait,
        RunEndStep::Kill { written: false } => RunEndAction::Fallback,
        RunEndStep::Fallback { emptied: true } => RunEndAction::Remove,
        RunEndStep::Fallback { emptied: false } => RunEndAction::RefuseWorkerWouldNotExit,
        RunEndStep::Wait { emptied: true } => RunEndAction::Remove,
        RunEndStep::Wait { emptied: false } => RunEndAction::RefuseWorkerWouldNotExit,
        RunEndStep::Remove { removed: true } => RunEndAction::RemoveRecord,
        RunEndStep::Remove { removed: false } => RunEndAction::RefuseBoundaryUnverified,
        RunEndStep::RemoveRecord { removed: true } => RunEndAction::Conclude,
        RunEndStep::RemoveRecord { removed: false } => RunEndAction::LogAndConclude,
    }
}

// ------------------------------------------------------------- the primitives

/// Which step of making a child cgroup failed: the `mkdir` (or the open of
/// what it made), what it opened not being root's, or the `fchmod`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MakeChildError {
    Mkdir(Errno),
    NotRoots,
    Mode(Errno),
}

/// A cgroup held by its directory descriptor, with its path beneath the
/// mount (as `/proc/<pid>/cgroup` names it) for the pinned fallback's check.
#[derive(Debug)]
pub struct Cgroup {
    dir: OwnedFd,
    relative: String,
}

impl Cgroup {
    /// The descriptor every act goes through.
    pub fn fd(&self) -> BorrowedFd<'_> {
        self.dir.as_fd()
    }

    /// The path beneath the mount, `/` first.
    pub fn relative(&self) -> &str {
        &self.relative
    }

    /// The device and inode `fstat` reads on the directory.
    pub fn identity(&self) -> std::io::Result<(u64, u64)> {
        let stat = fstat(self.dir.as_fd()).map_err(std::io::Error::from)?;
        Ok((stat.st_dev, stat.st_ino))
    }

    /// Opens a cgroup by its path beneath the mount, the one open by path:
    /// the agent's scope, or the record's.
    pub fn open(relative: &str) -> std::io::Result<Self> {
        let path = PathBuf::from(CGROUP_ROOT).join(relative.trim_start_matches('/'));
        let dir = nix::fcntl::open(
            &path,
            OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC | OFlag::O_RDONLY,
            Mode::empty(),
        )
        .map_err(std::io::Error::from)?;
        Ok(Cgroup {
            dir,
            relative: normalized(relative),
        })
    }

    /// **Opens a cgroup unless nothing stands at its path**: `None` only
    /// where the open answers `ENOENT`, any other failure its error, so no
    /// caller reads a failed open as absent.
    pub fn open_if_present(relative: &str) -> std::io::Result<Option<Self>> {
        match Self::open(relative) {
            Ok(cgroup) => Ok(Some(cgroup)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Opens a child cgroup beneath this one's descriptor.
    pub fn child(&self, name: &str) -> std::io::Result<Self> {
        let dir = openat(
            self.dir.as_fd(),
            name,
            OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC | OFlag::O_RDONLY,
            Mode::empty(),
        )
        .map_err(std::io::Error::from)?;
        Ok(Cgroup {
            dir,
            relative: format!("{}/{}", self.relative.trim_end_matches('/'), name),
        })
    }

    /// **Makes a child cgroup closed and opens it up through its
    /// descriptor**: made `0700` and set `DIRECTORY_MODE` by `fchmod`, so its
    /// mode is never the umask's and never wider than intended in between
    /// (6.1, the modes). `EEXIST` comes back as `Mkdir(EEXIST)` for the start
    /// step's judgment.
    pub fn make_child(&self, name: &str) -> Result<Self, MakeChildError> {
        mkdirat(self.dir.as_fd(), name, Mode::from_bits_truncate(0o700))
            .map_err(MakeChildError::Mkdir)?;
        let made = self
            .child(name)
            .map_err(|error| MakeChildError::Mkdir(io_errno(error)))?;
        // **What was opened must be what root made** (the Planner's grade of
        // #164): a delegated cgroup another account owns would let its
        // delegatee remove the fresh directory and make its own between the
        // `mkdir` and the open. One not root's is never opened up or built
        // on.
        if !fstat(made.dir.as_fd()).is_ok_and(|stat| stat.st_uid == nix::unistd::geteuid().as_raw())
        {
            return Err(MakeChildError::NotRoots);
        }
        fchmod(made.dir.as_fd(), Mode::from_bits_truncate(DIRECTORY_MODE))
            .map_err(MakeChildError::Mode)?;
        Ok(made)
    }

    /// Whether the interface file stands, read beneath the descriptor.
    pub fn has_file(&self, name: &str) -> bool {
        nix::sys::stat::fstatat(self.dir.as_fd(), name, AtFlags::AT_SYMLINK_NOFOLLOW).is_ok()
    }

    /// Sets one interface file's owner, beneath the descriptor.
    pub fn chown_file(&self, name: &str, uid: u32, gid: u32) -> nix::Result<()> {
        fchownat(
            self.dir.as_fd(),
            name,
            Some(Uid::from_raw(uid)),
            Some(Gid::from_raw(gid)),
            AtFlags::AT_SYMLINK_NOFOLLOW,
        )
    }

    /// **Sets one interface file's mode**, opened beneath the descriptor for
    /// write with no link followed and set by `fchmod` on that descriptor.
    pub fn chmod_file(&self, name: &str, mode: u32) -> nix::Result<()> {
        let fd = openat(
            self.dir.as_fd(),
            name,
            OFlag::O_WRONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            Mode::empty(),
        )?;
        fchmod(fd.as_fd(), Mode::from_bits_truncate(mode))
    }

    /// Writes an interface file, opened beneath the descriptor.
    fn write_file(&self, name: &str, bytes: &[u8]) -> std::io::Result<()> {
        let fd = openat(
            self.dir.as_fd(),
            name,
            OFlag::O_WRONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            Mode::empty(),
        )
        .map_err(std::io::Error::from)?;
        std::fs::File::from(fd).write_all(bytes)
    }

    /// Reads an interface file, opened beneath the descriptor.
    fn read_file(&self, name: &str) -> std::io::Result<String> {
        let fd = openat(
            self.dir.as_fd(),
            name,
            OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            Mode::empty(),
        )
        .map_err(std::io::Error::from)?;
        let mut text = String::new();
        std::fs::File::from(fd).read_to_string(&mut text)?;
        Ok(text)
    }

    /// **The kill**: `1` written to `cgroup.kill`, which signals every process
    /// of the cgroup and its descendants with `SIGKILL`.
    pub fn kill(&self) -> std::io::Result<()> {
        self.write_file("cgroup.kill", b"1")
    }

    /// **`cgroup.procs` opened for a child's own move**, before the fork: the
    /// child writes `0` to it in `pre_exec` (see `place_self`), so it moves
    /// itself in before its exec and no instruction of its own runs outside
    /// (6.1, C4).
    pub fn procs_for_placement(&self) -> std::io::Result<OwnedFd> {
        openat(
            self.dir.as_fd(),
            "cgroup.procs",
            OFlag::O_WRONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            Mode::empty(),
        )
        .map_err(std::io::Error::from)
    }

    /// `populated` from `cgroup.events`: `None` where the read fails, which
    /// every waiter reads as not yet empty unless the cgroup is gone from its
    /// path (6.1, [`emptied`](Self::emptied)).
    pub fn populated(&self) -> Option<bool> {
        let events = self.read_file("cgroup.events").ok()?;
        events
            .lines()
            .find_map(|line| line.strip_prefix("populated "))
            .map(|value| value.trim() != "0")
    }

    /// **Gone from its path**: nothing stands at this cgroup's path, or a
    /// directory with another device and inode does. The kernel removes
    /// only a cgroup with no process and no child, so a cgroup gone from its
    /// path is empty: PID1's collection of the agent's emptied scope removes
    /// the agent's cgroup with it (6.1, the scope's end), which a run end
    /// can meet after its kill. A path that does not open otherwise is not
    /// gone.
    pub fn gone(&self) -> bool {
        match Cgroup::open_if_present(&self.relative) {
            Ok(None) => true,
            Ok(Some(there)) => match (there.identity(), self.identity()) {
                (Ok(there), Ok(here)) => there != here,
                _ => false,
            },
            Err(_) => false,
        }
    }

    /// **Emptied, for the run end** (6.1, the run end and the scope's end):
    /// `populated 0`, or a failed read of `cgroup.events` on a cgroup
    /// [`gone`](Self::gone) from its path. A failed read of a cgroup still at
    /// its path is read as not yet empty.
    pub fn emptied(&self) -> bool {
        match self.populated() {
            Some(populated) => !populated,
            None => self.gone(),
        }
    }

    /// **The wait** (6.1, the run end's): [`emptied`](Self::emptied) within
    /// `bound`, so a failed read of a cgroup still at its path runs to the
    /// bound. Answers whether the cgroup emptied.
    pub fn wait_emptied(&self, bound: Duration) -> bool {
        poll_until(Instant::now() + bound, WAIT_SLICE, || self.emptied())
    }

    /// The pids `cgroup.procs` lists for this cgroup alone.
    pub fn procs(&self) -> std::io::Result<Vec<i32>> {
        Ok(self
            .read_file("cgroup.procs")?
            .lines()
            .filter_map(|line| line.trim().parse().ok())
            .collect())
    }

    /// This cgroup and every descendant, by descriptor, for the fallback.
    pub fn subtree(&self) -> std::io::Result<Vec<Cgroup>> {
        let mut found = vec![self.child(".")?];
        found[0].relative = self.relative.clone();
        let mut at = 0;
        while at < found.len() {
            let dir = nix::dir::Dir::openat(
                found[at].dir.as_fd(),
                ".",
                OFlag::O_DIRECTORY | OFlag::O_RDONLY | OFlag::O_CLOEXEC,
                Mode::empty(),
            )
            .map_err(std::io::Error::from)?;
            let mut names = Vec::new();
            for entry in dir.into_iter().flatten() {
                if entry.file_type() == Some(nix::dir::Type::Directory) {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name != "." && name != ".." {
                        names.push(name);
                    }
                }
            }
            // A child that does not open (removed between the listing and
            // the open, or closed to this account) is skipped, as a pid
            // failing a step is: the next pass finds what remains.
            for name in names {
                if let Ok(child) = found[at].child(&name) {
                    found.push(child);
                }
            }
            at += 1;
        }
        Ok(found)
    }

    /// **The pinned fallback**, one pass over this cgroup and its
    /// descendants: each pid read from `cgroup.procs` is pinned by a pidfd,
    /// confirmed through `/proc/<pid>/cgroup`, read after the open, to stand
    /// in the cgroup it was read from, then sent `SIGKILL` through the pidfd.
    /// A pid failing any step, or a listing that does not read, is skipped,
    /// the next pass finding what remains.
    pub fn signal_pinned_pass(&self) {
        let Ok(cgroups) = self.subtree() else {
            return;
        };
        for cgroup in &cgroups {
            for pid in cgroup.procs().unwrap_or_default() {
                signal_pinned(pid, &cgroup.relative);
            }
        }
    }

    /// **shell-con's signal's target** (6.1, shell-con's signal): each pid
    /// this cgroup's `cgroup.procs` lists is pinned by a pidfd, the listing
    /// is read again, and `signal` goes through the pidfd to each pinned pid
    /// still listed. A pid gone before its pin or its second reading is
    /// skipped, as is a listing that does not read. Answers the pids
    /// signalled.
    pub fn signal_listed(&self, signal: i32) -> Vec<i32> {
        let pinned: Vec<(i32, OwnedFd)> = self
            .procs()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|pid| crate::start::pidfd_open(pid).map(|pidfd| (pid, pidfd)))
            .collect();
        let listed = self.procs().unwrap_or_default();
        pinned
            .into_iter()
            .filter(|(pid, pidfd)| {
                listed.contains(pid) && crate::start::pidfd_signal(pidfd, signal)
            })
            .map(|(pid, _)| pid)
            .collect()
    }

    /// **The fallback step** (6.1, the run end's): passes repeated within
    /// `bound` until the cgroup has [`emptied`](Self::emptied), so it is its
    /// own wait. Answers whether it emptied, the run end's
    /// `Fallback { emptied }`.
    pub fn fallback_until_empty(&self, bound: Duration) -> bool {
        poll_until(Instant::now() + bound, WAIT_SLICE, || {
            self.signal_pinned_pass();
            self.emptied()
        })
    }
}

/// **The child's own move**, for `pre_exec`: `0` written to the
/// `cgroup.procs` descriptor `procs_for_placement` opened before the fork.
/// Async-signal-safe: one `nix` `write` on a static buffer, allocating
/// nothing. **It must come first in the same `pre_exec` as the privilege
/// drop**: the standard library runs `pre_exec` after `Command::uid` and
/// `gid`, so a constituent whose drop were left to those would move itself
/// after it, against 6.1's order (the move, then the drop, then the exec).
/// admin's spawns drop privileges inside their own `pre_exec` already.
pub fn place_self(procs: RawFd) -> std::io::Result<()> {
    // SAFETY: the descriptor was opened before the fork and stays open until
    // the exec closes it, so the borrow outlives the call.
    let procs = unsafe { BorrowedFd::borrow_raw(procs) };
    match nix::unistd::write(procs, b"0") {
        Ok(1) => Ok(()),
        Ok(_) => Err(std::io::Error::other("a short write of cgroup.procs")),
        Err(errno) => Err(std::io::Error::from(errno)),
    }
}

/// A pid pinned by a pidfd and confirmed in `relative` after the open, then
/// signalled through the pidfd, by the pinning `start.rs` holds for the
/// escalation. Answers whether the signal went.
fn signal_pinned(pid: i32, relative: &str) -> bool {
    let Some(pidfd) = crate::start::pidfd_open(pid) else {
        return false;
    };
    if process_cgroup(pid).as_deref() != Some(relative) {
        return false;
    }
    crate::start::pidfd_signal(&pidfd, nix::libc::SIGKILL)
}

/// The unified hierarchy's path `/proc/<pid>/cgroup` names, `/` first.
pub(crate) fn process_cgroup(pid: i32) -> Option<String> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
    text.lines()
        .find_map(|line| line.strip_prefix("0::"))
        .map(normalized)
}

/// The invoking process's own cgroup, `/proc/self/cgroup`'s unified line:
/// the instruments' parent for their scratch cgroups. The start step reads
/// its own through [`crate::scope::confirm`].
#[cfg(test)]
pub(crate) fn own_cgroup() -> std::io::Result<String> {
    let text = std::fs::read_to_string("/proc/self/cgroup")?;
    let own = text
        .lines()
        .find_map(|line| line.strip_prefix("0::"))
        .map(normalized)
        .ok_or_else(|| std::io::Error::other("no unified hierarchy line in /proc/self/cgroup"))?;
    // The suite's scope, though the memory instruments stood the suite in a
    // leaf of it.
    let leaf = format!("/{SUITE_LEAF}");
    Ok(own.strip_suffix(&leaf).unwrap_or(&own).to_string())
}

/// The leaf of its scope the suite stands in once the scope offers memory to
/// its children.
#[cfg(test)]
pub(crate) const SUITE_LEAF: &str = "weaver-suite";

fn normalized(relative: &str) -> String {
    let trimmed = relative.trim().trim_end_matches('/');
    if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{trimmed}")
    }
}

fn io_errno(error: std::io::Error) -> Errno {
    Errno::from_raw(error.raw_os_error().unwrap_or(nix::libc::EIO))
}

/// **The floor's mount**: a `cgroup2` filesystem at the mount, by `statfs`.
pub fn is_cgroup2() -> bool {
    nix::sys::statfs::statfs(CGROUP_ROOT)
        .is_ok_and(|fs| fs.filesystem_type() == nix::sys::statfs::CGROUP2_SUPER_MAGIC)
}

/// The files systemd hands a delegatee with a delegated cgroup: whoever
/// owns one of them can move processes or change the subtree.
const DELEGATION_FILES: [&str; 3] = ["cgroup.procs", "cgroup.threads", "cgroup.subtree_control"];

/// How far up the walk to the mount goes before it refuses: deeper than any
/// hierarchy systemd makes.
const ANCESTOR_LIMIT: usize = 64;

/// **The scope's ownership** (6.1, the floor; #166's guard): the
/// scope's directory and every file systemd delegates with it
/// (`cgroup.procs`, `cgroup.threads`, `cgroup.subtree_control`) owned by
/// `uid`, and every cgroup above it up to the mount root, its directory and
/// its `cgroup.procs`, owned by root or by `uid`: a migration needs write on
/// the common ancestor's `cgroup.procs`, which can be any cgroup from the
/// scope up to the mount root, and a delegatee owning one could move the
/// agent's processes beneath it. Under the user scope the levels above
/// `user@<uid>.service` are root's and the ones below the suite's. Read by `fstat` of the descriptor,
/// `fstatat` beneath it and `openat` of `..`, never by path. Root in
/// production; the user-scope instruments pass the suite's own uid.
pub fn owned_by(cgroup: &Cgroup, uid: u32) -> bool {
    let directory = fstat(cgroup.fd()).is_ok_and(|stat| stat.st_uid == uid);
    directory && delegated_files_owned(cgroup.fd(), uid) && ancestors_owned(cgroup.fd(), uid)
}

/// Every file of [`DELEGATION_FILES`] beneath `cgroup` owned by `uid`, a
/// missing one refusing.
fn delegated_files_owned(cgroup: BorrowedFd<'_>, uid: u32) -> bool {
    DELEGATION_FILES.iter().all(|name| {
        nix::sys::stat::fstatat(cgroup, *name, AtFlags::AT_SYMLINK_NOFOLLOW)
            .is_ok_and(|stat| stat.st_uid == uid)
    })
}

/// Whether every cgroup above the scope admits `uid`, by
/// [`ancestor_owners`] and [`ancestors_admit`]. A walk that fails refuses.
fn ancestors_owned(start: BorrowedFd<'_>, uid: u32) -> bool {
    ancestor_owners(start).is_some_and(|owners| ancestors_admit(&owners, uid))
}

/// Each ancestor's directory and `cgroup.procs` owners, in that order, from
/// the scope's parent up to the mount root, read by `openat` of `..`.
/// `None` where the walk cannot read an ancestor, reaches a directory that
/// is its own parent, or passes [`ANCESTOR_LIMIT`] without meeting the
/// mount root.
pub fn ancestor_owners(start: BorrowedFd<'_>) -> Option<Vec<u32>> {
    let mount = nix::sys::stat::stat(CGROUP_ROOT).ok()?;
    let mut owners = Vec::new();
    let mut current: Option<OwnedFd> = None;
    for _ in 0..ANCESTOR_LIMIT {
        let here = current.as_ref().map_or(start, |fd| fd.as_fd());
        let stat = fstat(here).ok()?;
        if (stat.st_dev, stat.st_ino) == (mount.st_dev, mount.st_ino) {
            return Some(owners);
        }
        let parent = openat(
            here,
            "..",
            OFlag::O_DIRECTORY | OFlag::O_CLOEXEC | OFlag::O_RDONLY,
            Mode::empty(),
        )
        .ok()?;
        let above = fstat(&parent).ok()?;
        if (above.st_dev, above.st_ino) == (stat.st_dev, stat.st_ino) {
            return None;
        }
        let procs =
            nix::sys::stat::fstatat(&parent, "cgroup.procs", AtFlags::AT_SYMLINK_NOFOLLOW).ok()?;
        owners.extend([above.st_uid, procs.st_uid]);
        current = Some(parent);
    }
    None
}

/// **The ancestors' rule** (#166's guard): every ancestor's directory and
/// `cgroup.procs` owned by root or by the floor's owner.
pub fn ancestors_admit(owners: &[u32], uid: u32) -> bool {
    owners.iter().all(|&owner| owner == 0 || owner == uid)
}

/// **systemd's delegate mark** on a cgroup, read as root: `user.delegate`
/// reading `1`, or `trusted.delegate` where set. `fgetxattr` is the stated
/// exception to the election (`weaver-admin-Spec` section 1), `nix` 0.31
/// having no extended attributes.
pub fn delegated(cgroup: &Cgroup) -> bool {
    ["user.delegate", "trusted.delegate"]
        .iter()
        .any(|name| xattr_reads_one(cgroup.fd(), name))
}

fn xattr_reads_one(fd: BorrowedFd<'_>, name: &str) -> bool {
    let Ok(name) = std::ffi::CString::new(name) else {
        return false;
    };
    let mut value = [0u8; 8];
    // SAFETY: fgetxattr on a descriptor this frame borrows, writing at most
    // the buffer's length into it.
    let read = unsafe {
        nix::libc::fgetxattr(
            fd.as_raw_fd(),
            name.as_ptr(),
            value.as_mut_ptr().cast(),
            value.len(),
        )
    };
    read > 0 && value[..read as usize].trim_ascii() == b"1"
}

/// **Removes the agent's cgroup, deepest first**, `ENOENT` read as removed.
/// Answers the first other failure.
pub fn remove_layout(parent: &Cgroup, name: &str) -> nix::Result<()> {
    for inner in SHELL_CON_DEEPEST_FIRST
        .into_iter()
        .chain(LAYOUT_DEEPEST_FIRST)
    {
        let path = format!("{name}/{inner}");
        match unlinkat(parent.fd(), path.as_str(), UnlinkatFlags::RemoveDir) {
            Ok(()) | Err(Errno::ENOENT) => {}
            Err(error) => return Err(error),
        }
    }
    match unlinkat(parent.fd(), name, UnlinkatFlags::RemoveDir) {
        Ok(()) | Err(Errno::ENOENT) => Ok(()),
        Err(error) => Err(error),
    }
}

/// **Makes the layout beneath the agent's cgroup** (6.1): `constituents/`,
/// `worker/`, `worker/run/`, `worker/tools/`, each `0755` by `fchmod`, and the
/// three delegated files set to the agent's account; and, where shell-con
/// is elected, `shell-con/`, `shell-con/serve/` and `shell-con/request/`, the three
/// `cgroup.procs` shell-con's, `request/cgroup.kill` shell-con's grouped
/// to the agent's group at `0660`, and `shell-con/cgroup.kill` root's grouped
/// to the agent's group at `0620`. Answers the step that failed, for
/// `made_judgment`.
pub fn make_layout(agent: &Cgroup, owners: impl Into<Owners>) -> Result<(), MadeStep> {
    let Owners {
        uid,
        gid,
        shell_con,
    } = owners.into();
    let failed = |error: MakeChildError| match error {
        MakeChildError::Mkdir(_) | MakeChildError::NotRoots => MadeStep::LayoutMade(false),
        MakeChildError::Mode(_) => MadeStep::ModesSet(false),
    };
    agent.make_child("constituents").map_err(failed)?;
    let worker = agent.make_child("worker").map_err(failed)?;
    worker.make_child("run").map_err(failed)?;
    worker.make_child("tools").map_err(failed)?;
    for file in DELEGATED_FILES {
        if agent.chown_file(file, uid, gid).is_err() {
            return Err(MadeStep::OwnersSet(false));
        }
    }
    // The memory limit is [`limit_memory`]'s, which needs the start step
    // out of the scope first.
    if let Some(shell_con) = shell_con {
        let cgroup = agent.make_child(SHELL_CON).map_err(failed)?;
        cgroup.make_child(SHELL_CON_SERVE).map_err(failed)?;
        cgroup.make_child("request").map_err(failed)?;
        let root = nix::unistd::geteuid().as_raw();
        let given = SHELL_CON_PROCS
            .iter()
            .map(|file| (*file, shell_con.uid, shell_con.gid, None))
            .chain([
                (REQUEST_KILL.0, shell_con.uid, gid, Some(REQUEST_KILL.1)),
                (SHELL_CON_KILL.0, root, gid, Some(SHELL_CON_KILL.1)),
            ]);
        for (file, owner, group, mode) in given {
            let set = agent
                .chown_file(file, owner, group)
                .and_then(|()| mode.map_or(Ok(()), |mode| agent.chmod_file(file, mode)));
            if set.is_err() {
                return Err(MadeStep::OwnersSet(false));
            }
        }
    }
    Ok(())
}

// ------------------------------------------------------------- the memory limit

/// Whether the cgroup is offered the memory controller, so it can enable it
/// for its children. A list that does not read offers nothing.
pub fn offers_memory(cgroup: &Cgroup) -> bool {
    lists_memory(cgroup, "cgroup.controllers")
}

fn lists_memory(cgroup: &Cgroup, file: &str) -> bool {
    cgroup
        .read_file(file)
        .is_ok_and(|list| list.split_whitespace().any(|name| name == "memory"))
}

/// **The start step steps aside** (6.1, the memory limit): where `pid` stands
/// in the scope's own cgroup, it is moved into [`START_LEAF`] beneath it,
/// made where it does not stand. A process that stands elsewhere keeps the
/// scope from nothing and is left where it is.
pub fn step_aside(scope: &Cgroup, pid: u32) -> std::io::Result<()> {
    if process_cgroup(pid as i32).as_deref() != Some(scope.relative()) {
        return Ok(());
    }
    match scope.make_child(START_LEAF) {
        Ok(_) | Err(MakeChildError::Mkdir(Errno::EEXIST)) => {}
        Err(error) => {
            return Err(std::io::Error::other(format!(
                "{START_LEAF}/ is not made: {error:?}"
            )));
        }
    }
    scope
        .child(START_LEAF)?
        .write_file("cgroup.procs", pid.to_string().as_bytes())
}

/// **The limit on shell-con's memory** (6.1): the memory controller enabled
/// for the children of the scope, of the agent's cgroup and of `shell-con/`;
/// `shell-con/` limited to `bytes` and `request/` to [`REQUEST_ROOM`] less,
/// neither with any swap, and `request/` ended whole where the limit is met.
/// Each write is read back, the limits in the whole pages the kernel keeps.
/// The files the controller brings are the writer's, root's, and none is
/// given away: shell-con's account reads `request/memory.events` and writes
/// none of them.
pub fn limit_memory(scope: &Cgroup, agent: &Cgroup, bytes: u64) -> Result<(), String> {
    let failed =
        |cgroup: &Cgroup, file: &str, why: String| format!("{}/{file}: {why}", cgroup.relative());
    let enable = |cgroup: &Cgroup| -> Result<(), String> {
        const FILE: &str = "cgroup.subtree_control";
        cgroup
            .write_file(FILE, b"+memory")
            .map_err(|error| failed(cgroup, FILE, error.to_string()))?;
        if !lists_memory(cgroup, FILE) {
            return Err(failed(cgroup, FILE, "memory does not read back".into()));
        }
        Ok(())
    };
    let set = |cgroup: &Cgroup, file: &str, value: u64, read: u64| -> Result<(), String> {
        cgroup
            .write_file(file, value.to_string().as_bytes())
            .map_err(|error| failed(cgroup, file, error.to_string()))?;
        let got = cgroup
            .read_file(file)
            .map_err(|error| failed(cgroup, file, error.to_string()))?;
        if got.trim().parse() != Ok(read) {
            return Err(failed(
                cgroup,
                file,
                format!("reads {:?} after {value}", got.trim()),
            ));
        }
        Ok(())
    };
    let page = nix::unistd::sysconf(nix::unistd::SysconfVar::PAGE_SIZE)
        .ok()
        .flatten()
        .and_then(|size| u64::try_from(size).ok())
        .filter(|size| *size > 0)
        .ok_or("the size of a page does not read")?;
    let shell_con = agent
        .child(SHELL_CON)
        .map_err(|error| failed(agent, SHELL_CON, error.to_string()))?;
    enable(scope)?;
    enable(agent)?;
    enable(&shell_con)?;
    let request = shell_con
        .child("request")
        .map_err(|error| failed(&shell_con, "request", error.to_string()))?;
    let inner = bytes.saturating_sub(REQUEST_ROOM);
    for (cgroup, limit) in [(&shell_con, bytes), (&request, inner)] {
        set(cgroup, "memory.max", limit, limit - limit % page)?;
        set(cgroup, "memory.swap.max", 0, 0)?;
    }
    set(&request, "memory.oom.group", 1, 1)
}

// ------------------------------------------------------------- the record's file

/// **The record**: the agent's cgroup's path beneath the mount, the device and
/// inode `fstat` read on it, and the run its load made it for (6.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub path: String,
    pub dev: u64,
    pub ino: u64,
    pub run: String,
    /// **The run writes no clean-unload marker**: a diagnostic run's, which
    /// leaves the agent as it was. While this record stands the marker is an
    /// earlier run's, or none, and no verb takes it for this one's.
    pub unmarked: bool,
}

/// **Writes the record atomically** in the run directory: a temporary,
/// `0600`, synced, renamed over `cgroup`, and the directory synced.
pub fn write_record(run_directory: BorrowedFd<'_>, record: &Record) -> std::io::Result<()> {
    let _ = unlinkat(run_directory, RECORD_TEMPORARY, UnlinkatFlags::NoRemoveDir);
    let fd = openat(
        run_directory,
        RECORD_TEMPORARY,
        OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::from_bits_truncate(0o600),
    )
    .map_err(std::io::Error::from)?;
    fchmod(fd.as_fd(), Mode::from_bits_truncate(0o600)).map_err(std::io::Error::from)?;
    let mut file = std::fs::File::from(fd);
    let text = serde_json::json!({
        "path": record.path,
        "dev": record.dev,
        "ino": record.ino,
        "run": record.run,
        "unmarked": record.unmarked,
    })
    .to_string();
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    nix::fcntl::renameat(run_directory, RECORD_TEMPORARY, run_directory, RECORD)
        .map_err(std::io::Error::from)?;
    nix::unistd::fsync(run_directory).map_err(std::io::Error::from)
}

/// Reads the record: `Ok(None)` where none stands, `Err` where it does not
/// read or names anything but a `weaver-<agent>` directory.
pub fn read_record(run_directory: BorrowedFd<'_>, agent: &str) -> Result<Option<Record>, ()> {
    let fd = match openat(
        run_directory,
        RECORD,
        OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(Errno::ENOENT) => return Ok(None),
        Err(_) => return Err(()),
    };
    let mut text = String::new();
    std::fs::File::from(fd)
        .read_to_string(&mut text)
        .map_err(|_| ())?;
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|_| ())?;
    let record = Record {
        path: value["path"].as_str().ok_or(())?.to_string(),
        dev: value["dev"].as_u64().ok_or(())?,
        ino: value["ino"].as_u64().ok_or(())?,
        run: value["run"].as_str().ok_or(())?.to_string(),
        // Absent from a record an earlier version of this program wrote,
        // which wrote a marker for every run.
        unmarked: match value.get("unmarked") {
            None => false,
            Some(said) => said.as_bool().ok_or(())?,
        },
    };
    let named = Path::new(&record.path)
        .file_name()
        .and_then(|name| name.to_str())
        == Some(format!("weaver-{agent}").as_str());
    // A path beneath the mount, `/` first, with no `.` or `..` or empty
    // component, so the record cannot point out of the mount.
    let plain = record
        .path
        .strip_prefix('/')
        .is_some_and(|rest| rest.split('/').all(|part| !matches!(part, "" | "." | "..")));
    if !named || !plain {
        return Err(());
    }
    Ok(Some(record))
}

/// Removes the record and a temporary left behind.
pub fn remove_record(run_directory: BorrowedFd<'_>) -> nix::Result<()> {
    let _ = unlinkat(run_directory, RECORD_TEMPORARY, UnlinkatFlags::NoRemoveDir);
    match unlinkat(run_directory, RECORD, UnlinkatFlags::NoRemoveDir) {
        Ok(()) | Err(Errno::ENOENT) => Ok(()),
        Err(error) => Err(error),
    }
}

/// **What a later verb finds at the record's path**, for `record_judgment`.
pub fn recorded_at(record: &Record) -> RecordedAt {
    match Cgroup::open_if_present(&record.path) {
        Ok(None) => RecordedAt::Absent,
        Err(_) => RecordedAt::Unreadable,
        // The opened directory must be on the cgroup2 mount (6.1, the record).
        Ok(Some(cgroup))
            if !nix::sys::statfs::fstatfs(cgroup.fd())
                .is_ok_and(|fs| fs.filesystem_type() == nix::sys::statfs::CGROUP2_SUPER_MAGIC) =>
        {
            RecordedAt::Unreadable
        }
        Ok(Some(cgroup)) => match cgroup.identity() {
            Ok(identity) if identity == (record.dev, record.ino) => RecordedAt::Same,
            Ok(_) => RecordedAt::Other,
            Err(_) => RecordedAt::Unreadable,
        },
    }
}

#[cfg(test)]
pub(crate) mod tests;
