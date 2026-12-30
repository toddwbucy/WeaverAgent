//! Entry: the argument vector the worker hands an SPU, the two inherited ends
//! at descriptors 3 and 4, then the one loop of [`weaver_spu_stub::serve`].

use std::os::fd::{AsFd, FromRawFd, OwnedFd, RawFd};
use std::process::ExitCode;

/// The lifecycle channel and the decode socket, at the numbers the real SPU's
/// `channel.rs` takes (`weaver-coordinator-Spec` section 2.2).
const LIFECYCLE_FD: RawFd = 3;
const DECODE_FD: RawFd = 4;

/// The worker's vector carries at most `--headroom-bytes <count>`
/// (`crates/weaver-coordinator/src/lifecycle.rs`, `headroom_bytes`). The stub
/// holds no device, so the count is read and unused; anything else refuses,
/// as the real SPU refuses it.
fn arguments_admitted(arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let mut arguments = arguments.peekable();
    let mut seen = false;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--headroom-bytes" => {
                let value = arguments
                    .next()
                    .ok_or_else(|| "--headroom-bytes takes a value".to_string())?;
                value
                    .parse::<u64>()
                    .map_err(|_| format!("--headroom-bytes wants a byte count, got {value}"))?;
                if std::mem::replace(&mut seen, true) {
                    return Err("--headroom-bytes is stated twice".to_string());
                }
            }
            other => return Err(format!("unknown parameter {other}")),
        }
    }
    Ok(())
}

fn inherited(fd: RawFd) -> Option<OwnedFd> {
    // SAFETY: F_GETFD takes a raw number and dereferences nothing; it answers
    // EBADF for a number that is not open.
    if unsafe { libc::fcntl(fd, libc::F_GETFD) } < 0 {
        return None;
    }
    // SAFETY: the number is open and was placed for this process by the
    // worker's fork; nothing else in this process owns it.
    Some(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// **The worker's death ends this process**, as the real SPU's entry arranges
/// it (`crates/weaver-spu/src/channel.rs`, `die_with_the_worker`): the signal
/// is armed after the exec, which may have cleared it, and the worker's end is
/// asked after that. Answers false where the worker has gone.
fn die_with_the_worker(lifecycle: &OwnedFd) -> bool {
    // SAFETY: prctl on this process, with a plain signal number.
    let armed = unsafe {
        libc::prctl(
            libc::PR_SET_PDEATHSIG,
            libc::SIGKILL as libc::c_ulong,
            0,
            0,
            0,
        )
    } == 0;
    let mut asked = libc::pollfd {
        fd: std::os::fd::AsRawFd::as_raw_fd(lifecycle),
        events: 0,
        revents: 0,
    };
    // SAFETY: one entry, on a descriptor the borrow holds open.
    armed && unsafe { libc::poll(&mut asked, 1, 0) } >= 0 && asked.revents & libc::POLLHUP == 0
}

fn main() -> ExitCode {
    if let Err(detail) = arguments_admitted(std::env::args().skip(1)) {
        eprintln!(
            "{}",
            serde_json::json!({"refusal": "bad_parameter", "detail": detail})
        );
        return ExitCode::FAILURE;
    }
    let (Some(lifecycle), Some(decode)) = (inherited(LIFECYCLE_FD), inherited(DECODE_FD)) else {
        eprintln!("{}", serde_json::json!({"refusal": "descriptors_unusable"}));
        return ExitCode::FAILURE;
    };
    if !die_with_the_worker(&lifecycle) {
        eprintln!("{}", serde_json::json!({"refusal": "worker_gone"}));
        return ExitCode::FAILURE;
    }
    match weaver_spu_stub::serve(lifecycle.as_fd(), decode.as_fd()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(fault) => {
            eprintln!("{}", serde_json::json!({"fault": format!("{fault:?}")}));
            ExitCode::FAILURE
        }
    }
}
