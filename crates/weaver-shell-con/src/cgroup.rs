//! **shell-con's part of its cgroup** (contract section 8.1 step 1, start step
//! 5): `request/`, beneath which each request's child moves itself before its
//! exec, its kill at every end and the wait for `populated 0`. Every file is
//! opened by `openat` beneath a held descriptor, never by path.

use std::ffi::CStr;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd, RawFd};
use std::path::Path;

use nix::fcntl::{OFlag, OpenHow, ResolveFlag, openat, openat2};
use nix::sys::stat::Mode;

/// The file a request's child writes `0` to, built before any fork so the
/// child allocates nothing.
pub const PROCS: &CStr = c"cgroup.procs";

/// The handles start step 5 opened, held for shell-con's life.
pub struct Cgroup {
    request: OwnedFd,
    /// `request/cgroup.events`, open for reading, its change raising
    /// `POLLPRI`.
    events: std::fs::File,
    /// `request/memory.events`, open for reading: admin wrote the limits, and
    /// shell-con reads what they did.
    memory: std::fs::File,
    /// The three files shell-con's domain grants, opened `O_PATH`.
    pub procs_rule: OwnedFd,
    pub kill_rule: OwnedFd,
    pub events_rule: OwnedFd,
}

fn on_cgroup2(fd: impl AsFd) -> bool {
    nix::sys::statfs::fstatfs(fd)
        .is_ok_and(|fs| fs.filesystem_type() == nix::sys::statfs::CGROUP2_SUPER_MAGIC)
}

/// shell-con's own cgroup from `/proc/self/cgroup`'s text: the unified
/// line's path, which must end `/shell-con/serve`, less its `serve`.
pub fn shell_con_of(text: &str) -> Result<String, String> {
    let own = text
        .lines()
        .find_map(|line| line.strip_prefix("0::"))
        .ok_or("no unified line names shell-con's cgroup")?;
    let shell_con = own
        .strip_suffix("/shell-con/serve")
        .ok_or_else(|| format!("shell-con's cgroup {own} does not end /shell-con/serve"))?;
    Ok(format!("{shell_con}/shell-con"))
}

/// `request/cgroup.events`' `populated` line, `None` where it does not read.
pub fn populated_of(text: &str) -> Option<bool> {
    text.lines()
        .find_map(|line| line.strip_prefix("populated "))
        .and_then(|value| match value.trim() {
            "0" => Some(false),
            "1" => Some(true),
            _ => None,
        })
}

/// `request/memory.events`' `oom_kill` line, the processes killed there for
/// memory since the cgroup was made, `None` where it does not read.
pub fn oom_kills_of(text: &str) -> Option<u64> {
    text.lines()
        .find_map(|line| line.strip_prefix("oom_kill "))
        .and_then(|value| value.trim().parse().ok())
}

impl Cgroup {
    /// **Start step 5**: shell-con's cgroup read from `own_cgroup`, opened
    /// `O_DIRECTORY` beneath `root` with no link followed, and its `request/`
    /// beneath it, each judged `cgroup2` by `fstatfs`; `request/` must read
    /// `populated 0`, and its `memory.events` must read, which it does only
    /// where the memory controller, and so the limit, stands.
    pub fn open(own_cgroup: &Path, root: &Path) -> Result<Cgroup, String> {
        let text = std::fs::read_to_string(own_cgroup)
            .map_err(|error| format!("{}: {error}", own_cgroup.display()))?;
        let shell_con_path = shell_con_of(&text)?;
        let root_fd = nix::fcntl::open(
            root,
            OFlag::O_PATH | OFlag::O_DIRECTORY | OFlag::O_CLOEXEC,
            Mode::empty(),
        )
        .map_err(|errno| format!("{}: {errno}", root.display()))?;
        let beneath = OpenHow::new()
            .flags(OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_CLOEXEC)
            .resolve(
                ResolveFlag::RESOLVE_BENEATH
                    | ResolveFlag::RESOLVE_NO_SYMLINKS
                    | ResolveFlag::RESOLVE_NO_MAGICLINKS,
            );
        let relative = shell_con_path.trim_start_matches('/');
        let shell_con = openat2(&root_fd, relative, beneath)
            .map_err(|errno| format!("shell-con's cgroup {shell_con_path}: {errno}"))?;
        let request = openat2(&shell_con, "request", beneath)
            .map_err(|errno| format!("{shell_con_path}/request: {errno}"))?;
        if !on_cgroup2(&shell_con) || !on_cgroup2(&request) {
            return Err(format!("{shell_con_path} is not on a cgroup2 filesystem"));
        }
        let at = |name: &str, flags: OFlag| {
            openat(
                &request,
                name,
                flags | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
                Mode::empty(),
            )
            .map_err(|errno| format!("{shell_con_path}/request/{name}: {errno}"))
        };
        let events = at("cgroup.events", OFlag::O_RDONLY)?;
        let memory = at("memory.events", OFlag::O_RDONLY)?;
        let cgroup = Cgroup {
            memory: std::fs::File::from(memory),
            procs_rule: at("cgroup.procs", OFlag::O_PATH)?,
            kill_rule: at("cgroup.kill", OFlag::O_PATH)?,
            events_rule: at("cgroup.events", OFlag::O_PATH)?,
            request,
            events: std::fs::File::from(events),
        };
        if cgroup.oom_kills().is_none() {
            return Err(format!(
                "{shell_con_path}/request/memory.events does not read"
            ));
        }
        match cgroup.populated() {
            Some(false) => Ok(cgroup),
            Some(true) => Err(format!("{shell_con_path}/request is not empty")),
            None => Err(format!(
                "{shell_con_path}/request/cgroup.events does not read"
            )),
        }
    }

    /// The raw number a request's child moves itself in through, valid while
    /// this handle lives.
    pub fn request_raw(&self) -> RawFd {
        std::os::fd::AsRawFd::as_raw_fd(&self.request)
    }

    /// `request/cgroup.events`, for the loop's `POLLPRI`.
    pub fn events(&self) -> BorrowedFd<'_> {
        self.events.as_fd()
    }

    /// **The kill**: `1` written to `request/cgroup.kill`.
    pub fn kill(&self) -> nix::Result<()> {
        let kill = openat(
            &self.request,
            "cgroup.kill",
            OFlag::O_WRONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            Mode::empty(),
        )?;
        match nix::unistd::write(&kill, b"1")? {
            1 => Ok(()),
            _ => Err(nix::Error::EIO),
        }
    }

    /// `request/`'s `populated` line, read again through the held descriptor,
    /// which also takes the change that raised `POLLPRI`. `None` where it
    /// does not read.
    pub fn populated(&self) -> Option<bool> {
        let mut buffer = [0u8; 256];
        let read = std::os::unix::fs::FileExt::read_at(&self.events, &mut buffer, 0).ok()?;
        populated_of(std::str::from_utf8(&buffer[..read]).ok()?)
    }

    /// `request/`'s count of kills for memory, read again through the held
    /// descriptor. `None` where it does not read, which is never a count of
    /// none.
    pub fn oom_kills(&self) -> Option<u64> {
        let mut buffer = [0u8; 256];
        let read = std::os::unix::fs::FileExt::read_at(&self.memory, &mut buffer, 0).ok()?;
        oom_kills_of(std::str::from_utf8(&buffer[..read]).ok()?)
    }
}

/// **A request's child moves itself into `request/` before its exec**
/// (contract section 8.3, step 1): `0` written to `cgroup.procs` opened by
/// `openat` beneath the handle. `nix`'s calls alone, async-signal-safe, on a
/// path built before the fork.
pub fn move_self(request: RawFd) -> std::io::Result<()> {
    // SAFETY: the handle outlives the spawn, which returns only once the child
    // has exec'd or failed.
    let request = unsafe { BorrowedFd::borrow_raw(request) };
    let procs = openat(
        request,
        PROCS,
        OFlag::O_WRONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::empty(),
    )?;
    match nix::unistd::write(&procs, b"0")? {
        1 => Ok(()),
        _ => Err(std::io::Error::from(nix::Error::EIO)),
    }
}

#[cfg(test)]
mod tests;
