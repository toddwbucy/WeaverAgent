use super::*;

const EXE: &str = "/opt/weaver/bin/weaver-shell-con";
const OWN: u32 = 4242;

fn defaults() -> Vec<String> {
    let mut args = Vec::new();
    for (flag, value) in [
        ("--code-bytes", "1048576"),
        ("--file-bytes", "8388608"),
        ("--clock-max-seconds", "240"),
        ("--address-space-bytes", "4294967296"),
        ("--processes", "1024"),
        ("--open-files", "1024"),
        ("--file-size-bytes", "1073741824"),
        ("--capture-bytes", "1048576"),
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
fn the_defaults_parse_and_derive_the_request_bound() {
    let vector = parse(&defaults()).unwrap();
    assert_eq!(vector.code_bytes, 1_048_576);
    assert_eq!(vector.agent_uid, 1000);
    assert_eq!(vector.prefix, Path::new("/opt/weaver"));
    assert_eq!(
        vector.tree(),
        Path::new("/opt/weaver/lib/weaver-shell-con-python")
    );
    assert_eq!(vector.clock_max_ms(), 240_000);
    // 10.73 MiB at the defaults (contract section 4): four thirds of 8 MiB
    // and 64 KiB.
    assert_eq!(vector.request_bound(), 11_184_812 + 65_536);
    let code = parse(&with("--code-bytes", "4194304")).unwrap();
    assert_eq!(code.request_bound(), 4_194_304 * 6 + 65_536);
}

/// Perturbation: drop a range check and its edge past the range parses.
#[test]
fn every_bound_holds_its_range_at_both_edges() {
    for (flag, low, high) in BOUNDS {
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
        assert!(parse(&with("--code-bytes", bad)).is_err(), "{bad:?}");
    }
}

#[test]
fn a_missing_repeated_unknown_or_stray_argument_is_a_fault() {
    let mut missing = defaults();
    missing.drain(0..2);
    assert!(
        parse(&missing)
            .unwrap_err()
            .contains("--code-bytes is missing")
    );
    let mut repeated = defaults();
    repeated.extend(["--processes".to_string(), "1024".to_string()]);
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
