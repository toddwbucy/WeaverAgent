//! **A program's spawn** (`weaver-shell-con-Spec` section 6, steps 1 to 3):
//! the text written beneath `/tmp` where its config says so, three
//! close-on-exec pipes, and the child's `pre_exec` taking contract section
//! 8.3's steps 1 to 9 in order.

use std::ffi::OsString;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::Instant;

use nix::fcntl::{FcntlArg, OFlag, fcntl, openat};
use nix::libc;
use nix::sys::resource::{Resource, setrlimit};
use nix::sys::stat::Mode;

use crate::config::Text;
use crate::lines::Fault;
use crate::selinux::Change;
use crate::start::{Program, Shortage, Standing};

/// The status pipe's three bytes: the cgroup's, the SELinux domain's, and every
/// other step's.
const CGROUP_BYTE: u8 = b'c';
const DOMAIN_BYTE: u8 = b'd';
const LAYER_BYTE: u8 = b'l';

/// A request's leader, running.
pub struct Running {
    pub child: Child,
    pub stdout: OwnedFd,
    pub stderr: OwnedFd,
    pub started: Instant,
}

/// The values the child's steps read, all taken before the fork.
#[derive(Clone, Copy)]
struct Steps {
    shell_con: libc::pid_t,
    request: RawFd,
    status: RawFd,
    limits: [(Resource, u64); 5],
    ruleset: RawFd,
    filter: usize,
}

/// **The child's steps 1 to 9** (contract section 8.3), in `pre_exec`.
/// Every call is `nix`'s or a raw call on a value taken before the fork, and
/// allocates nothing. A failed step writes its byte to the status pipe and
/// fails the spawn; a parent that is no longer shell-con has no reader, so
/// the child exits 1 with nothing written.
fn child_steps(steps: Steps, selinux: Option<&Change>) -> std::io::Result<()> {
    let fail = |byte: u8, error: std::io::Error| {
        // SAFETY: one byte to a descriptor held open across the fork.
        unsafe { libc::write(steps.status, [byte].as_ptr().cast(), 1) };
        Err(error)
    };
    // 1. Its cgroup, which is shell-con's right and not a program's, and then
    //    its SELinux domain, before the signal that a later change would clear.
    if let Err(error) = crate::cgroup::move_self(steps.request) {
        return fail(CGROUP_BYTE, error);
    }
    if let Some(change) = selinux
        && let Err(error) = change.take()
    {
        return fail(DOMAIN_BYTE, error);
    }
    // 2. Its parent.
    if let Err(errno) = nix::sys::prctl::set_pdeathsig(Some(nix::sys::signal::Signal::SIGKILL)) {
        return fail(LAYER_BYTE, errno.into());
    }
    if nix::unistd::getppid().as_raw() != steps.shell_con {
        // SAFETY: the child ends here, before its exec, writing nothing.
        unsafe { libc::_exit(1) };
    }
    // 3. Its session, and no signal blocked: shell-con's thread holds
    //    `SIGTERM` blocked, and a blocked signal crosses the exec.
    if let Err(errno) = nix::unistd::setsid() {
        return fail(LAYER_BYTE, errno.into());
    }
    if let Err(errno) = nix::sys::signal::SigSet::empty().thread_set_mask() {
        return fail(LAYER_BYTE, errno.into());
    }
    // 4. Its standing at a shortage is inherited: [`spawn`] stands at a
    //    program's value for the fork.
    // 5. Its resources, soft and hard alike.
    for (resource, value) in steps.limits {
        if let Err(errno) = setrlimit(resource, value, value) {
            return fail(LAYER_BYTE, errno.into());
        }
    }
    // 6. Its descriptors: every one above standard error marked
    //    close-on-exec, none closed.
    // SAFETY: close_range by number, flags marking and closing nothing.
    if unsafe {
        libc::syscall(
            libc::SYS_close_range,
            3u32,
            u32::MAX,
            libc::CLOSE_RANGE_CLOEXEC,
        )
    } != 0
    {
        return fail(LAYER_BYTE, std::io::Error::last_os_error());
    }
    // 7. Its privilege.
    // SAFETY: a prctl on the calling thread.
    if unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } != 0 {
        return fail(LAYER_BYTE, std::io::Error::last_os_error());
    }
    // 8. The wall.
    // SAFETY: a raw call on a ruleset held open across the fork.
    if unsafe { libc::syscall(libc::SYS_landlock_restrict_self, steps.ruleset, 0u32) } != 0 {
        return fail(LAYER_BYTE, std::io::Error::last_os_error());
    }
    // 9. The sockets and the rest, last.
    // SAFETY: the filter's static address; no-new-privs is set.
    if let Err(error) = unsafe { crate::confine::load_filter(steps.filter) } {
        return fail(LAYER_BYTE, error);
    }
    Ok(())
}

/// **Spawn one request** (section 6, steps 1 to 3). Answers the leader, or
/// the `errored` word and detail where nothing ran: `start_failed` where the
/// code could not be written or the exec failed, `cgroup_failed` or
/// `layer_failed` for the child's steps.
pub fn spawn(
    standing: &Standing,
    program: &Program,
    code: &str,
) -> Result<Running, (Fault, String)> {
    let config = &program.config;
    let start_failed = |what: &str, why: String| (Fault::StartFailed, format!("{what}: {why}"));
    let argument = match config.text {
        Text::File(name) => {
            let file = openat(
                &standing.folders.tmp,
                name,
                OFlag::O_WRONLY
                    | OFlag::O_CREAT
                    | OFlag::O_EXCL
                    | OFlag::O_NOFOLLOW
                    | OFlag::O_CLOEXEC,
                Mode::S_IRUSR | Mode::S_IWUSR,
            )
            .map_err(|errno| start_failed("the code's file", errno.to_string()))?;
            std::io::Write::write_all(&mut std::fs::File::from(file), code.as_bytes())
                .map_err(|error| start_failed("the code's file", error.to_string()))?;
            standing.layout.tmp.join(name).into_os_string()
        }
        Text::Argument => OsString::from(code),
    };
    let pipe = || {
        nix::unistd::pipe2(OFlag::O_CLOEXEC)
            .map_err(|errno| start_failed("pipe2", errno.to_string()))
    };
    let (stdout, stdout_w) = pipe()?;
    let (stderr, stderr_w) = pipe()?;
    let (status, status_w) = pipe()?;
    let layout = &standing.layout;
    let steps = Steps {
        shell_con: std::process::id() as libc::pid_t,
        request: standing.cgroup.request_raw(),
        status: status_w.as_raw_fd(),
        limits: [
            (Resource::RLIMIT_AS, config.limits.address_space_bytes),
            (Resource::RLIMIT_NPROC, config.limits.processes),
            (Resource::RLIMIT_NOFILE, config.limits.open_files),
            (Resource::RLIMIT_FSIZE, config.limits.file_size_bytes),
            (Resource::RLIMIT_CORE, 0),
        ],
        ruleset: program.domain.as_raw_fd(),
        filter: crate::confine::request_filter(config.sockets),
    };
    let mut command = Command::new(&config.program);
    command
        .args(config.options)
        .arg(argument)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout_w))
        .stderr(Stdio::from(stderr_w))
        .current_dir(&layout.work)
        .env_clear()
        .envs(config.variables.iter().map(|(name, value)| (*name, value)));
    let selinux = program.selinux.clone();
    // SAFETY: `child_steps` makes only async-signal-safe calls on values read
    // before the fork, allocating nothing.
    unsafe {
        command.pre_exec(move || child_steps(steps, selinux.as_ref()));
    }
    standing
        .shortage
        .stand_at(Shortage::PROGRAMS)
        .map_err(|error| (Fault::LayerFailed, format!("oom_score_adj: {error}")))?;
    let spawned = command.spawn();
    // Back at once, whatever the spawn gave. Both values were written at the
    // start, and one that no longer takes leaves shell-con the first to go and
    // nothing uncontained.
    let _ = standing.shortage.stand_at(Shortage::OWN);
    // The parent's ends of the child's pipes close here, so a read meets the
    // end once every process of the request has gone.
    drop(command);
    drop(status_w);
    let started = Instant::now();
    match spawned {
        Ok(child) => {
            for fd in [&stdout, &stderr] {
                fcntl(fd, FcntlArg::F_SETFL(OFlag::O_NONBLOCK))
                    .map_err(|errno| start_failed("the pipes", errno.to_string()))?;
            }
            Ok(Running {
                child,
                stdout,
                stderr,
                started,
            })
        }
        Err(error) => {
            let mut byte = [0u8; 1];
            match nix::unistd::read(&status, &mut byte) {
                Ok(1) if byte[0] == CGROUP_BYTE => Err((Fault::CgroupFailed, error.to_string())),
                Ok(1) if byte[0] == DOMAIN_BYTE => {
                    let why = program
                        .selinux
                        .as_ref()
                        .map(|change| change.refused(&error));
                    Err((Fault::LayerFailed, why.unwrap_or(error.to_string())))
                }
                Ok(1) => Err((Fault::LayerFailed, error.to_string())),
                _ => Err(start_failed("the exec", error.to_string())),
            }
        }
    }
}
