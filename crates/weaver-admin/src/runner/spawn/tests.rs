use super::*;
use std::os::fd::AsFd;

/// **The secure bits are the ones the runner's step 4 reads**
/// (`weaver-runner-Spec` section 4): `SECBIT_NOROOT` (`0x1`) and
/// `SECBIT_NO_CAP_AMBIENT_RAISE` (`0x40`) with their locks (`0x2`, `0x80`)
/// and `SECBIT_KEEP_CAPS`'s lock (`0x20`), and `SECBIT_KEEP_CAPS` itself
/// (`0x10`) clear.
///
/// Perturbation: set `SECBIT_KEEP_CAPS`, and the clear bit's assertion fails.
#[test]
fn the_secure_bits_are_the_runners() {
    assert_eq!(SECURE_BITS, 0xe3);
    assert_eq!(SECURE_BITS & nix::libc::SECBIT_KEEP_CAPS, 0);
}

/// A child standing in for the runner: `sh -c script`, its output piped.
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
        Readiness::Word("bind", "the runner's socket")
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
/// report from inside. The folder's file reads at `/run/work`, the socket
/// folder's at `/run/serve`, `/run` refuses a write, `/run/work`, `/tmp`
/// and `/dev/shm` are `noexec,nosuid,nodev`, `/tmp` carries its declared
/// size, and every capability set reads empty.
///
/// Run: `unshare --map-root-user --mount <test binary> --ignored --exact
/// runner::spawn::tests::userns_the_namespace_and_credentials_are_laid`.
///
/// Perturbation: drop the read-only remount, and the write to `/run`
/// succeeds; drop the bounding set's clearing, and `CapBnd` reads full.
#[test]
#[ignore = "runs as root over a user namespace"]
fn userns_the_namespace_and_credentials_are_laid() {
    use std::os::unix::process::CommandExt;
    let root = crate::runner::tests::scratch("userns-ns");
    let folder_path = root.join("folder");
    let sockets_path = root.join("sockets");
    std::fs::create_dir(&folder_path).unwrap();
    std::fs::create_dir(&sockets_path).unwrap();
    std::fs::write(folder_path.join("kept"), "in the folder").unwrap();
    std::fs::write(sockets_path.join("marker"), "in the socket folder").unwrap();
    let open = |path: &Path| {
        nix::fcntl::open(
            path,
            nix::fcntl::OFlag::O_PATH | nix::fcntl::OFlag::O_DIRECTORY,
            nix::sys::stat::Mode::empty(),
        )
        .unwrap()
    };
    let (folder, sockets) = (open(&folder_path), open(&sockets_path));
    let mut bounds = weaver_types::RunnerBounds::resolve(None);
    bounds.tmp_bytes = 67_108_864;
    let namespace = Namespace::new(folder.as_fd(), sockets.as_fd(), &bounds);
    let last_cap = last_cap().unwrap();
    let script = concat!(
        "cat /run/work/kept; echo; cat /run/serve/marker; echo; ",
        "if touch /run/x 2>/dev/null; then echo run-writable; else echo run-read-only; fi; ",
        "grep -E ' /run/work | /tmp | /dev/shm ' /proc/self/mountinfo; ",
        "grep -E '^Cap(Inh|Prm|Eff|Bnd|Amb)' /proc/self/status; ",
        "df -B1 /tmp | tail -1",
    );
    let mut command = std::process::Command::new("/bin/sh");
    command.arg("-c").arg(script);
    // SAFETY: the two steps are async-signal-safe.
    unsafe {
        command.pre_exec(move || {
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
    assert!(out.contains("in the folder"), "{out}");
    assert!(out.contains("in the socket folder"), "{out}");
    assert!(out.contains("run-read-only"), "{out}");
    for target in [" /run/work ", " /tmp ", " /dev/shm "] {
        // The last line for a target is the mount on top: a mount laid
        // over the host's lists after it.
        let line = out
            .lines()
            .filter(|line| line.contains(target))
            .last()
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
}
