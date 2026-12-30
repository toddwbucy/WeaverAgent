use std::path::Path;

use super::*;

const ID: &str = "0123456789abcdef";

fn vector() -> Vector {
    let mut args = Vec::new();
    for (flag, value) in [
        ("--code-bytes", "1024"),
        ("--file-bytes", "1024"),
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
    Vector::parse(&args, Path::new("/opt/weaver/bin/weaver-shell-con"), 4242).unwrap()
}

fn refusal(line: &str) -> (Option<String>, &'static str) {
    match parse_request(line.as_bytes(), &vector()).unwrap_err() {
        Answer::Refused { id, word, .. } => (id, word.word()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_contracts_two_requests_parse() {
    let run =
        r#"{"run_python":{"id":"0123456789abcdef","code":"print(1 + 1)\n","timeout_ms":30000}}"#;
    assert_eq!(
        parse_request(run.as_bytes(), &vector()).unwrap(),
        Request::RunPython {
            id: ID.into(),
            code: "print(1 + 1)\n".into(),
            timeout_ms: 30_000
        }
    );
    let write = r#"{"write_file":{"id":"0123456789abcdef","path":"src/solution.py","base64":"cHJpbnQoMSkK","timeout_ms":5000}}"#;
    assert_eq!(
        parse_request(write.as_bytes(), &vector()).unwrap(),
        Request::WriteFile {
            id: ID.into(),
            path: "src/solution.py".into(),
            bytes: b"print(1)\n".to_vec(),
            timeout_ms: 5_000
        }
    );
}

/// Perturbation: read the last of two keys, as `serde_json` does, and the
/// duplicate `code` parses.
#[test]
fn every_shape_fault_is_request_malformed_with_the_id_where_it_reads() {
    let none = [
        "",
        "not json",
        "[]",
        "{}",
        r#"{"run_python":{"id":"0123456789abcdef","code":"x","timeout_ms":1},"write_file":{}}"#,
        r#"{"read_file":{"id":"0123456789abcdef"}}"#,
        r#"{"run_python":"x"}"#,
        r#"{"run_python":{"id":"0123456789ABCDEF","code":"x","timeout_ms":1}}"#,
        r#"{"run_python":{"id":"0123456789abcde","code":"x","timeout_ms":1}}"#,
        r#"{"run_python":{"id":7,"code":"x","timeout_ms":1}}"#,
        r#"{"run_python":{"id":"0123456789abcdef","code":"x","timeout_ms":1}}{}"#,
    ];
    for line in none {
        assert_eq!(refusal(line), (None, "request_malformed"), "{line}");
    }
    let with_id = [
        r#"{"run_python":{"id":"0123456789abcdef","code":"x"}}"#,
        r#"{"run_python":{"id":"0123456789abcdef","code":"x","timeout_ms":1,"cwd":"/"}}"#,
        r#"{"run_python":{"id":"0123456789abcdef","code":7,"timeout_ms":1}}"#,
        r#"{"run_python":{"id":"0123456789abcdef","code":"x","code":"y","timeout_ms":1}}"#,
        r#"{"write_file":{"id":"0123456789abcdef","path":"a","base64":"QQ=","timeout_ms":1}}"#,
        r#"{"write_file":{"id":"0123456789abcdef","path":["a"],"base64":"","timeout_ms":1}}"#,
    ];
    for line in with_id {
        assert_eq!(
            refusal(line),
            (Some(ID.into()), "request_malformed"),
            "{line}"
        );
    }
    let outer_twice = r#"{"run_python":{"id":"0123456789abcdef","code":"x","timeout_ms":1},"run_python":{"id":"0123456789abcdef","code":"x","timeout_ms":1}}"#;
    assert_eq!(refusal(outer_twice), (None, "request_malformed"));
    let id_twice = r#"{"run_python":{"id":"0123456789abcdef","id":"fedcba9876543210","code":"x","timeout_ms":1}}"#;
    assert_eq!(refusal(id_twice), (None, "request_malformed"));
    let nested_twice =
        r#"{"run_python":{"id":"0123456789abcdef","code":"x","timeout_ms":1,"x":{"a":1,"a":2}}}"#;
    assert_eq!(
        refusal(nested_twice),
        (Some(ID.into()), "request_malformed")
    );
    let escaped_twice =
        r#"{"run_python":{"id":"0123456789abcdef","code":"x","c\u006fde":"y","timeout_ms":1}}"#;
    assert_eq!(
        refusal(escaped_twice),
        (Some(ID.into()), "request_malformed")
    );
}

#[test]
fn the_judgments_follow_the_shape_in_order() {
    let run = |code: &str, timeout: &str| {
        format!(
            r#"{{"run_python":{{"id":"{ID}","code":{},"timeout_ms":{timeout}}}}}"#,
            Value::String(code.into())
        )
    };
    for timeout in ["0", "240001", "1.5", "-1", "\"30\"", "null", "1e3"] {
        assert_eq!(
            refusal(&run("x", timeout)).1,
            "timeout_refused",
            "{timeout}"
        );
    }
    assert!(parse_request(run("x", "240000").as_bytes(), &vector()).is_ok());
    // The code bound counts decoded UTF-8 bytes: 512 two-byte characters fit
    // 1024, and one more does not.
    assert!(parse_request(run(&"\u{e9}".repeat(512), "1").as_bytes(), &vector()).is_ok());
    assert_eq!(
        refusal(&run(&"\u{e9}".repeat(513), "1")).1,
        "code_too_large"
    );
    // A late judgment never runs before an earlier one.
    assert_eq!(refusal(&run(&"x".repeat(2000), "0")).1, "timeout_refused");
    let write = |path: &str, bytes: &[u8]| {
        format!(
            r#"{{"write_file":{{"id":"{ID}","path":{},"base64":"{}","timeout_ms":1}}}}"#,
            Value::String(path.into()),
            crate::base64::encode(bytes)
        )
    };
    for path in [
        "",
        "/a",
        "a/",
        "a//b",
        ".",
        "..",
        "a/../b",
        "a b",
        "a\\b",
        "\u{e9}",
        &"a".repeat(256),
        &["a"; 17].join("/"),
    ] {
        assert_eq!(refusal(&write(path, b"x")).1, "path_refused", "{path:?}");
    }
    assert!(parse_request(write(&"a".repeat(255), b"x").as_bytes(), &vector()).is_ok());
    assert!(parse_request(write(&["a"; 16].join("/"), b"x").as_bytes(), &vector()).is_ok());
    assert!(parse_request(write(".hidden/x-1_2.py", b"x").as_bytes(), &vector()).is_ok());
    assert!(parse_request(write("a", &[0; 1024]).as_bytes(), &vector()).is_ok());
    assert_eq!(refusal(&write("a", &[0; 1025])).1, "file_too_large");
    assert_eq!(refusal(&write("a", &[0; 4000])).1, "file_too_large");
}

#[test]
fn the_cancel_names_the_request_and_a_by() {
    let line = |id: &str, by: &str| format!(r#"{{"cancel":{{"id":"{id}","by":"{by}"}}}}"#);
    assert_eq!(
        parse_cancel(line(ID, "cancel").as_bytes(), ID),
        Some(By::Cancel)
    );
    assert_eq!(
        parse_cancel(line(ID, "unload").as_bytes(), ID),
        Some(By::Unload)
    );
    assert_eq!(parse_cancel(line(ID, "clock").as_bytes(), ID), None);
    assert_eq!(
        parse_cancel(line("fedcba9876543210", "cancel").as_bytes(), ID),
        None
    );
    assert_eq!(
        parse_cancel(
            br#"{"cancel":{"id":"0123456789abcdef","by":"cancel","x":1}}"#,
            ID
        ),
        None
    );
    assert_eq!(
        parse_cancel(
            br#"{"cancel":{"id":"0123456789abcdef","by":"unload","by":"cancel"}}"#,
            ID
        ),
        None
    );
    assert_eq!(parse_cancel(b"x", ID), None);
}

/// Perturbation: escape non-ASCII as `\uXXXX` and the plain stream's line
/// passes twice its kept bytes.
#[test]
fn the_answer_lines_take_the_contracts_shapes() {
    let capture = |bytes: &[u8]| Capture {
        kept: bytes.to_vec(),
        dropped: 3,
    };
    let ran = Answer::Ran {
        id: ID.into(),
        ended: Ended::Exit(0),
        stdout: capture(b"2\n"),
        stderr: capture(b""),
        wall_ms: 41,
    };
    assert_eq!(
        String::from_utf8(ran.line()).unwrap(),
        "{\"result\":{\"id\":\"0123456789abcdef\",\"exit\":0,\"stdout\":\"2\\n\",\"stderr\":\"\",\"stdout_dropped\":3,\"stderr_dropped\":3,\"wall_ms\":41}}\n"
    );
    let signalled = Answer::Ran {
        id: ID.into(),
        ended: Ended::Signal(9),
        stdout: capture(&[0xff, 0]),
        stderr: capture("\u{e9}\t\r\n\u{7}".as_bytes()),
        wall_ms: 1,
    };
    let line: Value = serde_json::from_slice(&signalled.line()).unwrap();
    let result = &line["result"];
    assert_eq!(result["signal"], 9);
    assert!(result.get("exit").is_none());
    assert_eq!(result["stdout_base64"], "/wA=");
    assert!(result.get("stdout").is_none());
    assert!(result.get("stderr").is_none(), "a bell forces base64");
    let plain = Answer::Killed {
        id: ID.into(),
        by: By::Clock,
        stdout: capture("\u{e9}\"\\".repeat(100).as_bytes()),
        stderr: capture(b"\t\r\n"),
        wall_ms: 30_004,
    };
    let bytes = plain.line();
    assert!(String::from_utf8_lossy(&bytes).contains("\u{e9}"));
    let line: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(line["killed"]["by"], "clock");
    assert_eq!(line["killed"]["stdout"].as_str().unwrap().len(), 400);
    assert!(bytes.len() < 2 * 400 + 200);
    let refused = Answer::refused(None, Refusal::Busy, "a request runs\n\u{e9}");
    assert_eq!(
        String::from_utf8(refused.line()).unwrap(),
        "{\"refused\":{\"id\":null,\"word\":\"busy\",\"detail\":\"a request runs??\"}}\n"
    );
    let long = Answer::errored(ID, Fault::StartFailed, "x".repeat(5000));
    let line: Value = serde_json::from_slice(&long.line()).unwrap();
    assert_eq!(
        line["errored"]["detail"].as_str().unwrap().len(),
        DETAIL_MAX_BYTES
    );
    let wrote = Answer::Wrote {
        id: ID.into(),
        path: "src/solution.py".into(),
        bytes: 8,
        sha256: "a".repeat(64),
    };
    let line: Value = serde_json::from_slice(&wrote.line()).unwrap();
    assert_eq!(line["result"]["bytes"], 8);
    assert_eq!(line["result"]["path"], "src/solution.py");
}

#[test]
fn a_capture_keeps_to_its_bound_and_counts_the_rest() {
    let mut capture = Capture::default();
    capture.take(b"abcdef", 4);
    capture.take(b"gh", 4);
    assert_eq!(
        (capture.kept.as_slice(), capture.dropped),
        (&b"abcd"[..], 4)
    );
}
