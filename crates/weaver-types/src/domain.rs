//! **The SELinux domain a start names**, per `weaver-admin-Spec` section 12.3
//! on the operator's approval of 2026-12-29.
//!
//! Our programs start their children under `no_new_privs`, and SELinux then
//! runs a child in its parent's domain, silently, where a rule is missing. A
//! named domain is refused instead. The parent writes the name for its next
//! exec, starts the child, which takes the name with the credentials it is
//! forked with, and clears it.
//!
//! **A parent that runs in no domain of ours names nothing**: SELinux is off,
//! the module is not loaded, or the program lies in a folder with no label of
//! ours.

use std::io;
use std::path::Path;

/// Where the kernel shows a thread its own domain, and takes the next one's.
const ATTRIBUTES: &str = "/proc/thread-self/attr";

/// Each program of ours that another program of ours starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    /// The worker, and the loop's launcher.
    Agent,
    State,
    /// The model's program, and the classifier.
    Spu,
    Gate,
    /// The operator's loop, in Python.
    Loop,
    Shell,
    Runner,
    GateCon,
}

impl Domain {
    /// The type, as `deploy/selinux/weaver.te` declares it.
    pub fn type_name(self) -> &'static str {
        match self {
            Domain::Agent => "weaver_agent_t",
            Domain::State => "weaver_state_t",
            Domain::Spu => "weaver_spu_t",
            Domain::Gate => "weaver_gate_t",
            Domain::Loop => "weaver_loop_t",
            Domain::Shell => "weaver_shell_t",
            Domain::Runner => "weaver_runner_t",
            Domain::GateCon => "weaver_gatecon_t",
        }
    }
}

/// **Runs `start`, whose child runs in `child`'s domain.** `program` is named
/// in a refusal, which says which program and which rule. `start` forks on the
/// thread that calls it, as `std::process::Command::spawn` does.
pub fn start_in<T>(
    child: Domain,
    program: &Path,
    start: impl FnOnce() -> io::Result<T>,
) -> io::Result<T> {
    start_through(Path::new(ATTRIBUTES), child, program, start)
}

/// **This thread's own type, where it is a domain of ours**: a start from it
/// names its child's. A caller that forks by itself reads it before the fork,
/// to have [`refused`]'s words ready for a child that may build none.
pub fn own() -> Option<String> {
    let own = current(Path::new(ATTRIBUTES))?;
    type_of(&own).filter(|own| is_ours(own)).map(str::to_string)
}

fn start_through<T>(
    attributes: &Path,
    child: Domain,
    program: &Path,
    start: impl FnOnce() -> io::Result<T>,
) -> io::Result<T> {
    let Some(parent) = name_through(attributes, child, program)? else {
        return start();
    };
    let started = start();
    // The name holds until it is cleared, and this thread may start a program
    // that is not ours next. The kernel takes one newline as no name.
    if let Err(error) = write(attributes, "\n") {
        eprintln!(
            "the SELinux domain named for {} is not cleared: {error}",
            program.display()
        );
    }
    started.map_err(|error| refused(&parent, child, program, error))
}

/// **Names `child`'s domain for this thread's own next exec**, for a program
/// that becomes its child. It answers this thread's own type where a name was
/// written, for [`refused`] to say what an exec that then failed lacked.
pub fn name_own_exec(child: Domain, program: &Path) -> io::Result<Option<String>> {
    name_through(Path::new(ATTRIBUTES), child, program)
}

/// Writes the name, and answers this thread's own type where it did.
fn name_through(attributes: &Path, child: Domain, program: &Path) -> io::Result<Option<String>> {
    let Some(own) = current(attributes) else {
        return Ok(None);
    };
    let Some(parent) = type_of(&own).filter(|own| is_ours(own)) else {
        return Ok(None);
    };
    let mut parts = own.splitn(4, ':');
    let (user, role) = (
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or_default(),
    );
    let level = parts.nth(1).map(|level| format!(":{level}"));
    let named = format!(
        "{user}:{role}:{}{}",
        child.type_name(),
        level.unwrap_or_default()
    );
    match write(attributes, &named) {
        Ok(()) => Ok(Some(parent.to_string())),
        Err(error) => Err(refused(parent, child, program, error)),
    }
}

/// Which program and which rule. The kernel's answer is the same for a missing
/// SELinux rule and for a few other causes, so the words leave them open.
pub fn refused(parent: &str, child: Domain, program: &Path, error: io::Error) -> io::Error {
    let child = child.type_name();
    let program = program.display();
    let why = match error.raw_os_error() {
        // EINVAL: the kernel knows no such context.
        Some(22) => format!(
            "the loaded SELinux policy may not hold {child} for this user and role; load the module `weaver` of this install again"
        ),
        // EPERM and EACCES: the two rules of a start.
        Some(1 | 13) => format!(
            "where SELinux refused it, the policy lacks one of `allow {parent} {child}:process transition` and `allow {parent} {child}:process2 nnp_transition`, and the audit log names which"
        ),
        _ => "SELinux is one of several causes".to_string(),
    };
    io::Error::new(
        error.kind(),
        format!(
            "{program} did not start in the SELinux domain {child}, from {parent}: {error}; {why}"
        ),
    )
}

fn current(attributes: &Path) -> Option<String> {
    let text = std::fs::read_to_string(attributes.join("current")).ok()?;
    let text = text.trim_end_matches(['\0', '\n']);
    (!text.is_empty()).then(|| text.to_string())
}

/// The type of a context, `user:role:type` and a level where the policy has
/// them. Another security module's answer has no such form.
fn type_of(context: &str) -> Option<&str> {
    context.split(':').nth(2)
}

fn is_ours(name: &str) -> bool {
    name.starts_with("weaver_") && name.ends_with("_t")
}

/// One write, whole or an error: the kernel reads one write as one name.
fn write(attributes: &Path, text: &str) -> io::Result<()> {
    use std::io::Write as _;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .open(attributes.join("exec"))?;
    match file.write(text.as_bytes())? {
        written if written == text.len() => Ok(()),
        _ => Err(io::Error::from(io::ErrorKind::WriteZero)),
    }
}

#[cfg(test)]
mod tests;
