//! **The built binary** (`weaver-shell-con-Spec` sections 1, 2 and 4): it reads
//! its vector and `/proc/self/exe` itself, so a vector out of its grammar, or a
//! binary that is not `<prefix>/bin/weaver-shell-con`, writes `vector` in place
//! of `ready`, names why in its log line, and exits 2.

use std::process::Command;

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_weaver-shell-con"))
        .args(args)
        .env_clear()
        .output()
        .expect("the binary runs");
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn a_vector_out_of_its_grammar_writes_vector_and_exits_two() {
    let (code, stdout, stderr) = run(&["--python-processes"]);
    assert_eq!(code, Some(2));
    assert_eq!(stdout, "vector\n");
    assert!(
        stderr.starts_with("weaver-shell-con: refused vector: "),
        "{stderr}"
    );
    assert_eq!(stderr.lines().count(), 1);
}

/// The cargo target's binary is not `<prefix>/bin/weaver-shell-con`, so even a
/// whole vector refuses: the prefix is read from the binary, never the key.
#[test]
fn a_binary_outside_a_prefix_refuses_a_whole_vector() {
    let flags = [
        "--clock-max-seconds",
        "240",
        "--answer-bytes",
        "16384",
        "--store-bytes",
        "17179869184",
        "--tools",
        "run_python",
        "--python-address-space-bytes",
        "4294967296",
        "--python-processes",
        "1024",
        "--python-open-files",
        "1024",
        "--python-file-size-bytes",
        "1073741824",
        "--interpreter",
        "/opt/weaver/lib/weaver-shell-con-python/bin/python3.10",
        "--agent-uid",
        "1",
    ];
    let (code, stdout, stderr) = run(&flags);
    assert_eq!(code, Some(2));
    assert_eq!(stdout, "vector\n");
    assert!(
        stderr.contains("does not end /bin/weaver-shell-con"),
        "{stderr}"
    );
}
