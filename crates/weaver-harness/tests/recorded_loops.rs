//! **Three loops held to their records** (`weaver-harness-loop-contract` section 8): the
//! relay's one-line fixture and the loop library's context-keeping and bare loops. Each
//! wire file
//! runs under `loop-runner/runner.py` and
//! `/usr/bin/python3 -I -B -S` behind the loop relay, against a seat that answers each
//! case from a fixture and records every ask with its arguments and the delta's roles and
//! texts, and every record is compared whole with the fixture's.
//!
//! - The one-line loop, `tests/fixtures/one-line-wires.py`, is a fixture of this test
//!   and never the product's: no install lays it, no carry set carries it, and an agent
//!   is laid with no loop (the operator's ruling of 2026-12-08). Each pass decodes the
//!   turn's request alone and ends with that decode as its reply, or with none where it
//!   halted, so it proves the seat and the asks with the smallest loop. Its fixture,
//!   `tests/fixtures/one-line-loop-expected.json`, was recorded from it in act 7's C3,
//!   by this test run with `WEAVER_RECORD_ONE_LINE_LOOP` naming the file to write.
//! - The context-keeping loop, `loop-runner/library/context-keeping.py`, is the loop that
//!   was compiled into the worker until the Python loop's act removed it. `tests/fixtures/context-keeping-expected.json` is that loop's record, as
//!   compose recorded it, with the turn-context election's cases and its ask removed and
//!   its turn read as version 2's decode and end: changing it changes what the loop is
//!   held to.
//! - The bare loop, `loop-runner/library/bare.py` (`Loops/bare-loop.md`), flushes to the
//!   identity prefix and asks one decode of the request. Its cases and what each asks are
//!   written in its test, since the loop is short enough to read whole.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, BorrowedFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use weaver_harness::{
    Decoded, Delivered, Generated, Halt, LoopRelay, PassEnd, Recalled, RunShape, Seat,
    SessionShape, StepSampling, TurnError, TurnOutcome, place_child_ends,
};
use weaver_traits::{ContentBlock, Message, Role};
use weaver_types::{TokenRefusal, TurnKey};

const ONE_LINE_LOOP: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/one-line-wires.py"
);
const CONTEXT_KEEPING: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../loop-runner/library/context-keeping.py"
);
const BARE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../loop-runner/library/bare.py"
);
const RUNNER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../loop-runner/runner.py");
const ONE_LINE_EXPECTED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/one-line-loop-expected.json"
);
const CONTEXT_EXPECTED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/context-keeping-expected.json"
);
const PYTHON: &str = "/usr/bin/python3";
/// The context-keeping fixture's case count: compose's 31, less the three of the
/// independent election.
const CONTEXT_CASES: usize = 28;
/// The one-line loop's case count, as recorded.
const ONE_LINE_CASES: usize = 7;

/// The relay's reason lines, read back.
#[derive(Clone, Default)]
struct Lines(Rc<RefCell<Vec<u8>>>);

impl Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// **The runner, reaped when an assertion fails**: the unwind runs this
/// drop, which kills the runner and waits for it. A runner that ignores the
/// relay's close is not covered: `ended` reads its standard error to the end
/// first, and waits with it.
struct Runner(Child);

impl Drop for Runner {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The runner as deployed, on the far end of a pair placed at descriptor 3, and the
/// relay made on the near end, which has read the loop's `hello`.
fn wired(wires: &str) -> (LoopRelay<Lines>, Lines, Runner) {
    let (near, far) = nix::sys::socket::socketpair(
        nix::sys::socket::AddressFamily::Unix,
        nix::sys::socket::SockType::SeqPacket,
        None,
        nix::sys::socket::SockFlag::SOCK_CLOEXEC,
    )
    .expect("the pair");
    let digest = format!(
        "{:x}",
        Sha256::digest(std::fs::read(wires).expect("the wire file"))
    );
    let raw = far.as_raw_fd();
    let mut command = Command::new(PYTHON);
    command
        .args(["-I", "-B", "-S", RUNNER, wires])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    // SAFETY: place_child_ends runs between fork and exec, on an end this process made.
    unsafe {
        command.pre_exec(move || {
            place_child_ends(&[BorrowedFd::borrow_raw(raw)]).map_err(std::io::Error::from)
        });
    }
    // No skip: a seat with no interpreter fails here.
    let child = Runner(
        command
            .spawn()
            .expect("the interpreter at /usr/bin/python3"),
    );
    drop::<OwnedFd>(far);
    let lines = Lines::default();
    let relay = LoopRelay::make(near, &digest, lines.clone()).expect("the loop's hello");
    (relay, lines, child)
}

/// The relay closed, the runner's exit and what it said. Standard error is read to its
/// end before the wait: a runner that fills the pipe would otherwise never exit.
fn ended(relay: LoopRelay<Lines>, mut child: Runner) -> (bool, String) {
    drop(relay);
    let mut said = String::new();
    child
        .0
        .stderr
        .take()
        .expect("piped")
        .read_to_string(&mut said)
        .expect("the runner's standard error");
    let status = child.0.wait().expect("the runner's exit");
    (status.success(), said)
}

/// A pair of numbers, or none.
fn pair(value: &Value) -> Option<(u64, u64)> {
    value.as_array().map(|p| {
        (
            p[0].as_u64().expect("a number"),
            p[1].as_u64().expect("a number"),
        )
    })
}

fn text(value: &Value) -> String {
    value.as_str().expect("a string").to_string()
}

/// A seat answering one case's inputs, recording in the fixture's form. A case's
/// `decode` input, where present, names a halt every decode answers; otherwise each
/// decode answers a generation of the text "the answer".
struct Recording {
    inputs: Value,
    asked: RefCell<Vec<Value>>,
    halt: Option<Halt>,
    decodes: u64,
}

impl Recording {
    fn new(inputs: &Value) -> Recording {
        Recording {
            inputs: inputs.clone(),
            asked: RefCell::new(Vec::new()),
            halt: None,
            decodes: 0,
        }
    }
    fn ask(&self, ask: Value) {
        self.asked.borrow_mut().push(ask);
    }
    fn flag(&self, name: &str) -> bool {
        self.inputs[name].as_bool().expect(name)
    }
}

fn messages(delta: &[Message]) -> Vec<Value> {
    delta
        .iter()
        .map(|message| {
            let role = match message.role {
                Role::System => "system",
                Role::User => "user",
                _ => "another role",
            };
            let texts: Vec<String> = message
                .content
                .iter()
                .map(|block| match block {
                    ContentBlock::Text { text } => text.clone(),
                    _ => "(another block)".to_string(),
                })
                .collect();
            json!([role, texts])
        })
        .collect()
}

fn outcome(delivered: Delivered, emission: &str, aborted: bool) -> TurnOutcome {
    TurnOutcome {
        delivered,
        turn: TurnKey("t-1".to_string()),
        emission: emission.to_string(),
        stopped: false,
        aborted,
        truncated: false,
        cut_at_capacity: false,
        unrecovered: Vec::new(),
    }
}

impl Seat for Recording {
    fn first_turn(&self) -> bool {
        self.ask(json!("first_turn"));
        self.flag("first_turn")
    }
    fn seated(&self) -> bool {
        self.ask(json!("seated"));
        self.flag("seated")
    }
    fn fullness(&self, scale: Option<f32>) -> Option<(u64, u64)> {
        assert_eq!(scale, None, "the declared scale");
        self.ask(json!("fullness"));
        pair(&self.inputs["fullness"])
    }
    fn flush(&mut self, keep: u64, scale: Option<f32>) -> Option<(u64, u64)> {
        assert_eq!(scale, None, "the declared scale");
        self.ask(json!({ "flush": keep }));
        pair(&self.inputs["flush"])
    }
    fn recall(&mut self, last_turns: Option<u64>) -> Option<Vec<Recalled>> {
        self.ask(json!({ "recall": last_turns }));
        self.inputs["recall"].as_array().map(|events| {
            events
                .iter()
                .map(|e| Recalled {
                    kind: text(&e["kind"]),
                    run: text(&e["run"]),
                    turn: e["turn"].as_str().map(str::to_string),
                    sequence: text(&e["sequence"]),
                    pairs: e["pairs"]
                        .as_array()
                        .expect("pairs")
                        .iter()
                        .map(|p| (text(&p[0]), text(&p[1])))
                        .collect(),
                })
                .collect()
        })
    }
    fn session_shape(&mut self) -> Option<SessionShape> {
        self.ask(json!("session_shape"));
        self.inputs["shape"].as_array().map(|runs| SessionShape {
            runs: runs
                .iter()
                .map(|run| RunShape {
                    run: text(&run["run"]),
                    kinds: run["kinds"]
                        .as_array()
                        .expect("kinds")
                        .iter()
                        .map(|k| (text(&k[0]), k[1].as_u64().expect("a count")))
                        .collect(),
                })
                .collect(),
        })
    }
    fn open_pass(&mut self, _request: &str) -> Result<TurnKey, TurnError> {
        self.halt = None;
        self.decodes = 0;
        Ok(TurnKey("t-1".to_string()))
    }
    fn decode(
        &mut self,
        delta: Vec<Message>,
        sampling: Option<StepSampling>,
        adapter: Option<&str>,
        scale: Option<f32>,
    ) -> Decoded {
        assert_eq!(sampling, None, "the load's sampling");
        assert_eq!(adapter, None, "the load's adapter");
        assert_eq!(scale, None, "the declared scale");
        self.ask(json!({ "decode": messages(&delta) }));
        self.decodes += 1;
        let decode = self.decodes;
        self.halt = match self.inputs["decode"].as_str() {
            Some("directive") => Some(Halt::Directive),
            Some("unload") => Some(Halt::Unload),
            Some("refused") => Some(Halt::Refused),
            _ => self.halt,
        };
        match self.halt {
            Some(halted) => Decoded::Halted { decode, halted },
            None => Decoded::Generated(Generated {
                decode,
                text: "the answer".to_string(),
                finish: weaver_types::Finish::Completed,
                resident: 7,
                capacity: 100,
                cut: false,
            }),
        }
    }
    fn close_pass(&mut self, end: PassEnd) -> Result<TurnOutcome, TurnError> {
        self.ask(match &end {
            PassEnd::Decode(n) => json!({ "end": { "decode": n } }),
            PassEnd::Text(text) => json!({ "end": { "text": text } }),
            PassEnd::Ended => json!({ "end": null }),
            PassEnd::Refused => json!("refuse"),
            other => json!(format!("{other:?}")),
        });
        match (self.halt, end) {
            (Some(Halt::Directive), _) => Ok(outcome(Delivered::Nothing, "", true)),
            (Some(Halt::Unload), _) => Ok(outcome(Delivered::Unloaded, "", false)),
            (Some(_), _) => Err(TurnError::Refused {
                turn: TurnKey("t-1".to_string()),
                refusal: TokenRefusal::NotOpen,
            }),
            (None, PassEnd::Decode(_)) => Ok(outcome(Delivered::Answer, "the answer", false)),
            (None, PassEnd::Text(text)) => Ok(outcome(Delivered::LoopText, &text, false)),
            (None, PassEnd::Ended) => Ok(outcome(Delivered::Nothing, "", false)),
            (None, PassEnd::Refused) => Ok(outcome(Delivered::LoopRefused, "", false)),
            (None, _) => Err(TurnError::ChannelLost),
        }
    }
    fn halted(&self) -> bool {
        self.halt.is_some()
    }
    fn write(&mut self, _key: &str, _value: &serde_json::value::RawValue) -> Option<bool> {
        None
    }
    fn read(&mut self, _key: &str) -> Option<weaver_harness::ReadAnswer> {
        None
    }
    fn query(
        &mut self,
        _name: &str,
        _params: &serde_json::value::RawValue,
    ) -> Option<weaver_harness::QueryAnswer> {
        None
    }
    fn record_ask(
        &mut self,
        _ask: &str,
        _tag: u64,
        _arguments: &serde_json::value::RawValue,
        _value: &serde_json::value::RawValue,
        _written: Option<&weaver_trace::Written>,
        _origin: Option<weaver_trace::Origin>,
    ) -> bool {
        true
    }
}

/// What the dialer is answered, as the fixtures write it.
fn answered(result: &Result<TurnOutcome, TurnError>) -> String {
    match result {
        Ok(outcome) if outcome.aborted => "stopped by the directive".to_string(),
        Ok(outcome) => match outcome.delivered {
            Delivered::Answer => format!("answered: {}", outcome.emission),
            Delivered::LoopText => format!("answered the loop's text: {}", outcome.emission),
            Delivered::Nothing => "ended".to_string(),
            Delivered::LoopRefused => "stopped by the loop".to_string(),
            Delivered::Unloaded => "stopped by the unload".to_string(),
        },
        Err(TurnError::ChannelLost) => "ChannelLost".to_string(),
        Err(TurnError::Refused { .. }) => "refused".to_string(),
        Err(other) => format!("{other:?}"),
    }
}

/// One wire file run over every case: each case's asks and answer, and the runner's
/// end line, with no break named.
fn run_cases(wires: &str, cases: &[Value]) -> (Vec<(Value, String)>, usize) {
    let (mut relay, lines, child) = wired(wires);
    let mut ran = Vec::new();
    for case in cases {
        let mut seat = Recording::new(&case["inputs"]);
        let answer = relay.pass(&mut seat, &text(&case["inputs"]["text"]));
        ran.push((Value::Array(seat.asked.borrow().clone()), answered(&answer)));
    }
    assert_eq!(String::from_utf8_lossy(&lines.0.borrow()), "", "no break");
    let ended_by_end = ran
        .iter()
        .filter(|(asked, _)| {
            asked
                .as_array()
                .and_then(|a| a.last())
                .is_some_and(|last| last.get("end").is_some())
        })
        .count();
    let (exited_clean, runner_said) = ended(relay, child);
    assert!(exited_clean, "the runner's exit: {runner_said}");
    assert_eq!(
        runner_said,
        format!(
            "{{\"loop\": \"end\", \"passes\": {}, \"ended\": {ended_by_end}, \"refused\": {}}}\n",
            cases.len(),
            cases.len() - ended_by_end
        ),
        "the runner refused no pass of its own and broke nothing"
    );
    (ran, ended_by_end)
}

/// The one-line loop's cases, as recorded: the request alone, whatever it holds, and a
/// decode that halts.
fn one_line_inputs() -> Vec<(&'static str, Value)> {
    vec![
        ("a request", json!({"text": "the request"})),
        ("an empty request", json!({"text": ""})),
        (
            "a request of two lines",
            json!({"text": "the first line\nthe second"}),
        ),
        (
            "a request past the ASCII range",
            json!({"text": "na\u{ef}ve \u{1f600}"}),
        ),
        (
            "a decode the directive halts",
            json!({"text": "stop me", "decode": "directive"}),
        ),
        (
            "a decode the unload halts",
            json!({"text": "unload me", "decode": "unload"}),
        ),
        (
            "a decode the seam refuses",
            json!({"text": "refuse me", "decode": "refused"}),
        ),
    ]
}

/// **The one-line loop** (`weaver-harness-loop-contract` section 8): every pass asks one
/// decode of the request alone, as one user message with the load's sampling and
/// adapter, and ends with that decode as its reply, or with no reply
/// where the decode halted, the pass's close then the halt's. It asks nothing else: no
/// read, no flush, no recall, so a seated prompt is the one the decode runs under.
/// Perturbations, each in the one-line loop: a system message before the request, a
/// flush before the decode, a reply of the loop's own text; each fails here.
#[test]
fn the_one_line_loop_decodes_the_request_alone_and_replies_with_it() {
    if let Ok(path) = std::env::var("WEAVER_RECORD_ONE_LINE_LOOP") {
        let cases: Vec<Value> = one_line_inputs()
            .into_iter()
            .map(|(name, inputs)| json!({"name": name, "inputs": inputs}))
            .collect();
        let (ran, _) = run_cases(ONE_LINE_LOOP, &cases);
        let recorded: Vec<Value> = cases
            .iter()
            .zip(ran)
            .map(|(case, (asked, answer))| {
                json!({"name": case["name"], "inputs": case["inputs"], "asked": asked, "answer": answer})
            })
            .collect();
        let fixture = json!({"recorded_from": "one-line-wires.py", "cases": recorded});
        // ASCII only, as every file of the repository: a character past it is written
        // as its JSON escape, which only a string holds.
        let rendered = serde_json::to_string_pretty(&fixture).expect("renders");
        let mut ascii = String::with_capacity(rendered.len());
        for c in rendered.chars() {
            if c.is_ascii() {
                ascii.push(c);
            } else {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    ascii.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
        std::fs::write(path, ascii + "\n").expect("the fixture written");
        return;
    }
    let fixture: Value =
        serde_json::from_str(&std::fs::read_to_string(ONE_LINE_EXPECTED).expect("the fixture"))
            .expect("the fixture's JSON");
    assert_eq!(fixture["recorded_from"], "one-line-wires.py");
    let cases = fixture["cases"].as_array().expect("the cases");
    assert_eq!(cases.len(), ONE_LINE_CASES, "the fixture holds every case");
    let (ran, _) = run_cases(ONE_LINE_LOOP, cases);
    for (index, (case, (asked, answer))) in cases.iter().zip(ran).enumerate() {
        let name = format!("case {index}, {}", text(&case["name"]));
        assert_eq!(
            asked, case["asked"],
            "{name}: the one-line loop asked otherwise"
        );
        assert_eq!(answer, text(&case["answer"]), "{name}");
        let request = text(&case["inputs"]["text"]);
        assert_eq!(
            asked.as_array().expect("asks")[0],
            json!({"decode": [["user", [request]]]}),
            "{name}: the request alone"
        );
    }
}

/// **The context-keeping loop asks and sends what compose recorded**, on every case the
/// library keeps, and the runner ends with its counts and no other line.
/// Perturbations, each in the library loop: `RECALL_TURNS` 4 to 3, the pressure ratio's
/// 5 to 4, one word of `CONTINUITY`, and `QUOTE_BOUND` 600 to 599. Each fails here.
#[test]
fn the_context_keeping_loop_asks_and_sends_what_compose_recorded() {
    let fixture: Value =
        serde_json::from_str(&std::fs::read_to_string(CONTEXT_EXPECTED).expect("the fixture"))
            .expect("the fixture's JSON");
    assert_eq!(fixture["recorded_from"], "compose");
    let cases = fixture["cases"].as_array().expect("the cases");
    assert_eq!(
        cases.len(),
        CONTEXT_CASES,
        "the fixture holds every kept case"
    );
    let (ran, ended_by_end) = run_cases(CONTEXT_KEEPING, cases);
    assert_eq!(
        ended_by_end, CONTEXT_CASES,
        "every case ends with its decode"
    );
    for (index, (case, (asked, answer))) in cases.iter().zip(ran).enumerate() {
        // Three names stand twice among the cases: the index names the one.
        let name = format!("case {index}, {}", text(&case["name"]));
        assert_eq!(
            asked, case["asked"],
            "{name}: the library loop asked otherwise"
        );
        assert_eq!(answer, text(&case["answer"]), "{name}");
    }
}

/// **The bare loop** (`weaver-harness-loop-contract` section 8, `Loops/bare-loop.md`):
/// every pass asks `seated`, then `flush` with `keep` 0, then one decode of the request
/// with the load's sampling and adapter, and ends with it. Where nothing is seated the
/// request is led by an empty system message. A flush answered `null`, one that grows the
/// context, one that leaves an unseeded context holding a token, and one that leaves a
/// seated context empty refuse the pass before any decode.
/// Perturbations, each in the bare loop: the empty system message sent where a prompt is
/// seated, or left out where none is; `keep` 0 to 1; the unseeded `resident_after` check
/// dropped; the seated one dropped; the growth check dropped; a `null` flush let through
/// to the decode; `seated` asked after the flush; the request stripped. Each fails here.
#[test]
fn the_bare_loop_flushes_to_empty_and_decodes_the_request_once() {
    let unseeded = |text: &str| json!([["system", [""]], ["user", [text]]]);
    let seated = |text: &str| json!([["user", [text]]]);
    let decoded =
        |delta: Value| json!(["seated", {"flush": 0}, {"decode": delta}, {"end": {"decode": 1}}]);
    let refused = json!(["seated", {"flush": 0}, "refuse"]);
    let cases: Vec<(&str, Value, Value, &str)> = vec![
        (
            "a first request, nothing seated",
            json!({"text": "the request", "seated": false, "flush": [0, 0]}),
            decoded(unseeded("the request")),
            "answered: the answer",
        ),
        (
            "a later request, nothing seated, the last turn's context cut",
            json!({"text": "the next request", "seated": false, "flush": [907, 0]}),
            decoded(unseeded("the next request")),
            "answered: the answer",
        ),
        (
            "a request under a seated prompt, cut back to it",
            json!({"text": "the request", "seated": true, "flush": [1200, 340]}),
            decoded(seated("the request")),
            "answered: the answer",
        ),
        (
            "a request under a seated prompt, its white space kept",
            json!({"text": "\n  the request \n", "seated": true, "flush": [341, 340]}),
            decoded(seated("\n  the request \n")),
            "answered: the answer",
        ),
        (
            "an empty request",
            json!({"text": "", "seated": false, "flush": [0, 0]}),
            decoded(unseeded("")),
            "answered: the answer",
        ),
        (
            "a fenced request of three lines past the ASCII range",
            json!({"text": "```\nna\u{ef}ve \u{1f600}\n```\n", "seated": false, "flush": [12, 0]}),
            decoded(unseeded("```\nna\u{ef}ve \u{1f600}\n```\n")),
            "answered: the answer",
        ),
        (
            "a flush the harness does not confirm",
            json!({"text": "the request", "seated": false, "flush": null}),
            refused.clone(),
            "stopped by the loop",
        ),
        (
            "a flush that leaves an unseeded context holding tokens",
            json!({"text": "the request", "seated": false, "flush": [907, 3]}),
            refused.clone(),
            "stopped by the loop",
        ),
        (
            "a flush that grows a seated context",
            json!({"text": "the request", "seated": true, "flush": [340, 352]}),
            refused.clone(),
            "stopped by the loop",
        ),
        (
            "a flush that leaves a seated context with no prefix",
            json!({"text": "the request", "seated": true, "flush": [1200, 0]}),
            refused.clone(),
            "stopped by the loop",
        ),
        (
            "a seated flush that leaves the context as it was, the SPU's word",
            json!({"text": "the request", "seated": true, "flush": [340, 340]}),
            decoded(seated("the request")),
            "answered: the answer",
        ),
        (
            "a flush the harness does not confirm under a seated prompt",
            json!({"text": "the request", "seated": true, "flush": null}),
            refused,
            "stopped by the loop",
        ),
        (
            "a decode the directive halts",
            json!({"text": "stop me", "seated": false, "flush": [0, 0], "decode": "directive"}),
            json!(["seated", {"flush": 0}, {"decode": unseeded("stop me")}, {"end": null}]),
            "stopped by the directive",
        ),
    ];
    let inputs: Vec<Value> = cases
        .iter()
        .map(|(name, inputs, _, _)| json!({"name": name, "inputs": inputs}))
        .collect();
    let (ran, ended_by_end) = run_cases(BARE, &inputs);
    assert_eq!(
        ended_by_end, 8,
        "every case but the five refusals ends with an end"
    );
    for ((name, _, asks, answer), (asked, said)) in cases.iter().zip(ran) {
        assert_eq!(&asked, asks, "{name}: the bare loop asked otherwise");
        assert_eq!(said, *answer, "{name}");
    }
}
