//! shell-con's binary (`weaver-shell-con-Spec` section 1): it reads its vector
//! and `/proc/self/exe`, and calls the library with the fixed layout of the
//! shell-con's mount namespace, so the suite drives the code the binary runs.

use std::io::Write;
use std::os::fd::{FromRawFd, OwnedFd};
use std::process::ExitCode;

use weaver_shell_con::layout::Layout;
use weaver_shell_con::start;

/// **Standard output, admin's pipe** (section 4, step 11): `ready` or a word,
/// then closed by putting `/dev/null` over it, so admin's read meets its end
/// and no later descriptor takes number 1.
struct Ready;

impl Write for Ready {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        Ok(nix::unistd::write(std::io::stdout(), bytes)?)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for Ready {
    fn drop(&mut self) {
        if let Ok(null) = std::fs::OpenOptions::new().write(true).open("/dev/null") {
            let _ = nix::unistd::dup2_stdout(null);
        }
    }
}

/// The descriptor admin hands the store over as.
const STORE: i32 = 3;

/// **The store, which has no path here** (section 4, step 9), or `None` where
/// nothing was handed over.
fn store() -> Option<OwnedFd> {
    // SAFETY: a read of the descriptor's flags, which touches no memory.
    if unsafe { nix::libc::fcntl(STORE, nix::libc::F_GETFD) } < 0 {
        return None;
    }
    // SAFETY: it is open, and this is called once, before anything here opens
    // a descriptor, so nothing else owns it.
    Some(unsafe { OwnedFd::from_raw_fd(STORE) })
}

fn main() -> ExitCode {
    let store = store();
    let exe = std::fs::read_link("/proc/self/exe").ok();
    let mut log = std::io::stderr();
    let args: Option<Vec<String>> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().ok())
        .collect();
    let code = match args {
        Some(args) => start::run(
            &args,
            exe.as_deref(),
            Layout::fixed(),
            store,
            Box::new(Ready),
            &mut log,
        ),
        None => {
            let _ = Ready.write_all(b"vector\n");
            start::log_line(
                &mut log,
                "weaver-shell-con: refused vector: an argument is not UTF-8",
            );
            2
        }
    };
    ExitCode::from(code)
}
