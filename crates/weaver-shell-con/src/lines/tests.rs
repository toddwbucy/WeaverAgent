use super::*;

const ID: &str = "0123456789abcdef";

/// A shell-con with `run_python`'s config, its clock's maximum 240 seconds.
fn parse(line: &[u8]) -> Result<Request<'static>, Answer> {
    static PROGRAM: std::sync::OnceLock<Program> = std::sync::OnceLock::new();
    let program = PROGRAM.get_or_init(crate::scratch::python_program);
    parse_request(line, 240_000, std::slice::from_ref(program), true)
}

fn refusal(line: &str) -> (Option<String>, &'static str) {
    match parse(line.as_bytes()).unwrap_err() {
        Answer::Refused { id, word, .. } => (id, word.word()),
        other => panic!("{other:?}"),
    }
}

/// A call's line: `arguments` is the model's own string.
fn call(tool: &str, arguments: &str, timeout: &str) -> String {
    format!(
        r#"{{"call":{{"id":"{ID}","tool":{},"arguments":{},"timeout_ms":{timeout}}}}}"#,
        Value::String(tool.into()),
        Value::String(arguments.into())
    )
}

fn code_of(code: &str) -> String {
    serde_json::json!({ "code": code }).to_string()
}

#[test]
fn the_contracts_one_request_parses_for_both_tools() {
    let run = r#"{"call":{"id":"0123456789abcdef","tool":"run_python","arguments":"{\"code\":\"print(1 + 1)\\n\"}","timeout_ms":30000}}"#;
    let Ok(Request::Program {
        id,
        program,
        code,
        timeout_ms,
    }) = parse(run.as_bytes())
    else {
        panic!("a program's request");
    };
    assert_eq!(
        (id.as_str(), program.config.tool, code.as_str(), timeout_ms),
        (ID, "run_python", "print(1 + 1)\n", 30_000)
    );
    let write = call(
        "write_file",
        r#"{ "content" : "h\u00e9llo\n", "path": "src/solution.py" }"#,
        "5000",
    );
    let Ok(Request::WriteFile {
        id,
        path,
        bytes,
        timeout_ms,
    }) = parse(write.as_bytes())
    else {
        panic!("a write");
    };
    assert_eq!((id.as_str(), path.as_str()), (ID, "src/solution.py"));
    assert_eq!((bytes, timeout_ms), ("h\u{e9}llo\n".into(), 5_000));
}

/// **The arguments are read as the string they came in**: quotes, an escaped
/// NUL and 65,000 bytes reach the program as the model wrote them. A lone
/// surrogate's escape is in the string and is no text, so the arguments are
/// refused and the line is not.
///
/// Perturbation: take less of the string than all of it, and the long code is
/// short.
#[test]
fn the_arguments_are_read_from_the_string_as_it_came() {
    let long = "x".repeat(65_000 - 11);
    for code in ["print(\"a\\\"b\")\n", "a\u{0}b", long.as_str()] {
        let line = call("run_python", &code_of(code), "1");
        let Ok(Request::Program { code: read, .. }) = parse(line.as_bytes()) else {
            panic!("{}", &line[..100]);
        };
        assert_eq!(read, code);
    }
    let surrogate = call("run_python", r#"{"code":"\ud800"}"#, "1");
    assert_eq!(refusal(&surrogate), (Some(ID.into()), "arguments_refused"));
}

/// Perturbations: take the last of two keys, as `serde_json` does, and each
/// repeat parses; drop the member count, and a stray member of the line's
/// does.
#[test]
fn every_fault_of_the_lines_shape_is_request_malformed_with_the_id_where_it_reads() {
    let good = r#""id":"0123456789abcdef","tool":"run_python","arguments":"{\"code\":\"x\"}","timeout_ms":1"#;
    let none = [
        String::new(),
        "not json".into(),
        "[]".into(),
        "{}".into(),
        format!(r#"{{"call":{{{good}}},"cancel":{{}}}}"#),
        format!(r#"{{"run_python":{{{good}}}}}"#),
        r#"{"call":"x"}"#.into(),
        format!(r#"{{"call":{{{good}}}}}{{}}"#),
        format!(r#"{{"call":{{{good}}}}}"#).replace("abcdef", "ABCDEF"),
        format!(r#"{{"call":{{{good}}}}}"#).replace("abcdef", "abcde"),
        format!(r#"{{"call":{{{good}}}}}"#).replace("\"0123456789abcdef\"", "7"),
        // The outer object, and `id`, named twice.
        format!(r#"{{"call":{{{good}}},"call":{{{good}}}}}"#),
        format!(r#"{{"call":{{"id":"fedcba9876543210",{good}}}}}"#),
        // Another key twice before them.
        r#"{"save":{"timeout_ms":1,"timeout_ms":2,"id":"0123456789abcdef","id":"fedcba9876543210"}}"#.into(),
        r#"{"save":{"timeout_ms":1,"timeout_ms":2,"id":"0123456789abcdef"},"save":{}}"#.into(),
    ];
    for line in none {
        assert_eq!(refusal(&line), (None, "request_malformed"), "{line}");
    }
    let with_id = [
        format!(r#"{{"call":{{{good},"cwd":"/"}}}}"#),
        format!(r#"{{"call":{{{good},"tool":"write_file"}}}}"#),
        format!(r#"{{"call":{{{good},"t\u006fol":"run_python"}}}}"#),
        format!(r#"{{"call":{{{good},"x":{{"a":1,"a":2}}}}}}"#),
        format!(r#"{{"call":{{{good}}}}}"#).replace(",\"timeout_ms\":1", ""),
        format!(r#"{{"call":{{{good}}}}}"#).replace("\"run_python\"", "7"),
        format!(r#"{{"call":{{{good}}}}}"#).replace(r#""{\"code\":\"x\"}""#, r#"{"code":"x"}"#),
        // A shape's fault is said before the clock's.
        format!(r#"{{"call":{{{good}}}}}"#)
            .replace(r#""{\"code\":\"x\"}""#, "7")
            .replace("\"timeout_ms\":1", "\"timeout_ms\":0"),
    ];
    for line in with_id {
        assert_eq!(
            refusal(&line),
            (Some(ID.into()), "request_malformed"),
            "{line}"
        );
    }
}

/// **The judgments after the shape, in their order**: the tool, the clock,
/// the arguments by the tool's own members, then the path.
///
/// Perturbations: take any name, and `tool_unknown` is gone; judge the
/// arguments before the clock, and the order row fails; keep the last of a
/// repeated argument, and it parses.
#[test]
fn each_refusal_has_its_word_and_they_come_in_order() {
    let word = |tool: &str, arguments: &str, timeout: &str| {
        let (id, word) = refusal(&call(tool, arguments, timeout));
        assert_eq!(id.as_deref(), Some(ID));
        word
    };
    // Every later fault is present at each step, and the earlier one answers.
    assert_eq!(word("bash", "not json", "0"), "tool_unknown");
    assert_eq!(word("Run_python", "not json", "0"), "tool_unknown");
    for timeout in ["0", "240001", "1.5", "-1", "\"30\"", "null", "1e3"] {
        assert_eq!(
            word("run_python", "not json", timeout),
            "timeout_refused",
            "{timeout}"
        );
    }
    assert!(parse(call("run_python", &code_of("x"), "240000").as_bytes()).is_ok());
    for (tool, arguments) in [
        ("run_python", "not json"),
        ("run_python", ""),
        ("run_python", r#"["code"]"#),
        ("run_python", "{}"),
        ("run_python", r#"{"code":1}"#),
        ("run_python", r#"{"code":"1","timeout_ms":5}"#),
        ("run_python", r#"{"code":"1","code":"2"}"#),
        ("run_python", r#"{"code":"1","c\u006fde":"2"}"#),
        ("write_file", r#"{"path":"a"}"#),
        ("write_file", r#"{"content":"x"}"#),
        ("write_file", r#"{"path":3,"content":"x"}"#),
        ("write_file", r#"{"path":"a","content":["x"]}"#),
        (
            "write_file",
            r#"{"path":"a","content":"x","base64":"eA=="}"#,
        ),
        ("write_file", r#"{"path":"a","path":"/b","content":"x"}"#),
        ("write_file", r#"{"path":"/a","content":"x","content":"y"}"#),
    ] {
        assert_eq!(
            word(tool, arguments, "1"),
            "arguments_refused",
            "{arguments}"
        );
    }
    let write = |path: &str| {
        call(
            "write_file",
            &serde_json::json!({"path": path, "content": "x"}).to_string(),
            "1",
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
        "a\u{0}",
        "\u{e9}",
        &"a".repeat(256),
        &["a"; 17].join("/"),
    ] {
        assert_eq!(refusal(&write(path)).1, "path_refused", "{path:?}");
    }
    for path in [&"a".repeat(255), &["a"; 16].join("/"), ".hidden/x-1_2.py"] {
        assert!(parse(write(path).as_bytes()).is_ok());
    }
}

/// **A refusal quotes none of the arguments' values**, and a stray member's
/// name only in its first 64 characters, in printable ASCII.
///
/// Perturbations: quote the arguments, and the value shows; quote the name
/// whole, or as it came, and the bound or the characters fail.
#[test]
fn a_refusal_quotes_no_value_and_a_short_printable_name() {
    let detail = |arguments: &str| match parse(call("run_python", arguments, "1").as_bytes()) {
        Err(Answer::Refused { detail, .. }) => detail,
        other => panic!("{other:?}"),
    };
    let name = format!("\u{1}\u{e9} {}", "n".repeat(200));
    let arguments = serde_json::json!({"code": "SECRET", name.as_str(): "SECRET"}).to_string();
    assert_eq!(
        detail(&arguments),
        format!(
            "the arguments carry a member run_python does not take: ???{}",
            "n".repeat(61)
        )
    );
    for arguments in [
        r#"{"code":["SECRET"]}"#,
        "SECRET",
        r#"{"code":"SECRET","code":""}"#,
    ] {
        assert!(!detail(arguments).contains("SECRET"), "{arguments}");
    }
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
    // `memory` is the answer's alone.
    assert_eq!(parse_cancel(line(ID, "memory").as_bytes(), ID), None);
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
    let capture = |bytes: &[u8]| Head {
        kept: bytes.to_vec(),
        dropped: 3,
    };
    let tail = |bytes: &[u8]| Tail {
        kept: bytes.iter().copied().collect(),
        dropped: 3,
    };
    let line_of = |answer: &Answer| answer.line(16_384).unwrap().bytes().to_vec();
    let ran = Answer::Ran {
        id: ID.into(),
        ended: Ended::Exit(0),
        stdout: capture(b"2\n"),
        stderr: tail(b""),
        wall_ms: 41,
    };
    assert_eq!(
        String::from_utf8(line_of(&ran)).unwrap(),
        "{\"result\":{\"id\":\"0123456789abcdef\",\"exit\":0,\"stdout\":\"2\\n\",\"stderr\":\"\",\"stdout_dropped\":3,\"stderr_dropped\":3,\"wall_ms\":41}}\n"
    );
    let signalled = Answer::Ran {
        id: ID.into(),
        ended: Ended::Signal(9),
        stdout: capture(&[0xff, 0]),
        stderr: tail("\u{e9}\t\r\n\u{7}".as_bytes()),
        wall_ms: 1,
    };
    let line: Value = serde_json::from_slice(&line_of(&signalled)).unwrap();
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
        stderr: tail(b"\t\r\n"),
        wall_ms: 30_004,
    };
    let bytes = line_of(&plain);
    assert!(String::from_utf8_lossy(&bytes).contains("\u{e9}"));
    let line: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(line["killed"]["by"], "clock");
    assert_eq!(line["killed"]["stdout"].as_str().unwrap().len(), 400);
    assert!(bytes.len() < 2 * 400 + 200);
    let refused = Answer::refused(None, Refusal::Busy, "a request runs\n\u{e9}");
    assert_eq!(
        String::from_utf8(line_of(&refused)).unwrap(),
        "{\"refused\":{\"id\":null,\"word\":\"busy\",\"detail\":\"a request runs??\"}}\n"
    );
    let long = Answer::errored(ID, Fault::StartFailed, "x".repeat(5000));
    let line: Value = serde_json::from_slice(&line_of(&long)).unwrap();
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
    let line: Value = serde_json::from_slice(&line_of(&wrote)).unwrap();
    assert_eq!(line["result"]["bytes"], 8);
    assert_eq!(line["result"]["path"], "src/solution.py");
}

#[test]
fn a_capture_keeps_to_its_bound_and_counts_the_rest() {
    let mut capture = Head::default();
    capture.take(b"abcdef", 4);
    capture.take(b"gh", 4);
    assert_eq!(
        (capture.kept.as_slice(), capture.dropped),
        (&b"abcd"[..], 4)
    );
}

/// **Stderr keeps its last bytes, counts the rest and holds no more than its
/// bound**, however the reads fall: under it, across it, and one read longer
/// than it.
///
/// Perturbations: keep the first bytes, and the end is gone; count only what
/// a long read skips, and the count is short.
#[test]
fn a_tail_keeps_the_last_bytes_and_counts_the_rest() {
    let mut tail = Tail::default();
    for (read, kept, dropped) in [
        (&b"ab"[..], &b"ab"[..], 0),
        (b"cde", b"bcde", 1),
        (b"f", b"cdef", 2),
        (b"ghijklmnop", b"mnop", 12),
        (b"", b"mnop", 12),
    ] {
        tail.take(read, 4);
        assert_eq!(Vec::from(tail.kept.clone()), kept);
        assert_eq!(tail.dropped, dropped);
        assert!(tail.kept.capacity() <= 8, "{}", tail.kept.capacity());
    }
}

// --- The answer built to its room ---------------------------------------------

use crate::fit::{ANSWER_LEAD, ANSWER_LEAST, ANSWER_MOST};

/// One stream as a drain leaves it: what it kept and what it dropped.
#[derive(Debug, Clone, PartialEq)]
struct Drained {
    kept: Vec<u8>,
    dropped: u64,
}

fn drained(kept: impl AsRef<[u8]>) -> Drained {
    Drained {
        kept: kept.as_ref().to_vec(),
        dropped: 0,
    }
}

impl Drained {
    fn dropping(mut self, dropped: u64) -> Drained {
        self.dropped = dropped;
        self
    }

    fn head(&self) -> Head {
        Head {
            kept: self.kept.clone(),
            dropped: self.dropped,
        }
    }

    fn tail(&self) -> Tail {
        Tail {
            kept: self.kept.iter().copied().collect(),
            dropped: self.dropped,
        }
    }
}

/// A program's own end, or the clock's.
fn ran(killed: bool, stdout: &Drained, stderr: &Drained) -> Answer {
    if killed {
        Answer::Killed {
            id: ID.into(),
            by: By::Clock,
            stdout: stdout.head(),
            stderr: stderr.tail(),
            wall_ms: 41,
        }
    } else {
        Answer::Ran {
            id: ID.into(),
            ended: Ended::Exit(1),
            stdout: stdout.head(),
            stderr: stderr.tail(),
            wall_ms: 41,
        }
    }
}

/// The object of the answer's line at `number`, as text.
fn object(answer: &Answer, number: u64) -> String {
    let line = answer.line(number).expect("an answer fits");
    let line = std::str::from_utf8(line.bytes()).expect("UTF-8");
    let (_, object) = line.split_once(':').expect("one member");
    object
        .strip_suffix("}\n")
        .expect("the line's end")
        .to_owned()
}

/// What an object carries of one stream.
#[derive(Debug, Clone, PartialEq)]
struct Carried {
    bytes: Vec<u8>,
    base64: bool,
    dropped: u64,
}

fn carried(object: &str, name: &str) -> Carried {
    let object: Value = serde_json::from_str(object).expect("one JSON object");
    let encoded = format!("{name}_base64");
    let (bytes, base64) = match (object.get(name), object.get(&encoded)) {
        (Some(plain), None) => (plain.as_str().unwrap().as_bytes().to_vec(), false),
        (None, Some(encoded)) => (
            crate::base64::decode(encoded.as_str().unwrap()).expect("it decodes alone"),
            true,
        ),
        other => panic!("one member for {name}, got {other:?}"),
    };
    Carried {
        bytes,
        base64,
        dropped: object[format!("{name}_dropped")].as_u64().expect("a count"),
    }
}

/// Both streams of the answer at `number`, held to what was drained: stdout a
/// start, stderr an end, kept and dropped together unchanged, the object
/// within its room.
fn cut(answer_killed: bool, stdout: &Drained, stderr: &Drained, number: u64) -> [Carried; 2] {
    let text = object(&ran(answer_killed, stdout, stderr), number);
    let lead = if answer_killed { ANSWER_LEAD } else { 0 };
    assert!(crate::fit::rendered(&text) <= number as usize - 2 - lead);
    let out = carried(&text, "stdout");
    let err = carried(&text, "stderr");
    assert!(stdout.kept.starts_with(&out.bytes), "stdout keeps a start");
    assert!(stderr.kept.ends_with(&err.bytes), "stderr keeps an end");
    for (sent, kept) in [(stdout, &out), (stderr, &err)] {
        assert_eq!(
            (kept.bytes.len() as u64).saturating_add(kept.dropped),
            (sent.kept.len() as u64).saturating_add(sent.dropped),
        );
    }
    assert!(!text.contains("dropped_before"));
    [out, err]
}

/// The bytes the two streams share at `number`: a result's room less the
/// object with both streams empty and both counts as the drain left them.
fn shared(stdout: &Drained, stderr: &Drained, number: u64) -> usize {
    let empty = |drained: &Drained| Drained {
        kept: Vec::new(),
        dropped: drained.dropped,
    };
    let frame = object(&ran(false, &empty(stdout), &empty(stderr)), number);
    number as usize - 2 - serde_json::Value::from(frame).to_string().len() + 2
}

/// **The cut's rule as arithmetic, apart from the code under test**: of
/// `units` units of one byte of the program's output, each costing `cost`,
/// the most that fit `room` once the stream is charged the digits its count
/// gains. Answers the units kept and the bytes charged.
fn most(room: usize, units: usize, cost: usize, dropped: u64) -> (usize, usize) {
    if units * cost <= room {
        return (units, units * cost);
    }
    let digits = |count: u64| count.to_string().len();
    (0..units)
        .rev()
        .map(|kept| {
            let added = digits(dropped + (units - kept) as u64) - digits(dropped);
            (kept, kept * cost + added)
        })
        .find(|(_, charged)| *charged <= room)
        .expect("some cut fits")
}

/// **A character is charged what it costs in the message**: escaped inside
/// the object and again inside the message, a quote takes four bytes and a
/// line feed three, and the cut keeps exactly as many as the share holds.
///
/// Perturbations: charge a character its raw bytes, or its single escape, and
/// there is no line; charge every character the worst cost, and too little is
/// kept.
#[test]
fn quotes_and_line_feeds_are_cut_by_what_they_cost() {
    let nothing = drained(b"");
    let number = ANSWER_MOST;
    for (unit, cost) in [("\"", 4), ("\n", 3), ("\\", 4), ("x", 1)] {
        let long = drained(unit.repeat(100_000));
        let room = shared(&long, &nothing, number);
        let [out, _] = cut(false, &long, &nothing, number);
        assert_eq!(out.bytes.len(), most(room, 100_000, cost, 0).0, "{unit:?}");
        let [_, err] = cut(false, &nothing, &long, number);
        assert_eq!(err.bytes.len(), most(room, 100_000, cost, 0).0, "{unit:?}");

        // Both long: stdout is sure of half, and stderr takes what stdout's
        // whole characters and its count leave.
        let room = shared(&long, &long, number);
        let [out, err] = cut(false, &long, &long, number);
        let (start, charged) = most(room / 2, 100_000, cost, 0);
        assert_eq!(out.bytes.len(), start, "{unit:?}");
        assert_eq!(err.bytes.len(), most(room - charged, 100_000, cost, 0).0);
    }
}

/// **A cut never splits a character**: text of two-, three- and four-byte
/// characters, set off by one byte, is cut on a whole one at stdout's end and
/// at stderr's start.
///
/// Perturbation: cut on a byte count, and the slice is inside a character.
#[test]
fn a_multibyte_character_is_never_split() {
    for sample in ["\u{e9}", "\u{20ac}", "\u{1f600}"] {
        let width = sample.len();
        let stdout = drained(format!("x{}", sample.repeat(60_000 / width)));
        let stderr = drained(format!("{}y", sample.repeat(60_000 / width)));
        let [out, err] = cut(false, &stdout, &stderr, ANSWER_LEAST);
        assert!(!out.base64 && !err.base64, "{sample}");
        assert_eq!(out.bytes.len() % width, 1, "{sample}: stdout ends whole");
        assert_eq!(err.bytes.len() % width, 1, "{sample}: stderr starts whole");
        assert!(out.dropped > 0 && err.dropped > 0);
    }
}

/// **A `_base64` stream is cut on a group of its own bytes**, three from the
/// end it keeps, so what is kept decodes alone and is counted in the
/// program's bytes, for a stream of each padding.
///
/// Perturbations: keep any other number of bytes, and the length is no
/// multiple of three; cut stderr's groups from its start, and the same; count
/// the base64's own characters, and the sums fail.
#[test]
fn a_base64_stream_is_cut_on_groups_of_its_own_bytes() {
    for length in [90_000usize, 90_001, 90_002] {
        let bytes: Vec<u8> = (0..length).map(|at| (at % 251) as u8).collect();
        let long = drained(&bytes);
        let [out, err] = cut(false, &long, &long, ANSWER_LEAST);
        assert!(out.base64 && err.base64);
        assert_eq!((out.bytes.len() % 3, err.bytes.len() % 3), (0, 0));
        assert!(out.bytes.len() > 200 && err.bytes.len() > 200);
    }
    // One stream plain and the other not, each judged by its own bytes.
    let plain = drained("line\n".repeat(3_000));
    let binary = drained(vec![1u8; 10_000]);
    let [out, err] = cut(true, &plain, &binary, ANSWER_LEAST);
    assert!(!out.base64 && err.base64);
    let [out, err] = cut(true, &binary, &plain, ANSWER_LEAST);
    assert!(out.base64 && !err.base64);
}

/// **Each stream is sure of half the room and takes what the other does not
/// use**: a short stream crosses whole, its count as the drain left it, and
/// the long one takes all the rest.
///
/// Perturbations: give each stream its half and no more, and the long stream
/// keeps half as much; give stdout the whole room, and the short stderr is
/// cut away.
#[test]
fn each_stream_takes_what_the_other_does_not_use() {
    let number = 16_384;
    let long = drained("0123456789".repeat(2_000));
    let short = drained("Traceback:\nValueError: 7\n").dropping(3);
    // Two line feeds, three bytes each.
    let taken = short.kept.len() + 4;
    for swapped in [false, true] {
        let (stdout, stderr) = if swapped {
            (&short, &long)
        } else {
            (&long, &short)
        };
        let room = shared(stdout, stderr, number);
        let [out, err] = cut(false, stdout, stderr, number);
        let (whole, cut) = if swapped { (out, err) } else { (err, out) };
        assert_eq!((whole.bytes, whole.dropped), (short.kept.clone(), 3));
        assert_eq!(cut.bytes.len(), most(room - taken, 20_000, 1, 0).0);
    }
}

/// **Stdout keeps its start and stderr its end**: the first line the program
/// printed and the last line of its error both cross.
///
/// Perturbation: keep stderr's start, and the error's last line is gone.
#[test]
fn stdout_keeps_its_start_and_stderr_its_end() {
    let filler = "a line of output that fills the stream\n".repeat(400);
    let stdout = drained(format!("first line\n{filler}last line\n"));
    let stderr = drained(format!("Traceback:\n{filler}ZeroDivisionError\n"));
    let [out, err] = cut(false, &stdout, &stderr, ANSWER_LEAST);
    assert!(out.bytes.starts_with(b"first line\n"));
    assert!(err.bytes.ends_with(b"ZeroDivisionError\n"));
    assert!(!String::from_utf8_lossy(&err.bytes).contains("Traceback"));
}

/// **What the cut drops is added to the drain's count**, which already counts
/// what the drain discarded, and the sum saturates.
///
/// Perturbations: write the cut's count alone, and the drain's is lost; add
/// with a plain `+`, and the last case overflows.
#[test]
fn what_is_cut_is_added_to_the_drains_count() {
    let long = drained("x".repeat(20_000));
    let [out, err] = cut(
        false,
        &long.clone().dropping(5_000_000),
        &long.clone().dropping(u64::from(u32::MAX) + 9),
        ANSWER_LEAST,
    );
    assert!(out.dropped > 5_000_000 && err.dropped > u64::from(u32::MAX) + 9);
    let [out, _] = cut(
        false,
        &long.dropping(u64::MAX - 1),
        &drained(b""),
        ANSWER_LEAST,
    );
    assert_eq!(out.dropped, u64::MAX);
}

/// **A cut drops no more than it must**: an object `over` bytes past the room
/// loses the fewest units whose loss, less the digits the count gains, covers
/// `over`. An answer of exactly the room loses nothing.
///
/// Perturbations: hold a count at more digits than it has, and every case
/// loses more; cut a stream that exactly fills its room, and the first row
/// loses a byte.
#[test]
fn a_cut_drops_no_more_than_it_must() {
    let number = ANSWER_LEAST;
    let nothing = drained(b"");
    for over in [0usize, 1, 2, 9, 10, 11, 98, 99, 100, 1_000, 12_345] {
        for dropped in [0u64, 95, 999_999] {
            let span = shared(&nothing.clone().dropping(dropped), &nothing, number) + over;
            let stdout = drained("x".repeat(span)).dropping(dropped);
            let [out, _] = cut(false, &stdout, &nothing, number);
            let lost = out.dropped - dropped;
            assert_eq!(
                span - lost as usize,
                most(span - over, span, 1, dropped).0,
                "{over} over, {dropped} held"
            );
            if over == 0 {
                assert_eq!(lost, 0);
            }
        }
    }
}

/// **A stream is cut to nothing before there is no answer**: at a number too
/// small for any byte of a stream, the object still leaves, the streams empty
/// and counted whole, and one below what the counts take there is no line.
/// No number of the range is so small.
///
/// Perturbation: charge a cut nothing for the digits its count gains, and the
/// smallest number that answers is smaller by them.
#[test]
fn a_stream_is_cut_to_nothing_before_there_is_no_answer() {
    let long = drained("x".repeat(500));
    let answer = ran(false, &long, &long);
    let least = (1..ANSWER_LEAST)
        .find(|number| answer.line(*number).is_some())
        .expect("some number answers");
    let text = object(&answer, least);
    for name in ["stdout", "stderr"] {
        let carried = carried(&text, name);
        assert_eq!((carried.bytes.len(), carried.dropped), (0, 500), "{name}");
    }
    assert_eq!(
        crate::fit::rendered(&text),
        least as usize - 2,
        "to the byte"
    );
    // Both counts took two digits more.
    let empty = ran(false, &drained(b""), &drained(b""));
    assert_eq!(
        least as usize - 2,
        crate::fit::rendered(&object(&empty, ANSWER_LEAST)) + 4
    );
}

/// **The model is given at most the number, and the object stays whole**: at
/// both ends of the range and the default, for a `result` and a `killed`, of
/// stdout alone, stderr alone and both, over plain, escaped, multibyte and
/// `_base64` streams, and a cut wastes under one unit.
///
/// Perturbations: leave the coordinator loop's words out of a `killed`'s
/// room, and its rows have no line; add nothing to a count, and the sums
/// fail.
#[test]
fn an_answer_is_held_to_its_number() {
    let nothing = drained(b"");
    let units = ["x", "\n", "\"", "\\", "\u{e9}", "\u{1f600}"];
    let mut streams: Vec<Drained> = units
        .iter()
        .map(|unit| drained(unit.repeat(70_000)).dropping(12))
        .collect();
    streams.push(drained(vec![0xffu8; 70_001]));
    for number in [ANSWER_LEAST, 16_384, ANSWER_MOST] {
        for full in &streams {
            for (stdout, stderr) in [(full, &nothing), (&nothing, full), (full, full)] {
                for killed in [false, true] {
                    cut(killed, stdout, stderr, number);
                    let lead = if killed { ANSWER_LEAD } else { 0 };
                    let text = object(&ran(killed, stdout, stderr), number);
                    let counted = Value::from(text).to_string().len() + lead;
                    assert!(counted <= number as usize, "{counted} of {number}");
                    assert!(counted + 8 > number as usize, "{counted} of {number}");
                }
            }
        }
    }
}

/// **A traceback's last line is kept at the least number**, beside a stdout
/// that fills its half: in a `result` and in a `killed`, with every count
/// long, stderr keeps at least its last 300 rendered bytes.
///
/// Perturbations: keep stderr's start, and the line is gone; give stdout the
/// whole room, and it is too.
#[test]
fn a_tracebacks_last_line_is_kept_at_the_least_number() {
    let last = "ValueError: could not convert string to float: 'seven'\n";
    let frame = "  File \"/run/work/solution.py\", line 7, in <module>\n";
    let stderr = drained(format!("{}{last}", frame.repeat(200))).dropping(1 << 40);
    let stdout = drained("o".repeat(20_000)).dropping(1 << 40);
    for killed in [false, true] {
        let [_, err] = cut(killed, &stdout, &stderr, ANSWER_LEAST);
        let kept = String::from_utf8(err.bytes).unwrap();
        assert!(kept.ends_with(last), "{kept}");
        let rendered: usize = kept.chars().map(crate::fit::cost_twice).sum();
        assert!(rendered >= 300, "{rendered}");
    }
}

/// **The last line of a stderr of 16 MiB is kept**, through the drain: the
/// ring holds the end, and everything before it is counted.
///
/// Perturbation: keep the first bytes, as stdout does, and the line is gone.
#[test]
fn the_last_line_of_a_long_stderr_is_kept() {
    const LENGTH: usize = 16 << 20;
    let last = b"MemoryError: the last line\n";
    let mut written = b"e".repeat(LENGTH - last.len());
    written.extend_from_slice(last);
    for number in [ANSWER_LEAST, 16_384, ANSWER_MOST] {
        let (mut stdout, mut stderr) = (Head::default(), Tail::default());
        for read in written.chunks(64 << 10) {
            stdout.take(read, number);
            stderr.take(read, number);
        }
        assert_eq!(stderr.kept.len(), number as usize);
        let answer = Answer::Ran {
            id: ID.into(),
            ended: Ended::Exit(1),
            stdout,
            stderr,
            wall_ms: 1,
        };
        let err = carried(&object(&answer, number), "stderr");
        assert!(err.bytes.ends_with(last), "{number}");
        assert_eq!(err.bytes.len() as u64 + err.dropped, LENGTH as u64);
    }
}

/// **At the drain's cut edge at most 3 bytes of a character cut in two are
/// dropped, only where that makes the rest text**, and they count as dropped.
/// A stream the drain dropped nothing of is judged as the program wrote it.
///
/// Perturbations: trim whatever the drain dropped or not, and the whole
/// stream of a lone continuation byte crosses short; trim nothing, and each
/// cut character sends its stream as `_base64`; trim without judging the
/// rest, and the binary stream loses bytes.
#[test]
fn a_character_cut_by_the_drain_is_dropped_at_the_edge() {
    let smile = "\u{1f600}".as_bytes();
    for part in 1..smile.len() {
        let stdout = Drained {
            kept: [b"ok", &smile[..part]].concat(),
            dropped: 7,
        };
        let stderr = Drained {
            kept: [&smile[part..], b"ok"].concat(),
            dropped: 7,
        };
        let text = object(&ran(false, &stdout, &stderr), 16_384);
        let (out, err) = (carried(&text, "stdout"), carried(&text, "stderr"));
        assert_eq!(
            (out.bytes, out.base64, out.dropped),
            (b"ok".to_vec(), false, 7 + part as u64)
        );
        let lost = (smile.len() - part) as u64;
        assert_eq!(
            (err.bytes, err.base64, err.dropped),
            (b"ok".to_vec(), false, 7 + lost)
        );
    }
    // Nothing dropped by the drain: the bytes are the program's own.
    let [out, err] = cut(
        false,
        &drained([b"ok", &smile[..2]].concat()),
        &drained([&smile[2..], b"ok"].concat()),
        16_384,
    );
    assert!(out.base64 && err.base64);
    assert_eq!((out.dropped, err.dropped), (0, 0));
    // The rest is not text, so nothing is trimmed.
    for stream in [
        [&[0xffu8][..], &smile[..2]].concat(),
        [&b"\x07"[..], &smile[..2]].concat(),
    ] {
        let stdout = drained(&stream).dropping(7);
        let [out, _] = cut(false, &stdout, &drained(b""), 16_384);
        assert_eq!((out.bytes, out.dropped), (stream, 7));
    }
    for stream in [
        [&smile[2..], &[0xffu8][..]].concat(),
        [&[0x80u8; 4][..], b"ok"].concat(),
    ] {
        let stderr = drained(&stream).dropping(7);
        let [_, err] = cut(false, &drained(b""), &stderr, 16_384);
        assert_eq!((err.bytes, err.base64, err.dropped), (stream, true, 7));
    }
}

/// **An answer with one long text keeps what fits of it**: at the least
/// number a write's `result` keeps the end of a 1,024-byte path, and a
/// `refused` and an `errored` the start of a 1,024-byte `detail`, the count
/// right after the text exact. At the default each crosses whole.
///
/// Perturbations: judge such an object without shortening, and it has no
/// line; keep the path's start, and its name is gone; leave the count out,
/// and the sums fail.
#[test]
fn an_answer_with_one_long_text_is_shortened() {
    let path = format!("{}/solution.py", ["d".repeat(201).as_str(); 5].join("/"));
    assert!(path.len() > 1_000 && path.len() <= 1_024);
    let wrote = Answer::Wrote {
        id: ID.into(),
        path: path.clone(),
        bytes: 12_582_912,
        sha256: "ab".repeat(32),
    };
    let mut cases = vec![(wrote, "path", path, 0)];
    for unit in ["d", "\"", "\\"] {
        let detail = unit.repeat(1_024);
        cases.push((
            Answer::refused(Some(ID), Refusal::Busy, detail.clone()),
            "detail",
            detail.clone(),
            ANSWER_LEAD,
        ));
        cases.push((
            Answer::errored(ID, Fault::StartFailed, detail.clone()),
            "detail",
            detail,
            ANSWER_LEAD,
        ));
    }
    for (answer, member, text, lead) in cases {
        let own = object(&answer, ANSWER_LEAST);
        let counted = Value::from(own.as_str()).to_string().len() + lead;
        assert!(counted <= 1_024 && counted + 8 > 1_024, "{counted}: {own}");
        let value: Value = serde_json::from_str(&own).unwrap();
        let kept = value[member].as_str().unwrap();
        let dropped = value[format!("{member}_dropped")].as_u64().unwrap();
        assert_eq!(kept.len() as u64 + dropped, text.len() as u64);
        if member == "path" {
            assert!(text.ends_with(kept) && kept.ends_with("/solution.py"));
        } else {
            assert!(text.starts_with(kept) && kept.len() > 100);
        }
        let after = format!(",\"{member}_dropped\":{dropped}");
        assert!(
            own.contains(&format!("{}{after}", Value::from(kept))),
            "{own}"
        );
        let whole: Value = serde_json::from_str(&object(&answer, 16_384)).unwrap();
        assert_eq!(whole[member], text.as_str());
        assert!(whole.get(format!("{member}_dropped")).is_none());
    }
}

/// **Every kind of answer has a line at the least number**, each with its
/// longest members.
///
/// Perturbation: shorten nothing, and the long ones have none.
#[test]
fn every_kind_of_answer_leaves_at_the_least_number() {
    let stdout = Head {
        kept: b"\"".repeat(1_024),
        dropped: u64::MAX,
    };
    let stderr = Tail {
        kept: [0u8; 1_024].into(),
        dropped: u64::MAX,
    };
    let mut answers = vec![
        Answer::Ran {
            id: ID.into(),
            ended: Ended::Signal(i32::MIN),
            stdout: stdout.clone(),
            stderr: stderr.clone(),
            wall_ms: u64::MAX,
        },
        Answer::Killed {
            id: ID.into(),
            by: By::Cancel,
            stdout,
            stderr,
            wall_ms: u64::MAX,
        },
        Answer::Wrote {
            id: ID.into(),
            path: "p".repeat(PATH_MAX_BYTES),
            bytes: u64::MAX,
            sha256: "a".repeat(64),
        },
    ];
    let detail = "\"".repeat(DETAIL_MAX_BYTES);
    for word in [Refusal::Busy, Refusal::Stopping, Refusal::PathRefused] {
        answers.push(Answer::refused(None, word, detail.clone()));
    }
    answers.push(Answer::errored(ID, Fault::CgroupFailed, detail));
    for answer in answers {
        let line = answer.line(ANSWER_LEAST).expect("a line");
        let value: Value = serde_json::from_slice(line.bytes()).expect("one object");
        let (kind, own) = value.as_object().unwrap().iter().next().unwrap();
        assert_eq!(value.as_object().unwrap().len(), 1);
        let lead = if kind == "result" { 0 } else { ANSWER_LEAD };
        let text = String::from_utf8(line.bytes().to_vec()).unwrap();
        let text = &text[kind.len() + 4..text.len() - 2];
        assert!(crate::fit::rendered(text) <= 1_022 - lead, "{kind} {own}");
    }
}

/// **A count's digits are the digits JSON writes**, at every power of ten
/// and beside it.
///
/// Perturbation: count the digits one short at a power of ten, and a count
/// that gains a digit is charged nothing for it.
#[test]
fn a_counts_digits_are_what_json_writes() {
    let mut counts = vec![0u64, 1, u64::MAX - 1, u64::MAX];
    for power in 1..=19u32 {
        let ten = 10u64.pow(power);
        counts.extend([ten - 1, ten, ten + 1]);
    }
    for count in counts {
        assert_eq!(digits(count), count.to_string().len(), "{count}");
    }
}

/// A seeded generator, so the property's streams are the same at every run.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, bound: usize) -> usize {
        // xorshift64.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound as u64) as usize
    }

    /// A stream of runs of one kind of unit: text of one to four bytes, the
    /// characters that escape, and now and then what is no text.
    fn stream(&mut self) -> Vec<u8> {
        const TEXT: [&str; 9] = [
            "x",
            " ",
            "\"",
            "\\",
            "\n",
            "\t",
            "\u{e9}",
            "\u{20ac}",
            "\u{1f600}",
        ];
        const OTHER: [&[u8]; 4] = [b"\x00", b"\x07", b"\xff", b"\x80"];
        let length = match self.below(4) {
            0 => self.below(40),
            1 => self.below(2_000),
            _ => self.below(20_000),
        };
        let binary = self.below(4) == 0;
        let mut out = Vec::new();
        while out.len() < length {
            let unit: &[u8] = if binary && self.below(3) == 0 {
                OTHER[self.below(OTHER.len())]
            } else {
                TEXT[self.below(TEXT.len())].as_bytes()
            };
            for _ in 0..=self.below(30) {
                out.extend_from_slice(unit);
            }
        }
        out
    }
}

/// **Over many made-up streams, through the drain**: each answer fits, is one
/// JSON object, keeps a start of stdout and an end of stderr, `kept +
/// dropped` is what the program wrote, and where a stream is cut, one unit
/// more of it would not have fitted.
///
/// Perturbations: hold one byte of room back, or charge a cut one byte more
/// than it adds, and a unit more fits; count the drain's dropped bytes or the
/// edge's twice, and a sum fails.
#[test]
fn every_made_up_answer_fits_and_wastes_less_than_a_unit() {
    let mut seeded = Seeded(0x9e37_79b9_7f4a_7c15);
    let (mut cuts, mut encoded) = (0, 0);
    for round in 0..600 {
        let number = match seeded.below(3) {
            0 => ANSWER_LEAST,
            1 => ANSWER_LEAST + seeded.below(2_000) as u64,
            _ => ANSWER_LEAST + seeded.below((ANSWER_MOST - ANSWER_LEAST) as usize) as u64,
        };
        let killed = seeded.below(2) == 0;
        let written = [seeded.stream(), seeded.stream()];
        let (mut head, mut tail) = (Head::default(), Tail::default());
        for (output, capture) in written
            .iter()
            .zip([&mut head as &mut dyn Capture, &mut tail])
        {
            let mut rest = &output[..];
            while !rest.is_empty() {
                let read = 1 + seeded.below(rest.len().min(5_000));
                capture.take(&rest[..read], number);
                rest = &rest[read..];
            }
        }
        let answer = if killed {
            Answer::Killed {
                id: ID.into(),
                by: By::Clock,
                stdout: head,
                stderr: tail,
                wall_ms: 7,
            }
        } else {
            Answer::Ran {
                id: ID.into(),
                ended: Ended::Exit(0),
                stdout: head,
                stderr: tail,
                wall_ms: 7,
            }
        };
        let text = object(&answer, number);
        let room = number as usize - 2 - if killed { ANSWER_LEAD } else { 0 };
        assert!(crate::fit::rendered(&text) <= room, "round {round}");
        let value: Value = serde_json::from_str(&text).expect("one JSON object");
        let streams = [carried(&text, "stdout"), carried(&text, "stderr")];
        assert!(written[0].starts_with(&streams[0].bytes), "round {round}");
        assert!(written[1].ends_with(&streams[1].bytes), "round {round}");
        for (output, kept) in written.iter().zip(&streams) {
            assert_eq!(
                kept.bytes.len() as u64 + kept.dropped,
                output.len() as u64,
                "round {round}"
            );
        }
        encoded += streams.iter().filter(|kept| kept.base64).count();
        // What the drain kept bounds what the room had to choose from: the
        // stream cut last, stderr's where it is cut, takes one unit more.
        let bound = number as usize;
        let drained = [
            &written[0][..written[0].len().min(bound)],
            &written[1][written[1].len().saturating_sub(bound)..],
        ];
        // A trimmed edge is at most 3 bytes short of the drain's and is no
        // cut of the room's.
        let cut = |at: usize| streams[at].bytes.len() + 3 < drained[at].len();
        let Some(at) = [1, 0].into_iter().find(|at| cut(*at)) else {
            continue;
        };
        cuts += 1;
        let (name, end) = [("stdout", false), ("stderr", true)][at];
        let kept = &streams[at];
        let have = kept.bytes.len();
        let longer = |size: usize| {
            if end {
                &drained[at][drained[at].len() - size..]
            } else {
                &drained[at][..size]
            }
        };
        let size = if kept.base64 {
            have + 3
        } else {
            (have + 1..=have + 4)
                .find(|size| std::str::from_utf8(longer(*size)).is_ok())
                .expect("a character more")
        };
        let more = longer(size.min(drained[at].len()));
        let mut grown = value.clone();
        if kept.base64 {
            grown[format!("{name}_base64")] = crate::base64::encode(more).into();
        } else {
            grown[name] = std::str::from_utf8(more).unwrap().into();
        }
        grown[format!("{name}_dropped")] = ((written[at].len() - more.len()) as u64).into();
        // `serde_json` reorders the members, which changes no length.
        assert!(
            crate::fit::rendered(&grown.to_string()) > room,
            "round {round}: a unit more of {name} fits in {room}"
        );
    }
    assert!(cuts > 100 && encoded > 50, "{cuts} {encoded}");
}

/// **A shell-con without the config has no tool of that name**, and a write
/// stands without one (`weaver-shell-con-Spec` section 3).
///
/// Perturbation: take `run_python` by its name where no config is, and the
/// line is judged further.
#[test]
fn without_the_config_run_python_is_tool_unknown_and_a_write_is_read() {
    let line = call("run_python", &code_of("x"), "1");
    let Err(Answer::Refused { word, .. }) = parse_request(line.as_bytes(), 240_000, &[], true)
    else {
        panic!("a refusal");
    };
    assert_eq!(word.word(), "tool_unknown");
    let write = call("write_file", r#"{"path":"a","content":"x"}"#, "1");
    assert!(matches!(
        parse_request(write.as_bytes(), 240_000, &[], true),
        Ok(Request::WriteFile { .. })
    ));
}

/// **A `write_file` that the vector does not elect is `tool_unknown` too**, as
/// the gate refuses it before. Perturbation: read a write whatever is elected.
#[test]
fn a_write_that_is_not_elected_is_tool_unknown() {
    let write = call("write_file", r#"{"path":"a","content":"x"}"#, "1");
    let program = crate::scratch::python_program();
    let Err(Answer::Refused { word, .. }) = parse_request(
        write.as_bytes(),
        240_000,
        std::slice::from_ref(&program),
        false,
    ) else {
        panic!("a refusal");
    };
    assert_eq!(word.word(), "tool_unknown");
}

/// **A lay and a save are read with a call's care** (contract section 2.3).
#[test]
fn a_lay_and_a_save_are_read_with_a_calls_care() {
    let sha = "a".repeat(64);
    let id = "0123456789abcdef";
    let parse = |line: &str| parse_request(line.as_bytes(), 240_000, &[], false);
    let lay = |list: &str, ms: &str| {
        format!(r#"{{"lay":{{"id":"{id}","list":{list},"timeout_ms":{ms}}}}}"#)
    };
    let save = |ms: &str| format!(r#"{{"save":{{"id":"{id}","timeout_ms":{ms}}}}}"#);
    let Ok(Request::Lay {
        list, timeout_ms, ..
    }) = parse(&lay(&format!("\"{sha}\""), "120000"))
    else {
        panic!("a lay");
    };
    assert_eq!(list.unwrap().to_string(), sha);
    assert_eq!(timeout_ms, 120_000);
    assert!(matches!(
        parse(&lay("null", "1")),
        Ok(Request::Lay { list: None, .. })
    ));
    assert!(matches!(
        parse(&save("1")),
        Ok(Request::Save { timeout_ms: 1, .. })
    ));
    let word = |line: &str| match parse(line) {
        Err(Answer::Refused { word, .. }) => word.word(),
        other => panic!("{line}: {other:?}"),
    };
    for ms in ["0", "120001", "-1", "1.5", "\"5\"", "null"] {
        assert_eq!(word(&save(ms)), "timeout_refused", "{ms}");
        assert_eq!(word(&lay("null", ms)), "timeout_refused", "{ms}");
    }
    let upper = format!("\"{}\"", sha.to_uppercase());
    let short = format!("\"{}\"", "a".repeat(63));
    for list in ["\"\"", "\"null\"", "1", "[]", &upper, &short] {
        assert_eq!(word(&lay(list, "1")), "request_malformed", "{list}");
    }
    for line in [
        save("1").replace(id, "0123456789ABCDEF"),
        save("1").replace("\"timeout_ms\":1", "\"timeout_ms\":1,\"more\":1"),
        save("1").replace("\"timeout_ms\":1", "\"timeout_ms\":1,\"timeout_ms\":1"),
        save("1").replace("\"timeout_ms\":1", "\"list\":null"),
        lay("null", "1").replace("\"list\":null,", ""),
        lay("null", "1").replace("\"lay\"", "\"save\""),
        save("1").replace("\"save\"", "\"drop\""),
        save("1").replace("}}", "},\"save\":{}}"),
        r#"{"save":null}"#.to_string(),
    ] {
        assert_eq!(word(&line), "request_malformed", "{line}");
    }
}

#[test]
fn the_answers_to_a_lay_and_a_save() {
    let list = crate::list::Sha::of(b"l");
    let line =
        |answer: Answer| String::from_utf8(answer.line(1_024).unwrap().bytes().to_vec()).unwrap();
    assert_eq!(
        line(Answer::Laid {
            id: "i".into(),
            files: 812,
            bytes: 7
        }),
        "{\"laid\":{\"id\":\"i\",\"files\":812,\"bytes\":7}}\n"
    );
    assert_eq!(
        line(Answer::Saved {
            id: "i".into(),
            list,
            files: 1,
            bytes: 2,
            skipped: 3
        }),
        format!(
            "{{\"saved\":{{\"id\":\"i\",\"list\":\"{list}\",\"files\":1,\"bytes\":2,\"skipped\":3}}}}\n"
        )
    );
    assert_eq!(
        line(Answer::errored(
            "i",
            Fault::Files(crate::store::Word::StoreFull),
            "full"
        )),
        "{\"errored\":{\"id\":\"i\",\"word\":\"store_full\",\"detail\":\"full\"}}\n"
    );
}

/// **The answer's two counts stand inside its room**, `files_unread` only
/// where it is not 0: at the least bound the streams give up what the counts
/// take. Perturbations: add the counts after the room is judged; send
/// `files_unread` at 0.
#[test]
fn the_files_counts_are_inside_the_answers_room() {
    use crate::report::Tally;
    let full = Head {
        kept: vec![b'x'; 1024],
        dropped: 0,
    };
    let ran = Answer::Ran {
        id: "0123456789abcdef".to_owned(),
        ended: Ended::Exit(0),
        stdout: full,
        stderr: Tail::default(),
        wall_ms: 1,
    };
    let object = |tally: Tally| {
        let line = ran.line_counted(1024, Some(tally)).unwrap();
        let line = std::str::from_utf8(line.bytes()).unwrap().to_owned();
        let object = line
            .strip_prefix("{\"result\":")
            .and_then(|rest| rest.strip_suffix("}\n"))
            .unwrap()
            .to_owned();
        let carried = serde_json::to_string(&object).unwrap().len();
        assert!(carried <= 1024, "{carried}");
        serde_json::from_str::<serde_json::Value>(&object).unwrap()
    };
    let none = object(Tally {
        changed: u64::MAX,
        unread: 0,
    });
    assert_eq!(none["files_changed"], u64::MAX);
    assert!(none.get("files_unread").is_none());
    let some = object(Tally {
        changed: 3,
        unread: 2,
    });
    assert_eq!(
        (&some["files_changed"], &some["files_unread"]),
        (&3.into(), &2.into())
    );
}

/// The shell's call with `arguments`, judged with both programs elected.
fn shell_call(arguments: &str) -> Result<(String, String), Answer> {
    static BOTH: std::sync::OnceLock<[crate::start::Program; 2]> = std::sync::OnceLock::new();
    let both = BOTH.get_or_init(|| {
        [
            crate::scratch::python_program(),
            crate::scratch::bash_program(),
        ]
    });
    let line = call("bash", arguments, "1000");
    match parse_request(line.as_bytes(), 240_000, both, true)? {
        Request::Program { program, code, .. } => Ok((program.config.tool.to_owned(), code)),
        other => panic!("a program's request: {other:?}"),
    }
}

/// **`bash` takes the one member `command`**, as it came, and its config is
/// the one asked for.
///
/// Perturbations: take the first config whatever the tool; name the shell's
/// member `code`.
#[test]
fn the_shells_call_takes_a_command() {
    let text = "printf '%s\\n' \"a b\" | wc -l\n# -x";
    let arguments = serde_json::json!({ "command": text }).to_string();
    let (tool, command) = shell_call(&arguments).unwrap();
    assert_eq!((tool.as_str(), command.as_str()), ("bash", text));
    for bad in [
        r#"{"code":"true"}"#,
        r#"{"command":"true","code":"true"}"#,
        r#"{"command":1}"#,
        r#"{}"#,
        r#"{"command":"a","command":"b"}"#,
        "true",
    ] {
        let Err(Answer::Refused { word, .. }) = shell_call(bad) else {
            panic!("{bad} is refused");
        };
        assert_eq!(word, Refusal::ArgumentsRefused, "{bad}");
    }
}

/// **A command that holds a NUL is refused at its parse**, since an argument
/// ends at one, so nothing runs. A program that reaches its runner in a file
/// keeps its NUL.
///
/// Perturbation: drop the judgment, and the command parses.
#[test]
fn a_command_with_a_nul_is_arguments_refused() {
    let Err(Answer::Refused { word, detail, .. }) = shell_call(r#"{"command":"echo a\u0000b"}"#)
    else {
        panic!("refused");
    };
    assert_eq!(word, Refusal::ArgumentsRefused);
    assert_eq!(detail, "the command holds a NUL");
    let program = crate::scratch::python_program();
    let line = call("run_python", r#"{"code":"a\u0000b"}"#, "1000");
    let programs = std::slice::from_ref(&program);
    let parsed = parse_request(line.as_bytes(), 240_000, programs, true).unwrap();
    assert!(matches!(parsed, Request::Program { code, .. } if code == "a\0b"));
}
