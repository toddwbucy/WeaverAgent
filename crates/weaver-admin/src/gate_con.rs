//! **Gate-con's enrollment**, per `weaver-admin-Spec` section 4 and
//! `weaver-admin-operator-contract` section 8.11, on the operator's rulings
//! of 2026-11-25 that gate-con is created at the loop's install, with its
//! config, and never at the pairing.
//!
//! Two root lines run Weaver Web's own box commands, and this crate makes no
//! key of its own:
//! - `gate-request` runs `gate-con request` as root, which makes gate-con's
//!   key, and keeps the request line it prints beside the key;
//! - `gate-adopt` runs `gate-con adopt` as gate-con's own account, never as
//!   root, over the console's answer, and lays the config it wrote with the
//!   agent's gate socket appended, atomically.
//!
//! Neither starts a unit and neither changes a group: gate-con's units are
//! deploy/connectors.sh's, and its account holds the agent's gate group from
//! the agent's creation.

use std::io::{Read as _, Write as _};
use std::os::fd::{AsFd as _, OwnedFd};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use nix::errno::Errno;
use nix::fcntl::{AtFlags, OFlag};
use nix::sys::stat::Mode;
use nix::unistd::UnlinkatFlags;
use weaver_types::{GateCause, LifecycleAnswer, LifecycleRefusal};

/// The agent's root's key naming gate-con's binary (Spec section 9).
pub(crate) const BINARY_KEY: &str = "gate-con-binary";
/// The key naming gate-con's config, the path gate-con's unit reads.
pub(crate) const CONFIG_KEY: &str = "gate-con-config";
/// The key naming gate-con's private key.
pub(crate) const KEY_KEY: &str = "gate-con-key";
/// The box's gate-con account and its own group (`create-agent.sh`).
pub(crate) const ACCOUNT: &str = "weaver-gatecon";
/// The box's weaver-admin account, each part's one reader by its own
/// access entry (the operator's ruling of 2026-11-26, 77 (e)).
pub(crate) const READER: &str = "weaver-admin";
/// The reader's entry: on gate-con's part folder, and on the config.
const READER_ON_FOLDER: u16 = 0o5;
const READER_ON_CONFIG: u16 = 0o4;
/// The most bytes the console's answer may hold: `gate-con adopt`'s own
/// bound (`weaver-admin-operator-contract` section 8.11).
pub(crate) const ANSWER_BOUND: u64 = 64 * 1024;
/// The most a command's standard output may hold, and the most of its
/// standard error kept.
pub(crate) const OUTPUT_BOUND: usize = 16 * 1024;
/// The longest a command runs before it is killed.
pub(crate) const COMMAND_BOUND: Duration = Duration::from_secs(30);
/// The most bytes the config `gate-con adopt` writes may hold.
pub(crate) const CONFIG_BOUND: u64 = 64 * 1024;
/// The kept request's name is the key's with this appended.
pub(crate) const REQUEST_SUFFIX: &str = ".request";
/// The adopt's private folder, made in the config's folder for the run.
pub(crate) const RUN_FOLDER: &str = ".gate-adopt";
/// The kept request's and the laid config's mode.
const FILE_MODE: u32 = 0o640;
/// The most of gate-con's words a refusal carries.
const REASON_BOUND: usize = 1024;

/// How every folder is opened: never through a link at its own name.
const DIRECTORY: OFlag = OFlag::O_RDONLY
    .union(OFlag::O_DIRECTORY)
    .union(OFlag::O_NOFOLLOW)
    .union(OFlag::O_CLOEXEC);

/// How a file this module writes is made: new, never through a link.
const NEW_FILE: OFlag = OFlag::O_WRONLY
    .union(OFlag::O_CREAT)
    .union(OFlag::O_EXCL)
    .union(OFlag::O_NOFOLLOW)
    .union(OFlag::O_CLOEXEC);

/// **The three keys of the agent's root**, every path absolute.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Keys {
    pub binary: PathBuf,
    pub config: PathBuf,
    pub key: PathBuf,
}

impl Keys {
    /// The kept request, beside the key.
    pub(crate) fn request(&self) -> PathBuf {
        let mut name = self.key.as_os_str().to_owned();
        name.push(REQUEST_SUFFIX);
        PathBuf::from(name)
    }
}

/// **The identity the enrollment acts with**: `owner`, the uid the files
/// are owned by (root in production, the suite's own under test), and the
/// gate-con account's uid, its own group, and the groups it holds, its own
/// first, and weaver-admin's uid, the part's one reader.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Enrollment {
    pub owner: u32,
    pub account_uid: u32,
    pub account_gid: u32,
    pub account_groups: Vec<u32>,
    /// Weaver-admin's uid, the one named entry the part admits.
    pub reader_uid: u32,
    /// How long a command runs before it is killed.
    pub bound: Duration,
}

/// **The box's gate-con account, resolved by name**, with its own group
/// and the groups it holds. An account or group that does not resolve
/// refuses `BoundaryUnverified`, a box the deploy scripts did not lay.
pub(crate) fn box_enrollment() -> Result<Enrollment, LifecycleRefusal> {
    account_enrollment(ACCOUNT, READER)
}

pub(crate) fn account_enrollment(name: &str, reader: &str) -> Result<Enrollment, LifecycleRefusal> {
    let unresolved = |what: &str| {
        diag!("weaver-admin: the account {name} {what}");
        LifecycleRefusal::BoundaryUnverified
    };
    let user = nix::unistd::User::from_name(name)
        .ok()
        .flatten()
        .ok_or_else(|| unresolved("does not resolve"))?;
    let group = nix::unistd::Group::from_name(name)
        .ok()
        .flatten()
        .ok_or_else(|| unresolved("has no group of its name"))?;
    if user.gid != group.gid {
        return Err(unresolved("is not in its own group as its primary"));
    }
    let c_name = std::ffi::CString::new(name).map_err(|_| unresolved("is not a name"))?;
    let held = nix::unistd::getgrouplist(&c_name, user.gid)
        .map_err(|_| unresolved("has groups that do not read"))?;
    let mut groups = vec![user.gid.as_raw()];
    groups.extend(
        held.into_iter()
            .map(|g| g.as_raw())
            .filter(|g| *g != user.gid.as_raw()),
    );
    let reader_uid = nix::unistd::User::from_name(reader)
        .ok()
        .flatten()
        .ok_or_else(|| {
            diag!("weaver-admin: the account {reader} does not resolve");
            LifecycleRefusal::BoundaryUnverified
        })?
        .uid
        .as_raw();
    Ok(Enrollment {
        owner: nix::unistd::geteuid().as_raw(),
        account_uid: user.uid.as_raw(),
        account_gid: group.gid.as_raw(),
        account_groups: groups,
        reader_uid,
        bound: COMMAND_BOUND,
    })
}

/// The group `gate-con request` is told to give its key: the one that it runs
/// in already, so it needs no right to change a file's owner.
const ROOTS_GROUP: &str = "root";

/// **Gives the key that `gate-con request` made to the connector's group**, by
/// a descriptor on the file itself and never through a link.
fn hand_key_to_group(folder: &OwnedFd, name: &Path, group: u32) -> Result<(), String> {
    let flags = OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK | OFlag::O_CLOEXEC;
    let handed = || -> std::io::Result<()> {
        let key = nix::fcntl::openat(folder.as_fd(), name, flags, Mode::empty())?;
        let key = std::fs::File::from(key);
        if !key.metadata()?.is_file() {
            return Err(std::io::Error::other("it is no regular file"));
        }
        std::os::unix::fs::fchown(&key, None, Some(group))?;
        key.sync_all()
    };
    handed().map_err(|e| format!("the key cannot be given to gate-con's group ({e})"))
}

fn config_invalid(name: &str) -> LifecycleRefusal {
    LifecycleRefusal::ConfigInvalid {
        field: Some(weaver_types::FieldName(name.to_string())),
    }
}

/// **The three keys read from the agent's root**, per Spec section 4: each
/// absolute and naming a file. A root holding none refuses `ConfigInvalid`
/// naming `gate-con-binary`, and one holding some names the first missing.
/// Each is spelled one way. No two of the names root removes or writes
/// coincide, the binary is none of them, and neither the config nor the key
/// is named as the adopt's run folder.
pub(crate) fn read_keys(root: &Path) -> Result<Keys, LifecycleRefusal> {
    let mut values = Vec::with_capacity(3);
    for name in [BINARY_KEY, CONFIG_KEY, KEY_KEY] {
        let at = root.join(name);
        match std::fs::symlink_metadata(&at) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                diag!("weaver-admin: the agent's root has no {name}");
                return Err(config_invalid(name));
            }
            Err(e) => {
                diag!("weaver-admin: the agent's root's {name} does not read: {e}");
                return Err(config_invalid(name));
            }
            Ok(_) => {}
        }
        let text = std::fs::read_to_string(&at).map_err(|e| {
            diag!("weaver-admin: the agent's root's {name} does not read: {e}");
            config_invalid(name)
        })?;
        let spelled = text.trim();
        let path = PathBuf::from(spelled);
        // Compared by spelling below, so a spelling that names one file two
        // ways is refused: a trailing `/`, or a `.` or `..` component.
        if !path.is_absolute()
            || path.file_name().is_none()
            || path.parent().is_none()
            || spelled.ends_with('/')
            || spelled.split('/').any(|part| part == "." || part == "..")
        {
            diag!(
                "weaver-admin: the agent's root's {name} is not an absolute path to a file, \
                 spelled without a trailing /, . or .."
            );
            return Err(config_invalid(name));
        }
        values.push(path);
    }
    let key = values.pop().expect("three keys");
    let config = values.pop().expect("three keys");
    let binary = values.pop().expect("three keys");
    let keys = Keys {
        binary,
        config,
        key,
    };
    // Every name root removes or writes, each with the key it follows from:
    // the key, the kept request and its temporary file, the config, its
    // temporary file and the adopt's run folder beside it. No two coincide,
    // and the binary is none of them.
    let config_folder = keys
        .config
        .parent()
        .expect("an absolute file names a folder");
    let named = [
        (KEY_KEY, keys.key.clone()),
        (KEY_KEY, keys.request()),
        (KEY_KEY, partial_of(&keys.request())),
        (CONFIG_KEY, keys.config.clone()),
        (CONFIG_KEY, partial_of(&keys.config)),
        (CONFIG_KEY, config_folder.join(RUN_FOLDER)),
    ];
    for (i, (_, earlier)) in named.iter().enumerate() {
        for (name, later) in &named[i + 1..] {
            if earlier == later {
                diag!(
                    "weaver-admin: {name} names {}, which another name root touches",
                    later.display()
                );
                return Err(config_invalid(name));
            }
        }
    }
    // The run folder is removed whole, so nothing root keeps stands in it.
    let run = config_folder.join(RUN_FOLDER);
    for (name, path) in named.iter().take(5) {
        if path.starts_with(&run) {
            diag!(
                "weaver-admin: {name} names {}, inside the adopt's run folder",
                path.display()
            );
            return Err(config_invalid(name));
        }
    }
    if keys.binary.starts_with(&run) || named.iter().any(|(_, path)| keys.binary == *path) {
        diag!("weaver-admin: {BINARY_KEY} names a file root removes or writes");
        return Err(config_invalid(BINARY_KEY));
    }
    for (name, path) in [(CONFIG_KEY, &keys.config), (KEY_KEY, &keys.key)] {
        if path.file_name() == Some(std::ffi::OsStr::new(RUN_FOLDER)) {
            diag!("weaver-admin: {name} is named as the adopt's run folder, {RUN_FOLDER}");
            return Err(config_invalid(name));
        }
    }
    Ok(keys)
}

/// **The binary judged as the organ binaries are**: a regular file, not a
/// link, owned by `owner` and written by no group or other, every folder
/// above it the same. The path is resolved once, the resolved file and its
/// folders are what is judged, and the resolved path is what both commands
/// run, so a link in a folder of the key's spelling cannot be turned between
/// the judgment and the exec. Otherwise `BoundaryUnverified`, and nothing
/// runs.
fn judge_binary(binary: &Path, owner: u32) -> Result<PathBuf, LifecycleRefusal> {
    let refused = |why: String| {
        diag!("weaver-admin: {BINARY_KEY}: {why}");
        LifecycleRefusal::BoundaryUnverified
    };
    let spelled = std::fs::symlink_metadata(binary)
        .map_err(|e| refused(format!("{} does not stand: {e}", binary.display())))?;
    if !spelled.file_type().is_file() {
        return Err(refused(format!(
            "{} is not a regular file",
            binary.display()
        )));
    }
    let resolved = std::fs::canonicalize(binary)
        .map_err(|e| refused(format!("{} does not resolve: {e}", binary.display())))?;
    let metadata = std::fs::symlink_metadata(&resolved)
        .map_err(|e| refused(format!("{} does not stand: {e}", resolved.display())))?;
    if !metadata.file_type().is_file() {
        return Err(refused(format!(
            "{} is not a regular file",
            resolved.display()
        )));
    }
    if metadata.uid() != owner || metadata.mode() & 0o022 != 0 {
        return Err(refused(format!(
            "{} is not root's alone, owned by uid {} at mode {:o}",
            resolved.display(),
            metadata.uid(),
            metadata.mode() & 0o7777
        )));
    }
    // Every folder above it too, as the shell binary's are, so a swap
    // between this judgment and the exec needs root.
    let walked = crate::judge_ancestors(&resolved, &[owner, 0]).map_err(|_| {
        refused(format!(
            "a folder above {} is not root's or is writable by a group or others",
            resolved.display()
        ))
    })?;
    // The walk resolves the path again: the folders it judged are those of
    // the path it answers, which must be the path that runs.
    if walked != resolved {
        return Err(refused(format!(
            "{} resolved to {} and then to {}",
            binary.display(),
            resolved.display(),
            walked.display()
        )));
    }
    Ok(resolved)
}

/// The temporary name `lay_file` writes `file` through: `.<name>.partial`
/// beside it.
fn partial_of(file: &Path) -> PathBuf {
    let mut name = std::ffi::OsString::from(".");
    name.push(file.file_name().expect("a file names itself"));
    name.push(".partial");
    file.with_file_name(name)
}

/// **A file's folder, opened and judged**, the install's (Spec section 4): a
/// directory, root's, of a group gate-con's account holds, written by no
/// group and open to no other (`mode & 0o027` is 0, gate-con's own rule for
/// the folders it reads), carrying no access entry but weaver-admin's one
/// `r-x` (77 (e)), and every folder above it root's, written by no group or
/// other, and carrying no default access list. Answers the folder's descriptor
/// and the file's name in it. A folder that does not stand or is out of that
/// shape refuses `BoundaryUnverified`, and none is made.
fn open_folder(file: &Path, who: &Enrollment) -> Result<(OwnedFd, PathBuf), LifecycleRefusal> {
    let owner = who.owner;
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        diag!("weaver-admin: {} names no file in a folder", file.display());
        return Err(LifecycleRefusal::BoundaryUnverified);
    };
    let refused = |what: String| {
        diag!("weaver-admin: the folder {} {what}", folder.display());
        LifecycleRefusal::BoundaryUnverified
    };
    let fd = match nix::fcntl::open(folder, DIRECTORY, Mode::empty()) {
        Ok(fd) => fd,
        Err(Errno::ENOENT) => return Err(refused("does not stand".into())),
        Err(Errno::ELOOP) => return Err(refused("is a link".into())),
        Err(Errno::ENOTDIR) => return Err(refused("is not a directory".into())),
        Err(e) => return Err(refused(format!("does not open ({e})"))),
    };
    let metadata = std::fs::File::from(fd.try_clone().map_err(|e| refused(e.to_string()))?)
        .metadata()
        .map_err(|e| refused(format!("does not stat ({e})")))?;
    if metadata.uid() != owner {
        return Err(refused("is not root's".into()));
    }
    // Open to no other, so gate-con's account passes it by its group alone.
    if !who.account_groups.contains(&metadata.gid()) {
        return Err(refused(format!(
            "has group {}, which gate-con's account does not hold",
            metadata.gid()
        )));
    }
    if metadata.mode() & 0o027 != 0 {
        return Err(refused(
            "is writable by its group, or open to others".into(),
        ));
    }
    crate::admits_one_reader_fd(fd.as_fd(), who.reader_uid, READER_ON_FOLDER).map_err(refused)?;
    crate::judge_ancestors(folder, &[owner, 0]).map_err(|_| {
        refused("has a folder above it not root's, or writable by a group or others".into())
    })?;
    crate::no_default_list_above(folder)
        .map_err(|why| refused(format!("lies below where {why}")))?;
    Ok((fd, PathBuf::from(name)))
}

/// Whether anything stands at `name` in `folder`, asked of the link.
fn stands(folder: &OwnedFd, name: &Path) -> Result<bool, LifecycleRefusal> {
    match nix::sys::stat::fstatat(folder.as_fd(), name, AtFlags::AT_SYMLINK_NOFOLLOW) {
        Ok(_) => Ok(true),
        Err(Errno::ENOENT) => Ok(false),
        Err(e) => {
            diag!("weaver-admin: {} does not stat ({e})", name.display());
            Err(LifecycleRefusal::BoundaryUnverified)
        }
    }
}

/// `unlinkat` of a file, an absent one read as removed.
fn remove(folder: &OwnedFd, name: &Path) -> nix::Result<()> {
    match nix::unistd::unlinkat(folder.as_fd(), name, UnlinkatFlags::NoRemoveDir) {
        Ok(()) | Err(Errno::ENOENT) => Ok(()),
        Err(e) => Err(e),
    }
}

fn refused(cause: GateCause, exit: Option<i32>, reason: impl Into<String>) -> LifecycleRefusal {
    let mut reason: String = reason.into();
    if reason.len() > REASON_BOUND {
        let mut cut = REASON_BOUND;
        while !reason.is_char_boundary(cut) {
            cut -= 1;
        }
        reason.truncate(cut);
    }
    LifecycleRefusal::GateRefused {
        cause,
        exit,
        reason: (!reason.is_empty()).then_some(reason),
    }
}

/// **What a command left**: its exit status where it ended with one, its
/// standard output, and the most of its standard error kept.
#[derive(Debug)]
pub(crate) struct Ran {
    pub exit: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl Ran {
    /// The last non-empty line of standard output, as one JSON object.
    fn outcome(&self) -> Option<serde_json::Map<String, serde_json::Value>> {
        let text = std::str::from_utf8(&self.stdout).ok()?;
        let line = text.lines().rev().find(|l| !l.trim().is_empty())?;
        match serde_json::from_str(line).ok()? {
            serde_json::Value::Object(map) => Some(map),
            _ => None,
        }
    }

    /// The last non-empty line of standard error, gate-con's reason.
    fn reason(&self) -> String {
        String::from_utf8_lossy(&self.stderr)
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim()
            .to_string()
    }

    /// The outcome line's `event`, where it names one.
    fn event(&self) -> Option<String> {
        self.outcome()?.get("event")?.as_str().map(str::to_string)
    }
}

/// **Why a command did not end on its own**: it did not start, or it met
/// its bound and was killed.
#[derive(Debug)]
pub(crate) enum NotRan {
    Started(String),
    Bound(String),
}

/// **One command run, bounded**, per Spec section 4: an empty environment
/// and no input, in a process group of its own, its standard output read at
/// most one byte past [`OUTPUT_BOUND`], its standard error kept to that
/// bound, and its end waited at most `bound`, after which the whole group is
/// killed. Both pipes are read without blocking, one read each per pass, so
/// a command that writes forever meets the bound.
pub(crate) fn run_bounded(
    mut command: std::process::Command,
    bound: Duration,
) -> Result<Ran, NotRan> {
    use std::os::unix::process::CommandExt as _;
    command
        .env_clear()
        .process_group(0)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let program = std::path::PathBuf::from(command.get_program());
    let mut child =
        weaver_types::domain::start_in(weaver_types::domain::Domain::GateCon, &program, || {
            command.spawn()
        })
        .map_err(|e| NotRan::Started(format!("the command does not run ({e})")))?;
    let group = child.id() as i32;
    let kill = |child: &mut std::process::Child| {
        // A signal to the process group this function spawned, whose id
        // the unreaped leader holds.
        let _ = nix::sys::signal::killpg(
            nix::unistd::Pid::from_raw(group),
            nix::sys::signal::Signal::SIGKILL,
        );
        let _ = child.wait();
    };
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let mut stderr = child.stderr.take().expect("stderr is piped");
    for fd in [stdout.as_fd(), stderr.as_fd()] {
        let set = nix::fcntl::fcntl(fd, nix::fcntl::FcntlArg::F_GETFL).and_then(|flags| {
            let flags = OFlag::from_bits_retain(flags) | OFlag::O_NONBLOCK;
            nix::fcntl::fcntl(fd, nix::fcntl::FcntlArg::F_SETFL(flags))
        });
        if set.is_err() {
            kill(&mut child);
            return Err(NotRan::Started(
                "the command's pipes would not read without blocking".into(),
            ));
        }
    }
    let deadline = std::time::Instant::now() + bound;
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let (mut out_closed, mut err_closed) = (false, false);
    let mut chunk = [0u8; 4096];
    // The leader's end is observed without reaping it (`WNOWAIT`), so its
    // pid, the group's id, stays held until the group is killed or every
    // pipe has closed, and the kill never reaches a group the id was reused
    // for.
    let mut exited = false;
    loop {
        let mut read_any = false;
        for (pipe, bytes, closed, kept) in [
            (
                &mut stdout as &mut dyn std::io::Read,
                &mut out,
                &mut out_closed,
                false,
            ),
            (
                &mut stderr as &mut dyn std::io::Read,
                &mut err,
                &mut err_closed,
                true,
            ),
        ] {
            if *closed {
                continue;
            }
            // Standard output is read at most one byte past its bound, the
            // byte that shows the bound passed.
            let want = if kept {
                chunk.len()
            } else {
                chunk.len().min(OUTPUT_BOUND + 1 - bytes.len())
            };
            match pipe.read(&mut chunk[..want]) {
                Ok(0) => *closed = true,
                Ok(n) => {
                    read_any = true;
                    let room = if kept {
                        OUTPUT_BOUND.saturating_sub(bytes.len())
                    } else {
                        n
                    };
                    bytes.extend_from_slice(&chunk[..n.min(room)]);
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => {
                    kill(&mut child);
                    return Err(NotRan::Bound(format!(
                        "the command's output does not read ({e})"
                    )));
                }
            }
        }
        if out.len() > OUTPUT_BOUND {
            kill(&mut child);
            return Err(NotRan::Bound(format!(
                "the command wrote past {OUTPUT_BOUND} bytes on its standard output"
            )));
        }
        if !exited {
            use nix::sys::wait::{Id, WaitPidFlag, WaitStatus};
            let flags = WaitPidFlag::WEXITED | WaitPidFlag::WNOHANG | WaitPidFlag::WNOWAIT;
            match nix::sys::wait::waitid(Id::Pid(nix::unistd::Pid::from_raw(group)), flags) {
                Ok(WaitStatus::StillAlive) => {}
                Ok(_) => exited = true,
                Err(e) => {
                    kill(&mut child);
                    return Err(NotRan::Bound(format!(
                        "the command's end does not read ({e})"
                    )));
                }
            }
        }
        match pass_verdict(
            out_closed && err_closed && exited,
            std::time::Instant::now(),
            deadline,
        ) {
            Pass::Ended => {
                let status = child
                    .wait()
                    .map_err(|e| NotRan::Bound(format!("the command's end does not read ({e})")))?;
                return Ok(Ran {
                    exit: status.code(),
                    stdout: out,
                    stderr: err,
                });
            }
            Pass::Late => {
                kill(&mut child);
                return Err(NotRan::Bound(format!(
                    "the command did not end within {}s",
                    bound.as_secs()
                )));
            }
            Pass::Again => {}
        }
        if !read_any {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// **A string as TOML writes it**, through the `toml` crate's own encoder,
/// so every character TOML wants escaped is (U+007F among them, which a
/// JSON encoder leaves bare).
pub(crate) fn toml_string(text: &str) -> String {
    toml::Value::String(text.to_string()).to_string()
}

/// What one pass of [`run_bounded`]'s loop decides.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Pass {
    /// Both pipes closed and the leader ended, seen before the deadline.
    Ended,
    /// The deadline passed, whatever the pass saw.
    Late,
    /// Neither: another pass.
    Again,
}

/// **The deadline is read before an end is taken** (Spec section 4, the
/// command's bound): an end a pass sees at or past the deadline is refused
/// as the bound passed, never taken as a run.
pub(crate) fn pass_verdict(
    ended: bool,
    now: std::time::Instant,
    deadline: std::time::Instant,
) -> Pass {
    if now >= deadline {
        Pass::Late
    } else if ended {
        Pass::Ended
    } else {
        Pass::Again
    }
}

/// **A file written new into `folder` at `name`**, through a temporary file
/// made with `O_EXCL` beside it, a stale one removed first: owned by
/// `owner` and `group` at `mode` through its descriptor, given `reader`'s one
/// access entry where one is named, written, synced and
/// renamed over `name`. Answers `Ok` once the rename has landed, and
/// otherwise the error, the temporary file removed. The folder's sync after the rename is the caller's.
fn lay_file(
    folder: &OwnedFd,
    name: &Path,
    owner: u32,
    group: u32,
    mode: u32,
    reader: Option<(u32, u16)>,
    bytes: &[u8],
) -> Result<(), String> {
    let partial = partial_of(name);
    remove(folder, &partial)
        .map_err(|e| format!("a stale {} cannot be removed ({e})", partial.display()))?;
    let written = (|| -> std::io::Result<()> {
        let fd = nix::fcntl::openat(
            folder.as_fd(),
            &partial,
            NEW_FILE,
            Mode::from_bits_truncate(0o600),
        )?;
        let mut file = std::fs::File::from(fd);
        std::os::unix::fs::fchown(&file, Some(owner), Some(group))?;
        file.set_permissions(std::fs::Permissions::from_mode(mode))?;
        if let Some((uid, perm)) = reader {
            crate::lay_one_reader_fd(file.as_fd(), mode, uid, perm)?;
        }
        file.write_all(bytes)?;
        file.sync_all()
    })();
    if let Err(e) = written {
        let _ = remove(folder, &partial);
        return Err(format!("{} cannot be written ({e})", partial.display()));
    }
    if let Err(e) = nix::fcntl::renameat(folder.as_fd(), &partial, folder.as_fd(), name) {
        let _ = remove(folder, &partial);
        return Err(format!("{} cannot take its name ({e})", name.display()));
    }
    Ok(())
}

/// **`gate-request`**, per Spec section 4, under the invocation lock its
/// caller holds: the binary and both folders judged, an enrolled agent
/// refused, a request no adopt took removed, `gate-con request` run as this
/// process, and its line kept beside the key.
pub(crate) fn request(keys: &Keys, who: &Enrollment) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let binary = judge_binary(&keys.binary, who.owner)?;
    let (config_folder, config_name) = open_folder(&keys.config, who)?;
    let (key_folder, key_name) = open_folder(&keys.key, who)?;
    let request_name = PathBuf::from(
        keys.request()
            .file_name()
            .expect("the request names a file")
            .to_owned(),
    );
    // 1. An enrolled agent is refused, and nothing is touched.
    if stands(&config_folder, &config_name)? {
        diag!(
            "weaver-admin: gate-con's config {} stands",
            keys.config.display()
        );
        return Err(LifecycleRefusal::GateEnrolled);
    }
    // 2. A request no adopt took is removed, so the new one replaces it.
    for name in [&key_name, &request_name] {
        remove(&key_folder, name).map_err(|e| {
            refused(
                GateCause::Request,
                None,
                format!("{} cannot be removed ({e})", name.display()),
            )
        })?;
    }
    // 3. The command, as root.
    let mut command = std::process::Command::new(&binary);
    command
        .arg("request")
        .arg("--key-file")
        .arg(&keys.key)
        .arg("--group")
        .arg(ROOTS_GROUP);
    no_new_privileges(&mut command);
    let ran = match run_bounded(command, who.bound) {
        Ok(ran) => ran,
        Err(NotRan::Bound(why)) => {
            let _ = remove(&key_folder, &key_name);
            return Err(refused(GateCause::Command, None, why));
        }
        Err(NotRan::Started(why)) => {
            let _ = remove(&key_folder, &key_name);
            return Err(refused(GateCause::Request, None, why));
        }
    };
    let pem = ran.outcome().and_then(|line| {
        (line.get("event")?.as_str()? == "request")
            .then(|| line.get("request")?.as_str().map(str::to_string))
            .flatten()
            .filter(|pem| !pem.is_empty())
    });
    let (Some(0), Some(pem)) = (ran.exit, pem) else {
        let _ = remove(&key_folder, &key_name);
        let reason = match ran.reason() {
            r if r.is_empty() => format!("gate-con request ended {:?}", ran.event()),
            r => r,
        };
        return Err(refused(GateCause::Request, ran.exit, reason));
    };
    // The key's group, set here and not by the command (Spec section 12.3).
    if let Err(why) = hand_key_to_group(&key_folder, &key_name, who.account_gid) {
        let _ = remove(&key_folder, &key_name);
        return Err(refused(GateCause::Request, None, why));
    }
    // 4. The request kept beside the key, the line as printed.
    let line = std::str::from_utf8(&ran.stdout)
        .ok()
        .and_then(|t| t.lines().rev().find(|l| !l.trim().is_empty()))
        .map(|l| format!("{}\n", l.trim_end()))
        .expect("the outcome line parsed");
    let kept = lay_file(
        &key_folder,
        &request_name,
        who.owner,
        who.account_gid,
        FILE_MODE,
        None,
        line.as_bytes(),
    )
    .and_then(|()| {
        std::fs::File::from(key_folder.try_clone().map_err(|e| e.to_string())?)
            .sync_all()
            .map_err(|e| format!("the key's folder does not sync ({e})"))
    });
    if let Err(why) = kept {
        let _ = remove(&key_folder, &request_name);
        let _ = remove(&key_folder, &key_name);
        return Err(refused(GateCause::Request, None, why));
    }
    // 5. The answer.
    Ok(LifecycleAnswer::GateRequest { request: pem })
}

/// **The console's answer judged**, per Spec section 4, the adopt's step 1:
/// the frame at [`ANSWER_BOUND`], then the bytes as one JSON object. Its
/// members are not judged.
pub(crate) fn read_answer(input: impl std::io::Read) -> Result<Vec<u8>, LifecycleRefusal> {
    let frame = crate::loop_folder::read_frame_within(input, ANSWER_BOUND).map_err(|cause| {
        let cause = match cause {
            crate::loop_folder::FrameFault::Frame => GateCause::Frame,
            crate::loop_folder::FrameFault::Digest => GateCause::Digest,
            crate::loop_folder::FrameFault::Encoding => GateCause::Encoding,
        };
        refused(cause, None, "")
    })?;
    match serde_json::from_slice::<serde_json::Value>(&frame.bytes) {
        Ok(serde_json::Value::Object(_)) => Ok(frame.bytes),
        _ => Err(refused(
            GateCause::Encoding,
            None,
            "the answer is not one JSON object",
        )),
    }
}

/// **What an adopt's post-commit steps may fail at**, the folder's sync and
/// the kept request's removal: the real calls in production, a failing one
/// under test.
#[derive(Clone, Copy)]
pub(crate) struct AfterCommit {
    pub sync_folder: fn(&OwnedFd) -> std::io::Result<()>,
    pub remove_request: fn(&OwnedFd, &Path) -> nix::Result<()>,
}

impl AfterCommit {
    pub(crate) const REAL: AfterCommit = AfterCommit {
        sync_folder: |folder| std::fs::File::from(folder.try_clone()?).sync_all(),
        remove_request: remove,
    };
}

/// **What an adopt committed**: the answer, the sha256 and byte count of
/// the config laid, and what failed after the commit.
#[derive(Debug)]
pub(crate) struct Adopted {
    pub answer: LifecycleAnswer,
    pub laid: (String, u64),
    pub after: Vec<String>,
}

/// The adopt's private folder, removed when the line ends, whatever the
/// outcome.
struct RunFolder(PathBuf);

impl Drop for RunFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// **`gate-adopt`**, per Spec section 4, steps 2 to 6, under the invocation
/// lock its caller holds, the answer already judged: the enrollment's state
/// read, `gate-con adopt` run as gate-con's account in a private folder, its
/// config judged, then laid with `gate_socket` appended. From the rename on
/// the adopt is committed, and what fails after it refuses nothing.
pub(crate) fn adopt(
    keys: &Keys,
    who: &Enrollment,
    answer: &[u8],
    gate_socket: &Path,
    after_commit: AfterCommit,
) -> Result<Adopted, LifecycleRefusal> {
    let binary = judge_binary(&keys.binary, who.owner)?;
    let (config_folder, config_name) = open_folder(&keys.config, who)?;
    let (key_folder, key_name) = open_folder(&keys.key, who)?;
    let request_name = PathBuf::from(
        keys.request()
            .file_name()
            .expect("the request names a file")
            .to_owned(),
    );
    // 2. The enrollment's state.
    if stands(&config_folder, &config_name)? {
        diag!(
            "weaver-admin: gate-con's config {} stands",
            keys.config.display()
        );
        return Err(LifecycleRefusal::GateEnrolled);
    }
    if !stands(&key_folder, &key_name)? || !stands(&key_folder, &request_name)? {
        diag!(
            "weaver-admin: no request stands beside {}",
            keys.key.display()
        );
        return Err(LifecycleRefusal::GateNotRequested);
    }
    let request_line = read_kept_request(&key_folder, &request_name)?;

    // 3. The command, as gate-con's account, in a private folder.
    let run_path = keys
        .config
        .parent()
        .expect("the config names a folder")
        .join(RUN_FOLDER);
    match std::fs::remove_dir_all(&run_path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(refused(
                GateCause::Adopt,
                None,
                format!(
                    "the stale run folder {} cannot be removed ({e})",
                    run_path.display()
                ),
            ));
        }
        _ => {}
    }
    let _removed = RunFolder(run_path.clone());
    let run = make_run_folder(&config_folder, &run_path, who, &request_line, answer)?;
    let mut command = std::process::Command::new(&binary);
    command
        .arg("adopt")
        .arg("--request")
        .arg(run_path.join("request"))
        .arg("--answer")
        .arg(run_path.join("answer"))
        .arg("--key-file")
        .arg(&keys.key)
        .arg("--out")
        .arg(run_path.join("config"));
    as_account(&mut command, who);
    let ran = match run_bounded(command, who.bound) {
        Ok(ran) => ran,
        Err(NotRan::Bound(why)) => return Err(refused(GateCause::Command, None, why)),
        Err(NotRan::Started(why)) => return Err(refused(GateCause::Adopt, None, why)),
    };
    let outcome = ran.outcome();
    let field = |name: &str| {
        outcome
            .as_ref()
            .and_then(|o| o.get(name))
            .and_then(|v| v.as_str())
            .map(str::to_string)
    };
    let (agent, agent_id) = match (ran.exit, field("event").as_deref()) {
        (Some(0), Some("adopted")) => match (field("agent"), field("agent_id")) {
            (Some(agent), Some(agent_id)) => (agent, agent_id),
            _ => {
                return Err(refused(
                    GateCause::Adopt,
                    ran.exit,
                    "the adopted line names no agent or agent_id",
                ));
            }
        },
        (Some(4), Some("refused")) => {
            return Err(refused(
                GateCause::Answer,
                ran.exit,
                field("reason").unwrap_or_default(),
            ));
        }
        _ => {
            let reason = match ran.reason() {
                r if r.is_empty() => format!("gate-con adopt ended {:?}", ran.event()),
                r => r,
            };
            return Err(refused(GateCause::Adopt, ran.exit, reason));
        }
    };

    // 4. The config written, judged.
    let written = judge_written(&run, who)?;

    // 5. The config laid, `gate_socket` appended.
    let mut bytes = written;
    let Some(socket) = gate_socket.to_str() else {
        return Err(refused(
            GateCause::Laying,
            None,
            format!(
                "the gate socket's path {} is not UTF-8",
                gate_socket.display()
            ),
        ));
    };
    let quoted = toml_string(socket);
    bytes.extend_from_slice(format!("gate_socket = {quoted}\n").as_bytes());
    // The config as it will stand, parsed before it is laid: once laid it is
    // committed, so a config gate-con cannot read is refused here, never
    // after (a dotted or escaped key, an unclosed string, a table open at
    // the end, a `gate_socket` it already named).
    let parsed = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| text.parse::<toml::Table>().ok());
    if parsed.as_ref().and_then(|t| t.get("gate_socket")?.as_str()) != Some(socket) {
        return Err(refused(
            GateCause::Config,
            None,
            "the config, gate_socket appended, does not parse as TOML naming it at the top level",
        ));
    }
    lay_file(
        &config_folder,
        &config_name,
        who.owner,
        who.account_gid,
        FILE_MODE,
        Some((who.reader_uid, READER_ON_CONFIG)),
        &bytes,
    )
    .map_err(|why| refused(GateCause::Laying, None, why))?;
    // **Committed**: the config stands, and every later ask reads the agent
    // as enrolled, so nothing after this refuses.
    let sha256 = crate::loop_folder::hex_digest(&bytes);
    let mut after = Vec::new();
    if let Err(e) = (after_commit.sync_folder)(&config_folder) {
        after.push(format!(
            "the folder {} did not sync ({e}); the config is not durable until it does",
            keys.config.parent().expect("a folder").display()
        ));
    }
    // 6. The kept request removed.
    if let Err(e) = (after_commit.remove_request)(&key_folder, &request_name) {
        after.push(format!(
            "the kept request {} did not remove ({e})",
            keys.request().display()
        ));
    }
    Ok(Adopted {
        answer: LifecycleAnswer::GateAdopted {
            agent,
            agent_id,
            sha256: sha256.clone(),
        },
        laid: (sha256, bytes.len() as u64),
        after,
    })
}

/// The kept request read through its folder, never through a link, within
/// the bound of a command's output.
fn read_kept_request(folder: &OwnedFd, name: &Path) -> Result<Vec<u8>, LifecycleRefusal> {
    let read = (|| -> std::io::Result<Vec<u8>> {
        let fd = nix::fcntl::openat(
            folder.as_fd(),
            name,
            OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK | OFlag::O_CLOEXEC,
            Mode::empty(),
        )?;
        let file = std::fs::File::from(fd);
        if !file.metadata()?.file_type().is_file() {
            return Err(std::io::Error::other("not a regular file"));
        }
        let mut bytes = Vec::new();
        file.take(OUTPUT_BOUND as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > OUTPUT_BOUND {
            return Err(std::io::Error::other("past its bound"));
        }
        Ok(bytes)
    })();
    read.map_err(|e| {
        diag!(
            "weaver-admin: the kept request {} does not read ({e})",
            name.display()
        );
        LifecycleRefusal::GateNotRequested
    })
}

/// **The adopt's private folder**: made by this process at 0700, the kept
/// request and the answer written into it new, each mode 0644, and only
/// then handed to gate-con's account, so nothing of the account's stands in
/// it before the two files do.
fn make_run_folder(
    config_folder: &OwnedFd,
    run_path: &Path,
    who: &Enrollment,
    request_line: &[u8],
    answer: &[u8],
) -> Result<OwnedFd, LifecycleRefusal> {
    let failed = |why: String| refused(GateCause::Adopt, None, why);
    nix::sys::stat::mkdirat(
        config_folder.as_fd(),
        RUN_FOLDER,
        Mode::from_bits_truncate(0o700),
    )
    .map_err(|e| failed(format!("{} cannot be made ({e})", run_path.display())))?;
    let run = nix::fcntl::openat(config_folder.as_fd(), RUN_FOLDER, DIRECTORY, Mode::empty())
        .map_err(|e| failed(format!("{} does not open ({e})", run_path.display())))?;
    // Its mode set through the descriptor, so a umask the operator runs
    // under (0100, say) cannot leave it untraversable by the account.
    nix::sys::stat::fchmod(run.as_fd(), Mode::from_bits_truncate(0o700))
        .map_err(|e| failed(format!("{} cannot be set 0700 ({e})", run_path.display())))?;
    for (name, bytes) in [("request", request_line), ("answer", answer)] {
        let written = (|| -> std::io::Result<()> {
            let fd =
                nix::fcntl::openat(run.as_fd(), name, NEW_FILE, Mode::from_bits_truncate(0o600))?;
            let mut file = std::fs::File::from(fd);
            file.set_permissions(std::fs::Permissions::from_mode(0o644))?;
            file.write_all(bytes)
        })();
        written.map_err(|e| failed(format!("the run's {name} cannot be written ({e})")))?;
    }
    nix::unistd::fchown(
        run.as_fd(),
        Some(nix::unistd::Uid::from_raw(who.account_uid)),
        Some(nix::unistd::Gid::from_raw(who.account_gid)),
    )
    .map_err(|e| {
        failed(format!(
            "{} cannot be handed over ({e})",
            run_path.display()
        ))
    })?;
    Ok(run)
}

/// **The command gains no privilege by an exec**, `gate-con request` too,
/// which runs as root.
fn no_new_privileges(command: &mut std::process::Command) {
    use std::os::unix::process::CommandExt as _;
    // SAFETY: prctl is async-signal-safe and allocates nothing.
    unsafe {
        command.pre_exec(|| nix::sys::prctl::set_no_new_privs().map_err(std::io::Error::from));
    }
}

/// **The command runs as gate-con's account**: no new privileges, then, as
/// root, the account's groups, gid and uid; a process that is neither root
/// nor already the account does not run the command at all.
fn as_account(command: &mut std::process::Command, who: &Enrollment) {
    use std::os::unix::process::CommandExt as _;
    let uid = who.account_uid;
    let groups: Vec<nix::libc::gid_t> = who.account_groups.clone();
    no_new_privileges(command);
    // SAFETY: geteuid and the drop's three calls are async-signal-safe and
    // allocate nothing, and the group set is built before the fork.
    unsafe {
        command.pre_exec(move || match nix::unistd::geteuid().as_raw() {
            0 => crate::inventory::drop_to(uid, &groups),
            euid if euid == uid => Ok(()),
            _ => Err(std::io::Error::from(Errno::EPERM)),
        });
    }
}

/// **The config `gate-con adopt` wrote, judged**, per Spec section 4, step
/// 4: a regular file of one link, the account's, of 1 byte to
/// [`CONFIG_BOUND`], UTF-8. Whether it parses, `gate_socket` appended, is
/// judged before the laying.
fn judge_written(run: &OwnedFd, who: &Enrollment) -> Result<Vec<u8>, LifecycleRefusal> {
    let out = |why: &str| refused(GateCause::Config, None, why);
    let fd = nix::fcntl::openat(
        run.as_fd(),
        "config",
        OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
    .map_err(|e| out(&format!("the config gate-con wrote does not open ({e})")))?;
    let file = std::fs::File::from(fd);
    let metadata = file
        .metadata()
        .map_err(|e| out(&format!("the config does not stat ({e})")))?;
    if !metadata.file_type().is_file() || metadata.nlink() != 1 {
        return Err(out("the config is not a regular file of one link"));
    }
    if metadata.uid() != who.account_uid {
        return Err(out("the config is not gate-con's account's"));
    }
    let mut bytes = Vec::new();
    file.take(CONFIG_BOUND + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| out(&format!("the config does not read ({e})")))?;
    if bytes.is_empty() || bytes.len() as u64 > CONFIG_BOUND {
        return Err(out("the config is empty or past its bound"));
    }
    if std::str::from_utf8(&bytes).is_err() {
        return Err(out("the config is not UTF-8"));
    }
    Ok(bytes)
}

#[cfg(test)]
pub(crate) mod tests;
