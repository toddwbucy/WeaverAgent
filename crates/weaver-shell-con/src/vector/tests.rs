use super::*;
use crate::config;
use std::path::PathBuf;

const EXE: &str = "/opt/weaver/bin/weaver-shell-con";
const OWN: u32 = 4242;

fn defaults() -> Vec<String> {
    let mut args = Vec::new();
    for (flag, value) in [
        ("--clock-max-seconds", "240"),
        ("--answer-bytes", "16384"),
        ("--store-bytes", "17179869184"),
        ("--tools", "run_python,write_file"),
        ("--python-address-space-bytes", "4294967296"),
        ("--python-processes", "1024"),
        ("--python-open-files", "1024"),
        ("--python-file-size-bytes", "1073741824"),
        (
            "--interpreter",
            "/opt/weaver/lib/weaver-shell-con-python/bin/python3.10",
        ),
        ("--agent-uid", "1000"),
    ] {
        args.push(flag.to_string());
        args.push(value.to_string());
    }
    args
}

fn with(flag: &str, value: &str) -> Vec<String> {
    let mut args = defaults();
    let at = args.iter().position(|a| a == flag).unwrap();
    args[at + 1] = value.to_string();
    args
}

fn parse(args: &[String]) -> Result<Vector, String> {
    Vector::parse(args, Path::new(EXE), OWN)
}

#[test]
fn the_defaults_parse() {
    let vector = parse(&defaults()).unwrap();
    assert_eq!(vector.answer_bytes, 16_384);
    assert_eq!(vector.store_bytes, 17_179_869_184);
    assert_eq!(vector.agent_uid, 1000);
    assert_eq!(vector.prefix, Path::new("/opt/weaver"));
    assert_eq!(
        vector.programs,
        [config::Values {
            files: config::Files::Interpreter(PathBuf::from(
                "/opt/weaver/lib/weaver-shell-con-python/bin/python3.10"
            )),
            limits: config::Limits {
                address_space_bytes: 4_294_967_296,
                processes: 1_024,
                open_files: 1_024,
                file_size_bytes: 1_073_741_824,
            },
        }]
    );
    assert_eq!(vector.clock_max_ms(), 240_000);
}

/// Perturbation: drop a range check and its edge past the range parses.
#[test]
fn every_bound_holds_its_range_at_both_edges() {
    for (flag, low, high) in BOUNDS.into_iter().chain(config::LIMITS) {
        for good in [low, high] {
            assert!(
                parse(&with(flag, &good.to_string())).is_ok(),
                "{flag} {good}"
            );
        }
        for bad in [low - 1, high + 1] {
            let error = parse(&with(flag, &bad.to_string())).unwrap_err();
            assert!(error.contains(flag), "{error}");
        }
    }
}

#[test]
fn a_value_out_of_the_decimal_grammar_is_a_fault() {
    for bad in [
        "",
        "+1024",
        "-1",
        "01024",
        " 1024",
        "1024 ",
        "1e3",
        "0x400",
        "99999999999999999999",
    ] {
        assert!(parse(&with("--python-processes", bad)).is_err(), "{bad:?}");
    }
}

#[test]
fn a_missing_repeated_unknown_or_stray_argument_is_a_fault() {
    let mut missing = defaults();
    missing.drain(0..2);
    assert!(
        parse(&missing)
            .unwrap_err()
            .contains("--clock-max-seconds is missing")
    );
    let mut repeated = defaults();
    repeated.extend(["--python-processes".to_string(), "1024".to_string()]);
    assert!(parse(&repeated).unwrap_err().contains("twice"));
    let mut unknown = defaults();
    unknown.extend(["--tmp-bytes".to_string(), "1024".to_string()]);
    assert!(parse(&unknown).unwrap_err().contains("unknown"));
    let mut stray = defaults();
    stray.push("extra".to_string());
    assert!(parse(&stray).is_err());
    let mut valueless = defaults();
    valueless.truncate(valueless.len() - 1);
    assert!(parse(&valueless).is_err());
}

/// Perturbation: compare the interpreter by its file name alone and
/// `/usr/bin/python3.10` parses.
#[test]
fn the_interpreter_is_the_fixed_path_under_the_shell_cons_prefix() {
    for bad in [
        "/usr/bin/python3.10",
        "/opt/weaver/lib/weaver-shell-con-python/bin/python3",
        "/opt/weaver/lib/../lib/weaver-shell-con-python/bin/python3.10",
        "/usr/local/lib/weaver-shell-con-python/bin/python3.10",
    ] {
        assert!(parse(&with("--interpreter", bad)).is_err(), "{bad}");
    }
    let elsewhere = Vector::parse(
        &with(
            "--interpreter",
            "/usr/local/lib/weaver-shell-con-python/bin/python3.10",
        ),
        Path::new("/usr/local/bin/weaver-shell-con"),
        OWN,
    );
    assert!(elsewhere.is_ok());
    for exe in [
        "/opt/weaver/bin/weaver-shell-con (deleted)",
        "/opt/weaver/sbin/weaver-shell-con",
        "/bin/weaver-shell-con",
        "weaver-shell-con",
    ] {
        assert!(
            Vector::parse(&defaults(), Path::new(exe), OWN).is_err(),
            "{exe}"
        );
    }
}

#[test]
fn the_agent_uid_is_neither_root_nor_the_shell_cons_own() {
    assert!(parse(&with("--agent-uid", "0")).is_err());
    assert!(parse(&with("--agent-uid", &OWN.to_string())).is_err());
    assert!(parse(&with("--agent-uid", "4294967296")).is_err());
    assert_eq!(
        parse(&with("--agent-uid", "4294967295")).unwrap().agent_uid,
        u32::MAX
    );
}

/// The defaults without the config's five options, its tools as given.
fn without(tools: &str) -> Vec<String> {
    let mut args = with("--tools", tools);
    let mut at = 0;
    while at < args.len() {
        if config::is_flag(&args[at]) {
            args.drain(at..at + 2);
        } else {
            at += 2;
        }
    }
    args
}

/// **The config's five options stand together, and only where its tool is
/// among the vector's**, each fault naming the option.
///
/// Perturbations: take the options that are there where the tool is not
/// elected, and the first loop parses; let an elected tool's option default,
/// and the second does.
#[test]
fn the_configs_options_are_all_or_none_with_its_tool() {
    let flags = [
        "--interpreter",
        "--python-address-space-bytes",
        "--python-processes",
        "--python-open-files",
        "--python-file-size-bytes",
    ];
    let vector = parse(&without("write_file")).unwrap();
    assert_eq!(vector.programs, []);
    for flag in flags {
        let full = defaults();
        let at = full.iter().position(|a| a == flag).unwrap();
        let mut stray = without("write_file");
        stray.extend_from_slice(&full[at..at + 2]);
        assert_eq!(
            parse(&stray).unwrap_err(),
            format!("{flag} is given and --tools does not hold run_python")
        );
        let mut short = defaults();
        short.drain(at..at + 2);
        assert_eq!(parse(&short).unwrap_err(), format!("{flag} is missing"));
    }
    assert!(
        parse(&without("run_python"))
            .unwrap_err()
            .contains("is missing")
    );
}

#[test]
fn the_tools_are_shell_cons_own_each_once() {
    for bad in [
        "",
        "sh",
        "run_python,",
        "write_file,write_file",
        "bash,bash",
    ] {
        let error = parse(&without(bad)).unwrap_err();
        assert!(error.starts_with("--tools names "), "{bad:?}: {error}");
    }
    let mut args = defaults();
    let at = args.iter().position(|a| a == "--tools").unwrap();
    args.drain(at..at + 2);
    assert_eq!(parse(&args).unwrap_err(), "--tools is missing");
}

/// The shell's six options, each with a good value of its own.
const SHELL: [(&str, &str); 6] = [
    ("--bash", "/opt/weaver/lib/weaver-shell-con-bash/bash"),
    ("--busybox", "/opt/weaver/lib/weaver-shell-con-bash/busybox"),
    ("--bash-address-space-bytes", "2147483648"),
    ("--bash-processes", "64"),
    ("--bash-open-files", "128"),
    ("--bash-file-size-bytes", "2097152"),
];

/// `args` with the shell's six options added and its tools `tools`.
fn with_shell(mut args: Vec<String>, tools: &str) -> Vec<String> {
    let at = args.iter().position(|a| a == "--tools").unwrap();
    args[at + 1] = tools.to_string();
    for (flag, value) in SHELL {
        args.extend([flag.to_string(), value.to_string()]);
    }
    args
}

fn set(mut args: Vec<String>, flag: &str, value: &str) -> Vec<String> {
    let at = args.iter().position(|a| a == flag).unwrap();
    args[at + 1] = value.to_string();
    args
}

fn shell_values() -> config::Values {
    config::Values {
        files: config::Files::Shell {
            bash: PathBuf::from(SHELL[0].1),
            busybox: PathBuf::from(SHELL[1].1),
        },
        limits: config::Limits {
            address_space_bytes: 2_147_483_648,
            processes: 64,
            open_files: 128,
            file_size_bytes: 2_097_152,
        },
    }
}

/// **Both tools that run a program, either and neither**: each elected
/// config's values and no other's, `run_python`'s first whatever order
/// `--tools` names them in, and each with its own limits.
///
/// Perturbations: keep one config alone; take the order from `--tools`; give
/// one config the other's limits.
#[test]
fn both_either_and_neither_program_tool_parse() {
    let python = parse(&defaults()).unwrap().programs;
    for tools in ["run_python,bash", "bash,write_file,run_python"] {
        let both = parse(&with_shell(defaults(), tools)).unwrap().programs;
        assert_eq!(both, [python[0].clone(), shell_values()], "{tools}");
    }
    let shell = parse(&with_shell(without("bash"), "bash")).unwrap();
    assert_eq!(shell.programs, [shell_values()]);
    assert!(!shell.writes);
    let neither = parse(&without("write_file")).unwrap();
    assert_eq!(neither.programs, []);
    assert!(neither.writes);
}

/// **The shell's six options stand together, and only where `bash` is among
/// the vector's tools**, each fault naming the option.
///
/// Perturbations: take one that is there where `bash` is not elected; let one
/// default where it is.
#[test]
fn the_shells_options_are_all_or_none_with_bash() {
    for (flag, value) in SHELL {
        let mut stray = defaults();
        stray.extend([flag.to_string(), value.to_string()]);
        assert_eq!(
            parse(&stray).unwrap_err(),
            format!("{flag} is given and --tools does not hold bash")
        );
        let mut short = with_shell(defaults(), "run_python,bash");
        let at = short.iter().position(|a| a == flag).unwrap();
        short.drain(at..at + 2);
        assert_eq!(parse(&short).unwrap_err(), format!("{flag} is missing"));
    }
}

/// **The shell's four ranges are `run_python`'s**, held at both edges.
///
/// Perturbations: widen a range of the shell's; drop its check.
#[test]
fn the_shells_limits_hold_pythons_ranges_at_both_edges() {
    let both = with_shell(defaults(), "run_python,bash");
    for ((flag, low, high), (_, python_low, python_high)) in
        config::BASH_LIMITS.into_iter().zip(config::LIMITS)
    {
        assert_eq!((low, high), (python_low, python_high), "{flag}");
        for good in [low, high] {
            let args = set(both.clone(), flag, &good.to_string());
            assert!(parse(&args).is_ok(), "{flag} {good}");
        }
        for bad in [low - 1, high + 1] {
            let error = parse(&set(both.clone(), flag, &bad.to_string())).unwrap_err();
            assert!(error.contains(flag), "{error}");
        }
        let error = parse(&set(both.clone(), flag, "064")).unwrap_err();
        assert_eq!(error, format!("{flag} is not decimal"));
    }
}

/// **The two files are the fixed places under shell-con's prefix**, and
/// another path is a fault that names its option.
///
/// Perturbations: compare a file by its name alone; take one file's place for
/// the other's.
#[test]
fn the_shells_files_are_the_fixed_places() {
    let both = with_shell(defaults(), "run_python,bash");
    for (flag, bad) in [
        ("--bash", "/usr/bin/bash"),
        ("--bash", "/opt/weaver/lib/weaver-shell-con-bash/busybox"),
        ("--busybox", "/usr/sbin/busybox"),
        ("--busybox", "/opt/weaver/lib/weaver-shell-con-bash/bash"),
        (
            "--busybox",
            "/opt/weaver/lib/weaver-shell-con-python/busybox",
        ),
    ] {
        let error = parse(&set(both.clone(), flag, bad)).unwrap_err();
        assert!(
            error.starts_with(&format!("{flag} {bad} is not ")),
            "{error}"
        );
    }
}
