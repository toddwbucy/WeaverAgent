//! **How a dead part ended, for the account of its death**
//! (`weaver-coordinator-Spec` section 2.2): the signal that ended it, and where
//! the kernel counts a kill for lack of memory since the load, that.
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

    /// What the count says of a part that a kill ended, `None` where it did
    /// not rise since the load.
    fn words(&self) -> Option<&'static str> {
        (count(&self.file)? > self.before).then_some(if self.agents {
            "the kernel ended a process of this agent for lack of memory since the load, probably this one"
        } else {
            "the kernel ended a process on this machine for lack of memory since the load, probably this one"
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

fn memory() -> Option<&'static str> {
    #[cfg(test)]
    if let Some(planted) = PLANTED.with(|planted| planted.borrow().clone()) {
        return planted.words();
    }
    KILLS.get()?.as_ref()?.words()
}

/// The signal that ended the part, `None` where it ended otherwise, is not
/// gone within [`GONE_BOUND`], or is no child of this worker.
fn signal(pid: Pid) -> Option<Signal> {
    let deadline = Instant::now() + GONE_BOUND;
    let look = WaitPidFlag::WEXITED | WaitPidFlag::WNOHANG | WaitPidFlag::WNOWAIT;
    loop {
        match waitid(Id::Pid(pid), look) {
            Ok(WaitStatus::Signaled(_, signal, _)) => return Some(signal),
            Ok(WaitStatus::StillAlive) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(nix::errno::Errno::EINTR) => {}
            _ => return None,
        }
    }
}

/// **The account told how the part ended**: `signal` where one ended it, and
/// `memory` beside a `SIGKILL` where the kernel's count rose. Each is absent
/// where it is not known.
pub(crate) fn tell(account: &mut serde_json::Value, pid: Pid) {
    let Some(signal) = signal(pid) else {
        return;
    };
    account["signal"] = signal.as_str().into();
    if signal == Signal::SIGKILL
        && let Some(words) = memory()
    {
        account["memory"] = words.into();
    }
}

/// [`tell`]'s two facts as the end of a sentence, for a reason that is one
/// line.
pub(crate) fn phrase(pid: Pid) -> Option<String> {
    let mut account = serde_json::json!({});
    tell(&mut account, pid);
    let mut words = format!("ended by {}", account.get("signal")?.as_str()?);
    if let Some(memory) = account.get("memory").and_then(|words| words.as_str()) {
        words = format!("{words}: {memory}");
    }
    Some(words)
}

/// **The state member is no child of this worker**, admin having stood it, so
/// no signal of its reads here. Its closed end and the count say what is known.
pub(crate) fn tell_no_child(account: &mut serde_json::Value) {
    if let Some(words) = memory() {
        account["memory"] = words.into();
    }
}

#[cfg(test)]
pub(crate) mod tests;
