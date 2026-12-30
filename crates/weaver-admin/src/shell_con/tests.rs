//! shell-con's deployment (`weaver-admin-Spec` sections 4, 6 and 9). No
//! drive a test writes offers a project quota, so the folder's two kernel
//! readings are stood in; everything else runs plain, as the suite's uid.

use super::*;
use std::os::unix::fs::PermissionsExt;

fn own_uid() -> u32 {
    nix::unistd::geteuid().as_raw()
}

fn own_gid() -> u32 {
    nix::unistd::getegid().as_raw()
}

pub(crate) fn scratch(tag: &str) -> crate::scratch::Scratch {
    let path = std::env::temp_dir().join(format!(
        "weaver-admin-shell-con-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir(&path).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    crate::scratch::Scratch(path)
}

/// A prefix laid as the stack's scripts lay it: `bin/weaver-shell-con`, the
/// interpreter and the manifest, each `0755` or `0644`, the suite's own.
pub(crate) fn laid_prefix(root: &Path) -> PathBuf {
    let prefix = root.join("prefix");
    for directory in ["bin", "lib/weaver-shell-con-python/bin"] {
        std::fs::create_dir_all(prefix.join(directory)).unwrap();
    }
    for directory in [
        "",
        "bin",
        "lib",
        "lib/weaver-shell-con-python",
        "lib/weaver-shell-con-python/bin",
    ] {
        std::fs::set_permissions(
            prefix.join(directory),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
    for (file, mode) in [
        ("bin/weaver-shell-con", 0o755),
        (INTERPRETER_BENEATH, 0o755),
        (MANIFEST_BENEATH, 0o644),
    ] {
        std::fs::write(prefix.join(file), file.as_bytes()).unwrap();
        std::fs::set_permissions(prefix.join(file), std::fs::Permissions::from_mode(mode)).unwrap();
    }
    prefix
}

fn names(names: &[&str]) -> Vec<ToolName> {
    names
        .iter()
        .map(|name| ToolName((*name).to_string()))
        .collect()
}

/// **The grant's tools are the shell-con tools `tool-set` elects, in its
/// order** (`weaver-types-Spec` section 2): the shell and every other tool
/// left out, and none where it elects neither.
///
/// Perturbation: keep every tool, and `sh` and `calculator` stay.
#[test]
fn the_shell_con_tools_are_tool_sets_in_its_order() {
    assert_eq!(
        elected(&names(&["write_file", "sh", "calculator", "run_python"])),
        names(&["write_file", "run_python"])
    );
    assert_eq!(elected(&names(&["sh", "calculator"])), names(&[]));
}

/// **The two keys of the one shape pass, canonical** (Spec section 9):
/// `<prefix>/bin/weaver-shell-con` and
/// `<prefix>/lib/weaver-shell-con-python/bin/python3.10`, each root's alone,
/// here the suite's own uid standing for root.
///
/// Perturbation: compare the interpreter against another path beneath the
/// prefix, and the keys refuse `ConfigInvalid`.
#[test]
fn the_keys_of_the_one_shape_pass() {
    let root = scratch("keys");
    let prefix = laid_prefix(&root);
    let binary = prefix.join("bin/weaver-shell-con");
    let interpreter = prefix.join(INTERPRETER_BENEATH);
    let (judged_binary, judged_interpreter) =
        judge_keys(Some(&binary), Some(&interpreter), true, own_uid()).expect("in shape");
    let judged_interpreter = judged_interpreter.expect("judged where run_python is elected");
    assert_eq!(judged_binary, std::fs::canonicalize(&binary).unwrap());
    assert_eq!(
        judged_interpreter,
        std::fs::canonicalize(&interpreter).unwrap()
    );
}

/// **A key absent refuses `ConfigInvalid` with no field**, as every root
/// value that fails to read does (Spec section 9).
///
/// Perturbation: answer `Ok` for an absent interpreter, and the second case
/// passes.
#[test]
fn an_absent_key_refuses_with_no_field() {
    let root = scratch("absent");
    let prefix = laid_prefix(&root);
    let binary = prefix.join("bin/weaver-shell-con");
    let interpreter = prefix.join(INTERPRETER_BENEATH);
    for (binary, interpreter) in [
        (None, Some(interpreter.as_path())),
        (Some(binary.as_path()), None),
    ] {
        assert_eq!(
            judge_keys(binary, interpreter, true, own_uid()),
            Err(LifecycleRefusal::ConfigInvalid { field: None })
        );
    }
}

/// **Keys out of the one shape refuse `ConfigInvalid` naming
/// `python-interpreter`** (Spec section 9): an interpreter elsewhere beneath
/// the prefix, a binary of another name, and a binary not in a `bin`.
///
/// Perturbation: drop the shape's comparison, and each case passes.
#[test]
fn keys_out_of_the_shape_refuse_naming_the_interpreter() {
    let root = scratch("shape");
    let prefix = laid_prefix(&root);
    let named = Err(LifecycleRefusal::ConfigInvalid {
        field: Some(FieldName("python-interpreter".into())),
    });
    let elsewhere = prefix.join("bin/python3.10");
    std::fs::write(&elsewhere, b"x").unwrap();
    assert_eq!(
        judge_keys(
            Some(&prefix.join("bin/weaver-shell-con")),
            Some(&elsewhere),
            true,
            own_uid()
        ),
        named
    );
    let renamed = prefix.join("bin/other-shell-con");
    std::fs::write(&renamed, b"x").unwrap();
    assert_eq!(
        judge_keys(
            Some(&renamed),
            Some(&prefix.join(INTERPRETER_BENEATH)),
            true,
            own_uid()
        ),
        named
    );
    let unbinned = prefix.join("lib/weaver-shell-con");
    std::fs::write(&unbinned, b"x").unwrap();
    assert_eq!(
        judge_keys(
            Some(&unbinned),
            Some(&prefix.join(INTERPRETER_BENEATH)),
            true,
            own_uid()
        ),
        named
    );
}

/// **Without `run_python` the binary alone is judged** (Spec section 9):
/// `python-interpreter` is not asked for, and one that names nothing, or a
/// file open to its group, is not looked at.
///
/// Perturbation: judge the interpreter whatever is elected, and each case
/// refuses.
#[test]
fn without_run_python_the_interpreter_is_not_judged() {
    let root = scratch("no-python");
    let prefix = laid_prefix(&root);
    let binary = prefix.join("bin/weaver-shell-con");
    let canonical = std::fs::canonicalize(&binary).unwrap();
    std::fs::remove_dir_all(prefix.join("lib")).unwrap();
    let missing = prefix.join(INTERPRETER_BENEATH);
    for interpreter in [None, Some(missing.as_path())] {
        assert_eq!(
            judge_keys(Some(&binary), interpreter, false, own_uid()),
            Ok((canonical.clone(), None))
        );
    }
    assert_eq!(
        judge_keys(None, None, false, own_uid()),
        Err(LifecycleRefusal::ConfigInvalid { field: None }),
        "the binary is still required"
    );
}

/// **A key's file out of shape refuses `BoundaryUnverified`** (Spec section
/// 9): writable by its group, owned by another uid, or a link at its own
/// name.
///
/// Perturbation: skip the closed-file judgment, and each case passes the
/// shape.
#[test]
fn a_key_file_out_of_shape_refuses_unverified() {
    let root = scratch("closed");
    let prefix = laid_prefix(&root);
    let binary = prefix.join("bin/weaver-shell-con");
    let interpreter = prefix.join(INTERPRETER_BENEATH);
    std::fs::set_permissions(&interpreter, std::fs::Permissions::from_mode(0o775)).unwrap();
    assert_eq!(
        judge_keys(Some(&binary), Some(&interpreter), true, own_uid()),
        Err(LifecycleRefusal::BoundaryUnverified),
        "group-writable"
    );
    std::fs::set_permissions(&interpreter, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        judge_keys(Some(&binary), Some(&interpreter), true, own_uid() + 1),
        Err(LifecycleRefusal::BoundaryUnverified),
        "another owner"
    );
    let real = prefix.join("bin/weaver-shell-con.real");
    std::fs::rename(&binary, &real).unwrap();
    std::os::unix::fs::symlink(&real, &binary).unwrap();
    assert_eq!(
        judge_keys(Some(&binary), Some(&interpreter), true, own_uid()),
        Err(LifecycleRefusal::BoundaryUnverified),
        "a link"
    );
}

/// **The grant's `tree_sha256` is the manifest's sha256 in lowercase hex**
/// (Spec section 9), and a manifest absent or open to its group refuses
/// `BoundaryUnverified`.
///
/// Perturbation: digest the interpreter in place of the manifest, and the
/// first assertion fails.
#[test]
fn the_tree_digest_is_the_manifests() {
    use sha2::Digest;
    let root = scratch("manifest");
    let prefix = laid_prefix(&root);
    let binary = std::fs::canonicalize(prefix.join("bin/weaver-shell-con")).unwrap();
    let manifest = prefix.join(MANIFEST_BENEATH);
    std::fs::write(&manifest, b"tree manifest\n").unwrap();
    let expected: String = sha2::Sha256::digest(b"tree manifest\n")
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(manifest_digest(&binary, own_uid()), Ok(expected));
    std::fs::set_permissions(&manifest, std::fs::Permissions::from_mode(0o664)).unwrap();
    assert_eq!(
        manifest_digest(&binary, own_uid()),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
    std::fs::remove_file(&manifest).unwrap();
    assert_eq!(
        manifest_digest(&binary, own_uid()),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
}

fn found(uid: u32, gid: u32, shell: &str) -> Option<Found> {
    Some(Found {
        uid,
        gid,
        shell: PathBuf::from(shell),
    })
}

/// The agent's and the member's accounts, as `grant_shell_con` passes them.
const OTHERS: [(&str, Account); 2] = [
    ("the agent", Account { uid: 980, gid: 980 }),
    ("the state member", Account { uid: 981, gid: 981 }),
];

/// **The account's shape** (Spec section 9): present, not uid 0, a shell
/// that admits no login named by its whole path, and its primary group its
/// own named group, not gid 0.
///
/// Perturbation: drop the shell's judgment, and the login shell passes;
/// judge the shell by its file name, and `/nonexistent/nologin` passes.
#[test]
fn the_shell_con_account_is_judged_by_its_shape() {
    let name = "weaver-a-shellcon";
    assert_eq!(
        judge_account(
            name,
            found(990, 990, "/usr/sbin/nologin"),
            Some(990),
            &OTHERS
        ),
        Ok(Account { uid: 990, gid: 990 })
    );
    // An absent account names the option that lays it (the operator's
    // approval of 2026-12-22): rerunning create-agent.sh without it lays none.
    let absent = judge_account(name, None, Some(990), &OTHERS).unwrap_err();
    assert!(absent.contains("create-agent.sh --shell-con"), "{absent}");
    for shell in NO_LOGIN_SHELLS {
        assert!(
            judge_account(name, found(990, 990, shell), Some(990), &OTHERS).is_ok(),
            "{shell}"
        );
    }
    for (case, account, group) in [
        ("absent", None, Some(990)),
        ("root", found(0, 990, "/usr/sbin/nologin"), Some(990)),
        ("a login shell", found(990, 990, "/bin/bash"), Some(990)),
        (
            "a nologin elsewhere",
            found(990, 990, "/nonexistent/nologin"),
            Some(990),
        ),
        ("a relative false", found(990, 990, "false"), Some(990)),
        (
            "another group",
            found(990, 991, "/usr/sbin/nologin"),
            Some(990),
        ),
        ("no group", found(990, 990, "/usr/sbin/nologin"), None),
        ("gid 0", found(990, 0, "/usr/sbin/nologin"), Some(0)),
    ] {
        assert!(
            judge_account(name, account, group, &OTHERS).is_err(),
            "{case}"
        );
    }
}

/// **shell-con's ids are its own** (Spec section 9): a uid or a gid equal
/// to the agent's or the member's refuses, each of the four alone.
///
/// Perturbation: compare the uid alone, and the two gid cases pass.
#[test]
fn the_shell_con_shares_no_id_with_the_agent_or_the_member() {
    let name = "weaver-a-shellcon";
    for (case, uid, gid) in [
        ("the agent's uid", 980, 990),
        ("the agent's gid", 990, 980),
        ("the member's uid", 981, 990),
        ("the member's gid", 990, 981),
    ] {
        assert!(
            judge_account(
                name,
                found(uid, gid, "/usr/sbin/nologin"),
                Some(gid),
                &OTHERS
            )
            .is_err(),
            "{case}"
        );
    }
}

/// The folder's drive, stood in.
pub(crate) struct Stood {
    pub(crate) project: Result<u32, std::io::ErrorKind>,
    pub(crate) xflags: u32,
    pub(crate) enforced: Result<bool, std::io::ErrorKind>,
}

/// **The project a folder laid in shape carries**: [`Stood`] answers the
/// folder's owner's uid for it, as a folder laid by `chattr -p <shell-con uid>`
/// reads (Spec section 9). Never a project id the kernel hands out.
pub(crate) const FOLDER_OWNER: u32 = u32::MAX;

impl ProjectQuota for Stood {
    fn attributes(&self, folder: BorrowedFd<'_>) -> std::io::Result<Attributes> {
        let owner = nix::sys::stat::fstat(folder)?.st_uid;
        self.project
            .map(|project| Attributes {
                xflags: self.xflags,
                project: if project == FOLDER_OWNER {
                    owner
                } else {
                    project
                },
            })
            .map_err(std::io::Error::from)
    }

    fn enforced(&self, _: BorrowedFd<'_>) -> std::io::Result<bool> {
        self.enforced.map_err(std::io::Error::from)
    }

    fn set_limits(&self, _: BorrowedFd<'_>, _: u32, _: stand::Limits) -> std::io::Result<()> {
        Ok(())
    }

    fn limits(&self, _: BorrowedFd<'_>, _: u32) -> std::io::Result<stand::Limits> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    fn block_size(&self, _: BorrowedFd<'_>) -> std::io::Result<u64> {
        Ok(4096)
    }
}

/// A drive that keeps the limits set, for the quota's set and read-back,
/// rounding the bytes' limit up to its block as XFS does: `block` is its
/// block size (4096 where `None`), `refuses` fails the set, and `skew` adds
/// to the files read back.
#[derive(Default)]
pub(crate) struct Drive {
    pub(crate) set: std::cell::Cell<Option<(u32, stand::Limits)>>,
    pub(crate) block: Option<u64>,
    pub(crate) refuses: bool,
    pub(crate) skew: u64,
}

impl ProjectQuota for Drive {
    fn attributes(&self, _: BorrowedFd<'_>) -> std::io::Result<Attributes> {
        unreachable!("the quota's set reads no attributes")
    }

    fn enforced(&self, _: BorrowedFd<'_>) -> std::io::Result<bool> {
        unreachable!("the quota's set reads no enforcement")
    }

    fn set_limits(
        &self,
        _: BorrowedFd<'_>,
        project: u32,
        limits: stand::Limits,
    ) -> std::io::Result<()> {
        if self.refuses {
            return Err(std::io::Error::from_raw_os_error(nix::libc::EPERM));
        }
        let per_block = self.block.unwrap_or(4096) / stand::QUOTA_BLOCK;
        let kept = stand::Limits {
            blocks: limits.blocks.div_ceil(per_block) * per_block,
            ..limits
        };
        self.set.set(Some((project, kept)));
        Ok(())
    }

    fn limits(&self, _: BorrowedFd<'_>, project: u32) -> std::io::Result<stand::Limits> {
        match self.set.get() {
            Some((set, limits)) if set == project => Ok(stand::Limits {
                files: limits.files + self.skew,
                ..limits
            }),
            _ => Err(std::io::Error::from_raw_os_error(nix::libc::ESRCH)),
        }
    }

    fn block_size(&self, _: BorrowedFd<'_>) -> std::io::Result<u64> {
        Ok(self.block.unwrap_or(4096))
    }
}

/// **The folder's quota is set and read back** (Spec section 9): the
/// project's two hard limits are set as the declaration's, the bytes'
/// rounded down to the drive's granule, and read back equal on a drive that
/// rounds up to its block as XFS does, whatever its block size; a set that
/// fails, a read-back that differs, a block size out of shape, or a limit
/// that rounds to 0, which the kernel reads as none, refuses naming the
/// folder.
///
/// Perturbation: set the bytes in 512-byte blocks whatever the drive's
/// block, and the drives' read-back is larger than the limit set; skip the
/// read-back's comparison, and the skewed drive passes; set a zero limit,
/// and the bound of fewer bytes than a block is set.
#[test]
fn the_folder_quota_is_set_and_read_back() {
    let root = scratch("quota-set");
    let folder = territory(&root);
    let mut bounds = weaver_types::ShellConBounds::resolve(None);
    bounds.folder_bytes = 67_108_864 + 65_535;
    bounds.folder_files = 100_000;
    for block in [512, 4096, 65_536] {
        let drive = Drive {
            block: Some(block),
            ..Drive::default()
        };
        assert_eq!(
            set_folder_quota(&drive, folder.as_fd(), 4242, &bounds),
            Ok(()),
            "a drive of {block}-byte blocks"
        );
        let (project, kept) = drive.set.get().expect("the limits are kept");
        assert_eq!(project, 4242);
        assert!(
            kept.blocks * stand::QUOTA_BLOCK <= bounds.folder_bytes,
            "{block}"
        );
        assert_eq!(
            kept.blocks * stand::QUOTA_BLOCK % block.max(1024),
            0,
            "{block}"
        );
        assert_eq!(kept.files, 100_000);
    }
    let odd = Drive {
        block: Some(1000),
        ..Drive::default()
    };
    let why = set_folder_quota(&odd, folder.as_fd(), 4242, &bounds).unwrap_err();
    assert!(why.contains("block size of 1000"), "{why}");
    assert_eq!(
        odd.set.get(),
        None,
        "nothing is set on a drive out of shape"
    );
    let refused = Drive {
        refuses: true,
        ..Drive::default()
    };
    let why = set_folder_quota(&refused, folder.as_fd(), 4242, &bounds).unwrap_err();
    assert!(why.contains("does not set"), "{why}");
    let skewed = Drive {
        skew: 1,
        ..Drive::default()
    };
    let why = set_folder_quota(&skewed, folder.as_fd(), 4242, &bounds).unwrap_err();
    assert!(why.contains("reads back"), "{why}");
    for (bytes, files) in [(4095, 100_000), (67_108_864, 0)] {
        let mut zero = bounds;
        zero.folder_bytes = bytes;
        zero.folder_files = files;
        let drive = Drive::default();
        let why = set_folder_quota(&drive, folder.as_fd(), 4242, &zero).unwrap_err();
        assert!(why.contains("0 as no limit"), "{bytes} {files}: {why}");
        assert_eq!(drive.set.get(), None, "{bytes} {files}: nothing is set");
    }
}

pub(crate) const QUOTA: Stood = Stood {
    project: Ok(FOLDER_OWNER),
    xflags: FS_XFLAG_PROJINHERIT,
    enforced: Ok(true),
};

fn territory(root: &Path) -> OwnedFd {
    nix::fcntl::open(
        root,
        nix::fcntl::OFlag::O_RDONLY | nix::fcntl::OFlag::O_DIRECTORY,
        nix::sys::stat::Mode::empty(),
    )
    .unwrap()
}

fn own_account() -> Account {
    Account {
        uid: own_uid(),
        gid: own_gid(),
    }
}

/// **A folder in shape answers its descriptor and project id** (Spec
/// section 9): a directory at `shell-con/` beneath the territory, shell-con's
/// own, `0700`, with no access entry, on a project of its own.
///
/// Perturbation: answer the project as 0, and the folder refuses.
#[test]
fn a_folder_in_shape_answers_its_project() {
    let root = scratch("folder");
    std::fs::create_dir(root.join(FOLDER)).unwrap();
    std::fs::set_permissions(root.join(FOLDER), std::fs::Permissions::from_mode(0o700)).unwrap();
    let (folder, project) =
        judge_folder(territory(&root).as_fd(), own_account(), &QUOTA).expect("in shape");
    assert_eq!(project, own_uid(), "shell-con's uid");
    let stat = nix::sys::stat::fstat(folder.as_fd()).unwrap();
    let path = nix::sys::stat::stat(&root.join(FOLDER)).unwrap();
    assert_eq!((stat.st_dev, stat.st_ino), (path.st_dev, path.st_ino));
}

/// **A folder out of shape refuses, naming why** (Spec section 9): absent,
/// a link, a file, open to its group, another account's, on project 0, on a
/// project other than shell-con's uid, passing no project to what is made in it, on a drive that counts project
/// usage and enforces no limit, on one offering no project quota, or one
/// whose project does not read.
///
/// Perturbation: drop the mode's judgment, and the `0750` case passes;
/// drop the inherit flag's, and the flagless case passes; drop the
/// project's equality with shell-con's uid, and the other project's case
/// passes; take the quota's
/// presence for its enforcement, and the counted-only case passes.
#[test]
fn a_folder_out_of_shape_refuses() {
    let root = scratch("unfolded");
    let at = root.join(FOLDER);
    let judged = |account: Account, quota: &Stood| {
        judge_folder(territory(&root).as_fd(), account, quota).map(|(_, project)| project)
    };
    assert!(judged(own_account(), &QUOTA).is_err(), "absent");
    let elsewhere = root.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &at).unwrap();
    assert!(judged(own_account(), &QUOTA).is_err(), "a link");
    std::fs::remove_file(&at).unwrap();
    std::fs::write(&at, b"x").unwrap();
    assert!(judged(own_account(), &QUOTA).is_err(), "a file");
    std::fs::remove_file(&at).unwrap();
    std::fs::create_dir(&at).unwrap();
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o750)).unwrap();
    assert!(judged(own_account(), &QUOTA).is_err(), "0750");
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o700)).unwrap();
    let other = Account {
        uid: own_uid() + 1,
        gid: own_gid(),
    };
    assert!(judged(other, &QUOTA).is_err(), "another account's");
    for (case, quota, said) in [
        (
            "project 0",
            Stood {
                project: Ok(0),
                ..QUOTA
            },
            "project id 0",
        ),
        (
            "another project",
            Stood {
                project: Ok(own_uid() + 1),
                ..QUOTA
            },
            "not shell-con's uid",
        ),
        (
            "no inherit flag",
            Stood { xflags: 0, ..QUOTA },
            "FS_XFLAG_PROJINHERIT",
        ),
        (
            "counted, not enforced",
            Stood {
                enforced: Ok(false),
                ..QUOTA
            },
            "enforces no project limit",
        ),
        (
            "no project quota",
            Stood {
                enforced: Err(std::io::ErrorKind::NotFound),
                ..QUOTA
            },
            "offers no project quota",
        ),
        (
            "project unread",
            Stood {
                project: Err(std::io::ErrorKind::Unsupported),
                ..QUOTA
            },
            "does not read",
        ),
    ] {
        let why = judge_folder(territory(&root).as_fd(), own_account(), &quota)
            .map(|(_, project)| project)
            .expect_err(case);
        assert!(why.contains(said), "{case}: {why}");
    }
    assert_eq!(
        judged(own_account(), &QUOTA),
        Ok(own_uid()),
        "in shape at last"
    );
}

/// **A folder carrying an access entry refuses** (Spec section 9), even one
/// granting nothing: a named entry with no permission and an empty mask, so
/// the mode still reads `0700` and only the entry is out of shape.
///
/// Perturbation: drop the access entry's judgment, and the folder passes.
#[test]
fn a_folder_carrying_an_access_entry_refuses() {
    let root = scratch("acl");
    std::fs::create_dir(root.join(FOLDER)).unwrap();
    std::fs::set_permissions(root.join(FOLDER), std::fs::Permissions::from_mode(0o700)).unwrap();
    let folder = territory(&root.join(FOLDER));
    crate::lay_one_reader_fd(folder.as_fd(), 0o700, own_uid() + 1, 0)
        .expect("the scratch drive keeps access lists");
    assert_eq!(
        nix::sys::stat::fstat(folder.as_fd()).unwrap().st_mode & 0o7777,
        0o700,
        "only the entry is out of shape"
    );
    let why = judge_folder(territory(&root).as_fd(), own_account(), &QUOTA)
        .map(|(_, project)| project)
        .expect_err("refuses");
    assert!(why.contains("access-control entry"), "{why}");
}

/// **The two kernel structures are laid out as the kernel's headers lay
/// them**: `struct fsxattr` 28 bytes with the flags at 0 and the project id
/// at 12, and `struct fs_quota_statv` 160 bytes with its version at 0 and
/// its flags at 2; and an answer enforces limits by `FS_QUOTA_PDQ_ENFD`
/// alone, never by the accounting flag `FS_QUOTA_PDQ_ACCT` (`1 << 4`).
///
/// Perturbation: drop a padding member, and its size assertion fails.
#[test]
fn the_kernel_structures_are_laid_as_the_headers() {
    assert_eq!(std::mem::size_of::<Fsxattr>(), 28);
    assert_eq!(std::mem::offset_of!(Fsxattr, xflags), 0);
    assert_eq!(std::mem::offset_of!(Fsxattr, projid), 12);
    assert_eq!(std::mem::size_of::<QuotaStatV>(), 160);
    assert_eq!(std::mem::offset_of!(QuotaStatV, version), 0);
    assert_eq!(std::mem::offset_of!(QuotaStatV, flags), 2);
    assert!(limits_enforced(FS_QUOTA_PDQ_ENFD));
    assert!(
        !limits_enforced(1 << 4),
        "accounting alone enforces nothing"
    );
    assert_eq!(qcmd(Q_XGETQSTATV, PRJQUOTA), 0x0058_0802);
    assert_eq!(qcmd(Q_XGETQUOTA, PRJQUOTA), 0x0058_0302);
    assert_eq!(qcmd(Q_XSETQLIM, PRJQUOTA), 0x0058_0402);
    assert_eq!(std::mem::size_of::<FsDiskQuota>(), 112);
    assert_eq!(std::mem::offset_of!(FsDiskQuota, id), 4);
    assert_eq!(std::mem::offset_of!(FsDiskQuota, blk_hardlimit), 8);
    assert_eq!(std::mem::offset_of!(FsDiskQuota, ino_hardlimit), 24);
    let record = hard_limits(
        7,
        stand::Limits {
            blocks: 3,
            files: 5,
        },
    );
    assert_eq!(
        (record.version, record.flags, record.fieldmask, record.id),
        (1, 2, FS_DQ_BHARD | FS_DQ_IHARD, 7)
    );
    assert_eq!((record.blk_hardlimit, record.ino_hardlimit), (3, 5));
}

/// **The grant carries what the inventory judged** (`weaver-types-Spec`
/// section 2): the tools, the socket in the run directory's `shell-con/`, the
/// account's uid, the interpreter, the digest, and the clock maximum of the
/// resolved bounds, the answer bound beside it, and it stands in the shape the
/// gate's raise requires.
///
/// Perturbations: name the socket beside the folder, and the socket
/// assertion fails; fill any bound from another's, and its assertion fails.
#[test]
fn the_grant_carries_what_was_judged() {
    let root = scratch("grant");
    let judged = Judged {
        binary: PathBuf::from("/nonexistent/bin/weaver-shell-con"),
        python: Some(JudgedPython {
            interpreter: PathBuf::from("/nonexistent/lib/weaver-shell-con-python/bin/python3.10"),
            tree_sha256: "ab".repeat(32),
        }),
        account: Account { uid: 990, gid: 990 },
        folder: Arc::new(territory(&root)),
        project: 4242,
    };
    let mut bounds = weaver_types::ShellConBounds::resolve(None);
    bounds.clock_max_seconds = 77;
    let mut limits = weaver_types::ShellConBounds::resolve_python(None);
    limits.processes = 17;
    let grant = grant(
        names(&["run_python"]),
        Path::new("/nonexistent/run/weaver.run/a"),
        &judged,
        &bounds,
        &limits,
        1_024,
    );
    assert_eq!(grant.tools, names(&["run_python"]));
    assert_eq!(
        grant.socket,
        PathBuf::from("/nonexistent/run/weaver.run/a/shell-con/shell-con.sock")
    );
    assert_eq!(grant.uid, 990);
    let python = grant.python.as_ref().expect("run_python is elected");
    assert_eq!(
        python.interpreter,
        judged.python.as_ref().unwrap().interpreter
    );
    assert_eq!(python.tree_sha256, "ab".repeat(32));
    assert_eq!(
        (python.address_space_bytes, python.processes),
        (limits.address_space_bytes, 17)
    );
    assert_eq!(
        (python.open_files, python.file_size_bytes),
        (limits.open_files, limits.file_size_bytes)
    );
    assert_eq!(grant.clock_max_seconds, 77);
    assert_eq!(grant.answer_bytes, 1_024);
    assert!(grant.tools_in_shape() && grant.grants("run_python") && !grant.grants("write_file"));
}

/// **The socket folder is laid empty, `2750`, shell-con's and the agent's
/// group's** (Spec section 6, step 1): a stale one with entries in it is
/// removed first, and the run end's removal reads an absent folder as
/// removed. The suite's own uid and gid stand for the two accounts.
///
/// Perturbation: skip the stale folder's removal, and the lay refuses at
/// its `mkdir`.
#[test]
fn the_socket_folder_is_laid_empty_at_2750() {
    let root = scratch("socket-folder");
    let stale = root.join(SOCKET_FOLDER);
    std::fs::create_dir_all(stale.join("left/deeper")).unwrap();
    std::fs::write(stale.join(SOCKET), b"stale").unwrap();
    lay_socket_folder(&root, own_uid(), own_gid()).expect("laid");
    assert_eq!(
        socket_folder_shape(&root).unwrap(),
        (own_uid(), own_gid(), SOCKET_FOLDER_MODE)
    );
    assert_eq!(std::fs::read_dir(&stale).unwrap().count(), 0, "laid empty");
    remove_socket_folder(&root).expect("removed");
    assert!(std::fs::symlink_metadata(&stale).is_err());
    remove_socket_folder(&root).expect("an absent folder reads as removed");
}
