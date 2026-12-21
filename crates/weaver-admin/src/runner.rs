//! **The runner's deployment** (`weaver-admin-Spec` sections 4, 6, 6.1 and
//! 9, `weaver-gate-runner-contract` sections 1, 6, 8 and 9): where
//! `tool-set` elects `run_python` or `write_file`, the inventory judges the
//! root's `runner-binary` and `runner-interpreter`, the interpreter tree's
//! manifest, the account `weaver-<agent>-runner` and the folder `runner/` in
//! the territory, and builds the runner's grant; the start step lays the run
//! directory's `runner/`, the socket's folder, and the run end removes it.
//! The runner's cgroup is `containment`'s layout.

use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use weaver_types::{FieldName, LifecycleRefusal, RunnerGrant, ToolName};

/// The run directory's entry that holds the runner's socket (contract
/// section 1). It is neither the runner's cgroup nor its folder in the
/// territory, which share the name.
pub const SOCKET_FOLDER: &str = "runner";

/// The socket the runner binds in [`SOCKET_FOLDER`] (contract section 1).
pub const SOCKET: &str = "runner.sock";

/// The runner's folder in the territory (contract section 6).
pub const FOLDER: &str = "runner";

/// The socket folder's mode: setgid, so the socket takes the agent's
/// group, and an entry made by root and the runner's uid alone (Spec
/// section 6).
pub const SOCKET_FOLDER_MODE: u32 = 0o2750;

/// The folder's mode in the territory (contract section 6).
const FOLDER_MODE: u32 = 0o700;

/// The runner binary's file name beneath `<prefix>/bin` (Spec section 9).
const BINARY_NAME: &str = "weaver-runner";

/// The pinned interpreter beneath the prefix (Spec section 9).
const INTERPRETER_BENEATH: &str = "lib/weaver-runner-python/bin/python3.10";

/// The interpreter tree's manifest beneath the prefix (Spec section 9).
const MANIFEST_BENEATH: &str = "lib/weaver-runner-python.manifest";

/// The runner's account, `weaver-<agent>-runner` (contract section 1).
pub fn account_name(identity: &str) -> String {
    format!("{identity}-runner")
}

/// The runner's account as judged: its uid and its own primary group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Account {
    pub uid: u32,
    pub gid: u32,
}

/// **The runner as the inventory judged it**: the two keys by their
/// canonical paths, the manifest's digest, the account, and the folder held
/// on the descriptor it was judged on, with its project id.
#[derive(Debug, Clone)]
pub struct Judged {
    #[expect(
        dead_code,
        reason = "the start step execs it when it stands the runner, R3.6b"
    )]
    pub binary: PathBuf,
    pub interpreter: PathBuf,
    pub tree_sha256: String,
    pub account: Account,
    #[expect(dead_code, reason = "the start step attaches it at /run/work, R3.6b")]
    pub folder: Arc<OwnedFd>,
    #[expect(dead_code, reason = "the start step sets its quota by quotactl, R3.6b")]
    pub project: u32,
}

/// **The runner tools `tool-set` elects, in its order** (`weaver-types-Spec`
/// section 2): empty where it elects neither, so the runner is not stood.
pub fn elected(tool_set: &[ToolName]) -> Vec<ToolName> {
    tool_set
        .iter()
        .filter(|tool| weaver_types::RUNNER_TOOLS.contains(&tool.0.as_str()))
        .cloned()
        .collect()
}

/// **The two keys, judged** (Spec section 9): each required, absolute, a
/// regular file at its own name, root's alone and its ancestors closed, then
/// of the one shape `<prefix>/bin/weaver-runner` and
/// `<prefix>/lib/weaver-runner-python/bin/python3.10`, compared as canonical
/// paths. A missing key refuses `ConfigInvalid` with no field, as every root
/// value that fails to read does; a file out of shape `BoundaryUnverified`;
/// keys out of that shape `ConfigInvalid` naming `runner-interpreter`.
/// Answers the canonical binary and interpreter.
pub fn judge_keys(
    binary: Option<&Path>,
    interpreter: Option<&Path>,
    owner: u32,
) -> Result<(PathBuf, PathBuf), LifecycleRefusal> {
    let (Some(binary), Some(interpreter)) = (binary, interpreter) else {
        diag!(
            "weaver-admin: the declaration elects a runner tool, and the service configuration \
             lacks runner-binary or runner-interpreter"
        );
        return Err(LifecycleRefusal::ConfigInvalid { field: None });
    };
    let closed = |key: &str, path: &Path| -> Result<PathBuf, LifecycleRefusal> {
        crate::shell::closed_file(path, owner).map_err(|why| {
            diag!("weaver-admin: {key}: {why}");
            LifecycleRefusal::BoundaryUnverified
        })?;
        crate::judge_ancestors(path, &[owner, 0])
    };
    let binary = closed("runner-binary", binary)?;
    let interpreter = closed("runner-interpreter", interpreter)?;
    match prefix_of(&binary) {
        Some(prefix) if interpreter == prefix.join(INTERPRETER_BENEATH) => {
            Ok((binary, interpreter))
        }
        _ => {
            diag!(
                "weaver-admin: runner-interpreter {} is not <prefix>/{INTERPRETER_BENEATH} for \
                 runner-binary {} at <prefix>/bin/{BINARY_NAME}",
                interpreter.display(),
                binary.display()
            );
            Err(LifecycleRefusal::ConfigInvalid {
                field: Some(FieldName("runner-interpreter".into())),
            })
        }
    }
}

/// The prefix of a canonical `<prefix>/bin/weaver-runner`, or `None` where
/// the binary is not of that shape.
fn prefix_of(binary: &Path) -> Option<&Path> {
    if binary.file_name()? != BINARY_NAME {
        return None;
    }
    let bin = binary.parent()?;
    if bin.file_name()? != "bin" {
        return None;
    }
    bin.parent()
}

/// **The interpreter tree's manifest's digest** (Spec section 9):
/// `<prefix>/lib/weaver-runner-python.manifest`, judged as the keys are, its
/// sha256 in lowercase hex, the grant's `tree_sha256`. A manifest that
/// cannot be judged or read refuses `BoundaryUnverified`, naming the
/// interpreter.
pub fn manifest_digest(binary: &Path, owner: u32) -> Result<String, LifecycleRefusal> {
    use sha2::Digest;
    let refuse = |why: String| {
        diag!("weaver-admin: runner-interpreter: its tree's manifest {why}");
        LifecycleRefusal::BoundaryUnverified
    };
    let prefix = prefix_of(binary).ok_or_else(|| refuse("has no prefix".to_string()))?;
    let manifest = prefix.join(MANIFEST_BENEATH);
    crate::shell::closed_file(&manifest, owner).map_err(refuse)?;
    crate::judge_ancestors(&manifest, &[owner, 0]).map_err(|_| {
        refuse(format!(
            "{} has an open directory above",
            manifest.display()
        ))
    })?;
    let bytes = read_no_follow(&manifest)
        .map_err(|error| refuse(format!("{} does not read: {error}", manifest.display())))?;
    let digest = sha2::Sha256::digest(&bytes);
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// A file's bytes, opened without following a link at its own name.
fn read_no_follow(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let mut bytes = Vec::new();
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(nix::libc::O_NOFOLLOW)
        .open(path)?
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// An account as the account database answers it: the uid, the primary
/// gid and the login shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub uid: u32,
    pub gid: u32,
    pub shell: PathBuf,
}

/// **The account's shape** (Spec section 9): present, not root's, with no
/// login shell (`nologin` or `false`), and a primary group of its own, the
/// group of its own name, not gid 0. `found` and `group` are the account
/// database's answers for `name`.
pub fn judge_account(
    name: &str,
    found: Option<Found>,
    group: Option<u32>,
) -> Result<Account, String> {
    let Some(found) = found else {
        return Err(format!(
            "no {name} account for the runner to run as. Run deploy/create-agent.sh"
        ));
    };
    if found.uid == 0 {
        return Err(format!("{name} is uid 0"));
    }
    if !matches!(
        found.shell.file_name().and_then(|n| n.to_str()),
        Some("nologin" | "false")
    ) {
        return Err(format!(
            "{name} has the login shell {}",
            found.shell.display()
        ));
    }
    if group != Some(found.gid) || found.gid == 0 {
        return Err(format!(
            "{name}'s primary group (gid {}) is not the group {name} ({group:?}), or is gid 0",
            found.gid
        ));
    }
    Ok(Account {
        uid: found.uid,
        gid: found.gid,
    })
}

/// The account database's answers for `name`, for [`judge_account`].
pub fn look_up(name: &str) -> (Option<Found>, Option<u32>) {
    let found = nix::unistd::User::from_name(name)
        .ok()
        .flatten()
        .map(|user| Found {
            uid: user.uid.as_raw(),
            gid: user.gid.as_raw(),
            shell: user.shell,
        });
    let group = nix::unistd::Group::from_name(name)
        .ok()
        .flatten()
        .map(|group| group.gid.as_raw());
    (found, group)
}

/// **The folder's drive, as the kernel answers it**: the project id the
/// folder carries, and whether the drive offers a project quota. The
/// production reading is [`Kernel`]; the tests stand one in, since no drive
/// they write offers one.
pub trait ProjectQuota {
    fn project_id(&self, folder: BorrowedFd<'_>) -> std::io::Result<u32>;
    fn offered(&self, folder: BorrowedFd<'_>) -> std::io::Result<()>;
}

/// The kernel's answers: `FS_IOC_FSGETXATTR` for the project id, and
/// `quotactl_fd`'s `Q_GETINFO` for the project quota (Spec section 1's
/// register).
pub struct Kernel;

/// `struct fsxattr` (`linux/fs.h`).
#[repr(C)]
#[derive(Default)]
struct Fsxattr {
    xflags: u32,
    extsize: u32,
    nextents: u32,
    projid: u32,
    cowextsize: u32,
    pad: [u8; 8],
}

/// `struct if_dqinfo` (`linux/quota.h`).
#[repr(C)]
#[derive(Default)]
struct DqInfo {
    bgrace: u64,
    igrace: u64,
    flags: u32,
    valid: u32,
}

/// `_IOR('X', 31, struct fsxattr)`.
const FS_IOC_FSGETXATTR: nix::libc::c_ulong = 0x801C_581F;
/// `Q_GETINFO` and `PRJQUOTA`, joined as `QCMD` joins them.
const Q_GETINFO: u32 = 0x80_0005;
const PRJQUOTA: u32 = 2;

pub(crate) const fn qcmd(command: u32, kind: u32) -> u32 {
    (command << 8) | (kind & 0xff)
}

impl ProjectQuota for Kernel {
    fn project_id(&self, folder: BorrowedFd<'_>) -> std::io::Result<u32> {
        let mut attributes = Fsxattr::default();
        // SAFETY: the ioctl writes one `struct fsxattr` into a buffer of that
        // layout, on a descriptor this frame borrows.
        let answered = unsafe {
            nix::libc::ioctl(
                folder.as_raw_fd(),
                FS_IOC_FSGETXATTR,
                &mut attributes as *mut Fsxattr,
            )
        };
        if answered < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(attributes.projid)
    }

    fn offered(&self, folder: BorrowedFd<'_>) -> std::io::Result<()> {
        let mut info = DqInfo::default();
        // SAFETY: `quotactl_fd` by number, writing one `struct if_dqinfo`
        // into a buffer of that layout, on a descriptor this frame borrows.
        let answered = unsafe {
            nix::libc::syscall(
                nix::libc::SYS_quotactl_fd,
                folder.as_raw_fd(),
                qcmd(Q_GETINFO, PRJQUOTA),
                0,
                &mut info as *mut DqInfo,
            )
        };
        if answered < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }
}

/// **The folder, judged on its descriptor** (Spec section 9, contract
/// section 6): `runner/` opened beneath the territory's descriptor with no
/// link followed, a directory owned by the runner's account, mode `0700`,
/// carrying no access-control entry, with a project id other than 0 on a
/// drive that offers a project quota. Answers the descriptor and the
/// project id, or why the folder is out of shape.
pub fn judge_folder(
    territory: BorrowedFd<'_>,
    account: Account,
    quota: &impl ProjectQuota,
) -> Result<(OwnedFd, u32), String> {
    use nix::fcntl::{OFlag, openat};
    use nix::sys::stat::Mode;
    let folder = openat(
        territory,
        FOLDER,
        OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
    .map_err(|errno| format!("does not open as a directory: {errno}"))?;
    let stat =
        nix::sys::stat::fstat(folder.as_fd()).map_err(|errno| format!("does not stat: {errno}"))?;
    if stat.st_mode & nix::libc::S_IFMT != nix::libc::S_IFDIR {
        return Err("is not a directory".to_string());
    }
    if stat.st_uid != account.uid || stat.st_mode & 0o7777 != FOLDER_MODE {
        return Err(format!(
            "is owned by uid {} at mode {:o}, not the runner's (uid {}) at {FOLDER_MODE:o}",
            stat.st_uid,
            stat.st_mode & 0o7777,
            account.uid
        ));
    }
    match crate::carries_access_entries_fd(folder.as_fd()) {
        Ok(false) => {}
        Ok(true) => return Err("carries an access-control entry".to_string()),
        Err(errno) => return Err(format!("its access-control entries do not read: {errno}")),
    }
    let project = quota
        .project_id(folder.as_fd())
        .map_err(|error| format!("its project id does not read: {error}"))?;
    if project == 0 {
        return Err("carries project id 0, so no quota of its own bounds it".to_string());
    }
    quota
        .offered(folder.as_fd())
        .map_err(|error| format!("is on a drive that offers no project quota: {error}"))?;
    Ok((folder, project))
}

/// **The grant** (`weaver-types-Spec` section 2): the tools `tool-set`
/// elects, the socket in the run directory's `runner/`, the account's uid,
/// the canonical interpreter, the manifest's digest and the declaration's
/// capture bound.
pub fn grant(
    tools: Vec<ToolName>,
    run_directory: &Path,
    judged: &Judged,
    capture_bytes: u64,
) -> RunnerGrant {
    RunnerGrant {
        tools,
        socket: run_directory.join(SOCKET_FOLDER).join(SOCKET),
        uid: judged.account.uid,
        interpreter: judged.interpreter.clone(),
        tree_sha256: judged.tree_sha256.clone(),
        capture_bytes,
    }
}

/// **The run directory's `runner/`, laid empty** (Spec section 6, step 1):
/// a stale one a crash left removed first, then made afresh, owned by the
/// runner's account and grouped to the agent's own group, mode `2750` set
/// on its descriptor past the umask.
pub fn lay_socket_folder(run_directory: &Path, owner: u32, group: u32) -> Result<(), String> {
    use nix::fcntl::{OFlag, open};
    use nix::sys::stat::{Mode, fchmod};
    let folder = run_directory.join(SOCKET_FOLDER);
    remove_socket_folder(run_directory)
        .map_err(|e| format!("a stale {} does not remove: {e}", folder.display()))?;
    nix::unistd::mkdir(&folder, Mode::from_bits_truncate(0o700))
        .map_err(|e| format!("{} cannot be made: {e}", folder.display()))?;
    let opened = open(
        &folder,
        OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
    .map_err(|e| format!("{} does not open: {e}", folder.display()))?;
    nix::unistd::fchown(
        opened.as_fd(),
        Some(nix::unistd::Uid::from_raw(owner)),
        Some(nix::unistd::Gid::from_raw(group)),
    )
    .map_err(|e| format!("{} cannot be given to the runner: {e}", folder.display()))?;
    fchmod(opened.as_fd(), Mode::from_bits_truncate(SOCKET_FOLDER_MODE))
        .map_err(|e| format!("{} cannot be set to 2750: {e}", folder.display()))?;
    Ok(())
}

/// **The run end's removal of the run directory's `runner/`** where it
/// stands (Spec section 6), an absent one read as removed.
pub fn remove_socket_folder(run_directory: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(run_directory.join(SOCKET_FOLDER)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Whether the folder at `path` stands as [`lay_socket_folder`] lays it, for
/// the tests.
#[cfg(test)]
pub(crate) fn socket_folder_shape(run_directory: &Path) -> std::io::Result<(u32, u32, u32)> {
    use std::os::unix::fs::MetadataExt;
    let metadata = std::fs::symlink_metadata(run_directory.join(SOCKET_FOLDER))?;
    Ok((metadata.uid(), metadata.gid(), metadata.mode() & 0o7777))
}

#[cfg(test)]
mod tests;
