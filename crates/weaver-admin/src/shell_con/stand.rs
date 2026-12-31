//! **Standing shell-con** (`weaver-admin-Spec` section 6, shell-con's four
//! parts; `weaver-gate-shell-con-contract` section 8.1): what the start step
//! renders and judges around shell-con's exec. This file holds the parts
//! that read no kernel: the argument vector, the namespace's tmpfs data and
//! the readiness line's judgment.

use std::ffi::OsString;
use weaver_types::ShellConGrant;

/// **The argument vector** (Spec section 6, item 3; `weaver-shell-con-Spec`
/// section 2), rendered from the grant the inventory built: the clock's
/// maximum, `--answer-bytes`, `--store-bytes`, the most the store may hold,
/// `--tools`, the shell-con tools the grant names;
/// where the grant holds `python`, its four limits, each behind its own flag,
/// and `--interpreter`; and `--agent-uid`. Each number is a decimal integer.
/// `tmp-bytes`, `shm-bytes`, `folder-bytes`, `folder-files` and `memory-bytes`
/// are applied by the start step and never rendered. The first element is not the program:
/// the spawn names `shell-con-binary`.
pub(crate) fn vector(grant: &ShellConGrant, agent_uid: u32, store_bytes: u64) -> Vec<OsString> {
    let mut vector = Vec::with_capacity(20);
    let mut push = |flag: &str, value: OsString| {
        vector.push(OsString::from(flag));
        vector.push(value);
    };
    let number = |value: u64| OsString::from(value.to_string());
    push("--clock-max-seconds", number(grant.clock_max_seconds));
    push("--answer-bytes", number(grant.answer_bytes));
    push("--store-bytes", number(store_bytes));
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

/// **The data of the folder's tmpfs** (Spec section 6): `folder-bytes`,
/// `folder-files` and one inode for the folder itself, the account's alone,
/// and `noswap`, so that no page of it is written to a swap drive.
pub(crate) fn work_data(size_bytes: u64, files: u64, uid: u32, gid: u32) -> String {
    format!(
        "size={size_bytes},nr_inodes={},mode=0700,uid={uid},gid={gid},noswap",
        files + 1
    )
}

/// **The eleven words of a shell-con that does not stand** (`weaver-shell-con-Spec`
/// section 4), each refusing the load `BoundaryUnverified` naming the word,
/// with what `admin.log` names for it.
pub(crate) const WORDS: [(&str, &str); 11] = [
    ("vector", "shell-con's vector"),
    ("landlock_abi", "the Landlock check"),
    ("capabilities", "the capability check"),
    ("secure_bits", "the secure-bits check"),
    ("cgroup", "the cgroup check"),
    ("oom_score", "the shortage standing"),
    ("closure", "the interpreter's install"),
    ("folder", "shell-con's namespace"),
    ("store", "shell-con's store"),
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
    /// One of the eleven words: the check that failed, and what `admin.log`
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
