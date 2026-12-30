//! **shell-con's deployment** (`weaver-admin-Spec` sections 4, 6, 6.1 and
//! 9, `weaver-gate-shell-con-contract` sections 1, 6, 8 and 9): where
//! `tool-set` elects `run_python` or `write_file`, the inventory judges the
//! root's `shell-con-binary`, the account `weaver-<agent>-shellcon` and the
//! folder `shell-con/` in the territory, and builds shell-con's grant; where it
//! elects `run_python`, also the root's `python-interpreter` and the
//! interpreter tree's manifest. The start step lays the run directory's
//! `shell-con/`, the socket's folder, and the run end removes it. shell-con's
//! cgroup is `containment`'s layout.

use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use weaver_types::{
    FieldName, LifecycleRefusal, PythonGrant, ResolvedPythonBounds, ShellConGrant, ToolName,
};

/// The run directory's entry that holds shell-con's socket (contract
/// section 1). It is neither shell-con's cgroup nor its folder in the
/// territory, which share the name.
pub const SOCKET_FOLDER: &str = "shell-con";

/// The socket shell-con binds in [`SOCKET_FOLDER`] (contract section 1).
pub const SOCKET: &str = "shell-con.sock";

/// shell-con's folder in the territory (contract section 6).
pub const FOLDER: &str = "shell-con";

/// The socket folder's mode: setgid, so the socket takes the agent's
/// group, and an entry made by root and shell-con's uid alone (Spec
/// section 6).
pub const SOCKET_FOLDER_MODE: u32 = 0o2750;

/// The folder's mode in the territory (contract section 6).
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
/// folder held on the descriptor it was judged on, with its project id.
#[derive(Debug, Clone)]
pub struct Judged {
    pub binary: PathBuf,
    pub python: Option<JudgedPython>,
    pub account: Account,
    pub folder: Arc<OwnedFd>,
    pub project: u32,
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

/// **The folder's drive, as the kernel answers it**: the folder's file
/// attributes, its flags and its project id, whether the drive enforces
/// project quota limits, and the project's hard limits, set and read. The
/// production reading is [`Kernel`]; the tests stand one in, since no drive
/// they write offers a project quota.
pub trait ProjectQuota {
    fn attributes(&self, folder: BorrowedFd<'_>) -> std::io::Result<Attributes>;
    fn enforced(&self, folder: BorrowedFd<'_>) -> std::io::Result<bool>;
    fn set_limits(
        &self,
        folder: BorrowedFd<'_>,
        project: u32,
        limits: stand::Limits,
    ) -> std::io::Result<()>;
    fn limits(&self, folder: BorrowedFd<'_>, project: u32) -> std::io::Result<stand::Limits>;
    /// The folder's drive's block size, as `fstatfs` reads it.
    fn block_size(&self, folder: BorrowedFd<'_>) -> std::io::Result<u64>;
}

/// **The folder's quota is set from the declaration and read back** (Spec
/// section 9), as root before shell-con stands: the project's hard limits
/// of 512-byte blocks, rounded down to the drive's granule, and of files. A
/// drive whose block size is out of shape, a limit that rounds to 0, a limit
/// that does not set, or one that reads back otherwise, refuses, naming the
/// folder.
pub(crate) fn set_folder_quota(
    quota: &impl ProjectQuota,
    folder: BorrowedFd<'_>,
    project: u32,
    bounds: &weaver_types::ResolvedShellConBounds,
) -> Result<(), String> {
    let block_size = quota
        .block_size(folder)
        .map_err(|why| format!("the folder's drive's block size does not read: {why}"))?;
    let limits = stand::limits(bounds, stand::granule(block_size)?);
    // **A limit of 0 is no limit** to the kernel, so one that rounds to 0
    // refuses rather than leave the folder unbounded.
    if limits.blocks == 0 || limits.files == 0 {
        return Err(format!(
            "the folder's quota rounds to {} blocks and {} files, and the kernel reads 0 as no \
             limit",
            limits.blocks, limits.files
        ));
    }
    quota
        .set_limits(folder, project, limits)
        .map_err(|why| format!("the folder's quota of project {project} does not set: {why}"))?;
    let read = quota
        .limits(folder, project)
        .map_err(|why| format!("the folder's quota of project {project} does not read: {why}"))?;
    if read != limits {
        return Err(format!(
            "the folder's quota of project {project} reads back {} blocks and {} files, not {} and {}",
            read.blocks, read.files, limits.blocks, limits.files
        ));
    }
    Ok(())
}

/// The folder's flags and project id, as `FS_IOC_FSGETXATTR` reads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attributes {
    pub xflags: u32,
    pub project: u32,
}

/// `FS_XFLAG_PROJINHERIT` (`linux/fs.h`): an entry made in the directory
/// takes its project id. Without it a file a request writes lands in project
/// 0, outside the folder's quota.
pub const FS_XFLAG_PROJINHERIT: u32 = 0x0000_0200;

/// The kernel's answers: `FS_IOC_FSGETXATTR` for the attributes, and
/// `quotactl_fd`'s `Q_XGETQSTATV` for the project quota's state (Spec
/// section 1's register).
pub struct Kernel;

/// `struct fsxattr` (`linux/fs.h`).
#[repr(C)]
#[derive(Default)]
pub(crate) struct Fsxattr {
    pub(crate) xflags: u32,
    extsize: u32,
    nextents: u32,
    pub(crate) projid: u32,
    cowextsize: u32,
    pad: [u8; 8],
}

/// `struct fs_qfilestatv` (`linux/dqblk_xfs.h`).
#[repr(C)]
#[derive(Default)]
struct QFileStatV {
    ino: u64,
    nblks: u64,
    nextents: u32,
    pad: u32,
}

/// `struct fs_quota_statv` (`linux/dqblk_xfs.h`): the VFS answers it for
/// every filesystem that keeps quota, XFS and ext4 alike, mapping its own
/// state onto these flags.
#[repr(C)]
#[derive(Default)]
pub(crate) struct QuotaStatV {
    pub(crate) version: i8,
    pad1: u8,
    pub(crate) flags: u16,
    incoredqs: u32,
    uquota: QFileStatV,
    gquota: QFileStatV,
    pquota: QFileStatV,
    btimelimit: i32,
    itimelimit: i32,
    rtbtimelimit: i32,
    bwarnlimit: u16,
    iwarnlimit: u16,
    rtbwarnlimit: u16,
    pad3: u16,
    pad4: u32,
    pad2: [u64; 7],
}

/// `_IOR('X', 31, struct fsxattr)`.
const FS_IOC_FSGETXATTR: nix::libc::c_ulong = 0x801C_581F;
/// `Q_XGETQSTATV`, `XQM_CMD(8)`, and `PRJQUOTA`, joined as `QCMD` joins them.
const Q_XGETQSTATV: u32 = (b'X' as u32) << 8 | 8;
const PRJQUOTA: u32 = 2;
/// `FS_QSTATV_VERSION1`, which the caller sets before the call.
const FS_QSTATV_VERSION1: i8 = 1;
/// `FS_QUOTA_PDQ_ENFD`: project quota limits are enforced, not only counted.
pub const FS_QUOTA_PDQ_ENFD: u16 = 1 << 5;
/// `Q_XGETQUOTA`, `XQM_CMD(3)`, and `Q_XSETQLIM`, `XQM_CMD(4)`.
pub(crate) const Q_XGETQUOTA: u32 = (b'X' as u32) << 8 | 3;
pub(crate) const Q_XSETQLIM: u32 = (b'X' as u32) << 8 | 4;
/// `FS_DQUOT_VERSION`, `FS_PROJ_QUOTA`, and the two hard limits'
/// `d_fieldmask` bits, `FS_DQ_IHARD` and `FS_DQ_BHARD`.
const FS_DQUOT_VERSION: i8 = 1;
const FS_PROJ_QUOTA: i8 = 2;
pub(crate) const FS_DQ_IHARD: u16 = 1 << 1;
pub(crate) const FS_DQ_BHARD: u16 = 1 << 3;

/// `struct fs_disk_quota` (`linux/dqblk_xfs.h`), 112 bytes: the limits in
/// 512-byte blocks and in inodes, for `Q_XSETQLIM` and `Q_XGETQUOTA`, which
/// the VFS answers for ext4 and XFS alike.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct FsDiskQuota {
    pub(crate) version: i8,
    pub(crate) flags: i8,
    pub(crate) fieldmask: u16,
    pub(crate) id: u32,
    pub(crate) blk_hardlimit: u64,
    blk_softlimit: u64,
    pub(crate) ino_hardlimit: u64,
    ino_softlimit: u64,
    bcount: u64,
    icount: u64,
    itimer: i32,
    btimer: i32,
    iwarns: u16,
    bwarns: u16,
    itimer_hi: i8,
    btimer_hi: i8,
    rtbtimer_hi: i8,
    padding2: i8,
    rtb_hardlimit: u64,
    rtb_softlimit: u64,
    rtbcount: u64,
    rtbtimer: i32,
    rtbwarns: u16,
    padding3: i16,
    padding4: [u8; 8],
}

/// **The record `Q_XSETQLIM` takes**: the project's two hard limits, the
/// field mask naming those two alone, so the soft limits and timers stand.
pub(crate) fn hard_limits(project: u32, limits: stand::Limits) -> FsDiskQuota {
    FsDiskQuota {
        version: FS_DQUOT_VERSION,
        flags: FS_PROJ_QUOTA,
        fieldmask: FS_DQ_BHARD | FS_DQ_IHARD,
        id: project,
        blk_hardlimit: limits.blocks,
        ino_hardlimit: limits.files,
        ..FsDiskQuota::default()
    }
}

pub(crate) const fn qcmd(command: u32, kind: u32) -> u32 {
    (command << 8) | (kind & 0xff)
}

/// **Whether a `Q_XGETQSTATV` answer enforces project limits**: the
/// enforcement flag, not the accounting one, since a drive can count project
/// usage (ext4 without `prjquota`, XFS `pqnoenforce`) and refuse no write.
pub fn limits_enforced(flags: u16) -> bool {
    flags & FS_QUOTA_PDQ_ENFD != 0
}

impl ProjectQuota for Kernel {
    fn attributes(&self, folder: BorrowedFd<'_>) -> std::io::Result<Attributes> {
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
        Ok(Attributes {
            xflags: attributes.xflags,
            project: attributes.projid,
        })
    }

    fn enforced(&self, folder: BorrowedFd<'_>) -> std::io::Result<bool> {
        let mut state = QuotaStatV {
            version: FS_QSTATV_VERSION1,
            ..QuotaStatV::default()
        };
        // SAFETY: `quotactl_fd` by number, writing one `struct
        // fs_quota_statv` into a buffer of that layout, on a descriptor this
        // frame borrows.
        let answered = unsafe {
            nix::libc::syscall(
                nix::libc::SYS_quotactl_fd,
                folder.as_raw_fd(),
                qcmd(Q_XGETQSTATV, PRJQUOTA),
                0,
                &mut state as *mut QuotaStatV,
            )
        };
        if answered < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(limits_enforced(state.flags))
    }

    fn set_limits(
        &self,
        folder: BorrowedFd<'_>,
        project: u32,
        limits: stand::Limits,
    ) -> std::io::Result<()> {
        let mut record = hard_limits(project, limits);
        quotactl_fd(folder, Q_XSETQLIM, project, &mut record)
    }

    fn limits(&self, folder: BorrowedFd<'_>, project: u32) -> std::io::Result<stand::Limits> {
        let mut record = FsDiskQuota::default();
        quotactl_fd(folder, Q_XGETQUOTA, project, &mut record)?;
        Ok(stand::Limits {
            blocks: record.blk_hardlimit,
            files: record.ino_hardlimit,
        })
    }

    fn block_size(&self, folder: BorrowedFd<'_>) -> std::io::Result<u64> {
        let answer = nix::sys::statfs::fstatfs(folder)?;
        u64::try_from(answer.block_size())
            .map_err(|_| std::io::Error::other("the block size is negative"))
    }
}

/// `quotactl_fd` by number on the project quota, `record` one `struct
/// fs_disk_quota` the kernel reads or writes.
fn quotactl_fd(
    folder: BorrowedFd<'_>,
    command: u32,
    project: u32,
    record: &mut FsDiskQuota,
) -> std::io::Result<()> {
    // SAFETY: `quotactl_fd` by number, reading or writing one `struct
    // fs_disk_quota` in a buffer of that layout, on a descriptor this frame
    // borrows.
    let answered = unsafe {
        nix::libc::syscall(
            nix::libc::SYS_quotactl_fd,
            folder.as_raw_fd(),
            qcmd(command, PRJQUOTA),
            project,
            record as *mut FsDiskQuota,
        )
    };
    if answered < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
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

/// **The folder, judged on its descriptor** (Spec section 9, contract
/// section 6): `shell-con/` opened beneath the territory's descriptor with no
/// link followed, a directory owned by shell-con's account, mode `0700`,
/// carrying no access-control entry, with a project id other than 0 and
/// equal to shell-con's uid that it passes to what is made in it, on a
/// drive that enforces project limits. Answers the descriptor and the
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
            "is owned by uid {} at mode {:o}, not shell-con's (uid {}) at {FOLDER_MODE:o}",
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
    let attributes = quota
        .attributes(folder.as_fd())
        .map_err(|error| format!("its project id does not read: {error}"))?;
    if attributes.project == 0 {
        return Err("carries project id 0, so no quota of its own bounds it".to_string());
    }
    if attributes.project != account.uid {
        return Err(format!(
            "carries project id {}, not shell-con's uid {}, so its quota is not shown to be \
             shell-con's own",
            attributes.project, account.uid
        ));
    }
    if attributes.xflags & FS_XFLAG_PROJINHERIT == 0 {
        return Err(
            "does not pass its project to what is made in it (no FS_XFLAG_PROJINHERIT), so a \
             request's file would land in project 0"
                .to_string(),
        );
    }
    match quota.enforced(folder.as_fd()) {
        Ok(true) => {}
        Ok(false) => {
            return Err(
                "is on a drive that counts project usage and enforces no project limit".to_string(),
            );
        }
        Err(error) => {
            return Err(format!(
                "is on a drive that offers no project quota: {error}"
            ));
        }
    }
    Ok((folder, attributes.project))
}

/// **The grant** (`weaver-types-Spec` section 2): the tools `tool-set`
/// elects, the socket in the run directory's `shell-con/`, the account's uid,
/// `python` where the judged shell-con holds the tool's tree, with the limits
/// of `[shell-con.python]` as resolved, and the declaration's
/// clock maximum as resolved, which the harness reads. `answer_bytes` is
/// `tool-answer-bytes` as resolved, which the gate reads too and the shell's
/// grant carries.
pub fn grant(
    tools: Vec<ToolName>,
    run_directory: &Path,
    judged: &Judged,
    bounds: &weaver_types::ResolvedShellConBounds,
    limits: &ResolvedPythonBounds,
    answer_bytes: u64,
) -> ShellConGrant {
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
