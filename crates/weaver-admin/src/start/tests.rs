use super::*;

pub(crate) fn scratch(tag: &str) -> crate::scratch::Scratch {
    let path =
        std::env::temp_dir().join(format!("weaver-admin-start-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    crate::scratch::Scratch(path)
}

/// A child holding the run lock's description, as a constituent does:
/// `sleep` started with the description at the run lock's number.
pub(crate) fn holding_child(lock: &RunLock) -> std::process::Child {
    use std::os::unix::process::CommandExt;
    // A high copy, so the source is never the target number itself.
    // SAFETY: F_DUPFD_CLOEXEC on a descriptor the lock owns.
    let high = unsafe { nix::libc::fcntl(lock.raw(), nix::libc::F_DUPFD_CLOEXEC, 100) };
    assert!(high >= 100);
    let mut command = std::process::Command::new("/bin/sleep");
    command.arg("30");
    // SAFETY: dup2 is async-signal-safe and clears the flag at the target.
    unsafe {
        command.pre_exec(move || {
            if nix::libc::dup2(high, RUN_LOCK_FD) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = command.spawn().expect("the stand-in constituent");
    // SAFETY: closing the parent's high copy.
    unsafe { nix::libc::close(high) };
    child
}

/// **The run lock is held while any constituent holds the description,
/// and found by the scan**, per section 3: the invocation takes it,
/// forks a holder and lets its own copy go, and the lock still reads held,
/// a second take refuses, the scan names the holder, and the escalation
/// ends it and answers once the lock is free. Perturbation: take the lock
/// with `F_SETLK`, a classic lock, and the child never holds it, so the
/// lock reads free the moment the invocation's copy closes.
#[test]
fn the_run_lock_outlives_its_taker_and_the_escalation_ends_its_holder() {
    if crate::test_isolation::isolated!(
        the_run_lock_outlives_its_taker_and_the_escalation_ends_its_holder
    ) {
        return;
    }
    let dir = scratch("run-lock");
    let lock = take_run_lock(dir.0.as_path())
        .unwrap()
        .expect("a free lock is taken");
    let mut child = holding_child(&lock);
    drop(lock);
    assert!(
        run_lock_held(dir.0.as_path()).unwrap(),
        "the child holds it"
    );
    assert!(
        take_run_lock(dir.0.as_path()).unwrap().is_none(),
        "a second take refuses while a constituent stands"
    );
    // The expected constituent is found at the run lock's descriptor.
    let found = holders(dir.0.as_path());
    assert_eq!(
        found,
        vec![Holder {
            pid: child.id() as i32,
            fd: RUN_LOCK_FD
        }]
    );
    escalate_within(
        dir.0.as_path(),
        Duration::from_secs(5),
        Duration::from_secs(5),
    )
    .expect("the escalation ends the holder");
    assert!(!run_lock_held(dir.0.as_path()).unwrap());
    let _ = child.wait();
    assert!(
        take_run_lock(dir.0.as_path()).unwrap().is_some(),
        "and the lock is free"
    );
}

/// **The escalation reaches `SIGKILL` for a holder that ignores
/// `SIGTERM`.** Perturbation: send `SIGTERM` in both rounds and the
/// holder survives, refusing `WorkerWouldNotExit`.
#[test]
fn the_escalation_kills_a_holder_that_ignores_term() {
    if crate::test_isolation::isolated!(the_escalation_kills_a_holder_that_ignores_term) {
        return;
    }
    use std::os::unix::process::CommandExt;
    let dir = scratch("ignores-term");
    let lock = take_run_lock(dir.0.as_path()).unwrap().unwrap();
    // SAFETY: as in `holding_child`.
    let high = unsafe { nix::libc::fcntl(lock.raw(), nix::libc::F_DUPFD_CLOEXEC, 100) };
    let mut command = std::process::Command::new("/bin/sh");
    command.args(["-c", "trap '' TERM; while :; do sleep 1; done"]);
    // SAFETY: dup2 is async-signal-safe.
    unsafe {
        command.pre_exec(move || {
            if nix::libc::dup2(high, RUN_LOCK_FD) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = command.spawn().unwrap();
    // SAFETY: closing the parent's copies.
    unsafe { nix::libc::close(high) };
    drop(lock);
    std::thread::sleep(Duration::from_millis(100));
    escalate_within(
        dir.0.as_path(),
        Duration::from_millis(500),
        Duration::from_secs(5),
    )
    .expect("SIGKILL ends it");
    let _ = child.wait();
}

/// **The escalation ends every holder**, per Spec section 3: three
/// processes holding the description, as a worker, a member and a child of
/// either do, are each signalled and the lock reads free. Perturbation:
/// signal only the first holder the scan finds, and after both passes the
/// third keeps the lock, refusing `WorkerWouldNotExit`.
#[test]
fn the_escalation_ends_every_holder() {
    if crate::test_isolation::isolated!(the_escalation_ends_every_holder) {
        return;
    }
    let dir = scratch("every-holder");
    let lock = take_run_lock(dir.0.as_path()).unwrap().unwrap();
    let mut first = holding_child(&lock);
    let mut second = holding_child(&lock);
    let mut third = holding_child(&lock);
    drop(lock);
    // Every stand-in is found at the inherited run-lock descriptor.
    let mut found: Vec<i32> = holders(dir.0.as_path()).iter().map(|h| h.pid).collect();
    found.sort_unstable();
    let mut expected = vec![first.id() as i32, second.id() as i32, third.id() as i32];
    expected.sort_unstable();
    assert_eq!(found, expected);
    escalate_within(
        dir.0.as_path(),
        Duration::from_secs(5),
        Duration::from_secs(5),
    )
    .expect("all end");
    let _ = first.wait();
    let _ = second.wait();
    let _ = third.wait();
    assert!(!run_lock_held(dir.0.as_path()).unwrap());
}

/// Reads as the agent's scope the cgroup at `path`, or the test's own.
fn stand_scope_at(path: Option<&str>) {
    TEST_SCOPE.with(|named| *named.borrow_mut() = path.map(str::to_owned));
}

/// **A process outside the agent's scope that holds the lock is refused and
/// never killed** (section 3): the agent may hand its open lock file to any
/// process that takes it, and root signals none of them. The scope here is
/// PID1's own, which stands and holds other processes. Perturbation: look at
/// every process of the machine, and the stand-in is killed.
#[test]
fn a_holder_outside_the_scope_is_refused_and_not_killed() {
    if crate::test_isolation::isolated!(a_holder_outside_the_scope_is_refused_and_not_killed) {
        return;
    }
    let dir = scratch("outside");
    let lock = take_run_lock(dir.0.as_path()).unwrap().unwrap();
    let mut outside = holding_child(&lock);
    drop(lock);
    stand_scope_at(Some("/init.scope"));
    assert_eq!(holders(dir.0.as_path()), Vec::new());
    assert_eq!(
        escalate_within(
            dir.0.as_path(),
            Duration::from_millis(200),
            Duration::from_millis(200),
        ),
        Err(LifecycleRefusal::LockHolderUnknown),
        "a held lock is never answered as an ended run"
    );
    assert!(run_lock_held(dir.0.as_path()).unwrap());
    assert_eq!(outside.try_wait().unwrap(), None, "it still runs");
    let _ = outside.kill();
    let _ = outside.wait();
}

/// **A load that systemd has not moved yet is left to root** (section 3):
/// it holds the lock in its caller's cgroup, and the agent's scope does not
/// stand. The escalation refuses, signals nothing, and once the load stands
/// in the scope it ends it. Perturbation: answer an absent scope as an ended
/// run, and the first escalation answers `Ok`.
#[test]
fn a_load_not_yet_in_the_scope_is_refused_and_once_there_is_ended() {
    if crate::test_isolation::isolated!(
        a_load_not_yet_in_the_scope_is_refused_and_once_there_is_ended
    ) {
        return;
    }
    let dir = scratch("not-moved");
    let lock = take_run_lock(dir.0.as_path()).unwrap().unwrap();
    let mut load = holding_child(&lock);
    drop(lock);
    let escalated = || {
        escalate_within(
            dir.0.as_path(),
            Duration::from_secs(5),
            Duration::from_secs(5),
        )
    };
    stand_scope_at(Some("/weaver.slice/weaver-no-such-agent.scope"));
    assert_eq!(escalated(), Err(LifecycleRefusal::LockHolderUnknown));
    assert_eq!(load.try_wait().unwrap(), None, "it still runs");
    stand_scope_at(None);
    assert_eq!(escalated(), Ok(()));
    let _ = load.wait();
}

/// **The whole scope is read, and nothing beside it** (section 3): a holder
/// two cgroups beneath the scope is found and ended, and one in a cgroup
/// beside the scope is neither named nor signalled, the lock then refused as
/// held. Perturbations: read the scope's own list alone, and the first is not
/// found; read the parent's tree, and the second is killed.
#[test]
#[ignore = "needs a delegated cgroup scope"]
fn containment_the_holders_are_the_scopes_whole_tree_alone() {
    use crate::containment::tests::ScratchCgroup;
    let scope = ScratchCgroup::new("holders-scope");
    let beside = ScratchCgroup::new("holders-beside");
    let worker = scope
        .cgroup
        .make_child("worker")
        .expect("the worker's cgroup");
    let run = worker.make_child("run").expect("the run's cgroup");
    let place = |child: &std::process::Child, cgroup: &Cgroup| {
        let procs = cgroup.procs_for_placement().expect("cgroup.procs opens");
        nix::unistd::write(&procs, child.id().to_string().as_bytes()).expect("the move");
    };
    let dir = scratch("scope-tree");
    let lock = take_run_lock(dir.0.as_path()).unwrap().unwrap();
    let mut inside = holding_child(&lock);
    let mut outside = holding_child(&lock);
    drop(lock);
    place(&inside, &run);
    place(&outside, &beside.cgroup);
    stand_scope_at(Some(scope.cgroup.relative()));
    let named: Vec<i32> = holders(dir.0.as_path()).iter().map(|h| h.pid).collect();
    let escalated = escalate_within(
        dir.0.as_path(),
        Duration::from_millis(500),
        Duration::from_millis(500),
    );
    stand_scope_at(None);
    assert_eq!(named, vec![inside.id() as i32]);
    assert_eq!(escalated, Err(LifecycleRefusal::LockHolderUnknown));
    assert!(inside.wait().unwrap().code().is_none(), "ended by a signal");
    assert_eq!(outside.try_wait().unwrap(), None, "it still runs");
    let _ = outside.kill();
    let _ = outside.wait();
}

/// **What a person is told where the holder is outside** (section 3): that
/// nothing was signalled, to try again, and the command that finds it.
/// Perturbation: leave the path out, and the command finds nothing.
#[test]
fn the_refusal_of_an_outside_holder_says_what_to_do() {
    let said = outside_holder(Path::new("/run/weaver.run/alpha"));
    for words in [
        "outside the agent",
        "signalled nothing",
        "wait a minute and try again",
        "run as root: fuser -v /run/weaver.run/alpha/run.lock",
    ] {
        assert!(said.contains(words), "{words}: {said}");
    }
}

/// **A pid is pinned only while it still holds the file**, per Spec
/// section 3: a holder named at a descriptor that no longer refers to the
/// lock file, a pid reused since the scan in effect, is never pinned and so
/// never signalled. Perturbation: drop the re-check after `pidfd_open` and
/// the stale holder is pinned.
#[test]
fn a_holder_no_longer_holding_the_file_is_never_pinned() {
    if crate::test_isolation::isolated!(a_holder_no_longer_holding_the_file_is_never_pinned) {
        return;
    }
    let dir = scratch("pin");
    let lock = take_run_lock(dir.0.as_path()).unwrap().unwrap();
    let mut child = holding_child(&lock);
    drop(lock);
    let meta = std::fs::metadata(dir.0.join("run.lock")).unwrap();
    let target = (meta.dev(), meta.ino());
    let pid = child.id() as i32;
    assert!(
        pin(
            Holder {
                pid,
                fd: RUN_LOCK_FD
            },
            target
        )
        .is_some()
    );
    // Its standard input is not the lock file: a stale scan entry.
    assert!(pin(Holder { pid, fd: 0 }, target).is_none());
    let _ = child.kill();
    let _ = child.wait();
}

/// **A process with the lock file merely open is no holder**, per Spec
/// section 3: beside a constituent holding the description, a process
/// holding a fresh descriptor of the same file, as a concurrent `show`
/// does while it reads the lock, is neither named by the scan nor pinned.
/// Perturbation: match on the device and inode alone and the opener is
/// named at its standard input.
#[test]
fn a_process_with_the_lock_file_merely_open_is_no_holder() {
    if crate::test_isolation::isolated!(a_process_with_the_lock_file_merely_open_is_no_holder) {
        return;
    }
    let dir = scratch("merely-open");
    let lock = take_run_lock(dir.0.as_path()).unwrap().unwrap();
    let mut holder = holding_child(&lock);
    drop(lock);
    let mut opener = std::process::Command::new("/bin/sleep")
        .arg("30")
        .stdin(std::fs::File::open(dir.0.join("run.lock")).unwrap())
        .spawn()
        .unwrap();
    let found: Vec<i32> = holders(dir.0.as_path()).iter().map(|h| h.pid).collect();
    assert!(found.contains(&(holder.id() as i32)), "{found:?}");
    assert!(
        !found.contains(&(opener.id() as i32)),
        "the opener is no holder: {found:?}"
    );
    let meta = std::fs::metadata(dir.0.join("run.lock")).unwrap();
    let opened = Holder {
        pid: opener.id() as i32,
        fd: 0,
    };
    assert!(pin(opened, (meta.dev(), meta.ino())).is_none());
    for child in [&mut holder, &mut opener] {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// **A child takes its own session and comes back to the default
/// dispositions**, per Spec section 6: a child that inherited ignored
/// signals, as every child of this invocation does, runs with no signal
/// ignored and leads its own session. Perturbation: drop the reset from
/// `detach_and_reset` and `SigIgn` is not zero; drop the `setsid` and the
/// session is the test's.
#[test]
fn a_child_detaches_and_resets_its_signals() {
    use std::os::unix::process::CommandExt;
    let mut command = std::process::Command::new("/bin/sleep");
    command.arg("30");
    // SAFETY: signal, setsid and sigprocmask are async-signal-safe.
    unsafe {
        command.pre_exec(|| {
            for &sig in IGNORED_SIGNALS {
                nix::libc::signal(sig, nix::libc::SIG_IGN);
            }
            detach_and_reset()
        });
    }
    let mut child = command.spawn().unwrap();
    let pid = child.id();
    std::thread::sleep(Duration::from_millis(100));
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap();
    let ignored = status
        .lines()
        .find_map(|line| line.strip_prefix("SigIgn:"))
        .map(|mask| u64::from_str_radix(mask.trim(), 16).unwrap())
        .unwrap();
    assert_eq!(ignored, 0, "no signal stays ignored past the exec");
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let session: u32 = stat
        .rsplit(')')
        .next()
        .unwrap()
        .split_whitespace()
        .nth(3)
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(session, pid, "the child leads its own session");
    let _ = child.kill();
    let _ = child.wait();
}

/// **A held exclusive invocation lock refuses every other take**, per
/// section 3: from another process, both an exclusive take and a shared
/// one are refused, the shared one being `show`'s `InTransition`. A child
/// process asks, since a classic lock does not conflict within one
/// process. The shared holder's side is the test below. Perturbation:
/// take the exclusive lock as `F_RDLCK` and the child's shared take
/// succeeds.
#[test]
fn an_exclusive_invocation_lock_refuses_every_other_take() {
    let dir = scratch("invocation");
    let path = dir.0.as_path().join("admin.lock");
    let held = take_invocation_lock(dir.0.as_path(), crate::verb_table::HolderVerb::Load)
        .expect("the first take");
    // Built before the fork, so the child only calls what a fork of a
    // threaded process may.
    let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    // A forked child asks, a second process being what the lock orders.
    // SAFETY: the child only calls async-signal-safe functions.
    match unsafe { nix::unistd::fork() }.unwrap() {
        nix::unistd::ForkResult::Child => {
            close_inherited_except(None);
            // SAFETY: open and fcntl are async-signal-safe.
            let code = unsafe {
                let fd = nix::libc::open(c_path.as_ptr(), nix::libc::O_RDWR);
                let mut write = whole_file(nix::libc::F_WRLCK);
                let mut read = whole_file(nix::libc::F_RDLCK);
                let write_refused = nix::libc::fcntl(fd, nix::libc::F_SETLK, &mut write) != 0;
                let read_refused = nix::libc::fcntl(fd, nix::libc::F_SETLK, &mut read) != 0;
                if write_refused && read_refused { 0 } else { 1 }
            };
            // SAFETY: _exit is async-signal-safe.
            unsafe { nix::libc::_exit(code) };
        }
        nix::unistd::ForkResult::Parent { child } => {
            let status = nix::sys::wait::waitpid(child, None).unwrap();
            assert_eq!(
                status,
                nix::sys::wait::WaitStatus::Exited(child, 0),
                "an exclusive holder refuses both takes from another process"
            );
        }
    }
    drop(held);
}

/// A forked child holding the invocation lock shared for `hold`, as a
/// `show` does for its observation, answering its pid once it holds it.
/// **The ready byte says whether it holds** (#87): a child whose open or lock
/// failed, as under a parallel run short of descriptors, fails the test here
/// naming that, rather than letting the taker find the lock free.
fn shared_holder(path: &Path, hold: Duration) -> nix::unistd::Pid {
    let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    let (ready_read, ready_write) = nix::unistd::pipe().unwrap();
    let pause = nix::libc::timespec {
        tv_sec: hold.as_secs() as nix::libc::time_t,
        tv_nsec: hold.subsec_nanos() as nix::libc::c_long,
    };
    // SAFETY: the child calls only async-signal-safe functions.
    match unsafe { nix::unistd::fork() }.unwrap() {
        nix::unistd::ForkResult::Child => {
            close_inherited_except(Some(ready_write.as_raw_fd()));
            // SAFETY: open, fcntl, write, nanosleep and _exit are
            // async-signal-safe.
            unsafe {
                let fd = nix::libc::open(c_path.as_ptr(), nix::libc::O_RDWR);
                let read = whole_file(nix::libc::F_RDLCK);
                let held = fd >= 0 && nix::libc::fcntl(fd, nix::libc::F_SETLK, &read) == 0;
                nix::libc::write(ready_write.as_raw_fd(), [u8::from(held)].as_ptr().cast(), 1);
                nix::libc::nanosleep(&pause, std::ptr::null_mut());
                nix::libc::_exit(0);
            }
        }
        nix::unistd::ForkResult::Parent { child } => {
            drop(ready_write);
            let mut byte = [0u8; 1];
            nix::unistd::read(&ready_read, &mut byte).unwrap();
            assert_eq!(
                byte[0], 1,
                "the shared holder did not take its lock, so a take after it measures nothing"
            );
            child
        }
    }
}

/// **An exclusive taker behind `show`'s shared hold waits within `show`'s
/// bound, and is starved past it with readers named**, per section 3: a
/// shared hold released inside the bound lets the take through on a
/// retry, and one held past it refuses `InvocationInFlight` at about the
/// bound. Perturbation: refuse on any holder without reading its kind and
/// the first case refuses; retry without the bound and the second never
/// returns.
#[test]
fn an_exclusive_take_waits_out_a_brief_reader_and_is_starved_by_a_long_one() {
    let dir = scratch("readers");
    let path = dir.0.join("admin.lock");
    drop(open_lock_file(&path).unwrap());
    let brief = shared_holder(&path, Duration::from_millis(300));
    let taken = take_invocation_lock(dir.0.as_path(), crate::verb_table::HolderVerb::Load);
    assert!(taken.is_ok(), "a brief reader is waited out: {taken:?}");
    drop(taken);
    let _ = nix::sys::wait::waitpid(brief, None);
    let long = shared_holder(&path, Duration::from_secs(5));
    let started = Instant::now();
    assert_eq!(
        take_invocation_lock(dir.0.as_path(), crate::verb_table::HolderVerb::Load).err(),
        Some(LifecycleRefusal::InvocationInFlight),
        "a reader held past the bound starves the taker"
    );
    assert!(started.elapsed() < SHARED_HOLD_WAIT + Duration::from_secs(1));
    // SAFETY: kill on the child this test forked.
    unsafe { nix::libc::kill(long.as_raw(), nix::libc::SIGKILL) };
    let _ = nix::sys::wait::waitpid(long, None);
}

/// **Only an absent lock file is an absent run**: a run directory that
/// cannot be looked into refuses rather than reporting the lock free.
/// Perturbation: read every lookup failure as absent and the unreadable
/// case answers `false`.
#[test]
fn a_lock_that_cannot_be_looked_at_is_never_free() {
    let dir = scratch("unreadable-lock");
    assert_eq!(run_lock_held(dir.0.as_path()), Ok(false), "no file, no run");
    // A path through a regular file cannot be looked into (ENOTDIR).
    let file = dir.0.join("plain");
    std::fs::write(&file, "").unwrap();
    assert_eq!(
        run_lock_held(&file),
        Err(LifecycleRefusal::BoundaryUnverified),
        "a lookup that fails for another reason refuses"
    );
}

/// **Only contention is a holder**: a lock take refused for another reason,
/// here a write lock asked on a descriptor open for reading, refuses rather
/// than reading as a run or a transition. Perturbation: read every failed
/// take as contention and the bad take answers `Ok`.
#[test]
fn a_lock_failure_that_is_not_contention_refuses() {
    let dir = scratch("not-contention");
    let path = dir.0.join("run.lock");
    std::fs::write(&path, "").unwrap();
    let read_only = std::fs::File::open(&path).unwrap();
    let request = whole_file(nix::libc::F_WRLCK);
    // SAFETY: fcntl on a descriptor this test owns; EBADF is the point.
    let rc = unsafe { nix::libc::fcntl(read_only.as_raw_fd(), nix::libc::F_OFD_SETLK, &request) };
    assert_eq!(rc, -1);
    assert_eq!(contended(&path), Err(LifecycleRefusal::BoundaryUnverified));
    // Real contention reads as a holder.
    let held = take_run_lock(dir.0.as_path()).unwrap().unwrap();
    assert!(take_run_lock(dir.0.as_path()).unwrap().is_none());
    drop(held);
}

/// **The run directory is made root's and `0755`, and a link at its name
/// is refused**, per section 3. Run as the invoking user, so the owner
/// set is that user's; the mode and the refusal are what is watched.
/// Perturbation: drop `O_NOFOLLOW` from the open and a link to a
/// directory is followed and repaired.
#[test]
fn the_run_directory_is_held_and_a_link_refused() {
    let dir = scratch("run-dir");
    let uid = nix::unistd::getuid().as_raw();
    let gid = nix::unistd::getgid().as_raw();
    let made = dir.0.as_path().join("made");
    hold_directory(&made, uid, gid, 0o755).expect("made where absent");
    let mode = std::fs::metadata(&made).unwrap().mode() & 0o7777;
    assert_eq!(mode, 0o755);
    std::fs::set_permissions(&made, std::os::unix::fs::PermissionsExt::from_mode(0o777)).unwrap();
    hold_directory(&made, uid, gid, 0o755).expect("repaired where it stands");
    assert_eq!(std::fs::metadata(&made).unwrap().mode() & 0o7777, 0o755);
    let link = dir.0.as_path().join("link");
    std::os::unix::fs::symlink(&made, &link).unwrap();
    assert_eq!(
        hold_directory(&link, uid, gid, 0o755),
        Err(LifecycleRefusal::BoundaryUnverified)
    );
}

/// **A stand-in holder of the invocation lock**, run only when re-executed by
/// [`holding_invocation`] (a normal run passes at once). `F_GETLK` never
/// reports a process's own lock, so the holder must be another process.
/// `WEAVER_ADMIN_HOLDER_MODE` is `take:<verb>` to take the lock through
/// [`take_invocation_lock`], the production writer, or `raw` to take it bare
/// and write `WEAVER_ADMIN_HOLDER_FIRST`, then after
/// `WEAVER_ADMIN_HOLDER_DELAY_MS` write `WEAVER_ADMIN_HOLDER_SECOND`, each with
/// `{pid}` read as this process's pid, or `shared:<ms>` to hold it shared,
/// as `show` does, for that long and then let it go. It then holds until
/// killed.
#[test]
fn holder_stand_in() {
    let (Ok(dir), Ok(mode)) = (
        std::env::var("WEAVER_ADMIN_HOLDER_DIR"),
        std::env::var("WEAVER_ADMIN_HOLDER_MODE"),
    ) else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let pid = std::process::id().to_string();
    if let Some(ms) = mode.strip_prefix("shared:") {
        let file = open_lock_file(&dir.join("admin.lock")).expect("the lock file");
        let request = whole_file(nix::libc::F_RDLCK);
        // SAFETY: fcntl on a descriptor this frame owns.
        assert_eq!(
            unsafe { nix::libc::fcntl(file.as_raw_fd(), nix::libc::F_SETLK, &request) },
            0
        );
        std::thread::sleep(std::time::Duration::from_millis(ms.parse().expect("ms")));
        drop(file);
        std::thread::sleep(std::time::Duration::from_secs(20));
        return;
    }
    let _held = match mode.strip_prefix("take:") {
        Some(verb) => {
            let verb = crate::verb_table::HolderVerb::from_spelled(verb).expect("a verb");
            Box::new(take_invocation_lock(&dir, verb).expect("the take")) as Box<dyn std::any::Any>
        }
        None => {
            let file = open_lock_file(&dir.join("admin.lock")).expect("the lock file");
            let request = whole_file(nix::libc::F_WRLCK);
            // SAFETY: fcntl on a descriptor this frame owns.
            assert_eq!(
                unsafe { nix::libc::fcntl(file.as_raw_fd(), nix::libc::F_SETLK, &request) },
                0
            );
            let write = |record: &str| {
                let record = record.replace("{pid}", &pid);
                nix::unistd::ftruncate(&file, 0).expect("truncate");
                nix::sys::uio::pwrite(&file, record.as_bytes(), 0).expect("write");
            };
            write(&std::env::var("WEAVER_ADMIN_HOLDER_FIRST").unwrap_or_default());
            let delay = std::env::var("WEAVER_ADMIN_HOLDER_DELAY_MS")
                .ok()
                .and_then(|ms| ms.parse().ok())
                .unwrap_or(0);
            if delay > 0 {
                std::thread::sleep(std::time::Duration::from_millis(delay));
                write(&std::env::var("WEAVER_ADMIN_HOLDER_SECOND").unwrap_or_default());
            }
            Box::new(file) as Box<dyn std::any::Any>
        }
    };
    std::thread::sleep(std::time::Duration::from_secs(20));
}

/// Re-executes this test binary as [`holder_stand_in`] with `vars`, and
/// waits until the stand-in holds the invocation lock, exclusively or, in the
/// mode `shared:<ms>`, shared for that long. Answers the child, killed by the
/// caller.
pub(crate) fn holding_invocation(dir: &Path, vars: &[(&str, &str)]) -> std::process::Child {
    let mut command = std::process::Command::new(std::env::current_exe().expect("the test binary"));
    command
        .args([
            "--exact",
            "start::tests::holder_stand_in",
            "--test-threads",
            "1",
        ])
        .env("WEAVER_ADMIN_HOLDER_DIR", dir)
        .stdout(std::process::Stdio::null());
    for (name, value) in vars {
        command.env(name, value);
    }
    // The caller kills and waits on the child it is handed.
    #[allow(clippy::zombie_processes)]
    let child = command.spawn().expect("the stand-in holder");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let file = open_lock_file(&dir.join("admin.lock")).expect("the lock file");
        let mut probe = whole_file(nix::libc::F_WRLCK);
        // SAFETY: fcntl on a descriptor this frame owns.
        unsafe { nix::libc::fcntl(file.as_raw_fd(), nix::libc::F_GETLK, &mut probe) };
        if probe.l_type as i32 != nix::libc::F_UNLCK {
            return child;
        }
        assert!(
            std::time::Instant::now() < until,
            "the stand-in never held the lock"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// **A held lock reads its holder's verb** (section 3, the lock's verb;
/// I1): a holder taking the lock through the production writer for each
/// exclusive verb is read back as that verb, every `HolderVerb` spelled and
/// parsed. Perturbation: write no record on the take, and the read never
/// names the holder.
#[test]
fn every_exclusive_verb_records_its_name() {
    use crate::verb_table::HolderVerb;
    let dir = scratch("holder-verbs");
    for verb in [
        HolderVerb::Load,
        HolderVerb::Unload,
        HolderVerb::ForceUnload,
        HolderVerb::SavePoint,
        HolderVerb::Restore,
        HolderVerb::Stop,
        HolderVerb::Validate,
        HolderVerb::InstallLoop,
        HolderVerb::RemoveLoop,
        HolderVerb::GateRequest,
        HolderVerb::GateAdopt,
        HolderVerb::Seed,
        HolderVerb::BindState,
        HolderVerb::PlanUpdate,
        HolderVerb::CheckModel,
        HolderVerb::InstallState,
        HolderVerb::LaySchema,
        HolderVerb::InstallTables,
        HolderVerb::SetConversation,
        HolderVerb::KeepSavePoints,
        HolderVerb::Replay,
        HolderVerb::Fork,
        HolderVerb::EndFork,
    ] {
        // Exhaustive: a new verb fails to compile here until it is listed.
        match verb {
            HolderVerb::Load
            | HolderVerb::Unload
            | HolderVerb::ForceUnload
            | HolderVerb::SavePoint
            | HolderVerb::Restore
            | HolderVerb::Stop
            | HolderVerb::Validate
            | HolderVerb::InstallLoop
            | HolderVerb::RemoveLoop
            | HolderVerb::GateRequest
            | HolderVerb::GateAdopt
            | HolderVerb::Seed
            | HolderVerb::BindState
            | HolderVerb::PlanUpdate
            | HolderVerb::CheckModel
            | HolderVerb::InstallState
            | HolderVerb::LaySchema
            | HolderVerb::InstallTables
            | HolderVerb::SetConversation
            | HolderVerb::KeepSavePoints
            | HolderVerb::Replay
            | HolderVerb::Fork
            | HolderVerb::EndFork => {}
        }
        let mode = format!("take:{}", verb.spelled());
        let mut child = holding_invocation(&dir, &[("WEAVER_ADMIN_HOLDER_MODE", &mode)]);
        let read = read_holder(&dir);
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(read, Ok(LockHolder::Exclusive(verb)), "{verb:?}");
    }
}

/// **A record not naming the holder is read again until it does** (section
/// 3, the lock's verb; Codex on #109, rounds 45 and 46): a stale record, the
/// last holder's, is never taken for this holder's verb; the reader reads
/// every 100 ms until the record names the holder's pid. Perturbation: take
/// the record without matching its pid, and the stale `load` is read.
#[test]
fn a_record_not_naming_the_holder_is_read_again_until_it_does() {
    let dir = scratch("holder-stale");
    let mut child = holding_invocation(
        &dir,
        &[
            ("WEAVER_ADMIN_HOLDER_MODE", "raw"),
            ("WEAVER_ADMIN_HOLDER_FIRST", "load 1"),
            ("WEAVER_ADMIN_HOLDER_DELAY_MS", "300"),
            ("WEAVER_ADMIN_HOLDER_SECOND", "save-point {pid}"),
        ],
    );
    let started = std::time::Instant::now();
    let read = read_holder(&dir);
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(
        read,
        Ok(LockHolder::Exclusive(
            crate::verb_table::HolderVerb::SavePoint
        ))
    );
    assert!(started.elapsed() >= std::time::Duration::from_millis(200));
}

/// **A pre-act empty record is read again and never taken for `unload`**
/// (the plan's Review Focus 1): the window between the holder's lock and its
/// write reads empty, and the reader waits it out rather than guessing.
/// Perturbation: read an empty record as `unload`, and a force would join a
/// load's rollback.
#[test]
fn a_pre_act_empty_record_is_read_again_and_never_taken_for_unload() {
    let dir = scratch("holder-empty");
    let mut child = holding_invocation(
        &dir,
        &[
            ("WEAVER_ADMIN_HOLDER_MODE", "raw"),
            ("WEAVER_ADMIN_HOLDER_FIRST", ""),
            ("WEAVER_ADMIN_HOLDER_DELAY_MS", "300"),
            ("WEAVER_ADMIN_HOLDER_SECOND", "load {pid}"),
        ],
    );
    let read = read_holder(&dir);
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(
        read,
        Ok(LockHolder::Exclusive(crate::verb_table::HolderVerb::Load))
    );
}

/// **A record that cannot be read refuses `InvocationInFlight`** (section 3,
/// the forced unload, joining: "or the record cannot be read at all while
/// the lock is held"), as distinct from one not yet naming the holder,
/// which is read again. Perturbation: retry on a read error, and this never
/// returns.
#[test]
fn a_record_that_cannot_be_read_refuses_invocation_in_flight() {
    let read = read_holder_using(
        || Ok(HeldBy::Exclusive(4242)),
        || Err(std::io::Error::from_raw_os_error(nix::libc::EIO)),
        HOLDER_WINDOW,
    );
    assert_eq!(read, Err(LifecycleRefusal::InvocationInFlight));
}

/// **A holder whose record does not write still takes the lock** (section
/// 3, the lock's verb; I3, on the Planner's ruling of 2026-10-12 on #126): a
/// full or failing run directory never stops the taker, a force above all.
/// Perturbation: refuse on the failed write, and the take answers
/// `BoundaryUnverified`.
#[test]
fn a_holder_whose_record_cannot_be_written_takes_the_lock() {
    let dir = scratch("holder-unwritten");
    let path = dir.join("admin.lock");
    let file = open_lock_file(&path).expect("the lock file");
    let taken = recorded_with(
        file,
        crate::verb_table::HolderVerb::ForceUnload,
        &path,
        |_, _| Err(nix::errno::Errno::ENOSPC),
    );
    assert!(taken.is_ok(), "{taken:?}");
}

/// **A holder named with a verb this admin does not know is refused at
/// once** (section 3, the lock's verb, on the Planner's ruling of 2026-10-12
/// on #126): an admin of another version holding the lock names a verb this
/// one cannot read, and the reader refuses `InvocationInFlight` rather than
/// reading again. Perturbation: read an unknown verb as unnamed again, and
/// the read waits out the whole window.
#[test]
fn a_holder_naming_an_unknown_verb_is_refused_at_once() {
    let started = std::time::Instant::now();
    let read = read_holder_using(
        || Ok(HeldBy::Exclusive(4242)),
        || Ok(b"repair 4242".to_vec()),
        std::time::Duration::from_secs(3),
    );
    assert_eq!(read, Err(LifecycleRefusal::InvocationInFlight));
    assert!(
        started.elapsed() < std::time::Duration::from_secs(1),
        "refused at once: {:?}",
        started.elapsed()
    );
}

/// **A holder never named within the window is refused** (section 3, the
/// lock's verb, on the Planner's ruling of 2026-10-12 on #126): one holder
/// whose record never names it, a record that did not write, is read as a
/// verb that is no `unload`, and the reader refuses `InvocationInFlight`
/// past the window rather than reading for ever. Perturbation: drop the
/// window, and the read never returns.
#[test]
fn a_holder_never_named_within_the_window_is_refused() {
    let (answered, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = answered.send(read_holder_using(
            || Ok(HeldBy::Exclusive(4242)),
            || Ok(b"load 1".to_vec()),
            std::time::Duration::from_millis(300),
        ));
    });
    let read = answer
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the reader answers past its window");
    assert_eq!(read, Err(LifecycleRefusal::InvocationInFlight));
}

/// **A free lock reads free, and a shared holder reads `show`'s** (section 3:
/// `show` takes the lock shared and records nothing).
#[test]
fn a_free_lock_reads_free_and_a_shared_one_reads_shared() {
    let dir = scratch("holder-free");
    assert_eq!(read_holder(&dir), Ok(LockHolder::Free));
    assert_eq!(
        read_holder_using(|| Ok(HeldBy::Shared), || Ok(Vec::new()), HOLDER_WINDOW),
        Ok(LockHolder::Shared)
    );
}

/// **A lock file is judged and laid on its descriptor** (#98; the custody
/// audit's G17): one standing at another mode is set `0600`, and a FIFO at a
/// lock's name refuses, an `O_RDWR` open of it never blocking. Perturbation:
/// drop the `fchmod` and the mode stays; drop the type check and the FIFO is
/// taken for a lock.
#[test]
fn a_lock_file_is_judged_and_laid_on_its_descriptor() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("lock-judged");
    let path = dir.0.join("admin.lock");
    std::fs::write(&path, "").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    drop(open_lock_file(&path).expect("a lock file opens"));
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o7777,
        0o600
    );
    let fifo = dir.0.join("run.lock");
    nix::unistd::mkfifo(&fifo, nix::sys::stat::Mode::from_bits_truncate(0o600)).unwrap();
    assert_eq!(
        open_lock_file(&fifo).err(),
        Some(LifecycleRefusal::BoundaryUnverified)
    );
}

/// The seed's expired original deadline cannot create, repair or replace the
/// holder record. Removing the check ahead of open makes both probes fail.
#[test]
fn an_expired_invocation_deadline_never_touches_the_lock_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("invocation-expired");
    let path = dir.0.join("admin.lock");
    let deadline = Instant::now();
    assert_eq!(
        take_invocation_lock_until(&dir, crate::verb_table::HolderVerb::Seed, deadline).err(),
        Some(LifecycleRefusal::InvocationInFlight)
    );
    assert!(!path.exists(), "an expired take created its lock file");
    std::fs::write(&path, "previous holder").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
    assert_eq!(
        take_invocation_lock_until(&dir, crate::verb_table::HolderVerb::Seed, deadline).err(),
        Some(LifecycleRefusal::InvocationInFlight)
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"previous holder");
    assert_eq!(std::fs::metadata(&path).unwrap().mode() & 0o7777, 0o640);
}

/// A real reader in another process outlives the invocation's remaining budget.
/// Granting a fresh courtesy window delays this answer past the watched bound.
#[test]
fn an_invocation_deadline_caps_the_shared_holder_wait() {
    let dir = scratch("invocation-capped");
    let path = dir.0.join("admin.lock");
    drop(open_lock_file(&path).unwrap());
    std::fs::write(&path, "previous holder").unwrap();
    let holder = shared_holder(&path, Duration::from_secs(3));
    let started = Instant::now();
    let answer = take_invocation_lock_until(
        &dir,
        crate::verb_table::HolderVerb::Seed,
        started + Duration::from_millis(80),
    );
    let elapsed = started.elapsed();
    // Clean up before assertions, including when a deadline mutation fails.
    // SAFETY: this is the child this test forked, still held for its waitpid.
    unsafe { nix::libc::kill(holder.as_raw(), nix::libc::SIGKILL) };
    let _ = nix::sys::wait::waitpid(holder, None);
    assert_eq!(answer.err(), Some(LifecycleRefusal::InvocationInFlight));
    assert!(elapsed < Duration::from_millis(500), "waited {elapsed:?}");
    assert_eq!(std::fs::read(&path).unwrap(), b"previous holder");
}

/// The original deadline can cross after the loop's check but before the
/// shared-holder probe returns. It must not become show's starvation cause.
#[test]
fn an_invocation_deadline_crossed_during_shared_probe_keeps_its_cause() {
    let dir = scratch("invocation-probe-expiry");
    let path = dir.0.join("admin.lock");
    drop(open_lock_file(&path).unwrap());
    std::fs::write(&path, "previous holder").unwrap();
    let holder = shared_holder(&path, Duration::from_secs(3));
    let started = Instant::now();
    let deadline = started + Duration::from_millis(80);
    let readings = std::cell::Cell::new(0);
    let answer = take_invocation_lock_with_clock(
        &dir,
        crate::verb_table::HolderVerb::Seed,
        Some(deadline),
        || {
            let reading = readings.get();
            readings.set(reading + 1);
            // Entry, courtesy-window creation and loop entry precede expiry.
            // The first clock read after the real F_GETLK sees the deadline.
            if reading < 3 { started } else { deadline }
        },
    );
    // Clean up even when removing the post-probe guard changes the answer.
    // SAFETY: this is the child this test forked, still held for its waitpid.
    unsafe { nix::libc::kill(holder.as_raw(), nix::libc::SIGKILL) };
    let _ = nix::sys::wait::waitpid(holder, None);
    assert!(
        readings.get() >= 4,
        "the shared-holder probe was not reached"
    );
    assert_eq!(
        answer.err(),
        Some(TakeRefused::Other(LifecycleRefusal::InvocationInFlight))
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"previous holder");
}

/// A reader released while the original budget remains still permits a take.
/// Refusing every shared hold fails this probe, so the cap is not a blanket refusal.
#[test]
fn an_invocation_deadline_keeps_the_brief_reader_courtesy() {
    let dir = scratch("invocation-brief");
    let path = dir.0.join("admin.lock");
    drop(open_lock_file(&path).unwrap());
    let holder = shared_holder(&path, Duration::from_millis(100));
    let answer = take_invocation_lock_until(
        &dir,
        crate::verb_table::HolderVerb::Seed,
        Instant::now() + Duration::from_secs(2),
    );
    let _ = nix::sys::wait::waitpid(holder, None);
    let held = answer.expect("the reader released within both existing bounds");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        format!("seed {}", std::process::id())
    );
    drop(held);
}
