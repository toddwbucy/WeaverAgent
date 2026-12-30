//! **The SELinux domain a start names**, per `weaver-admin-Spec` section 12.3
//! on the operator's approval of 2026-12-29.
//!
//! Our programs start their children under `no_new_privs`, and SELinux then
//! runs a child in its parent's domain, silently, where a rule is missing. A
//! named domain is refused instead. The parent writes the name for its next
//! exec, starts the child, which takes the name with the credentials it is
//! forked with, and clears it.
//!
//! **A child that must die with its parent changes its own domain instead**
//! ([`change_to`]), where its program cannot arm the parent-death signal: the
//! kernel clears that signal at an exec that changes the domain, and not at
//! one that finds it changed.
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
    /// The worker.
    Agent,
    State,
    /// The model's program, and the classifier.
    Spu,
    Gate,
    /// The loop's launcher, and the operator's loop, in Python, that it becomes.
    Loop,
    Shell,
    ShellCon,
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
            Domain::ShellCon => "weaver_shellcon_t",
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

/// **A forked child's change into `child`'s domain, by itself and before its
/// exec**, or `None` where this thread runs in no domain of ours, and the
/// child then changes nothing. The exec that follows changes no domain, so a
/// parent-death signal armed after the change stays armed. Built by the
/// parent, before the fork.
pub fn change_to(child: Domain) -> Option<Change> {
    change_in(Path::new(ATTRIBUTES), child)
}

/// [`change_to`], from a folder that stands for the kernel's: the tests' own.
#[doc(hidden)]
pub fn change_in(attributes: &Path, child: Domain) -> Option<Change> {
    let own = current(attributes)?;
    let parent = type_of(&own).filter(|own| is_ours(own))?.to_string();
    Some(Change {
        named: in_domain(&own, child),
        parent,
        child,
        file: attributes.join("current"),
    })
}

/// What [`change_to`] built, for the child to take.
#[derive(Debug, Clone)]
pub struct Change {
    parent: String,
    child: Domain,
    named: String,
    file: std::path::PathBuf,
}

impl Change {
    /// The change, one write. **For the forked child, which has one thread**,
    /// as the kernel asks: it takes no lock and allocates nothing
    /// (`tests/domain_change.rs`).
    pub fn take(&self) -> io::Result<()> {
        write(&self.file, &self.named)
    }

    /// The words of a start that failed where a change was to be taken.
    pub fn refused(&self, program: &Path, error: io::Error) -> io::Error {
        let (parent, child) = (&self.parent, self.child.type_name());
        let rules = format!(
            "`allow {parent} self:process setcurrent` and `allow {parent} {child}:process dyntransition`"
        );
        refused_for(parent, self.child, program, error, &rules)
    }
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
    if let Err(error) = write(&attributes.join("exec"), "\n") {
        eprintln!(
            "the SELinux domain named for {} is not cleared: {error}",
            program.display()
        );
    }
    started.map_err(|error| refused(&parent, child, program, error))
}

/// Writes the name, and answers this thread's own type where it did.
fn name_through(attributes: &Path, child: Domain, program: &Path) -> io::Result<Option<String>> {
    let Some(own) = current(attributes) else {
        return Ok(None);
    };
    let Some(parent) = type_of(&own).filter(|own| is_ours(own)) else {
        return Ok(None);
    };
    match write(&attributes.join("exec"), &in_domain(&own, child)) {
        Ok(()) => Ok(Some(parent.to_string())),
        Err(error) => Err(refused(parent, child, program, error)),
    }
}

/// `own` with `child`'s type in place of its own: the user, the role and the
/// level stay.
fn in_domain(own: &str, child: Domain) -> String {
    let mut parts = own.splitn(4, ':');
    let (user, role) = (
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or_default(),
    );
    let level = parts.nth(1).map(|level| format!(":{level}"));
    format!(
        "{user}:{role}:{}{}",
        child.type_name(),
        level.unwrap_or_default()
    )
}

/// Which program and which rule. The kernel's answer is the same for a missing
/// SELinux rule and for a few other causes, so the words leave them open.
pub fn refused(parent: &str, child: Domain, program: &Path, error: io::Error) -> io::Error {
    let named = child.type_name();
    let rules = format!(
        "`allow {parent} {named}:process transition` and `allow {parent} {named}:process2 nnp_transition`"
    );
    refused_for(parent, child, program, error, &rules)
}

/// [`refused`]'s words, with the two rules that the start needs.
fn refused_for(
    parent: &str,
    child: Domain,
    program: &Path,
    error: io::Error,
    rules: &str,
) -> io::Error {
    let child = child.type_name();
    let program = program.display();
    let why = match error.raw_os_error() {
        // EINVAL: the kernel knows no such context.
        Some(22) => format!(
            "the loaded SELinux policy may not hold {child} for this user and role; load the module `weaver` of this install again"
        ),
        // EPERM and EACCES: the two rules of a start.
        Some(1 | 13) => format!(
            "where SELinux refused it, the policy lacks one of {rules}, and the audit log names which"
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
fn write(file: &Path, text: &str) -> io::Result<()> {
    use std::io::Write as _;
    let mut file = std::fs::OpenOptions::new().write(true).open(file)?;
    match file.write(text.as_bytes())? {
        written if written == text.len() => Ok(()),
        _ => Err(io::Error::from(io::ErrorKind::WriteZero)),
    }
}

#[cfg(test)]
mod tests;
