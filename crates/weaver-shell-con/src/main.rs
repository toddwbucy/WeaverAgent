//! shell-con's binary (`weaver-shell-con-Spec` section 1): it reads its vector
//! and `/proc/self/exe`, and calls the library with the fixed layout of the
//! shell-con's mount namespace, so the suite drives the code the binary runs.

use std::io::Write;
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

fn main() -> ExitCode {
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
