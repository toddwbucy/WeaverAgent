//! The runner's binary. Until the runner act's R3.3 lands the serve loop it
//! stands nothing: it writes the word `vector` where `ready` would stand
//! (weaver-runner-Spec section 4), names why on standard error, and exits 2, so
//! a start step that reached it would refuse the load rather than wait.

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let _ = writeln!(std::io::stdout(), "vector");
    let _ = writeln!(
        std::io::stderr(),
        "weaver-runner: refused vector: the serve loop is not built yet (weaver-runner-Spec, R3.3)"
    );
    ExitCode::from(2)
}
