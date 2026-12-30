use super::*;
use std::os::fd::{AsRawFd, OwnedFd};

/// **A filter's verdict for one call**, by walking the program production
/// loads: `arch`, `nr` and the low words of the first two arguments.
fn verdict_of(sockets: Sockets, arch: u32, nr: u32, arg0: u32, arg1: u32) -> u32 {
    let program: Vec<(u16, u8, u8, u32)> = request_filter_instructions(sockets).collect();
    let mut acc = 0u32;
    let mut pc = 0usize;
    loop {
        let (code, jt, jf, k) = program[pc];
        pc += 1;
        match code {
            BPF_LD_W_ABS => {
                acc = match k {
                    DATA_NR => nr,
                    DATA_ARCH => arch,
                    DATA_ARG0_LOW => arg0,
                    DATA_ARG1_LOW => arg1,
                    other => panic!("an offset the test does not model: {other}"),
                }
            }
            BPF_JEQ_K => pc += usize::from(if acc == k { jt } else { jf }),
            BPF_JGE_K => pc += usize::from(if acc >= k { jt } else { jf }),
            BPF_JSET_K => pc += usize::from(if acc & k != 0 { jt } else { jf }),
            BPF_RET_K => return k,
            other => panic!("an instruction the test does not model: {other:#x}"),
        }
        assert!(pc < program.len(), "the program runs off its end");
    }
}

/// The verdict of the filter that lets `AF_UNIX` through.
fn verdict(arch: u32, nr: u32, arg0: u32, arg1: u32) -> u32 {
    verdict_of(Sockets::Local, arch, nr, arg0, arg1)
}

fn call(nr: libc::c_long, arg0: u32, arg1: u32) -> u32 {
    verdict(AUDIT_ARCH_X86_64, nr as u32, arg0, arg1)
}

/// Perturbation: any jump moved by one fails a case here.
#[test]
fn the_filter_refuses_what_the_contract_names_and_lets_the_rest_through() {
    // Architecture and x32.
    assert_eq!(verdict(0x4000_0003, libc::SYS_read as u32, 0, 0), DENY);
    assert_eq!(verdict(AUDIT_ARCH_X86_64, X32_SYSCALL_BIT | 1, 0, 0), DENY);
    // Sockets: AF_UNIX alone.
    assert_eq!(
        call(libc::SYS_socket, libc::AF_UNIX as u32, 1),
        SECCOMP_RET_ALLOW
    );
    assert_eq!(
        call(libc::SYS_socketpair, libc::AF_UNIX as u32, 1),
        SECCOMP_RET_ALLOW
    );
    for family in [
        libc::AF_INET,
        libc::AF_INET6,
        libc::AF_NETLINK,
        libc::AF_PACKET,
        0,
    ] {
        assert_eq!(call(libc::SYS_socket, family as u32, 1), DENY, "{family}");
        assert_eq!(
            call(libc::SYS_socketpair, family as u32, 1),
            DENY,
            "{family}"
        );
    }
    // Namespaces.
    assert_eq!(call(libc::SYS_clone3, 0, 0), NOSYS);
    let thread = (libc::CLONE_VM
        | libc::CLONE_FS
        | libc::CLONE_FILES
        | libc::CLONE_SIGHAND
        | libc::CLONE_THREAD) as u32;
    assert_eq!(call(libc::SYS_clone, thread, 0), SECCOMP_RET_ALLOW);
    assert_eq!(
        call(libc::SYS_clone, libc::SIGCHLD as u32, 0),
        SECCOMP_RET_ALLOW
    );
    for flag in [
        libc::CLONE_NEWNS,
        libc::CLONE_NEWCGROUP,
        libc::CLONE_NEWUTS,
        libc::CLONE_NEWIPC,
        libc::CLONE_NEWUSER,
        libc::CLONE_NEWPID,
        libc::CLONE_NEWNET,
    ] {
        assert_eq!(
            call(libc::SYS_clone, flag as u32 | libc::SIGCHLD as u32, 0),
            DENY,
            "{flag:#x}"
        );
    }
    for refused in [
        libc::SYS_io_uring_setup,
        libc::SYS_unshare,
        libc::SYS_setns,
        libc::SYS_mount,
        libc::SYS_umount2,
        libc::SYS_pivot_root,
        libc::SYS_move_mount,
        libc::SYS_open_tree,
        SYS_OPEN_TREE_ATTR as libc::c_long,
        libc::SYS_fsopen,
        libc::SYS_fsconfig,
        libc::SYS_fsmount,
        libc::SYS_fspick,
        libc::SYS_mount_setattr,
        SYS_FILE_SETATTR as libc::c_long,
    ] {
        assert_eq!(call(refused, 0, 0), DENY, "{refused}");
    }
    // File attributes, by the command's low word.
    for command in [FS_IOC_FSSETXATTR, FS_IOC_SETFLAGS, FS_IOC32_SETFLAGS] {
        assert_eq!(call(libc::SYS_ioctl, 3, command), DENY, "{command:#x}");
    }
    assert_eq!(
        call(libc::SYS_ioctl, 3, libc::TCGETS as u32),
        SECCOMP_RET_ALLOW
    );
    // The calls a program makes every day.
    for allowed in [
        libc::SYS_read,
        libc::SYS_write,
        libc::SYS_openat,
        libc::SYS_execve,
        libc::SYS_wait4,
        libc::SYS_mmap,
        libc::SYS_close_range,
        libc::SYS_landlock_restrict_self,
    ] {
        assert_eq!(call(allowed, 0, 0), SECCOMP_RET_ALLOW, "{allowed}");
    }
}

/// **The filter with no socket refuses every family, `AF_UNIX` too, and is
/// otherwise the other one**: each socket call and each family walked in both,
/// and every other call the same in both.
///
/// Perturbations: let `AF_UNIX` through in the second filter; refuse it in the
/// first; change any other verdict of one alone.
#[test]
fn each_filters_sockets_and_nothing_else_differ() {
    let walk = |sockets, nr: libc::c_long, arg0, arg1| {
        verdict_of(sockets, AUDIT_ARCH_X86_64, nr as u32, arg0, arg1)
    };
    // Every family Linux numbers, and some it does not.
    for family in (0..64).chain([u32::MAX]) {
        for socket in [libc::SYS_socket, libc::SYS_socketpair] {
            let local = if family == libc::AF_UNIX as u32 {
                SECCOMP_RET_ALLOW
            } else {
                DENY
            };
            assert_eq!(walk(Sockets::Local, socket, family, 1), local, "{family}");
            assert_eq!(walk(Sockets::Refused, socket, family, 1), DENY, "{family}");
        }
    }
    let sockets = [libc::SYS_socket, libc::SYS_socketpair];
    let commands = [
        0,
        FS_IOC_FSSETXATTR,
        FS_IOC_SETFLAGS,
        FS_IOC32_SETFLAGS,
        libc::TCGETS as u32,
    ];
    for nr in (0..600).filter(|nr| !sockets.contains(nr)) {
        for arg0 in [0, libc::CLONE_NEWUSER as u32, libc::SIGCHLD as u32] {
            for arg1 in commands {
                assert_eq!(
                    walk(Sockets::Local, nr, arg0, arg1),
                    walk(Sockets::Refused, nr, arg0, arg1),
                    "{nr} {arg0:#x} {arg1:#x}"
                );
            }
        }
    }
    for arch in [0x4000_0003, 0] {
        assert_eq!(verdict_of(Sockets::Refused, arch, 0, 0, 0), DENY);
    }
    let x32 = X32_SYSCALL_BIT | 1;
    assert_eq!(
        verdict_of(Sockets::Refused, AUDIT_ARCH_X86_64, x32, 0, 0),
        DENY
    );
}

#[test]
fn the_floor_is_nine_and_a_failed_query_is_below_it() {
    assert_eq!(abi_at_floor(Ok(9)), Ok(9));
    assert_eq!(abi_at_floor(Ok(11)), Ok(11));
    assert!(
        abi_at_floor(Ok(8))
            .unwrap_err()
            .contains("ABI 8 is below the floor of 9")
    );
    assert!(
        abi_at_floor(Err(libc::ENOSYS))
            .unwrap_err()
            .contains("query failed")
    );
}

/// **Only the config's `starts` may be started, and a domain without a config
/// grants no execute and nothing of a tree** (contract sections 8.2 and 8.3).
/// Python's request starts the interpreter and the loader and nothing else.
///
/// Perturbations: grant execute on `reads` or `reads_beneath`, or on the work
/// places, and a descriptor more is executable; add the config's rules where
/// there is none, and the second half does not build.
#[test]
fn only_the_configs_files_may_be_started() {
    let program = crate::scratch::python_program();
    let null = || OwnedFd::from(std::fs::File::open("/dev/null").unwrap());
    let held: [OwnedFd; 10] = std::array::from_fn(|_| null());
    let [
        work,
        tmp,
        shm,
        serve,
        store,
        dev_null,
        urandom,
        procs,
        kill,
        events,
    ] = &held;
    let extra = [null()];
    let places = |configs| Places {
        work,
        tmp,
        shm,
        serve,
        store,
        null: dev_null,
        urandom,
        configs,
        request_procs: procs,
        request_kill: kill,
        request_events: events,
        extra_read: &extra,
    };
    let fds = |rules: &[(&OwnedFd, u64)], wanted: u64| -> Vec<i32> {
        rules
            .iter()
            .filter(|(_, access)| access & wanted != 0)
            .map(|(fd, _)| fd.as_raw_fd())
            .collect()
    };
    let with = places(std::slice::from_ref(&program.config));
    let rules = shared_rules(&with);
    let starts: Vec<i32> = program
        .config
        .starts
        .iter()
        .map(|fd| fd.as_raw_fd())
        .collect();
    assert_eq!(starts.len(), 2, "the interpreter and the loader");
    assert_eq!(fds(&rules, FS_EXECUTE), starts);
    let without = places(&[]);
    let rules = shared_rules(&without);
    assert!(fds(&rules, FS_EXECUTE).is_empty());
    let granted: Vec<i32> = rules.iter().map(|(fd, _)| fd.as_raw_fd()).collect();
    assert_eq!(
        granted,
        [work, tmp, shm, dev_null, urandom].map(|fd| fd.as_raw_fd())
    );
}

/// **Each program's domain grants its own config's files and no other's, and
/// shell-con's grants them all** (contract sections 8.2 and 8.3). The shell
/// starts its two files with no loader, and its request reads the folder of
/// names and starts nothing in it.
///
/// Perturbations: build a request's rules from every config; give the shell a
/// loader; grant execute beneath a folder a config reads.
#[test]
fn each_programs_rules_are_its_own_configs() {
    let python = crate::scratch::python_program().config;
    let mut shell = crate::scratch::bash_program().config;
    let null = || OwnedFd::from(std::fs::File::open("/dev/null").unwrap());
    // Step 8 adds the folder of names so.
    shell.reads_beneath.push(null());
    let names = shell.reads_beneath[0].as_raw_fd();
    let configs = [python, shell];
    /// What the rules of `configs` grant, each place the one held descriptor.
    fn granted(held: &OwnedFd, configs: &[Config]) -> Vec<(i32, u64)> {
        let places = Places {
            work: held,
            tmp: held,
            shm: held,
            serve: held,
            store: held,
            null: held,
            urandom: held,
            configs,
            request_procs: held,
            request_kill: held,
            request_events: held,
            extra_read: &[],
        };
        shared_rules(&places)
            .iter()
            .map(|(fd, access)| (fd.as_raw_fd(), *access))
            .collect()
    }
    let held = null();
    let starts = |configs: &[Config]| -> Vec<i32> {
        granted(&held, configs)
            .into_iter()
            .filter(|(_, access)| access & FS_EXECUTE != 0)
            .map(|(fd, _)| fd)
            .collect()
    };
    let of =
        |config: &Config| -> Vec<i32> { config.starts.iter().map(|fd| fd.as_raw_fd()).collect() };
    assert_eq!(of(&configs[1]).len(), 2, "bash and busybox, and no loader");
    assert_eq!(starts(std::slice::from_ref(&configs[0])), of(&configs[0]));
    assert_eq!(starts(std::slice::from_ref(&configs[1])), of(&configs[1]));
    assert_eq!(
        starts(&configs),
        [of(&configs[0]), of(&configs[1])].concat()
    );
    let listed = |configs: &[Config]| {
        granted(&held, configs)
            .into_iter()
            .find(|(fd, _)| *fd == names)
            .map(|(_, access)| access)
    };
    assert_eq!(
        listed(std::slice::from_ref(&configs[1])),
        Some(FS_READ_FILE | FS_READ_DIR)
    );
    assert_eq!(listed(std::slice::from_ref(&configs[0])), None);
}

/// **The real domains over real folders**: shell-con's own opens and lists the
/// store and reads beneath the socket's folder what it made, and a request's,
/// stacked beneath it, does neither in either. Landlock judges no `stat`.
///
/// Perturbation: grant the store or the socket's folder in `shared_rules`, and
/// the request opens it.
#[test]
#[ignore = "a kernel instrument: needs Landlock ABI 9, the floor of shell-con"]
fn a_requests_domain_grants_nothing_beneath_the_store_or_the_sockets_folder() {
    use std::io::ErrorKind::PermissionDenied;
    let scratch = crate::scratch::Folder::new("domain");
    let root = scratch.0.clone();
    for folder in ["work", "tmp", "shm", "serve", "store"] {
        std::fs::create_dir(root.join(folder)).unwrap();
    }
    for file in ["store/content", "serve/keep", "procs", "kill", "events"] {
        std::fs::write(root.join(file), b"x").unwrap();
    }
    std::thread::spawn(move || {
        let open =
            |name: &str| open_judged(&root.join(name), |_| None).expect("a scratch place opens");
        let [work, tmp, shm, serve, store, procs, kill, events] = [
            "work", "tmp", "shm", "serve", "store", "procs", "kill", "events",
        ]
        .map(open);
        let device = |path: &str| open_judged(Path::new(path), |_| None).unwrap();
        let (null, urandom) = (device("/dev/null"), device("/dev/urandom"));
        let places = Places {
            work: &work,
            tmp: &tmp,
            shm: &shm,
            serve: &serve,
            store: &store,
            null: &null,
            urandom: &urandom,
            configs: &[],
            request_procs: &procs,
            request_kill: &kill,
            request_events: &events,
            extra_read: &[],
        };
        let own = ruleset(Domain::ShellCon, &places).unwrap();
        let request = ruleset(Domain::Request, &places).unwrap();
        restrict_self(&own).unwrap();
        std::fs::read_dir(root.join("store")).unwrap();
        std::fs::read(root.join("store/content")).unwrap();
        restrict_self(&request).unwrap();
        std::fs::write(root.join("work/f"), b"x").unwrap();
        for folder in ["store", "serve"] {
            let listed = std::fs::read_dir(root.join(folder)).map(drop);
            assert_eq!(listed.unwrap_err().kind(), PermissionDenied, "{folder}");
            let made = std::fs::write(root.join(folder).join("new"), b"x");
            assert_eq!(made.unwrap_err().kind(), PermissionDenied, "{folder}");
        }
        for file in ["store/content", "serve/keep"] {
            let read = std::fs::read(root.join(file));
            assert_eq!(read.unwrap_err().kind(), PermissionDenied, "{file}");
        }
    })
    .join()
    .unwrap();
}
