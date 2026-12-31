//! **shell-con's child, from the fork to its line** (`weaver-admin-Spec`
//! section 6, items 3 and 4; `weaver-gate-shell-con-contract` sections 8.1 and
//! 8.4): the move into `serve/`, the mount namespace, the credentials, the
//! exec with no-new-privs, and the wait for `ready`. Every step between the
//! fork and the exec is a raw system call on what was prepared before the
//! fork, allocating nothing.

use super::stand::{self, Readiness};
use std::ffi::CString;
use std::io::Read;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd, RawFd};
use std::path::Path;
use std::time::{Duration, Instant};

/// `open_tree`'s and `move_mount`'s flags (`linux/mount.h`).
const OPEN_TREE_CLONE: nix::libc::c_uint = 0x1;
const MOVE_MOUNT_F_EMPTY_PATH: nix::libc::c_uint = 0x4;
/// The number shell-con holds its store at (contract section 8.1).
pub(crate) const STORE_FD: RawFd = 3;
/// `mount_setattr`'s attributes (`linux/mount.h`).
const MOUNT_ATTR_NOSUID: u64 = 0x2;
const MOUNT_ATTR_NODEV: u64 = 0x4;
const MOUNT_ATTR_NOEXEC: u64 = 0x8;
/// The `prctl` options of the credentials (`linux/prctl.h`).
const PR_CAPBSET_DROP: nix::libc::c_int = 24;
const PR_SET_SECUREBITS: nix::libc::c_int = 28;
const PR_CAP_AMBIENT: nix::libc::c_int = 47;
const PR_CAP_AMBIENT_CLEAR_ALL: nix::libc::c_ulong = 4;
/// `capget`'s and `capset`'s header version, 64-bit sets in two words
/// (`linux/capability.h`).
const LINUX_CAPABILITY_VERSION_3: u32 = 0x2008_0522;

/// `struct __user_cap_header_struct`.
#[repr(C)]
pub(crate) struct CapHeader {
    pub(crate) version: u32,
    pub(crate) pid: nix::libc::c_int,
}

/// `struct __user_cap_data_struct`, one of the two words of each set.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct CapData {
    pub(crate) effective: u32,
    pub(crate) permitted: u32,
    pub(crate) inheritable: u32,
}

/// The calling thread's three sets, read by `capget`.
///
/// # Safety
/// Async-signal-safe: one system call on stack memory.
pub(crate) unsafe fn capget() -> std::io::Result<(CapHeader, [CapData; 2])> {
    let mut header = CapHeader {
        version: LINUX_CAPABILITY_VERSION_3,
        pid: 0,
    };
    let mut data = [CapData {
        effective: 0,
        permitted: 0,
        inheritable: 0,
    }; 2];
    // SAFETY: the header and two data words the kernel's version 3 reads.
    let answered =
        unsafe { nix::libc::syscall(nix::libc::SYS_capget, &mut header, data.as_mut_ptr()) };
    step(answered as nix::libc::c_int, b"capget")?;
    Ok((header, data))
}

/// The calling thread's three sets written by `capset`.
///
/// # Safety
/// Async-signal-safe: one system call on stack memory.
pub(crate) unsafe fn capset(
    mut header: CapHeader,
    data: [CapData; 2],
    name: &'static [u8],
) -> std::io::Result<()> {
    // SAFETY: the header and two data words the kernel's version 3 reads.
    let answered = unsafe { nix::libc::syscall(nix::libc::SYS_capset, &mut header, data.as_ptr()) };
    step(answered as nix::libc::c_int, name).map(|_| ())
}

/// **The secure bits of contract section 8.1, step 3**: `SECBIT_NOROOT` and
/// `SECBIT_NO_CAP_AMBIENT_RAISE` set, `SECBIT_KEEP_CAPS` left off, and the
/// three locked, as shell-con's step 4 reads them.
pub(crate) const SECURE_BITS: nix::libc::c_int = nix::libc::SECBIT_NOROOT
    | nix::libc::SECBIT_NOROOT_LOCKED
    | nix::libc::SECBIT_NO_CAP_AMBIENT_RAISE
    | nix::libc::SECBIT_NO_CAP_AMBIENT_RAISE_LOCKED
    | nix::libc::SECBIT_KEEP_CAPS_LOCKED;

/// The flags of every mount the namespace lays for the agent's code.
const SEALED: nix::libc::c_ulong =
    nix::libc::MS_NOEXEC | nix::libc::MS_NOSUID | nix::libc::MS_NODEV;

/// `struct mount_attr`.
#[repr(C)]
struct MountAttr {
    attr_set: u64,
    attr_clr: u64,
    propagation: u64,
    userns_fd: u64,
}

/// **What the namespace is laid from**, opened before the fork: the socket
/// folder in the run directory, as a descriptor the child clones before
/// anything is mounted over it, and the three tmpfs mounts' data.
pub(crate) struct Namespace {
    pub(crate) sockets: RawFd,
    pub(crate) work: CString,
    pub(crate) tmp: CString,
    pub(crate) shm: CString,
}

impl Namespace {
    pub(crate) fn new(
        sockets: BorrowedFd<'_>,
        bounds: &weaver_types::ResolvedShellConBounds,
        uid: u32,
        gid: u32,
    ) -> Self {
        let work = stand::work_data(bounds.folder_bytes, bounds.folder_files, uid, gid);
        Namespace {
            sockets: sockets.as_raw_fd(),
            work: CString::new(work).expect("no NUL in digits"),
            tmp: CString::new(stand::tmpfs_data(bounds.tmp_bytes)).expect("no NUL in digits"),
            shm: CString::new(stand::tmpfs_data(bounds.shm_bytes)).expect("no NUL in digits"),
        }
    }
}

/// **A step's answer, its failure said by name** on standard error, which
/// is `shell-con.log` (Spec section 8), so a shell-con that never execs leaves
/// which step refused it. Static bytes and one `write`, allocation-free; the
/// error is read before the write can change it.
fn step(answer: nix::libc::c_int, name: &'static [u8]) -> std::io::Result<nix::libc::c_int> {
    if answer >= 0 {
        return Ok(answer);
    }
    let error = std::io::Error::last_os_error();
    // SAFETY: write is async-signal-safe, on static bytes.
    unsafe {
        let said = b"weaver-admin: shell-con's start step failed: ";
        nix::libc::write(2, said.as_ptr().cast(), said.len());
        nix::libc::write(2, name.as_ptr().cast(), name.len());
        nix::libc::write(2, b"\n".as_ptr().cast(), 1);
    }
    Err(error)
}

/// A detached clone of the tree at `fd`, by `open_tree`.
///
/// # Safety
/// Async-signal-safe; `fd` stays open across the call.
unsafe fn clone_tree(fd: RawFd) -> std::io::Result<RawFd> {
    // SAFETY: one system call on a borrowed descriptor and a static string.
    let cloned = unsafe {
        nix::libc::syscall(
            nix::libc::SYS_open_tree,
            fd,
            c"".as_ptr(),
            OPEN_TREE_CLONE
                | nix::libc::O_CLOEXEC as nix::libc::c_uint
                | nix::libc::AT_EMPTY_PATH as nix::libc::c_uint,
        )
    };
    step(cloned as nix::libc::c_int, b"open_tree")
}

/// `tree` attached at `target` by `move_mount`, then made
/// `noexec,nosuid,nodev` by a bind remount.
///
/// # Safety
/// Async-signal-safe; `target` is a static path.
unsafe fn attach(tree: RawFd, target: &std::ffi::CStr) -> std::io::Result<()> {
    // SAFETY: system calls on a descriptor this child holds and static paths.
    unsafe {
        step(
            nix::libc::syscall(
                nix::libc::SYS_move_mount,
                tree,
                c"".as_ptr(),
                nix::libc::AT_FDCWD,
                target.as_ptr(),
                MOVE_MOUNT_F_EMPTY_PATH,
            ) as nix::libc::c_int,
            b"move_mount",
        )?;
        nix::libc::close(tree);
        step(
            nix::libc::mount(
                std::ptr::null(),
                target.as_ptr(),
                std::ptr::null(),
                nix::libc::MS_REMOUNT | nix::libc::MS_BIND | SEALED,
                std::ptr::null(),
            ),
            b"the attached mount's flags",
        )?;
    }
    Ok(())
}

/// **The store, cloned as a detached tree** that is never attached
/// (contract section 8.1, step 2). The programs of a call run as shell-con's
/// account and Landlock judges no `chmod`, so the store must have no name to
/// call it by. The flags go on the detached mount itself, since a bind
/// remount needs a path. Cloned in admin, so a refusal is said by name, and
/// copied high, so no placement in the child lands on it.
pub(crate) fn clone_store(store: BorrowedFd<'_>) -> Result<OwnedFd, String> {
    // SAFETY: the descriptor is borrowed for the call.
    let cloned = unsafe { clone_tree(store.as_raw_fd()) }
        .map_err(|error| format!("does not clone: {error}"))?;
    // SAFETY: the clone was just made and nothing else owns it.
    let cloned = unsafe { OwnedFd::from_raw_fd(cloned) };
    let attributes = MountAttr {
        attr_set: MOUNT_ATTR_NOSUID | MOUNT_ATTR_NODEV | MOUNT_ATTR_NOEXEC,
        attr_clr: 0,
        propagation: 0,
        userns_fd: 0,
    };
    // SAFETY: one system call on an owned descriptor, a static string and a
    // structure whose size is given.
    let sealed = unsafe {
        nix::libc::syscall(
            nix::libc::SYS_mount_setattr,
            cloned.as_raw_fd(),
            c"".as_ptr(),
            nix::libc::AT_EMPTY_PATH,
            &attributes,
            std::mem::size_of::<MountAttr>(),
        )
    };
    if sealed < 0 {
        let error = std::io::Error::last_os_error();
        return Err(format!("does not take noexec,nosuid,nodev: {error}"));
    }
    crate::start::high(cloned.as_raw_fd()).map_err(|error| format!("does not copy: {error}"))
}

/// **Descriptor 3 held until the spawn has made its own descriptors**, so
/// the standard library's pipe, which reports a failed exec, is not at the
/// number the child places the store on. Where 3 is taken already the copy
/// lands above it, and 3 stays taken.
pub(crate) fn hold_store_number(store: BorrowedFd<'_>) -> std::io::Result<OwnedFd> {
    // SAFETY: F_DUPFD_CLOEXEC on a borrowed descriptor.
    let raw = unsafe { nix::libc::fcntl(store.as_raw_fd(), nix::libc::F_DUPFD_CLOEXEC, STORE_FD) };
    if raw < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: the number was just made and nothing else owns it.
    Ok(unsafe { OwnedFd::from_raw_fd(raw) })
}

/// **The hand-over**: the store at descriptor 3, not close-on-exec. It comes
/// after the namespace, when the child needs no other descriptor it was
/// handed. A refusal writes one byte to `refused`, so admin can name the
/// store: the spawn carries back an error number alone.
///
/// # Safety
/// For the child between fork and exec: async-signal-safe.
pub(crate) unsafe fn hand_store(store: RawFd, refused: RawFd) -> std::io::Result<()> {
    let handed = crate::start::place(store, STORE_FD).and_then(|()| {
        // SAFETY: one system call on the number just placed.
        let cleared = unsafe { nix::libc::fcntl(STORE_FD, nix::libc::F_SETFD, 0) };
        step(cleared, b"the store at descriptor 3").map(|_| ())
    });
    if handed.is_err() {
        // SAFETY: write is async-signal-safe, on a static byte.
        unsafe { nix::libc::write(refused, b"s".as_ptr().cast(), 1) };
    }
    handed
}

/// **The mount namespace** (contract section 8.1, step 2), in its order:
/// the socket folder cloned as a detached tree before anything is mounted,
/// and before the unshare, since `open_tree` clones only a mount of the
/// caller's own namespace; the namespace unshared with
/// propagation private; an empty tmpfs on `/run` holding `work` and `serve`;
/// the folder in memory mounted at `/run/work` and the socket folder
/// attached at `/run/serve`, each `noexec,nosuid,nodev`; `/run` remounted
/// read-only; `/dev/log` covered with `/dev/null` where it is a socket; and
/// a private tmpfs on `/tmp` and on `/dev/shm` with their declared sizes.
///
/// # Safety
/// For the child between fork and exec: async-signal-safe, allocating
/// nothing, every string prepared before the fork.
pub(crate) unsafe fn lay_namespace(namespace: &Namespace) -> std::io::Result<()> {
    // SAFETY: each call is one async-signal-safe system call on descriptors
    // and strings the caller prepared before the fork.
    unsafe {
        let serve = clone_tree(namespace.sockets)?;
        step(nix::libc::unshare(nix::libc::CLONE_NEWNS), b"unshare")?;
        step(
            nix::libc::mount(
                std::ptr::null(),
                c"/".as_ptr(),
                std::ptr::null(),
                nix::libc::MS_REC | nix::libc::MS_PRIVATE,
                std::ptr::null(),
            ),
            b"private propagation",
        )?;
        step(
            nix::libc::mount(
                c"tmpfs".as_ptr(),
                c"/run".as_ptr(),
                c"tmpfs".as_ptr(),
                SEALED,
                c"mode=0755,size=1m,nr_inodes=64".as_ptr().cast(),
            ),
            b"the /run tmpfs",
        )?;
        step(nix::libc::mkdir(c"/run/work".as_ptr(), 0o755), b"/run/work")?;
        step(
            nix::libc::mkdir(c"/run/serve".as_ptr(), 0o755),
            b"/run/serve",
        )?;
        // **`noswap` or no load**: without it the kernel may write the
        // folder to a swap drive.
        step(
            nix::libc::mount(
                c"tmpfs".as_ptr(),
                c"/run/work".as_ptr(),
                c"tmpfs".as_ptr(),
                SEALED,
                namespace.work.as_ptr().cast(),
            ),
            b"the folder's tmpfs",
        )?;
        attach(serve, c"/run/serve")?;
        step(
            nix::libc::mount(
                std::ptr::null(),
                c"/run".as_ptr(),
                std::ptr::null(),
                nix::libc::MS_REMOUNT | nix::libc::MS_BIND | nix::libc::MS_RDONLY | SEALED,
                std::ptr::null(),
            ),
            b"/run read-only",
        )?;
        let mut log: nix::libc::stat = std::mem::zeroed();
        if nix::libc::lstat(c"/dev/log".as_ptr(), &mut log) == 0
            && log.st_mode & nix::libc::S_IFMT == nix::libc::S_IFSOCK
        {
            step(
                nix::libc::mount(
                    c"/dev/null".as_ptr(),
                    c"/dev/log".as_ptr(),
                    std::ptr::null(),
                    nix::libc::MS_BIND,
                    std::ptr::null(),
                ),
                b"/dev/log",
            )?;
        }
        for (target, data) in [(c"/tmp", &namespace.tmp), (c"/dev/shm", &namespace.shm)] {
            step(
                nix::libc::mount(
                    c"tmpfs".as_ptr(),
                    target.as_ptr(),
                    c"tmpfs".as_ptr(),
                    SEALED,
                    data.as_ptr().cast(),
                ),
                b"a request's tmpfs",
            )?;
        }
    }
    Ok(())
}

/// **The capabilities** (contract section 8.1, step 3), in their order:
/// the bounding set cleared through `last_cap`, the ambient set cleared,
/// the inheritable set cleared by `capset`, so the sets shell-con execs
/// with are empty and not assumed so, the secure bits set and locked, and
/// no-new-privs.
///
/// # Safety
/// For the child between fork and exec: async-signal-safe.
pub(crate) unsafe fn clear_capabilities(last_cap: u32) -> std::io::Result<()> {
    // SAFETY: each call is one async-signal-safe system call.
    unsafe {
        for cap in 0..=last_cap {
            step(
                nix::libc::prctl(PR_CAPBSET_DROP, cap as nix::libc::c_ulong, 0, 0, 0),
                b"the bounding set",
            )?;
        }
        step(
            nix::libc::prctl(PR_CAP_AMBIENT, PR_CAP_AMBIENT_CLEAR_ALL, 0, 0, 0),
            b"the ambient set",
        )?;
        let (header, mut data) = capget()?;
        for word in &mut data {
            word.inheritable = 0;
        }
        capset(header, data, b"the inheritable set")?;
        step(
            nix::libc::prctl(
                PR_SET_SECUREBITS,
                SECURE_BITS as nix::libc::c_ulong,
                0,
                0,
                0,
            ),
            b"the secure bits",
        )?;
        step(
            nix::libc::prctl(nix::libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0),
            b"no-new-privs",
        )?;
    }
    Ok(())
}

/// **The drop** (contract section 8.1, step 3): no supplementary group,
/// then shell-con's own group and its uid, which, under the secure bits,
/// clears the permitted and effective sets.
///
/// # Safety
/// For the child between fork and exec: async-signal-safe.
pub(crate) unsafe fn drop_to_shell_con(uid: u32, gid: u32) -> std::io::Result<()> {
    // SAFETY: each call is one async-signal-safe system call.
    unsafe {
        step(nix::libc::setgroups(0, std::ptr::null()), b"setgroups")?;
        step(nix::libc::setresgid(gid, gid, gid), b"setresgid")?;
        step(nix::libc::setresuid(uid, uid, uid), b"setresuid")?;
    }
    Ok(())
}

/// **The kernel's last capability**, read before the fork from
/// `/proc/sys/kernel/cap_last_cap`, so the child clears every one this
/// kernel knows.
pub(crate) fn last_cap() -> std::io::Result<u32> {
    std::fs::read_to_string("/proc/sys/kernel/cap_last_cap")?
        .trim()
        .parse()
        .map_err(|_| std::io::Error::other("cap_last_cap does not parse"))
}

/// What the start step hands shell-con it forks.
pub(crate) struct ShellConStart<'a> {
    pub(crate) binary: &'a Path,
    pub(crate) vector: Vec<std::ffi::OsString>,
    pub(crate) uid: u32,
    pub(crate) gid: u32,
    /// `shell-con/serve/cgroup.procs`, opened before the fork: the child moves
    /// itself in first (Spec 6.1).
    pub(crate) placement: RawFd,
    pub(crate) namespace: Namespace,
    /// The store as [`clone_store`] made it.
    pub(crate) store: OwnedFd,
    /// `shell-con.log`, or `/dev/null` where it was refused (Spec section 8).
    pub(crate) log: std::process::Stdio,
}

/// **Forks shell-con** (contract section 8.1): standard input `/dev/null`,
/// standard output a pipe this side holds, standard error `shell-con.log`, no
/// environment but `LANG`, the store at descriptor 3 and every other
/// descriptor sealed (Spec section 10's allowlist); then, in the child, the move into `serve/`, a new session,
/// the namespace, the credentials, the store's hand-over and the exec. A
/// refusal answers in words.
pub(crate) fn spawn(start: ShellConStart<'_>) -> Result<std::process::Child, String> {
    use std::os::unix::process::CommandExt;
    let forked = |error: std::io::Error| format!("does not fork: {error}");
    let last_cap = last_cap().map_err(forked)?;
    let ShellConStart {
        binary,
        vector,
        uid,
        gid,
        placement,
        namespace,
        store,
        log,
    } = start;
    let held = hold_store_number(store.as_fd())
        .map_err(|error| format!("its store does not reach descriptor 3: {error}"))?;
    let (noted, note) =
        nix::unistd::pipe2(nix::fcntl::OFlag::O_CLOEXEC | nix::fcntl::OFlag::O_NONBLOCK)
            .map_err(|errno| format!("does not fork: {errno}"))?;
    let (handed, note_raw) = (store.as_raw_fd(), note.as_raw_fd());
    let mut command = std::process::Command::new(binary);
    command
        .args(&vector)
        .env_clear()
        .env("LANG", "C.UTF-8")
        .current_dir("/")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(log);
    // SAFETY: every call below is async-signal-safe, run in the child
    // between fork and exec.
    unsafe {
        command.pre_exec(move || {
            crate::containment::place_self(placement)?;
            crate::start::seal_except(&[])?;
            crate::start::detach_and_reset()?;
            lay_namespace(&namespace)?;
            clear_capabilities(last_cap)?;
            drop_to_shell_con(uid, gid)?;
            hand_store(handed, note_raw)
        });
    }
    let spawned =
        weaver_types::domain::start_in(weaver_types::domain::Domain::ShellCon, binary, || {
            command.spawn()
        });
    drop(held);
    spawned.map_err(|error| match nix::unistd::read(&noted, &mut [0u8; 1]) {
        Ok(1) => format!("its store is not handed over at descriptor 3: {error}"),
        _ => forked(error),
    })
}

/// **The readiness wait** (contract section 8.4): up to `bound` for one
/// line on shell-con's standard output. The line is judged whole by
/// [`stand::judge_line`]; output that closes first is shell-con's exit,
/// its status read where it has one. The read end closes when the wait
/// answers: shell-con writes nothing more on its standard output, putting
/// `/dev/null` over it after its line (`weaver-shell-con-Spec` section 4, step
/// 11), so no later write of shell-con meets the closed pipe.
pub(crate) fn wait_ready(child: &mut std::process::Child, bound: Duration) -> Readiness {
    let Some(stdout) = child.stdout.take() else {
        return Readiness::Exited(None);
    };
    let deadline = Instant::now() + bound;
    let mut line = Vec::new();
    let mut stdout = stdout;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Readiness::Bound;
        }
        let mut poll = [nix::poll::PollFd::new(
            // SAFETY: the pipe stays open while `stdout` lives.
            unsafe { BorrowedFd::borrow_raw(stdout.as_raw_fd()) },
            nix::poll::PollFlags::POLLIN,
        )];
        let millis = u16::try_from(left.as_millis()).unwrap_or(u16::MAX);
        match nix::poll::poll(&mut poll, nix::poll::PollTimeout::from(millis)) {
            Ok(0) => continue,
            Ok(_) => {}
            Err(nix::errno::Errno::EINTR) => continue,
            Err(_) => return Readiness::Exited(None),
        }
        let mut byte = [0u8; 1];
        match stdout.read(&mut byte) {
            Ok(0) => return Readiness::Exited(exit_status(child)),
            Ok(_) if byte[0] == b'\n' => return stand::judge_line(&line),
            // A line longer than any word is out of shape whatever follows.
            Ok(_) if line.len() >= 64 => return Readiness::OutOfShape,
            Ok(_) => line.push(byte[0]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return Readiness::Exited(exit_status(child)),
        }
    }
}

/// The exit status of a shell-con whose output closed, waited for briefly.
fn exit_status(child: &mut std::process::Child) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;
    let deadline = Instant::now() + Duration::from_secs(1);
    while Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            return status.code().or(status.signal().map(|signal| 128 + signal));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

/// **The socket folder, opened before the fork for its clone and judged on
/// that descriptor** (Spec section 6, step 1): `O_PATH`, a directory, no
/// link followed, owned by shell-con's account, grouped to the agent's
/// own group, mode `2750`, as [`super::lay_socket_folder`] laid it. Any
/// other shape answers why, and the stand refuses.
pub(crate) fn open_sockets(
    run_directory: &Path,
    owner: u32,
    group: u32,
) -> Result<OwnedFd, String> {
    let opened = nix::fcntl::open(
        &run_directory.join(super::SOCKET_FOLDER),
        nix::fcntl::OFlag::O_PATH
            | nix::fcntl::OFlag::O_DIRECTORY
            | nix::fcntl::OFlag::O_NOFOLLOW
            | nix::fcntl::OFlag::O_CLOEXEC,
        nix::sys::stat::Mode::empty(),
    )
    .map_err(|errno| format!("does not open as a directory: {errno}"))?;
    let stat =
        nix::sys::stat::fstat(opened.as_fd()).map_err(|errno| format!("does not stat: {errno}"))?;
    let mode = stat.st_mode & 0o7777;
    if stat.st_mode & nix::libc::S_IFMT != nix::libc::S_IFDIR
        || (stat.st_uid, stat.st_gid, mode) != (owner, group, super::SOCKET_FOLDER_MODE)
    {
        return Err(format!(
            "is uid {} group {} mode {mode:o}, not shell-con's (uid {owner}) grouped {group} at \
             {:o}",
            stat.st_uid,
            stat.st_gid,
            super::SOCKET_FOLDER_MODE
        ));
    }
    Ok(opened)
}

#[cfg(test)]
mod tests;
