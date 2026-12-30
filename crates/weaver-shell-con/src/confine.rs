//! **shell-con's layers** (contract sections 8.2 and 8.3, `weaver-shell-con-Spec`
//! sections 1 and 6): shell-con's own Landlock domain, and each request's
//! domain, seccomp filter and rlimits.
//!
//! **The mechanism is a copy** of the gate's (`crates/weaver-gate/src/tools/
//! confine.rs`): the Landlock structures and the three calls by number, the ABI
//! query, `allow`, `open_judged` and `add_rule`, as written there (#865). The
//! filter and the rules are shell-con's own. A fix to the mechanism in one copy
//! is checked against the other two in the same act.
//!
//! **Built in the parent, applied by the child to itself.** Both rulesets and
//! the filter are built before any fork and held for shell-con's life, so a
//! request's child only restricts and loads, allocating nothing.

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::Path;

use nix::libc;

use crate::config::Config;

// **The seccomp filter names x86-64's architecture word and refuses every
// other** (contract section 8.3), and reads an argument's low word at its
// little-endian offset, so a build for another architecture would offer a
// shell-con whose every request its own filter ends. That build fails here.
#[cfg(not(target_arch = "x86_64"))]
compile_error!("shell-con's seccomp filter is written for x86-64 alone (weaver-shell-con-Spec 1)");

/// The lowest Landlock ABI shell-con stands on: 9 brings pathname-socket
/// lookups (`LANDLOCK_ACCESS_FS_RESOLVE_UNIX`), with scoping (6) beneath it
/// (contract section 8.2).
pub const LANDLOCK_ABI_FLOOR: i64 = 9;

// ------------------------------------------------------------ linux/landlock.h

const CREATE_RULESET_VERSION: u32 = 1 << 0;
const RULE_PATH_BENEATH: u32 = 1;

pub(crate) const FS_EXECUTE: u64 = 1 << 0;
pub(crate) const FS_WRITE_FILE: u64 = 1 << 1;
pub(crate) const FS_READ_FILE: u64 = 1 << 2;
pub(crate) const FS_READ_DIR: u64 = 1 << 3;
const FS_REMOVE_FILE: u64 = 1 << 5;
const FS_MAKE_DIR: u64 = 1 << 7;
const FS_MAKE_REG: u64 = 1 << 8;
const FS_MAKE_SOCK: u64 = 1 << 9;
const FS_TRUNCATE: u64 = 1 << 14;
/// Every filesystem right through ABI 5: `REFER` (2), `TRUNCATE` (3) and
/// `IOCTL_DEV` (5) beside ABI 1's.
const FS_ALL_V5: u64 = (1 << 16) - 1;
/// Pathname UNIX socket lookups, `connect` and an addressed `sendmsg`: ABI 9.
const FS_RESOLVE_UNIX: u64 = 1 << 16;

const NET_BIND_TCP: u64 = 1 << 0;
const NET_CONNECT_TCP: u64 = 1 << 1;

const SCOPE_ABSTRACT_UNIX_SOCKET: u64 = 1 << 0;
const SCOPE_SIGNAL: u64 = 1 << 1;

#[repr(C)]
struct RulesetAttr {
    handled_access_fs: u64,
    handled_access_net: u64,
    scoped: u64,
}

#[repr(C, packed)]
struct PathBeneathAttr {
    allowed_access: u64,
    parent_fd: i32,
}

/// The Landlock ABI this kernel reports, or the errno of the query.
pub fn landlock_abi() -> Result<i64, i32> {
    // SAFETY: the version query takes no attribute and creates nothing.
    let version = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            std::ptr::null::<RulesetAttr>(),
            0usize,
            CREATE_RULESET_VERSION,
        )
    };
    if version < 0 {
        Err(nix::errno::Errno::last_raw())
    } else {
        Ok(version)
    }
}

/// **The floor's judgment of an ABI query** (contract section 8.2): a failed
/// query answers as one below the floor, so nothing stands on a kernel that
/// lacks Landlock. The fault names the ABI read.
pub fn abi_at_floor(query: Result<i64, i32>) -> Result<i64, String> {
    match query {
        Ok(abi) if abi >= LANDLOCK_ABI_FLOOR => Ok(abi),
        Ok(abi) => Err(format!(
            "Landlock ABI {abi} is below the floor of {LANDLOCK_ABI_FLOOR}"
        )),
        Err(errno) => Err(format!(
            "the Landlock ABI query failed: {}",
            nix::errno::Errno::from_raw(errno)
        )),
    }
}

/// What the store does beneath its folder ([`crate::store`]): it makes its two
/// folders, lists them, and makes, reads, writes, cuts, renames and removes
/// the files in them.
const STORE_ACCESS: u64 = FS_READ_FILE
    | FS_READ_DIR
    | FS_WRITE_FILE
    | FS_TRUNCATE
    | FS_MAKE_DIR
    | FS_MAKE_REG
    | FS_REMOVE_FILE;

// ------------------------------------------------------------ the two domains

/// **The descriptors the domains are built from**, opened by start steps 5, 7
/// and 8 and held for shell-con's life (`weaver-shell-con-Spec` section 4).
#[derive(Clone, Copy)]
pub struct Places<'a> {
    pub work: &'a OwnedFd,
    pub tmp: &'a OwnedFd,
    pub shm: &'a OwnedFd,
    pub serve: &'a OwnedFd,
    /// The store, which shell-con's own domain grants and no request's does.
    pub store: &'a OwnedFd,
    pub null: &'a OwnedFd,
    pub urandom: &'a OwnedFd,
    /// What each elected config adds. A request's domain is built from its
    /// own config alone, and shell-con's from all of them.
    pub configs: &'a [Config],
    pub request_procs: &'a OwnedFd,
    pub request_kill: &'a OwnedFd,
    pub request_events: &'a OwnedFd,
    /// Read beneath each, in a test's layout alone: the machine's own
    /// interpreter's library, which the scratch tree stands over.
    #[cfg(test)]
    pub extra_read: &'a [OwnedFd],
}

/// Which of the two domains a ruleset is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    /// shell-con's own (contract section 8.2).
    ShellCon,
    /// Each request's, stacked beneath shell-con's (contract section 8.3).
    Request,
}

/// **The rules both domains grant**, the request's whole list (contract
/// section 8.3's wall row): every right but execute beneath the folder, `/tmp`
/// and `/dev/shm`, and a pathname-socket connect beneath the folder and `/tmp`
/// alone; read and write on `/dev/null`, read on `/dev/urandom`; and what each
/// config of `places` adds: execute and read on each file it may start, read
/// on each file and beneath each folder it reads. With none, no rule grants
/// execute.
fn shared_rules<'a>(places: &'a Places<'a>) -> Vec<(&'a OwnedFd, u64)> {
    let beneath = FS_ALL_V5 & !FS_EXECUTE;
    let mut rules = vec![
        (places.work, beneath | FS_RESOLVE_UNIX),
        (places.tmp, beneath | FS_RESOLVE_UNIX),
        (places.shm, beneath),
        (places.null, FS_READ_FILE | FS_WRITE_FILE),
        (places.urandom, FS_READ_FILE),
    ];
    if places.configs.is_empty() {
        return rules;
    }
    for config in places.configs {
        rules.extend(
            config
                .reads_beneath
                .iter()
                .map(|folder| (folder, FS_READ_FILE | FS_READ_DIR)),
        );
        rules.extend(
            config
                .starts
                .iter()
                .map(|file| (file, FS_EXECUTE | FS_READ_FILE)),
        );
        rules.extend(config.reads.iter().map(|file| (file, FS_READ_FILE)));
    }
    #[cfg(test)]
    rules.extend(
        places
            .extra_read
            .iter()
            .map(|root| (root, FS_READ_FILE | FS_READ_DIR)),
    );
    rules
}

/// **One domain's ruleset**, built from held descriptors: every filesystem
/// right the kernel offers handled, TCP bind and connect handled with no port
/// granted, and signal and abstract-socket scoping. shell-con's adds, beyond
/// the request's (contract section 8.2), what the store does beneath it, making
/// and removing its socket and writing the facts file beneath `/run/serve`,
/// write on `request/`'s `cgroup.procs` and `cgroup.kill` and read on its
/// `cgroup.events`. Nothing beneath `/proc`, and nothing else
/// beneath the cgroup filesystem.
pub fn ruleset(domain: Domain, places: &Places<'_>) -> Result<OwnedFd, String> {
    let attr = RulesetAttr {
        handled_access_fs: FS_ALL_V5 | FS_RESOLVE_UNIX,
        handled_access_net: NET_CONNECT_TCP | NET_BIND_TCP,
        scoped: SCOPE_SIGNAL | SCOPE_ABSTRACT_UNIX_SOCKET,
    };
    // SAFETY: the attribute is a live `repr(C)` value of the size passed.
    let fd = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            &attr as *const RulesetAttr,
            std::mem::size_of::<RulesetAttr>(),
            0u32,
        )
    };
    if fd < 0 {
        let errno = nix::errno::Errno::last();
        return Err(format!("the ruleset: create: {errno}"));
    }
    // SAFETY: a fresh descriptor the kernel returned, owned from here.
    let ruleset = unsafe { OwnedFd::from_raw_fd(fd as RawFd) };
    let mut rules = shared_rules(places);
    if domain == Domain::ShellCon {
        rules.extend([
            (
                places.serve,
                FS_MAKE_SOCK | FS_REMOVE_FILE | FS_MAKE_REG | FS_WRITE_FILE,
            ),
            (places.store, STORE_ACCESS),
            (places.request_procs, FS_WRITE_FILE),
            (places.request_kill, FS_WRITE_FILE),
            (places.request_events, FS_READ_FILE),
        ]);
    }
    for (place, access) in rules {
        add_rule(&ruleset, place, access)?;
    }
    Ok(ruleset)
}

/// **shell-con puts itself in its own domain** (start step 9):
/// no-new-privs, which admin's start already set and a test's thread sets
/// here, then `landlock_restrict_self`. Both act on the calling thread.
pub fn restrict_self(ruleset: &OwnedFd) -> Result<(), String> {
    // SAFETY: prctl and a raw system call on a held descriptor.
    unsafe {
        if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
            return Err(format!("no-new-privs: {}", nix::errno::Errno::last()));
        }
        if libc::syscall(libc::SYS_landlock_restrict_self, ruleset.as_raw_fd(), 0u32) != 0 {
            return Err(format!("restrict: {}", nix::errno::Errno::last()));
        }
    }
    Ok(())
}

/// `path` opened `O_PATH` without following a link at its last component,
/// and judged by `fstat` on that descriptor: `fault` answers why it is not
/// what the rule may take, or nothing.
pub fn open_judged(
    path: &Path,
    fault: impl Fn(&libc::stat) -> Option<String>,
) -> Result<OwnedFd, String> {
    let fd = nix::fcntl::open(
        path,
        nix::fcntl::OFlag::O_PATH | nix::fcntl::OFlag::O_NOFOLLOW | nix::fcntl::OFlag::O_CLOEXEC,
        nix::sys::stat::Mode::empty(),
    )
    .map_err(|errno| format!("{} does not open: {errno}", path.display()))?;
    let stat = nix::sys::stat::fstat(&fd)
        .map_err(|errno| format!("{}: fstat: {errno}", path.display()))?;
    if stat.st_mode & libc::S_IFMT == libc::S_IFLNK {
        return Err(format!("{} is a link", path.display()));
    }
    match fault(&stat) {
        Some(why) => Err(format!("{} {why}", path.display())),
        None => Ok(fd),
    }
}

/// One path-beneath rule on an open descriptor.
fn add_rule(ruleset: &OwnedFd, parent: &OwnedFd, access: u64) -> Result<(), String> {
    let rule = PathBeneathAttr {
        allowed_access: access,
        parent_fd: parent.as_raw_fd(),
    };
    // SAFETY: a live `repr(C, packed)` attribute and two owned descriptors.
    let added = unsafe {
        libc::syscall(
            libc::SYS_landlock_add_rule,
            ruleset.as_raw_fd(),
            RULE_PATH_BENEATH,
            &rule as *const PathBeneathAttr,
            0u32,
        )
    };
    if added != 0 {
        let errno = nix::errno::Errno::last();
        return Err(format!(
            "the ruleset: rule on descriptor {}: {errno}",
            parent.as_raw_fd()
        ));
    }
    Ok(())
}

// ------------------------------------------------------------ the seccomp filter

#[repr(C)]
#[derive(Clone, Copy)]
struct SockFilter {
    code: u16,
    jt: u8,
    jf: u8,
    k: u32,
}

#[repr(C)]
struct SockFprog {
    len: u16,
    filter: *const SockFilter,
}

const BPF_LD_W_ABS: u16 = 0x20;
const BPF_JEQ_K: u16 = 0x15;
const BPF_JGE_K: u16 = 0x35;
const BPF_JSET_K: u16 = 0x45;
const BPF_RET_K: u16 = 0x06;
const SECCOMP_RET_ALLOW: u32 = 0x7fff_0000;
const SECCOMP_RET_ERRNO: u32 = 0x0005_0000;
const AUDIT_ARCH_X86_64: u32 = 0xc000_003e;
const X32_SYSCALL_BIT: u32 = 0x4000_0000;
/// Every refusal of the filter answers `EACCES` (contract section 8.3).
const DENY: u32 = SECCOMP_RET_ERRNO | libc::EACCES as u32;
/// `clone3` answers `ENOSYS`, so the C library falls back to `clone`, whose
/// flags the filter can read.
const NOSYS: u32 = SECCOMP_RET_ERRNO | libc::ENOSYS as u32;

/// `seccomp_data`'s offsets: `nr` at 0, `arch` at 4, `args[0]` at 16 and
/// `args[1]` at 24, each read as its low word, the first on little-endian
/// x86-64.
const DATA_NR: u32 = 0;
const DATA_ARCH: u32 = 4;
const DATA_ARG0_LOW: u32 = 16;
const DATA_ARG1_LOW: u32 = 24;

/// `open_tree_attr`, 467 on x86-64 (`asm/unistd_64.h`), and `file_setattr`,
/// 469, which libc 0.2.189 does not carry.
const SYS_OPEN_TREE_ATTR: u32 = 467;
const SYS_FILE_SETATTR: u32 = 469;
/// `FS_IOC_FSSETXATTR`, `_IOW('X', 32, struct fsxattr)` with that struct's
/// 28 bytes (`linux/fs.h`), which libc 0.2.189 does not carry.
const FS_IOC_FSSETXATTR: u32 = libc::_IOW::<[u8; 28]>('X' as u32, 32) as u32;
const FS_IOC_SETFLAGS: u32 = libc::FS_IOC_SETFLAGS as u32;
const FS_IOC32_SETFLAGS: u32 = libc::FS_IOC32_SETFLAGS as u32;
/// Every `CLONE_NEW*` flag `clone` reads in its low word: `NEWNS`,
/// `NEWCGROUP`, `NEWUTS`, `NEWIPC`, `NEWUSER`, `NEWPID` and `NEWNET`.
/// `CLONE_NEWTIME` is `clone3`'s and `unshare`'s alone, both refused whole.
const CLONE_NEW_ANY: u32 = (libc::CLONE_NEWNS
    | libc::CLONE_NEWCGROUP
    | libc::CLONE_NEWUTS
    | libc::CLONE_NEWIPC
    | libc::CLONE_NEWUSER
    | libc::CLONE_NEWPID
    | libc::CLONE_NEWNET) as u32;

const fn op(code: u16, jt: u8, jf: u8, k: u32) -> SockFilter {
    SockFilter { code, jt, jf, k }
}

/// A plain refusal of one call: two instructions, the accumulator still the
/// number after it.
const fn deny(nr: u32) -> [SockFilter; 2] {
    [op(BPF_JEQ_K, 0, 1, nr), op(BPF_RET_K, 0, 0, DENY)]
}

const fn nr(call: libc::c_long) -> u32 {
    call as u32
}

/// **Which sockets a request's program may make**: the one thing in which the
/// filters of two configs differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sockets {
    /// `AF_UNIX` alone.
    Local,
    /// No family at all, as the gate's shell has it.
    Refused,
}

/// **A request's seccomp filter** (contract section 8.3's sockets,
/// namespaces and file attributes rows), every refusal `EACCES` but
/// `clone3`'s `ENOSYS`:
///
/// - any architecture but x86-64 refused whole, and every x32 call;
/// - `io_uring_setup`, whose `IORING_OP_SOCKET` makes a socket without
///   `socket`;
/// - `socket` and `socketpair` for every family but `AF_UNIX`, or, under
///   [`Sockets::Refused`], for every family;
/// - `unshare`, `setns`, `clone` with any `CLONE_NEW*` flag, and `clone3`;
/// - the mount calls;
/// - `file_setattr`, and `ioctl` for `FS_IOC_FSSETXATTR`, `FS_IOC_SETFLAGS`
///   and `FS_IOC32_SETFLAGS`, each command read by its low 32 bits, as the
///   kernel reads it.
///
/// Each block returns, so a jump is local to its block: a jump goes to the
/// next instruction plus its offset.
///
/// Both filters are built here, from the one table, so they cannot drift.
const fn filter_of(sockets: Sockets) -> [SockFilter; 61] {
    // What `AF_UNIX` answers. The program is otherwise the same.
    let unix = match sockets {
        Sockets::Local => SECCOMP_RET_ALLOW,
        Sockets::Refused => DENY,
    };
    let head = [
        op(BPF_LD_W_ABS, 0, 0, DATA_ARCH),
        op(BPF_JEQ_K, 1, 0, AUDIT_ARCH_X86_64),
        op(BPF_RET_K, 0, 0, DENY),
        op(BPF_LD_W_ABS, 0, 0, DATA_NR),
        op(BPF_JGE_K, 0, 1, X32_SYSCALL_BIT),
        op(BPF_RET_K, 0, 0, DENY),
        op(BPF_JEQ_K, 0, 1, nr(libc::SYS_clone3)),
        op(BPF_RET_K, 0, 0, NOSYS),
    ];
    let plain: [[SockFilter; 2]; 14] = [
        deny(nr(libc::SYS_io_uring_setup)),
        deny(nr(libc::SYS_unshare)),
        deny(nr(libc::SYS_setns)),
        deny(nr(libc::SYS_mount)),
        deny(nr(libc::SYS_umount2)),
        deny(nr(libc::SYS_pivot_root)),
        deny(nr(libc::SYS_move_mount)),
        deny(nr(libc::SYS_open_tree)),
        deny(SYS_OPEN_TREE_ATTR),
        deny(nr(libc::SYS_fsopen)),
        deny(nr(libc::SYS_fsconfig)),
        deny(nr(libc::SYS_fsmount)),
        deny(nr(libc::SYS_fspick)),
        deny(nr(libc::SYS_mount_setattr)),
    ];
    let tail = [
        // file_setattr
        op(BPF_JEQ_K, 0, 1, SYS_FILE_SETATTR),
        op(BPF_RET_K, 0, 0, DENY),
        // socket: AF_UNIX at most
        op(BPF_JEQ_K, 0, 4, nr(libc::SYS_socket)),
        op(BPF_LD_W_ABS, 0, 0, DATA_ARG0_LOW),
        op(BPF_JEQ_K, 0, 1, libc::AF_UNIX as u32),
        op(BPF_RET_K, 0, 0, unix),
        op(BPF_RET_K, 0, 0, DENY),
        // socketpair: AF_UNIX at most
        op(BPF_JEQ_K, 0, 4, nr(libc::SYS_socketpair)),
        op(BPF_LD_W_ABS, 0, 0, DATA_ARG0_LOW),
        op(BPF_JEQ_K, 0, 1, libc::AF_UNIX as u32),
        op(BPF_RET_K, 0, 0, unix),
        op(BPF_RET_K, 0, 0, DENY),
        // clone: no CLONE_NEW* flag
        op(BPF_JEQ_K, 0, 4, nr(libc::SYS_clone)),
        op(BPF_LD_W_ABS, 0, 0, DATA_ARG0_LOW),
        op(BPF_JSET_K, 0, 1, CLONE_NEW_ANY),
        op(BPF_RET_K, 0, 0, DENY),
        op(BPF_RET_K, 0, 0, SECCOMP_RET_ALLOW),
        // ioctl: no attribute change
        op(BPF_JEQ_K, 0, 6, nr(libc::SYS_ioctl)),
        op(BPF_LD_W_ABS, 0, 0, DATA_ARG1_LOW),
        op(BPF_JEQ_K, 3, 0, FS_IOC_FSSETXATTR),
        op(BPF_JEQ_K, 2, 0, FS_IOC_SETFLAGS),
        op(BPF_JEQ_K, 1, 0, FS_IOC32_SETFLAGS),
        op(BPF_RET_K, 0, 0, SECCOMP_RET_ALLOW),
        op(BPF_RET_K, 0, 0, DENY),
        // everything else
        op(BPF_RET_K, 0, 0, SECCOMP_RET_ALLOW),
    ];
    let mut out = [op(0, 0, 0, 0); 61];
    let mut at = 0;
    let mut i = 0;
    while i < head.len() {
        out[at] = head[i];
        at += 1;
        i += 1;
    }
    let mut p = 0;
    while p < plain.len() {
        out[at] = plain[p][0];
        out[at + 1] = plain[p][1];
        at += 2;
        p += 1;
    }
    let mut t = 0;
    while t < tail.len() {
        out[at] = tail[t];
        at += 1;
        t += 1;
    }
    assert!(at == 61, "the filter's length is its instructions'");
    out
}

static LOCAL_FILTER: [SockFilter; 61] = filter_of(Sockets::Local);
static REFUSED_FILTER: [SockFilter; 61] = filter_of(Sockets::Refused);

fn filter_for(sockets: Sockets) -> &'static [SockFilter; 61] {
    match sockets {
        Sockets::Local => &LOCAL_FILTER,
        Sockets::Refused => &REFUSED_FILTER,
    }
}

/// The filter's address, for a child's `pre_exec`: a `static`, so it outlives
/// every fork, and an address, not a pointer, so a closure holding it is
/// `Send`.
pub fn request_filter(sockets: Sockets) -> usize {
    filter_for(sockets).as_ptr() as usize
}

/// **Load the request's filter** on the calling thread (contract section 8.3,
/// step 9). Async-signal-safe: one `prctl` on a static program.
///
/// # Safety
///
/// `filter` is [`request_filter`]'s address, and no-new-privs is set.
pub unsafe fn load_filter(filter: usize) -> std::io::Result<()> {
    let prog = SockFprog {
        len: LOCAL_FILTER.len() as u16,
        filter: filter as *const SockFilter,
    };
    // SAFETY: the program lives in a static; the caller's contract covers the
    // rest.
    if unsafe {
        libc::prctl(
            libc::PR_SET_SECCOMP,
            libc::SECCOMP_MODE_FILTER,
            &prog as *const SockFprog,
            0,
            0,
        )
    } != 0
    {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// **A filter's instructions as `(code, jt, jf, k)`**, read-only, so a test
/// walks the program production loads.
pub fn request_filter_instructions(sockets: Sockets) -> impl Iterator<Item = (u16, u8, u8, u32)> {
    filter_for(sockets).iter().map(|instruction| {
        (
            instruction.code,
            instruction.jt,
            instruction.jf,
            instruction.k,
        )
    })
}

#[cfg(test)]
mod tests;
