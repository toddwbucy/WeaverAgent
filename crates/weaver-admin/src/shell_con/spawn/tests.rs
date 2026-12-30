use super::*;
use std::os::fd::AsFd;

/// **The secure bits are the ones shell-con's step 4 reads**
/// (`weaver-shell-con-Spec` section 4): `SECBIT_NOROOT` (`0x1`) and
/// `SECBIT_NO_CAP_AMBIENT_RAISE` (`0x40`) with their locks (`0x2`, `0x80`)
/// and `SECBIT_KEEP_CAPS`'s lock (`0x20`), and `SECBIT_KEEP_CAPS` itself
/// (`0x10`) clear.
///
/// Perturbation: set `SECBIT_KEEP_CAPS`, and the clear bit's assertion fails.
#[test]
fn the_secure_bits_are_the_shell_cons() {
    assert_eq!(SECURE_BITS, 0xe3);
    assert_eq!(SECURE_BITS & nix::libc::SECBIT_KEEP_CAPS, 0);
}

/// A child standing in for shell-con: `sh -c script`, its output piped.
fn standing_in(script: &str) -> std::process::Child {
    std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("sh spawns")
}

/// **The readiness wait** (contract section 8.4): `ready` stands; a word
/// names its check; output that closes first is the exit, with its status;
/// silence past the bound is the bound's end; an endless line is out of
/// shape.
///
/// Perturbation: read the line as ready on any newline, and the word's case
/// stands; ignore the bound, and the silent case hangs past its assertion.
#[test]
fn the_readiness_wait_reads_one_line_within_its_bound() {
    let bound = Duration::from_secs(5);
    let mut child = standing_in("printf 'ready\\n'; sleep 2");
    assert_eq!(wait_ready(&mut child, bound), Readiness::Ready);
    let _ = child.kill();
    let _ = child.wait();
    let mut child = standing_in("printf 'bind\\n'; exit 2");
    assert_eq!(
        wait_ready(&mut child, bound),
        Readiness::Word("bind", "shell-con's socket")
    );
    let _ = child.wait();
    let mut child = standing_in("exit 3");
    assert_eq!(wait_ready(&mut child, bound), Readiness::Exited(Some(3)));
    let mut child = standing_in("sleep 5");
    let started = Instant::now();
    assert_eq!(
        wait_ready(&mut child, Duration::from_millis(300)),
        Readiness::Bound
    );
    assert!(started.elapsed() < Duration::from_secs(2));
    let _ = child.kill();
    let _ = child.wait();
    let mut child = standing_in("head -c 200 /dev/zero | tr '\\0' x; sleep 2");
    assert_eq!(wait_ready(&mut child, bound), Readiness::OutOfShape);
    let _ = child.kill();
    let _ = child.wait();
}

/// **The namespace and the credentials, laid in a user namespace**
/// (contract section 8.1, steps 2 and 3): run as root over a user namespace
/// with its own mount namespace (`unshare --map-root-user --mount`), so the
/// clone of a mount is permitted as it is to root, the instrument forks a
/// child that lays the
/// namespace and clears the capabilities under the secure bits, staying uid
/// 0, then execs `sh` to
/// report from inside. The store's file reads at `/run/store`, the socket
/// folder's at `/run/serve`, `/run` refuses a write, `/run/work` is an
/// empty tmpfs of its declared size and inodes, `/run/work`,
/// `/run/store`, `/tmp` and `/dev/shm` are `noexec,nosuid,nodev`, `/tmp`
/// carries its declared size, and every capability set reads empty.
///
/// **The folder's tmpfs is mounted here without `noswap`**, which the
/// kernel takes from real root alone, as no mapped root is. Its data's bytes
/// are `stand::tests`', and only a live session shows the mount with
/// `noswap` in force.
///
/// Run: `unshare --map-root-user --mount <test binary> --ignored --exact
/// shell_con::spawn::tests::userns_the_namespace_and_credentials_are_laid`.
///
/// The child raises its inheritable set before the namespace is laid, so
/// the clearing of it is shown, not assumed.
///
/// Perturbation: drop the read-only remount, and the write to `/run`
/// succeeds; drop the bounding set's clearing, and `CapBnd` reads full;
/// drop the inheritable set's clearing, and `CapInh` reads `CAP_CHOWN`.
#[test]
#[ignore = "runs as root over a user namespace"]
fn userns_the_namespace_and_credentials_are_laid() {
    use std::os::unix::process::CommandExt;
    let root = crate::shell_con::tests::scratch("userns-ns");
    let store_path = root.join("store");
    let sockets_path = root.join("sockets");
    std::fs::create_dir(&store_path).unwrap();
    std::fs::create_dir(&sockets_path).unwrap();
    std::fs::write(store_path.join("kept"), "in the store").unwrap();
    std::fs::write(sockets_path.join("marker"), "in the socket folder").unwrap();
    let open = |path: &Path| {
        nix::fcntl::open(
            path,
            nix::fcntl::OFlag::O_PATH | nix::fcntl::OFlag::O_DIRECTORY,
            nix::sys::stat::Mode::empty(),
        )
        .unwrap()
    };
    let (store, sockets) = (open(&store_path), open(&sockets_path));
    let mut bounds = weaver_types::ShellConBounds::resolve(None);
    bounds.tmp_bytes = 67_108_864;
    bounds.folder_bytes = 134_217_728;
    bounds.folder_files = 1000;
    let mut namespace = Namespace::new(store.as_fd(), sockets.as_fd(), &bounds, 0, 0);
    let work = namespace.work.to_str().unwrap().to_string();
    namespace.work = CString::new(work.strip_suffix(",noswap").expect("noswap is asked")).unwrap();
    let last_cap = last_cap().unwrap();
    let script = concat!(
        "cat /run/store/kept; echo; cat /run/serve/marker; echo; ",
        "echo \"work holds [$(ls -A /run/work)]\"; stat -f -c 'work files %c' /run/work; ",
        "echo \"work bytes $(df -B1 --output=size /run/work | tail -1)\"; ",
        "if touch /run/x 2>/dev/null; then echo run-writable; else echo run-read-only; fi; ",
        "grep -E ' /run/work | /run/store | /tmp | /dev/shm ' /proc/self/mountinfo; ",
        "grep -E '^Cap(Inh|Prm|Eff|Bnd|Amb)' /proc/self/status; ",
        "df -B1 /tmp | tail -1",
    );
    let mut command = std::process::Command::new("/bin/sh");
    command.arg("-c").arg(script);
    // SAFETY: the two steps are async-signal-safe.
    unsafe {
        command.pre_exec(move || {
            let (header, mut data) = capget()?;
            // CAP_CHOWN, capability 0 (`linux/capability.h`).
            data[0].inheritable |= 1;
            capset(header, data, b"the instrument's inheritable set")?;
            lay_namespace(&namespace)?;
            clear_capabilities(last_cap)?;
            // `setgroups` is denied in an unprivileged user namespace, so
            // the drop's three calls are the root lane's; uid 0 under the
            // secure bits still execs with every set empty.
            step(nix::libc::setresuid(0, 0, 0), b"setresuid")?;
            Ok(())
        });
    }
    let output = command.output().expect("the child runs");
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{out}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(out.contains("in the store"), "{out}");
    assert!(out.contains("work holds []"), "{out}");
    assert!(out.contains("work files 1001"), "{out}");
    let bytes = out
        .lines()
        .find_map(|line| line.strip_prefix("work bytes "))
        .map(str::trim);
    assert_eq!(bytes, Some("134217728"), "{out}");
    assert!(out.contains("in the socket folder"), "{out}");
    assert!(out.contains("run-read-only"), "{out}");
    for target in [" /run/work ", " /run/store ", " /tmp ", " /dev/shm "] {
        // The last line for a target is the mount on top: a mount laid
        // over the host's lists after it.
        let line = out
            .lines()
            .rfind(|line| line.contains(target))
            .unwrap_or_else(|| panic!("{target} is mounted: {out}"));
        for flag in ["nosuid", "nodev", "noexec"] {
            assert!(line.contains(flag), "{target} {flag}: {line}");
        }
    }
    for set in ["CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb"] {
        let line = out.lines().find(|line| line.starts_with(set)).unwrap();
        assert!(line.ends_with("0000000000000000"), "{line}");
    }
    let size: u64 = out
        .lines()
        .last()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|size| size.parse().ok())
        .unwrap();
    assert_eq!(size, 67_108_864, "{out}");
    // **A refused folder's mount fails the start, with no second try without
    // `noswap`**: the data as the start step builds it, which the kernel
    // refuses to this mapped root.
    let namespace = Namespace::new(store.as_fd(), sockets.as_fd(), &bounds, 0, 0);
    let mut command = std::process::Command::new("/bin/true");
    // SAFETY: the step is async-signal-safe.
    unsafe {
        command.pre_exec(move || lay_namespace(&namespace));
    }
    let refused = command.output().expect_err("the folder's tmpfs is refused");
    assert_eq!(refused.raw_os_error(), Some(nix::libc::EINVAL), "{refused}");
}

/// **The socket folder is judged on the descriptor that is cloned** (Spec
/// section 6, step 1): laid as the start step lays it, it opens; another
/// mode, another owner's, another group's, a link or a file refuses, naming
/// what it is.
///
/// Perturbation: drop the judgment, and the `2770` folder opens.
#[test]
fn the_socket_folder_is_judged_as_it_opens() {
    use std::os::unix::fs::PermissionsExt;
    let root = crate::shell_con::tests::scratch("sockets-judged");
    let (uid, gid) = (
        nix::unistd::geteuid().as_raw(),
        nix::unistd::getegid().as_raw(),
    );
    let at = root.join(crate::shell_con::SOCKET_FOLDER);
    crate::shell_con::lay_socket_folder(&root, uid, gid).unwrap();
    assert!(open_sockets(&root, uid, gid).is_ok(), "laid in shape");
    let why = open_sockets(&root, uid + 1, gid).unwrap_err();
    assert!(why.contains("not shell-con's"), "{why}");
    let why = open_sockets(&root, uid, gid + 1).unwrap_err();
    assert!(why.contains("not shell-con's"), "{why}");
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o2770)).unwrap();
    let why = open_sockets(&root, uid, gid).unwrap_err();
    assert!(why.contains("mode 2770"), "{why}");
    std::fs::remove_dir(&at).unwrap();
    let elsewhere = root.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &at).unwrap();
    assert!(open_sockets(&root, uid, gid).is_err(), "a link");
    std::fs::remove_file(&at).unwrap();
    std::fs::write(&at, b"x").unwrap();
    assert!(open_sockets(&root, uid, gid).is_err(), "a file");
}
