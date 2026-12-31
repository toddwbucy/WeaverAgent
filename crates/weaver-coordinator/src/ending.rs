//! **How a dead part ended, for the account of its death**
//! (`weaver-coordinator-Spec` section 2.2): the signal that ended it or its
//! exit status, and where the kernel's count of kills for lack of memory rose
//! since the load, the count. **It says what it read and concludes nothing.**
//!
//! **It looks and takes nothing.** The status is read with `WNOWAIT`, so the
//! part stays to be reaped where it always was. **It is asked before this
//! worker kills**, so a kill of the worker's own is never read here.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use nix::sys::signal::Signal;
use nix::sys::wait::{Id, WaitPidFlag, WaitStatus, waitid};
use nix::unistd::Pid;

/// How long a part whose channel closed may take to be gone: the kernel closes
/// what a process held before it has a status to read, a card's memory
/// included.
const GONE_BOUND: Duration = Duration::from_secs(1);

/// **Where the kernel counts its kills for lack of memory**, and what it
/// counted when this worker began, which is the load.
#[derive(Debug, Clone)]
pub(crate) struct Kills {
    /// `memory.events` of the agent's own cgroup, or the machine's `vmstat`.
    file: PathBuf,
    /// Whether `file` counts this agent's processes alone.
    agents: bool,
    before: u64,
}

impl Kills {
    /// **The agent's own count where it reads, else the machine's.** The
    /// agent's holds its tools and its loop too, so neither count names the
    /// part that was killed.
    pub(crate) fn from(agent: Option<&Path>, vmstat: &Path) -> Option<Self> {
        let of = |file: PathBuf, agents| {
            let before = count(&file)?;
            Some(Self {
                file,
                agents,
                before,
            })
        };
        agent
            .and_then(|folder| of(folder.join("memory.events"), true))
            .or_else(|| of(vmstat.to_path_buf(), false))
    }

    /// The count at the load and now, and where it stands, `None` where it did
    /// not rise. **It names no process, so the command that does stands beside
    /// it**: the kernel's own line has the number, and the agent's account does
    /// not read that log.
    fn words(&self, pid: Option<Pid>) -> Option<String> {
        let (before, now) = (self.before, count(&self.file)?);
        let of = if self.agents {
            "memory.events of this agent"
        } else {
            "/proc/vmstat of this machine"
        };
        let pid = pid.map_or(String::new(), |pid| format!(" {pid} "));
        (now > before).then(|| {
            format!(
                "oom_kill in {of}: {before} at the load, {now} now. The kernel's line: journalctl -k --grep 'Killed process{pid}'"
            )
        })
    }
}

/// The `oom_kill` line's number, which both files write alike.
fn count(file: &Path) -> Option<u64> {
    std::fs::read_to_string(file)
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("oom_kill "))?
        .trim()
        .parse()
        .ok()
}

static KILLS: OnceLock<Option<Kills>> = OnceLock::new();

#[cfg(test)]
thread_local! {
    /// The count a test plants, for its own thread.
    pub(crate) static PLANTED: std::cell::RefCell<Option<Kills>> = const { std::cell::RefCell::new(None) };
}

/// **Read the count this run's deaths are held against**, once, as the worker
/// begins.
pub(crate) fn begin() {
    KILLS.get_or_init(|| {
        Kills::from(
            crate::tools_cgroup::own_agent_folder().as_deref(),
            Path::new("/proc/vmstat"),
        )
    });
}

fn memory(pid: Option<Pid>) -> Option<String> {
    #[cfg(test)]
    if let Some(planted) = PLANTED.with(|planted| planted.borrow().clone()) {
        return planted.words(pid);
    }
    KILLS.get()?.as_ref()?.words(pid)
}

/// What the kernel holds of an ended child.
enum End {
    Signal(Signal),
    Status(i32),
}

/// How the part ended, `None` where it is not gone within [`GONE_BOUND`], or
/// is no child of this worker.
fn end(pid: Pid) -> Option<End> {
    let deadline = Instant::now() + GONE_BOUND;
    let look = WaitPidFlag::WEXITED | WaitPidFlag::WNOHANG | WaitPidFlag::WNOWAIT;
    loop {
        match waitid(Id::Pid(pid), look) {
            Ok(WaitStatus::Signaled(_, signal, _)) => return Some(End::Signal(signal)),
            Ok(WaitStatus::Exited(_, status)) => return Some(End::Status(status)),
            Ok(WaitStatus::StillAlive) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(nix::errno::Errno::EINTR) => {}
            _ => return None,
        }
    }
}

/// **The account told how the part ended**: `signal` where one ended it, else
/// its `exit_status`, and `memory` beside a `SIGKILL` where the kernel's count
/// rose. Each is absent where it is not known.
pub(crate) fn tell(account: &mut serde_json::Value, pid: Pid) {
    match end(pid) {
        Some(End::Signal(signal)) => {
            account["signal"] = signal.as_str().into();
            if signal == Signal::SIGKILL
                && let Some(words) = memory(Some(pid))
            {
                account["memory"] = words.into();
            }
        }
        Some(End::Status(status)) => account["exit_status"] = status.into(),
        None => {}
    }
}

/// [`tell`]'s facts as the end of a sentence, for a reason that is one
/// line.
pub(crate) fn phrase(pid: Pid) -> Option<String> {
    let mut account = serde_json::json!({});
    tell(&mut account, pid);
    if let Some(status) = account.get("exit_status") {
        return Some(format!("ended with exit status {status}"));
    }
    let name = account.get("signal")?.as_str()?;
    let number = name.parse::<Signal>().ok()? as i32;
    let mut words = format!("ended by signal {number} ({name})");
    if let Some(memory) = account.get("memory").and_then(|words| words.as_str()) {
        words = format!("{words}. {memory}");
    }
    Some(words)
}

/// **The state member is no child of this worker**, admin having stood it, so
/// neither a signal nor a status of its reads here. Its closed end and the count
/// say what is known.
pub(crate) fn tell_no_child(account: &mut serde_json::Value) {
    if let Some(words) = memory(None) {
        account["memory"] = words.into();
    }
}

#[cfg(test)]
pub(crate) mod tests;
