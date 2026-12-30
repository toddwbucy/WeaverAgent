//! **Standing shell-con** (`weaver-admin-Spec` section 6, shell-con's four
//! parts; `weaver-gate-shell-con-contract` section 8.1): what the start step
//! renders and judges around shell-con's exec. This file holds the parts
//! that read no kernel: the argument vector, the namespace's tmpfs data, the
//! folder's quota limits in the kernel's units, and the readiness line's
//! judgment.

use std::ffi::OsString;
use weaver_types::{ResolvedShellConBounds, ShellConGrant};

/// **The argument vector** (Spec section 6, item 3; `weaver-shell-con-Spec`
/// section 2), rendered from the grant the inventory built: the clock's
/// maximum, `--answer-bytes`, `--tools`, the shell-con tools the grant names;
/// where the grant holds `python`, its four limits, each behind its own flag,
/// and `--interpreter`; and `--agent-uid`. Each number is a decimal integer.
/// `tmp-bytes`, `shm-bytes`, `folder-bytes` and `folder-files` are applied by
/// the start step and never rendered. The first element is not the program:
/// the spawn names `shell-con-binary`.
pub(crate) fn vector(grant: &ShellConGrant, agent_uid: u32) -> Vec<OsString> {
    let mut vector = Vec::with_capacity(18);
    let mut push = |flag: &str, value: OsString| {
        vector.push(OsString::from(flag));
        vector.push(value);
    };
    let number = |value: u64| OsString::from(value.to_string());
    push("--clock-max-seconds", number(grant.clock_max_seconds));
    push("--answer-bytes", number(grant.answer_bytes));
    let tools: Vec<&str> = grant.tools.iter().map(|tool| tool.0.as_str()).collect();
    push("--tools", OsString::from(tools.join(",")));
    if let Some(python) = &grant.python {
        for (flag, value) in [
            ("--python-address-space-bytes", python.address_space_bytes),
            ("--python-processes", python.processes),
            ("--python-open-files", python.open_files),
            ("--python-file-size-bytes", python.file_size_bytes),
        ] {
            push(flag, number(value));
        }
        push("--interpreter", python.interpreter.as_os_str().to_owned());
    }
    push("--agent-uid", number(agent_uid.into()));
    vector
}

/// The inode bound of the namespace's two tmpfs mounts, fixed beside their
/// declared size (contract sections 4 and 8.1).
pub(crate) const TMPFS_INODES: u64 = 65536;

/// **The data of a request's tmpfs mount**, `/tmp` or `/dev/shm` (contract
/// section 8.1, step 2.5): its declared size, the fixed inode bound and mode
/// `1777`.
pub(crate) fn tmpfs_data(size_bytes: u64) -> String {
    format!("size={size_bytes},nr_inodes={TMPFS_INODES},mode=1777")
}

/// The kernel's quota block, 512 bytes (`linux/dqblk_xfs.h`, a "basic
/// block").
pub(crate) const QUOTA_BLOCK: u64 = 512;

/// **The folder's hard limits in the kernel's units** (Spec section 9): the
/// declaration's `folder-bytes` rounded down to a multiple of the drive's
/// [`granule`], so the limit set is never above the one declared and the
/// drive keeps it as set, then counted in 512-byte blocks; and
/// `folder-files` as it stands. The read-back compares these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limits {
    pub(crate) blocks: u64,
    pub(crate) files: u64,
}

pub(crate) fn limits(bounds: &ResolvedShellConBounds, granule: u64) -> Limits {
    Limits {
        blocks: bounds.folder_bytes / granule * (granule / QUOTA_BLOCK),
        files: bounds.folder_files,
    }
}

/// **The unit a drive keeps a byte limit in** (Spec section 9): a drive
/// rounds the limit set up to its own unit, XFS to its filesystem block and
/// ext4's quota file to 1024 bytes, so a limit that is not a multiple of
/// that unit reads back larger than it was set. The granule is the drive's
/// block size as `fstatfs` reads it on the folder, and at least 1024 bytes;
/// a block size that is not a power of two of at least 512 bytes is out of
/// shape.
pub(crate) fn granule(block_size: u64) -> Result<u64, String> {
    if block_size < QUOTA_BLOCK || !block_size.is_power_of_two() {
        return Err(format!(
            "the folder's drive answers a block size of {block_size} bytes, not a power of two \
             of at least {QUOTA_BLOCK}"
        ));
    }
    Ok(block_size.max(1024))
}

/// **The ten words of a shell-con that does not stand** (`weaver-shell-con-Spec`
/// section 4), each refusing the load `BoundaryUnverified` naming the word,
/// with what `admin.log` names for it.
pub(crate) const WORDS: [(&str, &str); 10] = [
    ("vector", "shell-con's vector"),
    ("landlock_abi", "the Landlock check"),
    ("capabilities", "the capability check"),
    ("secure_bits", "the secure-bits check"),
    ("cgroup", "the cgroup check"),
    ("oom_score", "the shortage standing"),
    ("closure", "the interpreter's install"),
    ("folder", "shell-con's namespace"),
    ("domain", "shell-con's domain"),
    ("bind", "shell-con's socket"),
];

/// The readiness bound (contract section 8.4): 30 seconds for the line.
pub(crate) const READINESS: std::time::Duration = std::time::Duration::from_secs(30);

/// **What the readiness wait met** (contract section 8.4; Spec section 6,
/// item 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Readiness {
    /// `ready`: shell-con stands.
    Ready,
    /// One of the ten words: the check that failed, and what `admin.log`
    /// names for it.
    Word(&'static str, &'static str),
    /// A line that is neither `ready` nor a word.
    OutOfShape,
    /// shell-con's standard output closed before a line, its exit status
    /// where one was read.
    Exited(Option<i32>),
    /// The bound ran out with no line.
    Bound,
}

/// **The judgment of one line shell-con wrote** before its newline: `ready`,
/// a word, or out of shape. A line is compared whole, so `ready ` or
/// `readyx` is out of shape.
pub(crate) fn judge_line(line: &[u8]) -> Readiness {
    if line == b"ready" {
        return Readiness::Ready;
    }
    WORDS
        .iter()
        .find(|(word, _)| line == word.as_bytes())
        .map_or(Readiness::OutOfShape, |(word, names)| {
            Readiness::Word(word, names)
        })
}

/// What `admin.log` says of a shell-con that did not stand.
pub(crate) fn said(readiness: &Readiness) -> String {
    match readiness {
        Readiness::Ready => "shell-con stands".to_string(),
        Readiness::Word(word, names) => format!("shell-con refused {word}: {names}"),
        Readiness::OutOfShape => "shell-con wrote a line out of shape".to_string(),
        Readiness::Exited(Some(status)) => {
            format!("shell-con exited before its line, status {status}")
        }
        Readiness::Exited(None) => "shell-con exited before its line".to_string(),
        Readiness::Bound => format!(
            "shell-con wrote no line within {} seconds",
            READINESS.as_secs()
        ),
    }
}

#[cfg(test)]
mod tests;
