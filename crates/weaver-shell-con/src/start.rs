//! **The start** (`weaver-shell-con-Spec` section 4): twelve steps, each before
//! the next and none after the first `ready`. A failure writes its word in
//! place of `ready`, one line to `shell-con.log` naming the step and the system's
//! error, and exits 2.

use std::io::Write;
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::Path;

use nix::fcntl::OFlag;
use nix::libc;
use nix::sys::socket::{
    AddressFamily, Backlog, SockFlag, SockType, UnixAddr, bind, listen, socket,
};
use nix::sys::stat::{Mode, SFlag, fstat};

use crate::cgroup::Cgroup;
use crate::config::Config;
use crate::confine::{self, Domain, Places};
use crate::files::Files;
use crate::layout::Layout;
use crate::vector::Vector;

/// The eleven start words, in their steps' order (section 4's table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    Vector,
    LandlockAbi,
    Capabilities,
    SecureBits,
    Cgroup,
    OomScore,
    Closure,
    Folder,
    Store,
    Domain,
    Bind,
}

impl Word {
    pub fn word(self) -> &'static str {
        match self {
            Word::Vector => "vector",
            Word::LandlockAbi => "landlock_abi",
            Word::Capabilities => "capabilities",
            Word::SecureBits => "secure_bits",
            Word::Cgroup => "cgroup",
            Word::OomScore => "oom_score",
            Word::Closure => "closure",
            Word::Folder => "folder",
            Word::Store => "store",
            Word::Domain => "domain",
            Word::Bind => "bind",
        }
    }
}

/// The namespace's places, opened by step 8 and held for shell-con's life.
pub struct Folders {
    pub work: OwnedFd,
    pub tmp: OwnedFd,
    pub shm: OwnedFd,
    pub serve: OwnedFd,
    pub null: OwnedFd,
    pub urandom: OwnedFd,
    #[cfg(test)]
    pub extra_read: Vec<OwnedFd>,
}

/// A config, and the domain of its requests, built from the same descriptors
/// as shell-con's own.
#[derive(Debug)]
pub struct Program {
    pub config: Config,
    pub domain: OwnedFd,
    /// The change into the program's SELinux domain, where shell-con runs in
    /// one of ours.
    pub selinux: Option<crate::selinux::Change>,
}

/// What a start that reached `ready` holds for the serve loop.
pub struct Standing {
    pub vector: Vector,
    pub layout: Layout,
    pub abi: i64,
    pub cgroup: Cgroup,
    pub shortage: Shortage,
    pub folders: Folders,
    /// The elected tools that run a program, of those the vector's tools
    /// hold.
    pub programs: Vec<Program>,
    pub listener: OwnedFd,
}

/// **Step 3**: `CapInh`, `CapPrm`, `CapEff`, `CapBnd` and `CapAmb` of the
/// status text are each zero.
pub fn judge_capabilities(status: &str) -> Result<(), String> {
    for set in ["CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb"] {
        let value = status
            .lines()
            .find_map(|line| line.strip_prefix(set)?.strip_prefix(':'))
            .ok_or_else(|| format!("{set} is not in the status"))?;
        match u64::from_str_radix(value.trim(), 16) {
            Ok(0) => {}
            Ok(bits) => return Err(format!("{set} is {bits:016x}, not empty")),
            Err(_) => return Err(format!("{set} does not read")),
        }
    }
    Ok(())
}

/// The secure bits contract section 8.1 step 3 sets: `SECBIT_NOROOT` and
/// `SECBIT_NO_CAP_AMBIENT_RAISE`, and the locks of those two and of
/// `SECBIT_KEEP_CAPS`.
pub const SECURE_BITS: i32 = libc::SECBIT_NOROOT
    | libc::SECBIT_NOROOT_LOCKED
    | libc::SECBIT_NO_CAP_AMBIENT_RAISE
    | libc::SECBIT_NO_CAP_AMBIENT_RAISE_LOCKED
    | libc::SECBIT_KEEP_CAPS_LOCKED;

/// **Step 4**: the five bits set and `SECBIT_KEEP_CAPS` clear.
pub fn judge_securebits(bits: i32) -> Result<(), String> {
    if bits & SECURE_BITS != SECURE_BITS || bits & libc::SECBIT_KEEP_CAPS != 0 {
        return Err(format!("the secure bits read {bits:#x}"));
    }
    Ok(())
}

fn securebits(layout: &Layout) -> Result<i32, String> {
    #[cfg(test)]
    if let Some(bits) = layout.securebits {
        return Ok(bits);
    }
    let _ = layout;
    // SAFETY: a read of the calling thread's secure bits.
    let bits = unsafe { libc::prctl(libc::PR_GET_SECUREBITS, 0, 0, 0, 0) };
    if bits < 0 {
        return Err(format!("PR_GET_SECUREBITS: {}", nix::errno::Errno::last()));
    }
    Ok(bits)
}

/// **shell-con's standing at a shortage of memory**: its own `oom_score_adj`,
/// opened before its domain and held, since the domain grants nothing beneath
/// `/proc`. A program inherits the value at its fork and has no `/proc` to
/// write another, so shell-con stands at [`Shortage::PROGRAMS`] for the fork
/// alone and at [`Shortage::OWN`] otherwise. The kernel's killer takes the
/// process with the largest memory and standing together, so with one value for
/// both it takes shell-con before a program of many small processes.
pub struct Shortage {
    file: std::fs::File,
}

impl Shortage {
    /// A program's: the first to go.
    pub const PROGRAMS: &str = "1000";
    /// shell-con's own: before the agent's other processes, after a program.
    pub const OWN: &str = "500";

    /// **Step 6**: each value written and read back, shell-con's own last.
    fn open(path: &Path) -> Result<Shortage, String> {
        let file = std::fs::File::options()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let shortage = Shortage { file };
        for value in [Self::PROGRAMS, Self::OWN] {
            shortage
                .stand_at(value)
                .map_err(|error| format!("{}: {error}", path.display()))?;
        }
        Ok(shortage)
    }

    /// `value` written, then read back.
    pub fn stand_at(&self, value: &str) -> std::io::Result<()> {
        use std::os::unix::fs::FileExt;
        self.file.write_all_at(format!("{value}\n").as_bytes(), 0)?;
        let mut read = [0u8; 16];
        let length = self.file.read_at(&mut read, 0)?;
        let read = String::from_utf8_lossy(&read[..length]);
        if read.lines().next() != Some(value) {
            return Err(std::io::Error::other(format!(
                "reads {read:?} after {value}"
            )));
        }
        Ok(())
    }
}

/// One place of step 8, opened `O_PATH` with no link followed at its last
/// component, and judged its kind: a folder, or the character device of
/// `device`'s major and minor.
fn place(path: &Path, device: Option<(u64, u64)>) -> Result<OwnedFd, String> {
    let fd = nix::fcntl::open(
        path,
        OFlag::O_PATH | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
        Mode::empty(),
    )
    .map_err(|errno| format!("{}: {errno}", path.display()))?;
    of_kind(&fd, &path.display().to_string(), device)?;
    Ok(fd)
}

/// Judge a held descriptor a folder, or the character device of `device`.
fn of_kind(fd: &OwnedFd, name: &str, device: Option<(u64, u64)>) -> Result<(), String> {
    let stat = fstat(fd).map_err(|errno| format!("{name}: fstat: {errno}"))?;
    let kind = SFlag::from_bits_truncate(stat.st_mode) & SFlag::S_IFMT;
    let fits = match device {
        None => kind == SFlag::S_IFDIR,
        Some((major, minor)) => {
            kind == SFlag::S_IFCHR
                && libc::major(stat.st_rdev) as u64 == major
                && libc::minor(stat.st_rdev) as u64 == minor
        }
    };
    if !fits {
        return Err(format!("{name} is not of its kind"));
    }
    Ok(())
}

fn folders(layout: &Layout) -> Result<Folders, String> {
    Ok(Folders {
        work: place(&layout.work, None)?,
        tmp: place(&layout.tmp, None)?,
        shm: place(&layout.shm, None)?,
        serve: place(&layout.serve, None)?,
        null: place(&layout.null, Some((1, 3)))?,
        urandom: place(&layout.urandom, Some((1, 9)))?,
        #[cfg(test)]
        extra_read: layout
            .extra_read
            .iter()
            .map(|path| place(path, None))
            .collect::<Result<_, _>>()?,
    })
}

/// **Step 11**: a socket that stands from an earlier load is removed, never
/// another kind of file; then `shell-con.sock` binds, is made `0660` by
/// `fchmodat` beneath the folder's descriptor, and listens. A connect before
/// the `listen` is refused, and the folder is shell-con's alone, so nothing
/// meets the socket at the bind's mode. The umask is left as it stands, as a
/// change to it is the whole process's.
fn bind_socket(layout: &Layout, serve: &OwnedFd) -> Result<OwnedFd, String> {
    match nix::sys::stat::fstatat(
        serve,
        "shell-con.sock",
        nix::fcntl::AtFlags::AT_SYMLINK_NOFOLLOW,
    ) {
        Ok(stat) if SFlag::from_bits_truncate(stat.st_mode) & SFlag::S_IFMT == SFlag::S_IFSOCK => {
            nix::unistd::unlinkat(
                serve,
                "shell-con.sock",
                nix::unistd::UnlinkatFlags::NoRemoveDir,
            )
            .map_err(|errno| format!("the standing socket: {errno}"))?;
        }
        Ok(_) => return Err("shell-con.sock stands and is not a socket".to_string()),
        Err(nix::errno::Errno::ENOENT) => {}
        Err(errno) => return Err(format!("shell-con.sock: {errno}")),
    }
    let listener = socket(
        AddressFamily::Unix,
        SockType::Stream,
        SockFlag::SOCK_CLOEXEC | SockFlag::SOCK_NONBLOCK,
        None,
    )
    .map_err(|errno| format!("socket: {errno}"))?;
    let address =
        UnixAddr::new(&layout.socket()).map_err(|errno| format!("the address: {errno}"))?;
    bind(listener.as_raw_fd(), &address).map_err(|errno| format!("bind: {errno}"))?;
    nix::sys::stat::fchmodat(
        serve,
        "shell-con.sock",
        Mode::from_bits_truncate(0o660),
        nix::sys::stat::FchmodatFlags::FollowSymlink,
    )
    .map_err(|errno| format!("the socket's mode: {errno}"))?;
    listen(&listener, Backlog::new(8).expect("a small backlog"))
        .map_err(|errno| format!("listen: {errno}"))?;
    Ok(listener)
}

/// **Steps 1 to 11**, each with its word. `exe` is `/proc/self/exe` as read,
/// or `None` where it did not read.
pub fn start(
    args: &[String],
    exe: Option<&Path>,
    own_uid: u32,
    layout: Layout,
    store: Option<OwnedFd>,
) -> Result<(Standing, Files), (Word, String)> {
    let exe = exe.ok_or((Word::Vector, "/proc/self/exe does not read".to_string()))?;
    let vector = Vector::parse(args, exe, own_uid).map_err(|why| (Word::Vector, why))?;
    let abi =
        confine::abi_at_floor(confine::landlock_abi()).map_err(|why| (Word::LandlockAbi, why))?;
    let status = std::fs::read_to_string(&layout.status).map_err(|error| {
        (
            Word::Capabilities,
            format!("{}: {error}", layout.status.display()),
        )
    })?;
    judge_capabilities(&status).map_err(|why| (Word::Capabilities, why))?;
    securebits(&layout)
        .and_then(judge_securebits)
        .map_err(|why| (Word::SecureBits, why))?;
    let cgroup =
        Cgroup::open(&layout.own_cgroup, &layout.cgroup_root).map_err(|why| (Word::Cgroup, why))?;
    let shortage = Shortage::open(&layout.oom_score_adj).map_err(|why| (Word::OomScore, why))?;
    // Step 7 is made for the elected configs alone: with none, no file of a
    // program is read and no domain grants one.
    let mut configs = vector
        .programs
        .iter()
        .map(|values| values.judge(&vector.prefix, layout.owner, &layout))
        .collect::<Result<Vec<Config>, String>>()
        .map_err(|why| (Word::Closure, why))?;
    let folders = folders(&layout).map_err(|why| (Word::Folder, why))?;
    // A folder a config lists is opened for that config alone.
    for config in &mut configs {
        if let Some(path) = &config.listed {
            let folder = place(path, None).map_err(|why| (Word::Folder, why))?;
            config.reads_beneath.push(folder);
        }
    }
    // Step 9. `keep` is read before the restriction, which grants no read
    // beneath the socket's folder.
    let store = store.ok_or_else(|| (Word::Store, "no store was handed over".to_string()))?;
    of_kind(&store, "the store", None).map_err(|why| (Word::Store, why))?;
    let files = Files::open(&store, &folders.serve, vector.store_bytes)
        .map_err(|why| (Word::Store, why))?;
    let places = Places {
        work: &folders.work,
        tmp: &folders.tmp,
        shm: &folders.shm,
        serve: &folders.serve,
        store: &store,
        null: &folders.null,
        urandom: &folders.urandom,
        configs: &configs,
        request_procs: &cgroup.procs_rule,
        request_kill: &cgroup.kill_rule,
        request_events: &cgroup.events_rule,
        #[cfg(test)]
        extra_read: &folders.extra_read,
    };
    // One ruleset for each program, from its own config alone.
    let request_rulesets = configs
        .iter()
        .map(|config| {
            let alone = Places {
                configs: std::slice::from_ref(config),
                ..places
            };
            confine::ruleset(Domain::Request, &alone)
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|why| (Word::Domain, why))?;
    // Read before the restriction, which grants nothing beneath `/proc`.
    let selinux = crate::selinux::Change::read(&layout.own_domain);
    let shell_con_ruleset =
        confine::ruleset(Domain::ShellCon, &places).map_err(|why| (Word::Domain, why))?;
    confine::restrict_self(&shell_con_ruleset).map_err(|why| (Word::Domain, why))?;
    drop(shell_con_ruleset);
    let listener = bind_socket(&layout, &folders.serve).map_err(|why| (Word::Bind, why))?;
    let standing = Standing {
        vector,
        layout,
        abi,
        cgroup,
        shortage,
        folders,
        programs: configs
            .into_iter()
            .zip(request_rulesets)
            .map(|(config, domain)| Program {
                config,
                domain,
                selinux: selinux.clone(),
            })
            .collect(),
        listener,
    };
    Ok((standing, files))
}

/// A `shell-con.log` line: ASCII alone, at most 4096 bytes with its newline.
pub fn log_line(log: &mut dyn Write, text: &str) {
    let mut line: String = text
        .chars()
        .map(|c| {
            if c == ' ' || c.is_ascii_graphic() {
                c
            } else {
                '?'
            }
        })
        .take(4095)
        .collect();
    line.push('\n');
    let _ = log.write_all(line.as_bytes());
    let _ = log.flush();
}

/// **shell-con, start to end**: the start; then `ready` on `stdout`, which
/// is then dropped and so closed; then the serve loop. Answers the exit
/// status: 0 after `SIGTERM`, 1 where a request could not be contained, 2 at a
/// start check.
pub fn run(
    args: &[String],
    exe: Option<&Path>,
    layout: Layout,
    store: Option<OwnedFd>,
    stdout: Box<dyn Write>,
    log: &mut dyn Write,
) -> u8 {
    run_as(
        args,
        exe,
        nix::unistd::getuid().as_raw(),
        layout,
        store,
        stdout,
        log,
    )
}

/// [`run`] for a named own uid: the suite's shell-con admits its own uid as the
/// agent's, so it names another as shell-con's.
pub(crate) fn run_as(
    args: &[String],
    exe: Option<&Path>,
    own_uid: u32,
    layout: Layout,
    store: Option<OwnedFd>,
    mut stdout: Box<dyn Write>,
    log: &mut dyn Write,
) -> u8 {
    // **`SIGTERM` is held from the first step**, so an unload that follows
    // `ready` at once meets the serve loop's `signalfd`, never the default
    // action. It cannot fail with this mask.
    let _ = crate::serve::signals().thread_block();
    match start(args, exe, own_uid, layout, store) {
        Err((word, why)) => {
            let _ = writeln!(stdout, "{}", word.word());
            let _ = stdout.flush();
            log_line(
                log,
                &format!("weaver-shell-con: refused {}: {why}", word.word()),
            );
            2
        }
        Ok((standing, files)) => {
            let _ = stdout.write_all(b"ready\n");
            let _ = stdout.flush();
            drop(stdout);
            let sums: String = standing
                .programs
                .iter()
                .flat_map(|program| &program.config.sums)
                .map(|(name, sha256)| format!(" {name}={sha256}"))
                .collect();
            log_line(
                log,
                &format!(
                    "weaver-shell-con: start abi={} pid={}{sums}",
                    standing.abi,
                    std::process::id(),
                ),
            );
            crate::serve::serve(standing, files, log)
        }
    }
}

#[cfg(test)]
mod tests;
