//! shell-con's deployment (`weaver-admin-Spec` sections 4, 6 and 9), run
//! plain, as the suite's uid.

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

/// A store laid as `create-agent.sh` lays it, beneath a scratch territory.
fn laid_store(tag: &str) -> (crate::scratch::Scratch, PathBuf) {
    let root = scratch(tag);
    let at = root.join(FOLDER);
    std::fs::create_dir(&at).unwrap();
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o700)).unwrap();
    (root, at)
}

/// **A store in shape answers its descriptor** (Spec section 9): a
/// directory at `shell-con/` beneath the territory, shell-con's own, `0700`,
/// with no access entry, empty as it is made and then with the two folders
/// shell-con makes in it.
///
/// Perturbation: take `files` or `lists` out of the names a store may hold,
/// and the second judgment refuses.
#[test]
fn a_store_in_shape_answers_its_descriptor() {
    let (root, at) = laid_store("store");
    let judge = || judge_store(territory(&root).as_fd(), own_account());
    let store = judge().expect("in shape, empty");
    let stat = nix::sys::stat::fstat(store.as_fd()).unwrap();
    let path = nix::sys::stat::stat(&at).unwrap();
    assert_eq!((stat.st_dev, stat.st_ino), (path.st_dev, path.st_ino));
    for name in ["files", "lists"] {
        std::fs::create_dir(at.join(name)).unwrap();
    }
    judge().expect("in shape, in use");
}

/// **A store that holds anything beside `files/` and `lists/` refuses,
/// naming it, and nothing is removed** (Spec section 9): an earlier build
/// kept the folder itself there, and no old layout is carried on.
///
/// Perturbation: drop the listing's judgment, and every case is judged in
/// shape.
#[test]
fn a_store_holding_anything_else_refuses_naming_it() {
    for (tag, name, folder) in [
        ("store-file", "notes.txt", false),
        ("store-hidden", ".profile", false),
        ("store-folder", "project", true),
    ] {
        let (root, at) = laid_store(tag);
        for held in ["files", "lists"] {
            std::fs::create_dir(at.join(held)).unwrap();
        }
        let other = at.join(name);
        match folder {
            true => std::fs::create_dir(&other).unwrap(),
            false => std::fs::write(&other, b"an earlier build's").unwrap(),
        }
        let why = judge_store(territory(&root).as_fd(), own_account()).expect_err(name);
        assert!(why.starts_with(&format!("holds {name}, ")), "{why}");
        assert!(why.contains("no old layout is carried on"), "{why}");
        assert!(other.exists(), "nothing is removed");
    }
}

/// **A store out of shape refuses, naming why** (Spec section 9): absent, a
/// link, a file, open to its group, or another account's.
///
/// Perturbation: drop the mode's judgment, and the `0750` case passes.
#[test]
fn a_store_out_of_shape_refuses() {
    let root = scratch("unstored");
    let at = root.join(FOLDER);
    let judged =
        |account: Account| judge_store(territory(&root).as_fd(), account).map(|_descriptor| ());
    assert!(judged(own_account()).is_err(), "absent");
    let elsewhere = root.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &at).unwrap();
    assert!(judged(own_account()).is_err(), "a link");
    std::fs::remove_file(&at).unwrap();
    std::fs::write(&at, b"x").unwrap();
    assert!(judged(own_account()).is_err(), "a file");
    std::fs::remove_file(&at).unwrap();
    std::fs::create_dir(&at).unwrap();
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o750)).unwrap();
    assert!(judged(own_account()).is_err(), "0750");
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o700)).unwrap();
    let other = Account {
        uid: own_uid() + 1,
        gid: own_gid(),
    };
    assert!(judged(other).is_err(), "another account's");
    assert_eq!(judged(own_account()), Ok(()), "in shape at last");
}

/// **A store carrying an access entry refuses** (Spec section 9), even one
/// granting nothing: a named entry with no permission and an empty mask, so
/// the mode still reads `0700` and only the entry is out of shape.
///
/// Perturbation: drop the access entry's judgment, and the store passes.
#[test]
fn a_store_carrying_an_access_entry_refuses() {
    let (root, at) = laid_store("acl");
    let store = territory(&at);
    crate::lay_one_reader_fd(store.as_fd(), 0o700, own_uid() + 1, 0)
        .expect("the scratch drive keeps access lists");
    assert_eq!(
        nix::sys::stat::fstat(store.as_fd()).unwrap().st_mode & 0o7777,
        0o700,
        "only the entry is out of shape"
    );
    let why = judge_store(territory(&root).as_fd(), own_account()).expect_err("refuses");
    assert!(why.contains("access-control entry"), "{why}");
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
        store: Arc::new(territory(&root)),
    };
    let mut bounds = weaver_types::ShellConBounds::resolve(None);
    bounds.clock_max_seconds = 77;
    let mut limits = weaver_types::ShellConBounds::resolve_python(None);
    limits.processes = 17;
    let mut bash_limits = weaver_types::ShellConBounds::resolve_bash(None);
    bash_limits.processes = 19;
    let grant = grant(
        names(&["run_python"]),
        Path::new("/nonexistent/run/weaver.run/a"),
        &judged,
        &bounds,
        &bash_limits,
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
    assert_eq!(grant.bash, None, "bash is not among the tools");
}

/// **The grant holds `bash` exactly where `bash` is among its tools**
/// (`weaver-types-Spec` section 2): the four limits of `[shell-con.bash]` as
/// resolved, each its own and none Python's.
///
/// Perturbations: author `bash` whatever the tools are, or never, and a row
/// fails; fill any of its limits from Python's, and its assertion fails.
#[test]
fn the_grants_bash_stands_exactly_with_its_tool() {
    let root = scratch("grant-bash");
    let judged = Judged {
        binary: PathBuf::from("/nonexistent/bin/weaver-shell-con"),
        python: None,
        account: Account { uid: 990, gid: 990 },
        store: Arc::new(territory(&root)),
    };
    let bash_limits = weaver_types::ResolvedProgramBounds {
        address_space_bytes: 268_435_456,
        processes: 16,
        open_files: 64,
        file_size_bytes: 1_048_576,
    };
    let limits = weaver_types::ShellConBounds::resolve_python(None);
    let granted = |tools: &[&str]| {
        grant(
            names(tools),
            Path::new("/nonexistent/run/weaver.run/a"),
            &judged,
            &weaver_types::ShellConBounds::resolve(None),
            &bash_limits,
            &limits,
            1_024,
        )
        .bash
    };
    let expected = weaver_types::BashGrant {
        address_space_bytes: 268_435_456,
        processes: 16,
        open_files: 64,
        file_size_bytes: 1_048_576,
    };
    assert_eq!(granted(&["bash"]), Some(expected.clone()));
    assert_eq!(granted(&["write_file", "bash"]), Some(expected));
    assert_eq!(granted(&["write_file"]), None);
    assert_eq!(granted(&["run_python", "write_file"]), None);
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
