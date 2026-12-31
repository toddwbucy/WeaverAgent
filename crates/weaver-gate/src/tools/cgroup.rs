//! The gate's part of the agent's cgroup (`weaver-admin-Spec` section 6.1,
//! `weaver-gate-Spec` sections 1, 2 and 8, #111): the handle on `tools/` it
//! receives at descriptor 4, beneath which each shell's child moves itself in
//! before its exec, and the kill and the wait at every end of an execution;
//! and, where shell-con is granted, the handle on shell-con's cgroup at
//! descriptor 5, which a lost shell-con's kill and wait reach (section 8.2).
//!
//! The primitives are this crate's own, by the plan of 2026-10-14 (each organ
//! carries what it calls; no organ links another). Every file is opened by
//! `openat` beneath the handle, never by path.

use std::ffi::CStr;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd, RawFd};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use nix::fcntl::{FcntlArg, FdFlag, OFlag, fcntl, openat};
use nix::sys::stat::{Mode, SFlag, fstat};

/// The inherited number of the handle on `tools/`, beside the channel's end
/// at 3 (`weaver-coordinator-Spec` section 2.2).
pub const TOOLS_FD: RawFd = 4;

/// The inherited number of the handle on shell-con's cgroup, where the
/// enter carries shell-con's grant (`weaver-coordinator-Spec` section 2.2).
pub const SHELL_CON_FD: RawFd = 5;

/// **The containment bound**, the floor's `CONTAINMENT_BOUND_MS`: the wait for
/// `populated 0` after a `cgroup.kill`.
pub const CONTAINMENT_BOUND: Duration = Duration::from_millis(weaver_types::CONTAINMENT_BOUND_MS);

/// How often the wait reads `cgroup.events`.
const WAIT_SLICE: Duration = Duration::from_millis(10);

/// The file the shell's child writes `0` to, built before any fork so the
/// child allocates nothing.
const PROCS: &CStr = c"cgroup.procs";

/// The handle adopted at entry, read by every execution.
static ADOPTED: OnceLock<Tools> = OnceLock::new();

/// shell-con's handle as entry found it: `None` where nothing stood at 5.
static SHELL_CON_ADOPTED: OnceLock<Option<Tools>> = OnceLock::new();

/// The gate's handle on `tools/`.
#[derive(Debug)]
pub struct Tools {
    dir: OwnedFd,
}

/// Why entry refused a handle: each refuses every directive
/// `BoundaryUnverified`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleFault {
    /// Descriptor 4 is not open. (Nothing at 5 is no fault at entry: the
    /// raise refuses shell-con's grant without it.)
    Absent,
    /// It is open and not a directory.
    NotADirectory,
    /// It is a directory on no `cgroup2` filesystem: a plain directory
    /// holding files of the same names would let a shell run outside any
    /// cgroup while every kill read as contained.
    NotACgroup,
    /// Its close-on-exec flag would not set, or entry already ran.
    Hygiene,
}

/// **Entry takes descriptor 4** (`weaver-gate-Spec` section 2): open, a
/// directory by `fstat` on the `cgroup2` filesystem by `fstatfs`, and marked
/// close-on-exec at once, so no shell
/// inherits it past its exec; it stays open across the shell's fork for the
/// child's move. Kept for every execution after.
pub fn adopt() -> Result<(), HandleFault> {
    if ADOPTED.get().is_some() {
        return Err(HandleFault::Hygiene);
    }
    let dir = judged(TOOLS_FD)?.ok_or(HandleFault::Absent)?;
    ADOPTED.set(Tools { dir }).map_err(|_| HandleFault::Hygiene)
}

/// **Entry takes descriptor 5 where it stands** (`weaver-gate-Spec` section
/// 2), judged as 4 is and marked close-on-exec at once, so no shell and
/// nothing the gate forks inherits it. Nothing at 5 is held as `None`: a
/// raise without shell-con's grant leaves 5 unused, and one with it refuses
/// `BoundaryUnverified` (section 8.2).
pub fn adopt_shell_con() -> Result<(), HandleFault> {
    if SHELL_CON_ADOPTED.get().is_some() {
        return Err(HandleFault::Hygiene);
    }
    let held = judged(SHELL_CON_FD)?.map(|dir| Tools { dir });
    SHELL_CON_ADOPTED
        .set(held)
        .map_err(|_| HandleFault::Hygiene)
}

/// shell-con's handle entry adopted, `None` before entry or where nothing
/// stood at 5.
pub fn shell_con_adopted() -> Option<&'static Tools> {
    SHELL_CON_ADOPTED.get().and_then(Option::as_ref)
}

/// **One judgment for 4 and 5**: open, a directory by `fstat` on the
/// `cgroup2` filesystem by `fstatfs`, and marked close-on-exec once owned.
/// `None` where the number is not open.
fn judged(number: RawFd) -> Result<Option<OwnedFd>, HandleFault> {
    // SAFETY: borrowed only to read its flags; owned below once it verifies.
    let borrowed = unsafe { BorrowedFd::borrow_raw(number) };
    if fcntl(borrowed, FcntlArg::F_GETFD).is_err() {
        return Ok(None);
    }
    let stat = fstat(borrowed).map_err(|_| HandleFault::Absent)?;
    if SFlag::from_bits_truncate(stat.st_mode) & SFlag::S_IFMT != SFlag::S_IFDIR {
        return Err(HandleFault::NotADirectory);
    }
    if !nix::sys::statfs::fstatfs(borrowed)
        .is_ok_and(|fs| fs.filesystem_type() == nix::sys::statfs::CGROUP2_SUPER_MAGIC)
    {
        return Err(HandleFault::NotACgroup);
    }
    // SAFETY: the number was confirmed open above, and each caller owns its
    // number once, guarded by its own `OnceLock`.
    let dir = unsafe { OwnedFd::from_raw_fd(number) };
    fcntl(dir.as_fd(), FcntlArg::F_SETFD(FdFlag::FD_CLOEXEC)).map_err(|_| HandleFault::Hygiene)?;
    Ok(Some(dir))
}

/// The handle entry adopted, `None` before entry.
pub fn adopted() -> Option<&'static Tools> {
    ADOPTED.get()
}

impl Tools {
    /// A handle on a directory the caller opened: the suite's scratch
    /// `tools/`.
    #[cfg(test)]
    pub(crate) fn from_owned(dir: OwnedFd) -> Self {
        Self { dir }
    }

    /// The raw number the shell's child moves itself in through, valid while
    /// this handle lives.
    pub fn raw(&self) -> RawFd {
        self.dir.as_raw_fd()
    }

    /// **The kill**: `1` written to `cgroup.kill` beneath the handle.
    pub fn kill(&self) -> nix::Result<()> {
        let kill = openat(
            &self.dir,
            "cgroup.kill",
            OFlag::O_WRONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            Mode::empty(),
        )?;
        match nix::unistd::write(&kill, b"1")? {
            1 => Ok(()),
            _ => Err(nix::Error::EIO),
        }
    }

    /// `cgroup.events`' `populated` line: `None` where it does not read.
    pub fn populated(&self) -> Option<bool> {
        let fd = openat(
            &self.dir,
            "cgroup.events",
            OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            Mode::empty(),
        )
        .ok()?;
        let text = std::io::read_to_string(std::fs::File::from(fd)).ok()?;
        let populated = text
            .lines()
            .find_map(|line| line.strip_prefix("populated "))
            .and_then(|value| match value.trim() {
                "0" => Some(false),
                "1" => Some(true),
                _ => None,
            });
        #[cfg(test)]
        super::interrupt_tests::populated_observed(populated);
        populated
    }

    /// **The wait**: `true` once `tools/` reads `populated 0` within
    /// `bound`, a read that fails read as not yet empty (6.1).
    pub fn wait_empty(&self, bound: Duration) -> bool {
        self.wait_empty_until_with(Instant::now() + bound, std::thread::sleep)
    }

    /// Wait against an existing containment deadline while the supervisor keeps
    /// servicing its channel. The callback may return early, but never receives
    /// more than the original deadline's remaining slice. Failed reads remain
    /// populated until that deadline, as in the ordinary wait.
    pub(super) fn wait_empty_until_with(
        &self,
        deadline: Instant,
        mut progress: impl FnMut(Duration),
    ) -> bool {
        loop {
            progress(Duration::ZERO);
            if self.populated() == Some(false) {
                return true;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return false;
            }
            progress(remaining.min(WAIT_SLICE));
        }
    }

    /// **The kill and the wait at an execution's end** (6.1, the gate's
    /// rows): `false` where the write fails or `tools/` does not empty within
    /// `bound`, and the gate then exits with the execution unanswered.
    pub fn contain(&self, bound: Duration) -> bool {
        self.kill().is_ok() && self.wait_empty(bound)
    }
}

/// **The shell's child binds itself to the gate before its exec**
/// (`weaver-gate-Spec` section 8), run in `pre_exec` before the walls, in
/// this order:
///
/// 1. it moves into `tools/`, by `0` written to `cgroup.procs` opened by
///    `openat` beneath the handle. First, since that is the gate's right and
///    not the shell's
/// 2. it changes its own SELinux domain, where one was built (#997), so that
///    its exec changes none and the signal stays armed
/// 3. it sets the parent-death signal to `SIGKILL`
/// 4. it confirms the gate still its parent: one that died before the arming
///    sent no signal
///
/// Every call is async-signal-safe and every value was built before the fork,
/// so the child allocates nothing. A failure fails the spawn, and the gate
/// answers `Errored` with nothing run.
pub fn bind_self(
    tools: RawFd,
    gate: nix::unistd::Pid,
    domain: Option<&weaver_types::domain::Change>,
) -> std::io::Result<()> {
    move_self(tools)?;
    if let Some(change) = domain {
        change.take()?;
    }
    nix::sys::prctl::set_pdeathsig(Some(nix::sys::signal::Signal::SIGKILL))?;
    if nix::unistd::getppid() != gate {
        return Err(std::io::Error::from(nix::Error::ESRCH));
    }
    Ok(())
}

fn move_self(tools: RawFd) -> std::io::Result<()> {
    // SAFETY: the handle outlives the spawn, which returns only once the
    // child has exec'd or failed.
    let tools = unsafe { BorrowedFd::borrow_raw(tools) };
    let procs = openat(
        tools,
        PROCS,
        OFlag::O_WRONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::empty(),
    )?;
    match nix::unistd::write(&procs, b"0")? {
        1 => Ok(()),
        _ => Err(std::io::Error::from(nix::Error::EIO)),
    }
}
