//! **A program's own SELinux domain** (`weaver-admin-Spec` section 12.3): the
//! request's child changes into the shell's before its exec, so the policy too
//! can hold a program away from shell-con's socket and its files.
//!
//! The change is the child's own, and before it arms the parent-death signal:
//! the kernel clears that signal at an exec that changes the domain. The floor
//! has this change for the gate's shell, through `/proc`. shell-con links no
//! crate of ours, and its Landlock domain grants nothing beneath `/proc`, so
//! here the kernel's own call takes the name.

use std::io;
use std::path::Path;

use nix::libc;

/// The domain, as `deploy/selinux/weaver.te` declares it.
const SHELL: &str = "weaver_shell_t";

/// `LSM_ATTR_CURRENT` and `LSM_ID_SELINUX` (`linux/lsm.h`).
const ATTR_CURRENT: u32 = 100;
const ID_SELINUX: u64 = 101;
/// `lsm_set_self_attr` on x86-64, this crate's one architecture. `libc` does
/// not name it.
const SET_SELF_ATTR: nix::libc::c_long = 460;

/// **What the child takes**, built by shell-con before any fork.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// shell-con's own type, for the words of a refusal.
    parent: String,
    /// One `struct lsm_ctx` with the context the child asks for.
    named: Vec<u8>,
}

impl Change {
    /// The change from the domain `attribute` shows, this process's own, or
    /// `None` where it is no domain of ours: SELinux is off, the module is not
    /// loaded, or the binary lies in a folder with no label of ours. The child
    /// then changes nothing.
    pub fn read(attribute: &Path) -> Option<Change> {
        let own = std::fs::read_to_string(attribute).ok()?;
        let mut parts = own.trim_end_matches(['\0', '\n']).splitn(4, ':');
        let (user, role, parent) = (parts.next()?, parts.next()?, parts.next()?);
        if !(parent.starts_with("weaver_") && parent.ends_with("_t")) {
            return None;
        }
        let level = parts
            .next()
            .map(|level| format!(":{level}"))
            .unwrap_or_default();
        Some(Change {
            parent: parent.to_string(),
            named: lsm_ctx(&format!("{user}:{role}:{SHELL}{level}")),
        })
    }

    /// The change, one call. **For the forked child, which has one thread**, as
    /// the kernel asks: it takes no lock and allocates nothing.
    pub fn take(&self) -> io::Result<()> {
        // SAFETY: a call on a buffer that lives through it, its size its own.
        let answer = unsafe {
            libc::syscall(
                SET_SELF_ATTR,
                ATTR_CURRENT,
                self.named.as_ptr(),
                self.named.len() as u32,
                0u32,
            )
        };
        match answer {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    }

    /// The words of a change that was refused, with the two rules it needs.
    pub fn refused(&self, error: &io::Error) -> String {
        let parent = &self.parent;
        format!(
            "the program did not enter the SELinux domain {SHELL}, from {parent}: {error}; the \
             policy needs `allow {parent} self:process setcurrent` and `allow {parent} \
             {SHELL}:process dyntransition`, and the audit log names which it lacks"
        )
    }
}

/// `struct lsm_ctx`: the module's id, no flags, the whole's length in eights,
/// the context's length with its zero byte, and the context.
fn lsm_ctx(context: &str) -> Vec<u8> {
    let held = context.len() + 1;
    let whole = (32 + held).next_multiple_of(8);
    let mut ctx = Vec::with_capacity(whole);
    for word in [ID_SELINUX, 0, whole as u64, held as u64] {
        ctx.extend_from_slice(&word.to_ne_bytes());
    }
    ctx.extend_from_slice(context.as_bytes());
    ctx.resize(whole, 0);
    ctx
}

#[cfg(test)]
mod tests;
