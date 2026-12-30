//! **shell-con's deployment** (`weaver-admin-Spec` sections 4, 6, 6.1 and
//! 9, `weaver-gate-shell-con-contract` sections 1, 6, 8 and 9): where
//! `tool-set` elects `run_python` or `write_file`, the inventory judges the
//! root's `shell-con-binary`, the account `weaver-<agent>-shellcon` and the
//! store `shell-con/` in the territory, and builds shell-con's grant; where it
//! elects `run_python`, also the root's `python-interpreter` and the
//! interpreter tree's manifest. The start step lays the run directory's
//! `shell-con/`, the socket's folder, and the run end removes it. shell-con's
//! cgroup is `containment`'s layout.

use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use weaver_types::{
    BashGrant, FieldName, LifecycleRefusal, PythonGrant, ResolvedProgramBounds, ShellConGrant,
    ToolName,
};

/// The run directory's entry that holds shell-con's socket (contract
/// section 1). It is neither shell-con's cgroup nor its folder in the
/// territory, which share the name.
pub const SOCKET_FOLDER: &str = "shell-con";

/// The socket shell-con binds in [`SOCKET_FOLDER`] (contract section 1).
pub const SOCKET: &str = "shell-con.sock";

/// shell-con's store in the territory (contract section 6): the folder is
/// saved there, and the folder itself lives in memory.
pub const FOLDER: &str = "shell-con";

/// The socket folder's mode: setgid, so the socket takes the agent's
/// group, and an entry made by root and shell-con's uid alone (Spec
/// section 6).
pub const SOCKET_FOLDER_MODE: u32 = 0o2750;

/// The store's mode in the territory (contract section 6).
const FOLDER_MODE: u32 = 0o700;

/// The folder's name in a territory laid when shell-con had its earlier name.
const EARLIER_FOLDER: &str = "runner";

/// The shell-con binary's file name beneath `<prefix>/bin` (Spec section 9).
const BINARY_NAME: &str = "weaver-shell-con";

/// The pinned interpreter beneath the prefix (Spec section 9).
const INTERPRETER_BENEATH: &str = "lib/weaver-shell-con-python/bin/python3.10";

/// The interpreter tree's manifest beneath the prefix (Spec section 9).
const MANIFEST_BENEATH: &str = "lib/weaver-shell-con-python.manifest";

/// shell-con's account, `weaver-<agent>-shellcon` (contract section 1).
pub fn account_name(identity: &str) -> String {
    format!("{identity}-shellcon")
}

/// shell-con's account as judged: its uid and its own primary group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Account {
    pub uid: u32,
    pub gid: u32,
}

/// **What `run_python` adds to the judged shell-con**: the interpreter by its
/// canonical path and the tree manifest's digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgedPython {
    pub interpreter: PathBuf,
    pub tree_sha256: String,
}

/// **shell-con as the inventory judged it**: the binary by its canonical
/// path, the tool's tree where `run_python` is elected, the account, and the
/// store held on the descriptor it was judged on.
#[derive(Debug, Clone)]
pub struct Judged {
    pub binary: PathBuf,
    pub python: Option<JudgedPython>,
    pub account: Account,
    pub store: Arc<OwnedFd>,
}

/// **The shell-con tools `tool-set` elects, in its order** (`weaver-types-Spec`
/// section 2): empty where it elects neither, so shell-con is not stood.
pub fn elected(tool_set: &[ToolName]) -> Vec<ToolName> {
    tool_set
        .iter()
        .filter(|tool| weaver_types::SHELL_CON_TOOLS.contains(&tool.0.as_str()))
        .cloned()
        .collect()
}

/// **The keys, judged** (Spec section 9): `shell-con-binary` always, and
/// `python-interpreter` where `run_python` is elected and not otherwise. Each
/// that is judged is required, absolute, a regular file at its own name, root's
/// alone and its ancestors closed, and the two together are of the one shape
/// `<prefix>/bin/weaver-shell-con` and
/// `<prefix>/lib/weaver-shell-con-python/bin/python3.10`, compared as canonical
/// paths. A missing key refuses `ConfigInvalid` with no field, as every root
/// value that fails to read does; a file out of shape `BoundaryUnverified`;
/// keys out of that shape `ConfigInvalid` naming `python-interpreter`.
/// Answers the canonical binary, and the interpreter where it was judged.
pub fn judge_keys(
    binary: Option<&Path>,
    interpreter: Option<&Path>,
    run_python: bool,
    owner: u32,
) -> Result<(PathBuf, Option<PathBuf>), LifecycleRefusal> {
    let lacks = |key: &str| {
        diag!(
            "weaver-admin: the declaration elects a shell-con tool, and the service configuration \
             lacks {key}"
        );
        LifecycleRefusal::ConfigInvalid { field: None }
    };
    let binary = binary.ok_or_else(|| lacks("shell-con-binary"))?;
    let interpreter = match run_python {
        true => Some(interpreter.ok_or_else(|| lacks("python-interpreter"))?),
        false => None,
    };
    let closed = |key: &str, path: &Path| -> Result<PathBuf, LifecycleRefusal> {
        crate::shell::closed_file(path, owner).map_err(|why| {
            diag!("weaver-admin: {key}: {why}");
            LifecycleRefusal::BoundaryUnverified
        })?;
        crate::judge_ancestors(path, &[owner, 0])
    };
    let binary = closed("shell-con-binary", binary)?;
    let Some(interpreter) = interpreter else {
        return Ok((binary, None));
    };
    let interpreter = closed("python-interpreter", interpreter)?;
    match prefix_of(&binary) {
        Some(prefix) if interpreter == prefix.join(INTERPRETER_BENEATH) => {
            Ok((binary, Some(interpreter)))
        }
        _ => {
            diag!(
                "weaver-admin: python-interpreter {} is not <prefix>/{INTERPRETER_BENEATH} for \
                 shell-con-binary {} at <prefix>/bin/{BINARY_NAME}",
                interpreter.display(),
                binary.display()
            );
            Err(LifecycleRefusal::ConfigInvalid {
                field: Some(FieldName("python-interpreter".into())),
            })
        }
    }
}

/// The prefix of a canonical `<prefix>/bin/weaver-shell-con`, or `None` where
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
/// `<prefix>/lib/weaver-shell-con-python.manifest`, judged as the keys are, its
/// sha256 in lowercase hex, the grant's `python.tree_sha256`. A manifest that
/// cannot be judged or read refuses `BoundaryUnverified`, naming the
/// interpreter.
pub fn manifest_digest(binary: &Path, owner: u32) -> Result<String, LifecycleRefusal> {
    use sha2::Digest;
    let refuse = |why: String| {
        diag!("weaver-admin: python-interpreter: its tree's manifest {why}");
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

/// The shells that admit no login, named by their whole path (Spec section
/// 9): a file name alone would admit `/nonexistent/nologin`.
pub const NO_LOGIN_SHELLS: [&str; 4] = [
    "/usr/sbin/nologin",
    "/sbin/nologin",
    "/usr/bin/false",
    "/bin/false",
];

/// **The account's shape** (Spec section 9): present, not root's, with no
/// login shell (one of [`NO_LOGIN_SHELLS`]), a primary group of its own, the
/// group of its own name, not gid 0, and **ids of its own**: its uid none of
/// `others`' uids and its gid none of their gids, `others` being the
/// agent's and the member's accounts. An equal uid would pass the gate's
/// `SO_PEERCRED` check as shell-con or reach the member's room; an equal
/// gid would let shell-con write what the agent's group holds,
/// `shell-con/cgroup.kill` among it. `found` and `group` are the account
/// database's answers for `name`.
pub fn judge_account(
    name: &str,
    found: Option<Found>,
    group: Option<u32>,
    others: &[(&str, Account)],
) -> Result<Account, String> {
    let Some(found) = found else {
        return Err(format!(
            "no {name} account for shell-con to run as: an agent that elects shell-con is made with deploy/create-agent.sh --shell-con"
        ));
    };
    if found.uid == 0 {
        return Err(format!("{name} is uid 0"));
    }
    if !NO_LOGIN_SHELLS
        .iter()
        .any(|shell| found.shell == Path::new(shell))
    {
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
    for (whose, other) in others {
        if found.uid == other.uid || found.gid == other.gid {
            return Err(format!(
                "{name} (uid {}, gid {}) shares an id with {whose} (uid {}, gid {})",
                found.uid, found.gid, other.uid, other.gid
            ));
        }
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

/// **A territory that holds the folder of the earlier layout refuses** (Spec
/// section 9): no old layout is carried forward, so the text names the folder
/// and says that the agent is made anew. Judged only where a tool of
/// shell-con's is elected, since an agent without one needs nothing of it.
pub fn judge_layout(territory: BorrowedFd<'_>) -> Result<(), String> {
    match nix::sys::stat::fstatat(
        territory,
        EARLIER_FOLDER,
        nix::fcntl::AtFlags::AT_SYMLINK_NOFOLLOW,
    ) {
        Ok(stat) if stat.st_mode & nix::libc::S_IFMT == nix::libc::S_IFDIR => Err(format!(
            "{EARLIER_FOLDER}/ is a folder of an earlier layout, so the agent is made anew with \
             create-agent.sh --shell-con"
        )),
        Ok(_) | Err(nix::errno::Errno::ENOENT) => Ok(()),
        Err(errno) => Err(format!("{EARLIER_FOLDER}/ does not stat: {errno}")),
    }
}

/// What the store holds, and nothing else (contract section 6).
const STORE_ENTRIES: [&str; 2] = ["files", "lists"];

/// **The store, judged on its descriptor** (Spec section 9, contract
/// section 6): `shell-con/` opened beneath the territory's descriptor with no
/// link followed, a directory owned by shell-con's account, mode `0700`,
/// carrying no access-control entry, and holding nothing beside `files/` and
/// `lists/`. Anything else in it was left by an earlier build, whose folder
/// stood there, and no old layout is carried on. Nothing is removed. Answers
/// the descriptor, or why the store is out of shape.
pub fn judge_store(territory: BorrowedFd<'_>, account: Account) -> Result<OwnedFd, String> {
    use nix::fcntl::{OFlag, openat};
    use nix::sys::stat::Mode;
    let store = openat(
        territory,
        FOLDER,
        OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
    .map_err(|errno| format!("does not open as a directory: {errno}"))?;
    let stat =
        nix::sys::stat::fstat(store.as_fd()).map_err(|errno| format!("does not stat: {errno}"))?;
    if stat.st_mode & nix::libc::S_IFMT != nix::libc::S_IFDIR {
        return Err("is not a directory".to_string());
    }
    if stat.st_uid != account.uid || stat.st_mode & 0o7777 != FOLDER_MODE {
        return Err(format!(
            "is owned by uid {} at mode {:o}, not shell-con's (uid {}) at {FOLDER_MODE:o}",
            stat.st_uid,
            stat.st_mode & 0o7777,
            account.uid
        ));
    }
    match crate::carries_access_entries_fd(store.as_fd()) {
        Ok(false) => {}
        Ok(true) => return Err("carries an access-control entry".to_string()),
        Err(errno) => return Err(format!("its access-control entries do not read: {errno}")),
    }
    let entries = crate::save_points::list_directory(store.as_fd())
        .map_err(|errno| format!("does not list: {errno}"))?;
    if let Some(other) = entries
        .iter()
        .filter(|name| !STORE_ENTRIES.contains(&name.as_str()))
        .min()
    {
        return Err(format!(
            "holds {}, beside files/ and lists/: an earlier build made it, and no old layout is \
             carried on, so the agent is made anew with create-agent.sh --shell-con",
            other.escape_debug()
        ));
    }
    Ok(store)
}

/// **The grant** (`weaver-types-Spec` section 2): the tools `tool-set`
/// elects, the socket in the run directory's `shell-con/`, the account's uid,
/// `bash` where `tools` names it, with the limits of `[shell-con.bash]` as
/// resolved, `python` where the judged shell-con holds the tool's tree, with the limits
/// of `[shell-con.python]` as resolved, and the declaration's
/// clock maximum as resolved, which the harness reads. `answer_bytes` is
/// `tool-answer-bytes` as resolved, which the gate reads too and the shell's
/// grant carries.
pub fn grant(
    tools: Vec<ToolName>,
    run_directory: &Path,
    judged: &Judged,
    bounds: &weaver_types::ResolvedShellConBounds,
    bash_limits: &ResolvedProgramBounds,
    limits: &ResolvedProgramBounds,
    answer_bytes: u64,
) -> ShellConGrant {
    let bash = tools
        .iter()
        .any(|tool| tool.0 == weaver_types::BASH_TOOL)
        .then_some(BashGrant {
            address_space_bytes: bash_limits.address_space_bytes,
            processes: bash_limits.processes,
            open_files: bash_limits.open_files,
            file_size_bytes: bash_limits.file_size_bytes,
        });
    let python = judged.python.as_ref().map(|python| PythonGrant {
        interpreter: python.interpreter.clone(),
        tree_sha256: python.tree_sha256.clone(),
        address_space_bytes: limits.address_space_bytes,
        processes: limits.processes,
        open_files: limits.open_files,
        file_size_bytes: limits.file_size_bytes,
    });
    ShellConGrant {
        tools,
        socket: run_directory.join(SOCKET_FOLDER).join(SOCKET),
        uid: judged.account.uid,
        bash,
        python,
        clock_max_seconds: bounds.clock_max_seconds,
        answer_bytes,
    }
}

/// **The run directory's `shell-con/`, laid empty** (Spec section 6, step 1):
/// a stale one a crash left removed first, then made afresh, owned by the
/// shell-con's account and grouped to the agent's own group, mode `2750` set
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
    .map_err(|e| format!("{} cannot be given to shell-con: {e}", folder.display()))?;
    fchmod(opened.as_fd(), Mode::from_bits_truncate(SOCKET_FOLDER_MODE))
        .map_err(|e| format!("{} cannot be set to 2750: {e}", folder.display()))?;
    Ok(())
}

/// The name, in the socket folder, of the lists shell-con is to keep.
pub const KEEP: &str = "keep";

/// **The lists to keep, written for one load** (contract section 8.1): `keep`
/// in the socket folder, a regular file of this process's, `0640` in
/// shell-con's group, one list's digest to a line. It is made anew and never
/// written over, since the folder is shell-con's account's.
pub fn write_keep(
    run_directory: &Path,
    lists: &std::collections::BTreeSet<&str>,
    group: u32,
) -> Result<(), String> {
    use nix::sys::stat::{Mode, fchmod};
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let path = run_directory.join(SOCKET_FOLDER).join(KEEP);
    match std::fs::remove_file(&path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!(
                "a standing {} does not remove: {e}",
                path.display()
            ));
        }
        _ => {}
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(nix::libc::O_NOFOLLOW)
        .open(&path)
        .map_err(|e| format!("{} cannot be made: {e}", path.display()))?;
    let text: String = lists.iter().map(|list| format!("{list}\n")).collect();
    file.write_all(text.as_bytes())
        .map_err(|e| format!("{} cannot be written: {e}", path.display()))?;
    // The owner is said too, as the folder's setgid bit would give the group.
    nix::unistd::fchown(
        file.as_fd(),
        Some(nix::unistd::geteuid()),
        Some(nix::unistd::Gid::from_raw(group)),
    )
    .map_err(|e| {
        format!(
            "{} cannot be given to shell-con's group: {e}",
            path.display()
        )
    })?;
    fchmod(file.as_fd(), Mode::from_bits_truncate(0o640))
        .map_err(|e| format!("{} cannot be set to 0640: {e}", path.display()))
}

/// The name, in the socket folder, of what shell-con tells of its store.
pub const FACTS: &str = "files";
/// The most bytes of it that are read.
const FACTS_BOUND: u64 = 1024;

/// **What shell-con tells of its store**, as `show` carries it (contract
/// section 6). The file is shell-con's account's, so it is read as a
/// stranger's: no link followed, no wait on a FIFO, a regular file, the
/// account's, at most 1 KiB, exactly the five members in their kinds.
/// Answers the object rendered anew, so no byte of the file passes through.
pub fn read_facts(run_directory: &Path, owner: u32) -> Result<String, String> {
    use std::io::Read;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let path = run_directory.join(SOCKET_FOLDER).join(FACTS);
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(nix::libc::O_NOFOLLOW | nix::libc::O_NONBLOCK)
        .open(&path)
        .map_err(|e| format!("does not open: {e}"))?;
    let metadata = file.metadata().map_err(|e| format!("does not stat: {e}"))?;
    if !metadata.is_file() || metadata.uid() != owner {
        return Err("is not a regular file of shell-con's account".into());
    }
    let mut bytes = Vec::new();
    file.take(FACTS_BOUND + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("does not read: {e}"))?;
    if bytes.len() as u64 > FACTS_BOUND {
        return Err(format!("is over {FACTS_BOUND} bytes"));
    }
    let shape = || "is not the five members in their kinds".to_string();
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| shape())?;
    // No value of the five holds a colon, so a member named twice is seen.
    let members = bytes.iter().filter(|byte| **byte == b':').count();
    let object = value
        .as_object()
        .filter(|object| object.len() == 5 && members == 5)
        .ok_or_else(shape)?;
    let count = |name: &str| object.get(name).and_then(|v| v.as_u64()).ok_or_else(shape);
    let list = match object.get("list") {
        Some(serde_json::Value::Null) => "null".to_string(),
        Some(serde_json::Value::String(list))
            if list.len() == 64
                && list
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) =>
        {
            format!("\"{list}\"")
        }
        _ => return Err(shape()),
    };
    Ok(format!(
        "{{\"list\":{list},\"folder\":{},\"store\":{},\"limit\":{},\"room\":{}}}",
        count("folder")?,
        count("store")?,
        count("limit")?,
        count("room")?
    ))
}

/// **The run end's removal of the run directory's `shell-con/`** where it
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

pub(crate) mod spawn;
pub(crate) mod stand;
#[cfg(test)]
pub(crate) mod tests;
