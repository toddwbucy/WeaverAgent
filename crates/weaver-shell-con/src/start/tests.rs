use super::*;
use crate::scratch::Scratch;

#[test]
fn the_capability_sets_must_each_be_empty() {
    let zero = "0000000000000000";
    let status = |bnd: &str| {
        format!(
            "CapInh:\t{zero}\nCapPrm:\t{zero}\nCapEff:\t{zero}\nCapBnd:\t{bnd}\nCapAmb:\t{zero}\n"
        )
    };
    assert!(judge_capabilities(&status(zero)).is_ok());
    assert!(
        judge_capabilities(&status("000001ffffffffff"))
            .unwrap_err()
            .contains("CapBnd")
    );
    assert!(judge_capabilities(&status("zz")).is_err());
    assert!(
        judge_capabilities("CapInh:\t0\n")
            .unwrap_err()
            .contains("CapPrm is not")
    );
}

#[test]
fn the_secure_bits_are_contract_eight_one_s() {
    assert!(judge_securebits(SECURE_BITS).is_ok());
    assert!(judge_securebits(SECURE_BITS | libc::SECBIT_NO_SETUID_FIXUP).is_ok());
    assert!(judge_securebits(SECURE_BITS | libc::SECBIT_KEEP_CAPS).is_err());
    for bit in [
        libc::SECBIT_NOROOT,
        libc::SECBIT_NOROOT_LOCKED,
        libc::SECBIT_NO_CAP_AMBIENT_RAISE,
        libc::SECBIT_NO_CAP_AMBIENT_RAISE_LOCKED,
        libc::SECBIT_KEEP_CAPS_LOCKED,
    ] {
        assert!(judge_securebits(SECURE_BITS & !bit).is_err(), "{bit:#x}");
    }
    assert!(judge_securebits(0).is_err());
}

fn word(scratch: &Scratch) -> &'static str {
    scratch
        .start_in_thread()
        .expect_err("the start refuses")
        .0
        .word()
}

/// **The start's first five steps refuse in order, each with its word, each
/// fact stood in.** The Landlock ABI is the kernel's own answer, which on
/// this machine passes the floor. Perturbation: drop any check and the next
/// step's word answers in its place.
#[test]
fn the_first_steps_refuse_with_their_words() {
    let mut scratch = Scratch::plain();
    assert_eq!(word(&scratch), "cgroup", "every fact before step 5 stands");
    let refused = scratch.start_in_thread().err().unwrap().1;
    assert!(refused.contains("not on a cgroup2 filesystem"), "{refused}");
    scratch.set("--python-processes", "15");
    assert_eq!(word(&scratch), "vector");
    scratch.set("--python-processes", "4096");
    let status = std::fs::read_to_string(&scratch.layout.status).unwrap();
    std::fs::write(
        &scratch.layout.status,
        status.replace("CapEff:\t0000000000000000", "CapEff:\t0000000000000400"),
    )
    .unwrap();
    assert_eq!(word(&scratch), "capabilities");
    std::fs::write(&scratch.layout.status, &status).unwrap();
    scratch.layout.securebits = Some(0);
    assert_eq!(word(&scratch), "secure_bits");
    scratch.layout.securebits = Some(SECURE_BITS);
    let exe = scratch.prefix.exe();
    let missing = std::thread::spawn(move || {
        start(&[], Some(&exe), 1, Layout::fixed(), None)
            .err()
            .unwrap()
            .0
    })
    .join()
    .unwrap();
    assert_eq!(missing, Word::Vector);
    let none = std::thread::spawn(|| start(&[], None, 1, Layout::fixed(), None).err().unwrap().0)
        .join()
        .unwrap();
    assert_eq!(none, Word::Vector);
}

/// A refusal writes its word in place of `ready` and one line to the log, and
/// exits 2.
#[test]
fn a_refusal_writes_its_word_and_its_line_and_exits_two() {
    let scratch = Scratch::plain();
    let (args, exe, layout) = (scratch.argv(), scratch.prefix.exe(), scratch.layout.clone());
    let (code, out, log) = std::thread::spawn(move || {
        let out = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        struct Shared(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl Write for Shared {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut log = Vec::new();
        let code = run_as(
            &args,
            Some(&exe),
            crate::scratch::SHELL_CON_UID,
            layout,
            None,
            Box::new(Shared(out.clone())),
            &mut log,
        );
        let out = out.lock().unwrap().clone();
        (code, out, log)
    })
    .join()
    .unwrap();
    assert_eq!(code, 2);
    assert_eq!(out, b"cgroup\n");
    let log = String::from_utf8(log).unwrap();
    assert!(
        log.starts_with("weaver-shell-con: refused cgroup: "),
        "{log}"
    );
    assert_eq!(log.lines().count(), 1);
}

#[test]
fn a_log_line_is_ascii_and_bounded() {
    let mut log = Vec::new();
    log_line(&mut log, &format!("a\u{e9}\nb{}", "x".repeat(5000)));
    assert_eq!(log.len(), 4096);
    assert!(log.starts_with(b"a??bxxx"));
    assert_eq!(log.last(), Some(&b'\n'));
}

/// **Steps 6 to 11 refuse with their words**, each fact broken in a scratch
/// shell-con beneath the delegated scope (a cgroup instrument: run under
/// `systemd-run --user --scope -p Delegate=yes`). Perturbation: drop any
/// check and the start stands, or the next step's word answers.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn the_later_steps_refuse_with_their_words() {
    let stood = Scratch::delegated();
    assert_eq!(
        stood.start_in_thread().map_err(|(w, why)| (w.word(), why)),
        Ok(())
    );
    assert_eq!(
        std::fs::read_to_string(&stood.layout.oom_score_adj)
            .unwrap()
            .lines()
            .next(),
        Some("500"),
        "step 6 writes the shortage standing"
    );
    use std::os::unix::fs::PermissionsExt;
    let socket = std::fs::metadata(stood.layout.socket()).unwrap();
    assert_eq!(
        socket.permissions().mode() & 0o777,
        0o660,
        "the socket is 0660"
    );

    let mut oom = Scratch::delegated();
    oom.layout.oom_score_adj = oom.layout.work.clone();
    assert_eq!(word(&oom), "oom_score");

    let closure = Scratch::delegated();
    closure.prefix.write_lib(
        "weaver-shell-con-python.manifest",
        "# weaver shell-con interpreter 1\n",
        0o644,
    );
    assert_eq!(word(&closure), "closure");

    let folder = Scratch::delegated();
    std::fs::remove_dir(&folder.layout.shm).unwrap();
    std::fs::write(&folder.layout.shm, b"").unwrap();
    assert_eq!(word(&folder), "folder");
    let mut device = Scratch::delegated();
    device.layout.urandom = std::path::PathBuf::from("/dev/zero");
    assert_eq!(word(&device), "folder");

    // The store that does not open, and each way `keep` does not.
    let store = Scratch::delegated();
    std::fs::remove_dir(store.store()).unwrap();
    assert_eq!(word(&store), "store");
    std::fs::write(store.store(), b"").unwrap();
    assert_eq!(word(&store), "store");
    let keep = Scratch::delegated();
    std::fs::remove_file(keep.keep()).unwrap();
    assert_eq!(word(&keep), "store");
    std::fs::create_dir(keep.keep()).unwrap();
    assert_eq!(word(&keep), "store");
    let taken = Scratch::delegated();
    std::fs::write(taken.store().join("files"), b"").unwrap();
    assert_eq!(word(&taken), "store");

    let bind = Scratch::delegated();
    std::fs::write(bind.layout.socket(), b"not a socket").unwrap();
    let refused = bind
        .start_in_thread()
        .expect_err("a file at the socket refuses");
    assert_eq!(refused.0.word(), "bind");
    assert!(refused.1.contains("is not a socket"), "{}", refused.1);

    // A socket standing from an earlier start is removed and bound again.
    let again = Scratch::delegated();
    assert!(again.start_in_thread().is_ok());
    assert!(again.layout.socket().exists());
    assert!(
        again.start_in_thread().is_ok(),
        "the standing socket is replaced"
    );

    // A request/ with no memory controller, so with no limit, refuses cgroup:
    // it has no memory.events to read.
    let unlimited = Scratch::delegated();
    let shell_con = unlimited.cgroup.as_ref().unwrap().request();
    let shell_con = shell_con.parent().unwrap();
    std::fs::write(shell_con.join("cgroup.subtree_control"), "-memory").unwrap();
    let refused = unlimited.start_in_thread().err().unwrap();
    assert_eq!(refused.0.word(), "cgroup");
    assert!(refused.1.contains("memory.events"), "{}", refused.1);

    // A request/ that is not empty refuses cgroup: a sleeper moved in, and
    // killed with the scratch cgroup when it drops.
    let populated = Scratch::delegated();
    let mut sleeper = std::process::Command::new("sleep")
        .arg("60")
        .spawn()
        .unwrap();
    let request = populated.cgroup.as_ref().unwrap().request();
    std::fs::write(request.join("cgroup.procs"), sleeper.id().to_string()).unwrap();
    let refused = populated.start_in_thread().err().unwrap();
    assert_eq!(refused.0.word(), "cgroup");
    assert!(refused.1.contains("is not empty"), "{}", refused.1);
    let _ = sleeper.kill();
    let _ = sleeper.wait();
}

/// **Step 7 judges the shell's two files and step 8 opens the folder of
/// names, each only where `bash` is elected** (section 4).
///
/// Perturbations: judge one file alone; open the folder of names for every
/// start, and the start without it refuses; do not open it where `bash` is
/// elected, and the start stands without it.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn the_shells_files_and_names_are_judged_where_bash_is_elected() {
    use std::os::unix::fs::PermissionsExt;
    let shell = |tools| {
        let mut scratch = Scratch::delegated();
        scratch.elect_bash(tools);
        if !tools.contains("run_python") {
            scratch.drop_python();
        }
        scratch
    };
    let stood = shell("run_python,bash,write_file");
    assert_eq!(
        stood.start_in_thread().map_err(|(w, why)| (w.word(), why)),
        Ok(())
    );
    for file in [
        |s: &Scratch| s.prefix.bash(),
        |s: &Scratch| s.prefix.busybox(),
    ] {
        let writable = shell("bash");
        let path = file(&writable);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o775)).unwrap();
        let (word, why) = writable.start_in_thread().err().unwrap();
        assert_eq!(word.word(), "closure", "{why}");
        assert!(why.starts_with(path.to_str().unwrap()), "{why}");
    }
    let unnamed = shell("bash");
    std::fs::remove_dir_all(&unnamed.layout.names).unwrap();
    assert_eq!(word(&unnamed), "folder");
    std::fs::write(&unnamed.layout.names, b"").unwrap();
    assert_eq!(word(&unnamed), "folder");
    let without = Scratch::delegated();
    std::fs::remove_dir(&without.layout.names).unwrap();
    assert_eq!(
        without
            .start_in_thread()
            .map_err(|(w, why)| (w.word(), why)),
        Ok(())
    );
}
