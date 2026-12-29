//! **Four loops held to their records** (`weaver-harness-loop-contract` section 8): the
//! relay's one-line fixture and the loop library's context-keeping, bare and /remember
//! loops. Each wire file runs under `loop-runner/runner.py` and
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
//! - The /remember loop, `loop-runner/library/remember.py`, searches the record for a
//!   commanded line and clears a full context for any line. Its cases are written in its
//!   tests.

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
const REMEMBER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../loop-runner/library/remember.py"
);
/// The Chat template's own copy of that loop, held to the same cases.
const CHAT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../templates/chat/1/loop.py"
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
    let relay = LoopRelay::make(
        near,
        &digest,
        weaver_types::laid_loop::DECODES_DEFAULT,
        lines.clone(),
    )
    .expect("the loop's hello");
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
/// decode answers a generation of its `made` input, or of the text "the answer", that
/// ended by its `finish` input, or completed. A case's `query` input, where
/// present, lists the answers its queries are given in turn: `null` where the member does
/// not answer, `{"refused": word}`, or the value served.
struct Recording {
    inputs: Value,
    asked: RefCell<Vec<Value>>,
    halt: Option<Halt>,
    decodes: u64,
    queries: usize,
}

impl Recording {
    fn new(inputs: &Value) -> Recording {
        Recording {
            inputs: inputs.clone(),
            asked: RefCell::new(Vec::new()),
            halt: None,
            decodes: 0,
            queries: 0,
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
    /// The case's own, or where its flush ends, which is the prefix.
    fn prefix(&self, _scale: Option<f32>) -> u64 {
        self.inputs["prefix"]
            .as_u64()
            .or(pair(&self.inputs["flush"]).map(|(_, after)| after))
            .unwrap_or(0)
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
                text: self.inputs["made"]
                    .as_str()
                    .unwrap_or("the answer")
                    .to_string(),
                finish: match self.inputs["finish"].as_str() {
                    Some("length") => weaver_types::Finish::Length,
                    _ => weaver_types::Finish::Completed,
                },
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
    fn stopped(&self) -> bool {
        false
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
    fn change_state(
        &mut self,
        _name: &str,
        _values: &[(String, weaver_types::write_grammar::Strict)],
    ) -> Option<weaver_harness::Changed> {
        None
    }
    fn query(
        &mut self,
        name: &str,
        params: &serde_json::value::RawValue,
    ) -> Option<weaver_harness::QueryAnswer> {
        let params: Value = serde_json::from_str(params.get()).expect("the params");
        self.ask(json!({ "query": [name, params] }));
        let answer = &self.inputs["query"][self.queries];
        self.queries += 1;
        if answer.is_null() {
            return None;
        }
        Some(match answer["refused"].as_str() {
            Some("interrupted") => weaver_harness::QueryAnswer::Refused("interrupted"),
            Some("bound") => weaver_harness::QueryAnswer::Refused("bound"),
            Some(other) => panic!("a refusal the seat does not script: {other}"),
            None => weaver_harness::QueryAnswer::Answered {
                value: serde_json::value::to_raw_value(answer).expect("renders"),
                origin: None,
            },
        })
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
            Delivered::Capped(cap) => format!("stopped at its cap of {cap}"),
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
    // The one departure from compose: a later turn with no decode answered yet reads the
    // conversation back, which `the_context_keeping_loop_reads_back_into_an_empty_context`
    // holds.
    let (departed, cases): (Vec<Value>, Vec<Value>) = cases
        .iter()
        .cloned()
        .partition(|case| case["name"] == "a later turn, no fullness");
    assert_eq!(departed.len(), 1);
    let (ran, ended_by_end) = run_cases(CONTEXT_KEEPING, &cases);
    assert_eq!(
        ended_by_end,
        CONTEXT_CASES - 1,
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

/// **A later turn whose context holds nothing past the prompt reads the conversation
/// back** with no flush: a stop ended an earlier turn between its flush and its decode, or
/// before any decode was answered. One token past the prompt asks for no recall.
/// Perturbations, each in the library loop: the `null` left out of the condition; the
/// `prefix` compared left out; a flush asked first. Each fails here.
#[test]
fn the_context_keeping_loop_reads_back_into_an_empty_context() {
    let recall = json!([{"kind": "message.user", "run": "now", "turn": "t-1", "sequence": "1",
        "pairs": [["content", "[{\"type\": \"text\", \"text\": \"my dog is Rex\"}]"]]}]);
    let case = |name: &str, seated: bool, fullness: Value, prefix: u64| {
        json!({"name": name, "inputs": {"text": "hello", "seated": seated, "first_turn": false,
            "fullness": fullness, "prefix": prefix, "recall": recall}})
    };
    let cases = [
        case("a stop after the flush", true, json!([600, 1000]), 600),
        case("the same, nothing seated", false, json!([0, 1000]), 0),
        case("no decode answered yet", true, json!(null), 600),
        case("one token past the prompt", true, json!([601, 1000]), 600),
    ];
    let (ran, _) = run_cases(CONTEXT_KEEPING, &cases);
    for (index, (case, (asked, _))) in cases.iter().zip(ran).enumerate() {
        let name = text(&case["name"]);
        let asked = asked.as_array().expect("the asks").clone();
        let read_back = asked.contains(&json!({"recall": 4}));
        assert_eq!(read_back, index < 3, "{name}: {asked:?}");
        assert!(!asked.contains(&json!({"flush": 0})), "{name}: {asked:?}");
        let sent = asked
            .iter()
            .find_map(|ask| ask.get("decode"))
            .expect("the decode")
            .to_string();
        assert_eq!(sent.contains("user: my dog is Rex"), index < 3, "{name}");
        let prompted = sent.contains("You are a careful assistant.");
        assert_eq!(prompted, index == 1, "{name}: {sent}");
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

/// A /remember case: its name, the seat's inputs, every ask, and the dialer's answer.
type Case = (String, Value, Value, String);

fn held_to(cases: Vec<Case>) {
    let inputs: Vec<Value> = cases
        .iter()
        .map(|(name, inputs, _, _)| json!({"name": name, "inputs": inputs}))
        .collect();
    for file in [REMEMBER, CHAT] {
        let (ran, _) = run_cases(file, &inputs);
        for ((name, _, asks, answer), (asked, said)) in cases.iter().zip(ran) {
            assert_eq!(&asked, asks, "{name}: {file} asked otherwise");
            assert_eq!(&said, answer, "{name}: {file}");
        }
    }
}

/// The search as asked: the words as one JSON text, and the run names' bounds.
fn search(words: &[&str], since: &str, until: &str) -> Value {
    let words: Vec<String> = words.iter().map(|w| format!("\"{w}\"")).collect();
    json!({"query": ["search_said", {
        "words": format!("[{}]", words.join(", ")),
        "since": since,
        "until": until,
        "most": 6,
        "caller": "operator",
    }]})
}

fn rows(rows: Value) -> Value {
    json!({"columns": ["run", "hits", "text"], "rows": rows, "more": false})
}

/// A pass that ends with the loop's own sentence after `asks`, on a `/remember` line.
fn ends(name: &str, mut inputs: Value, mut asks: Vec<Value>, sentence: &str) -> Case {
    inputs["seated"] = json!(true);
    inputs["first_turn"] = json!(true);
    asks.push(json!({"end": {"text": sentence}}));
    (
        name.to_string(),
        inputs,
        Value::Array(asks),
        format!("answered the loop's text: {sentence}"),
    )
}

/// A pass that asks `asks` and then decodes `delta` once.
fn decodes(name: &str, inputs: Value, mut asks: Vec<Value>, delta: Value) -> Case {
    asks.push(json!({ "decode": delta }));
    asks.push(json!({"end": {"decode": 1}}));
    (
        name.to_string(),
        inputs,
        Value::Array(asks),
        "answered: the answer".to_string(),
    )
}

const FOUND: &str = "[From the record]\nExchanges from earlier conversations, each under the date its conversation began. If they do not answer the question, say so.";
const NO_WORDS: &str =
    "Write what to look for after /remember, for example: /remember when does my dog eat";
const NO_DATE: &str =
    "This conversation's date is not known. Write the date instead: since 2026-12-20.";

/// **The /remember loop's command**: both forms and what is not one, the line the model is
/// sent, the block of what was found, the words asked, and each ending with no decode.
/// Perturbations, each in the loop: `(?!\S)` dropped from `COMMAND`; either `(?ai:` of
/// `COMMAND` made case-sensitive; `form + rest`
/// to `text`; `run[:10]` to `run[:11]`; the two blocks swapped; the retry's `> 2` to
/// `> 1`; `words[:2]` to `words[:3]`; the retry dropped; `key=len` without
/// `reverse=True`; `[:5]` to `[:6]`; `[:64]` to `[:65]`; `word not in words` dropped;
/// the `'s` drop dropped; `len(word) > 1` to `> 0`; `ensure_ascii=False` dropped;
/// `"most": 6` to 5; the answer's `frame` unread; the mark left off it. Each fails here.
#[test]
fn the_remember_loop_searches_for_a_command_and_for_no_other_line() {
    let one = rows(json!([[
        "2026-12-20T09:00:00Z-a",
        2,
        "user: my dog eats at six\nassistant: Noted."
    ]]));
    let two = rows(json!([
        ["2026-12-20T09:00:00Z-a", 2, "user: the dog"],
        ["2026-11-02T09:00:00Z-b", 1, "assistant: eat"]
    ]));
    let block_one =
        format!("{FOUND}\n\n2026-12-20\nuser: my dog eats at six\nassistant: Noted.\n\n");
    let block_two =
        format!("{FOUND}\n\n2026-12-20\nuser: the dog\n\n2026-11-02\nassistant: eat\n\n");
    // A row's own sentence takes the place of the loop's, under the loop's mark.
    let mut framed = one.clone();
    framed["frame"] = json!("You remember this.");
    let block_framed = block_one.replace(FOUND, "[From the record]\nYou remember this.");
    let first = |text: &str, answers: Value| json!({"text": text, "seated": true, "first_turn": true, "query": answers});
    let found =
        |name: &str, text: &str, words: &[&str], block: &str, line: &str, answers: Value| {
            decodes(
                name,
                first(text, answers),
                vec![search(words, "", "~"), json!("seated"), json!("first_turn")],
                json!([["user", [block, line]]]),
            )
        };
    let ordinary = |text: &str| {
        decodes(
            text,
            json!({"text": text, "seated": true, "first_turn": true}),
            vec![json!("seated"), json!("first_turn")],
            json!([["user", [text]]]),
        )
    };
    let empty = rows(json!([]));
    let none = |name: &str, text: &str, words: &[&str], named: &str| {
        ends(
            name,
            json!({"text": text, "query": [empty]}),
            vec![search(words, "", "~")],
            &format!("Nothing in the record matches: {named}."),
        )
    };
    let not_run = |reason: &str| {
        format!(
            "The search did not run ({reason}). This does not say that the record holds nothing."
        )
    };
    let long = "a".repeat(70);
    let cut = "a".repeat(64);
    let interrupted = json!({"refused": "interrupted"});
    let cases = vec![
        found(
            "the command",
            "/remember when does my dog eat",
            &["dog", "eat"],
            &block_one,
            "/remember when does my dog eat",
            json!([one]),
        ),
        found(
            "the row holds a frame",
            "/remember the dog",
            &["dog"],
            &block_framed,
            "/remember the dog",
            json!([framed]),
        ),
        found(
            "the command in odd case, led and ended by white space, with a full stop",
            " \n /ReMeMbEr   when does my dog eat. \n",
            &["dog", "eat"],
            &block_two,
            "/remember when does my dog eat.",
            json!([two]),
        ),
        found(
            "the long form",
            "eXAMINE your Memory FOR my dog",
            &["dog"],
            &block_one,
            "Examine your memory for my dog",
            json!([one]),
        ),
        found(
            "the long form, a full stop and a line end",
            "Examine your memory for\nthe dog\nbowl.",
            &["bowl", "dog"],
            &block_one,
            "Examine your memory for the dog\nbowl.",
            json!([one]),
        ),
        ordinary("/remembering dogs"),
        ordinary("/remember, the dog"),
        ordinary("Examine the code for errors"),
        ordinary("Examine your memory forever"),
        ordinary("Please /remember the dog"),
        ends("no REST", json!({"text": "/remember"}), vec![], NO_WORDS),
        ends(
            "no REST, the long form",
            json!({"text": "Examine your memory for   "}),
            vec![],
            NO_WORDS,
        ),
        ends(
            "common and one-letter words alone",
            json!({"text": "/remember what is it I don't x, please, you know I told you to remember."}),
            vec![],
            NO_WORDS,
        ),
        none("no rows", "/remember dog, eat", &["dog", "eat"], "dog, eat"),
        none(
            "five longest, longest first, equals as typed, doubles once",
            "/remember the Dog dog DOG's bone, an elephant; a giraffe and ox zebra antelope",
            &["elephant", "antelope", "giraffe", "zebra", "bone"],
            "elephant, antelope, giraffe, zebra, bone",
        ),
        none(
            "apostrophes, letters past ASCII, digits and underscores",
            "/remember Zo\u{eb}\u{2019}s caf\u{e9} O\u{2019}Neil isn\u{2019}t a_b 42",
            &["o'neil", "caf\u{e9}", "zo\u{eb}", "42"],
            "o'neil, caf\u{e9}, zo\u{eb}, 42",
        ),
        none(
            "a double among fewer than five",
            "/remember dog Dog bone",
            &["bone", "dog"],
            "bone, dog",
        ),
        none(
            "a word cut at 64",
            &format!("/remember {long}"),
            &[&cut],
            &cut,
        ),
        ends(
            "refused",
            json!({"text": "/remember dog bone leash", "query": [{"refused": "bound"}]}),
            vec![search(&["leash", "bone", "dog"], "", "~")],
            &not_run("bound"),
        ),
        ends(
            "no answer",
            json!({"text": "/remember dog", "query": [null]}),
            vec![search(&["dog"], "", "~")],
            &not_run("no answer"),
        ),
        decodes(
            "interrupted, then answered with two words",
            first("/remember dog bone leash", json!([interrupted, one])),
            vec![
                search(&["leash", "bone", "dog"], "", "~"),
                search(&["leash", "bone"], "", "~"),
                json!("seated"),
                json!("first_turn"),
            ],
            json!([["user", [block_one, "/remember dog bone leash"]]]),
        ),
        ends(
            "interrupted twice",
            json!({"text": "/remember dog bone leash", "query": [interrupted, interrupted]}),
            vec![
                search(&["leash", "bone", "dog"], "", "~"),
                search(&["leash", "bone"], "", "~"),
            ],
            &not_run("interrupted"),
        ),
        ends(
            "interrupted, then no rows: the words last asked",
            json!({"text": "/remember dog bone leash", "query": [interrupted, empty]}),
            vec![
                search(&["leash", "bone", "dog"], "", "~"),
                search(&["leash", "bone"], "", "~"),
            ],
            "Nothing in the record matches: leash, bone.",
        ),
        ends(
            "interrupted with two words is not asked again",
            json!({"text": "/remember dog bone", "query": [interrupted]}),
            vec![search(&["bone", "dog"], "", "~")],
            &not_run("interrupted"),
        ),
    ];
    held_to(cases);
}

/// **The /remember loop's `when`**: each form at the start and at the end, the days
/// counted from the last run's name over a year's end and a leap day, and each ending a
/// date gives. Perturbations, each in the loop: `shape["runs"][-1]` to `[0]`; `year %
/// 400 == 0` dropped; the century rule made `True`; `year, month = year - 1, 12` to
/// `year, month = year, 12`; `days_before(today, 7)` to 6; yesterday's `until` left
/// `~`; the trailing full stop left in the search; the `,` dropped
/// from the leading `when`'s lookahead; `[.?!]?` after a trailing one dropped;
/// `(?<!\S)` dropped; the date's `calendar` check dropped; `span` " on " to " since ".
/// Each fails here.
#[test]
fn the_remember_loop_bounds_a_search_by_its_when() {
    let shape = |last: &str| {
        json!([
            {"run": "2025-05-05T00:00:00Z-old", "kinds": []},
            {"run": last, "kinds": [["turn.closed", 1]]}
        ])
    };
    // A dated search that finds nothing, so that its sentence shows the span.
    let dated =
        |text: &str, today: Option<&str>, words: &[&str], since: &str, until: &str, span: &str| {
            let mut inputs = json!({"text": text, "query": [rows(json!([]))]});
            let mut asks = Vec::new();
            if let Some(today) = today {
                inputs["shape"] = shape(&format!("{today}T08:00:00Z-now"));
                asks.push(json!("session_shape"));
            }
            asks.push(search(words, since, until));
            ends(
                text,
                inputs,
                asks,
                &format!("Nothing in the record{span} matches: {}.", words.join(", ")),
            )
        };
    let yesterday = |text: &str, today: &str, since: &str| {
        dated(
            text,
            Some(today),
            &["dog"],
            since,
            today,
            &format!(" on {since}"),
        )
    };
    let week = |text: &str, today: &str, since: &str| {
        dated(
            text,
            Some(today),
            &["dog"],
            since,
            "~",
            &format!(" since {since}"),
        )
    };
    let since = |text: &str, words: &[&str], day: &str| {
        dated(text, None, words, day, "~", &format!(" since {day}"))
    };
    let unknown = |name: &str, shape: Value| {
        ends(
            name,
            json!({"text": "/remember dog yesterday", "shape": shape}),
            vec![json!("session_shape")],
            NO_DATE,
        )
    };
    let no_date = |date: &str| {
        ends(
            date,
            json!({"text": format!("/remember since {date} dog")}),
            vec![],
            &format!("{date} is not a date."),
        )
    };
    held_to(vec![
        yesterday("/remember Yesterday, the dog", "2026-12-28", "2026-12-27"),
        yesterday("/remember the dog yesterday?", "2027-01-01", "2026-12-31"),
        yesterday("/remember dog YESTERDAY!", "2028-03-01", "2028-02-29"),
        yesterday("/remember dog yesterday.", "2027-03-01", "2027-02-28"),
        yesterday("/remember yesterday dog", "2100-03-01", "2100-02-28"),
        yesterday("/remember yesterday dog.", "2000-03-01", "2000-02-29"),
        week("/remember last week the dog", "2027-01-03", "2026-12-27"),
        week("/remember the dog Last Week.", "2028-03-05", "2028-02-27"),
        since("/remember since 2026-12-20: dog", &["dog"], "2026-12-20"),
        yesterday("/remember yesterday. The dog", "2026-12-28", "2026-12-27"),
        // The full stop goes first, so the mark before it is the one after the `when`.
        yesterday("/remember dog yesterday?.", "2026-12-28", "2026-12-27"),
        since("/remember since 2026-12-20, dog", &["dog"], "2026-12-20"),
        since("/remember dog since 2028-02-29?", &["dog"], "2028-02-29"),
        dated(
            "/remember the yesterday dog",
            None,
            &["yesterday", "dog"],
            "",
            "~",
            "",
        ),
        dated(
            "/remember yesterday's walk",
            None,
            &["yesterday", "walk"],
            "",
            "~",
            "",
        ),
        dated(
            "/remember dog,yesterday",
            None,
            &["yesterday", "dog"],
            "",
            "~",
            "",
        ),
        unknown("no shape", json!(null)),
        unknown("no run", json!([])),
        unknown("a run with no date", shape("run-7")),
        unknown("a run dated past its month", shape("2027-02-29T00:00:00Z")),
        no_date("2026-02-30"),
        no_date("2026-13-01"),
    ]);
}

/// **What the person gets where the model closed a thought in its text**: what follows
/// the last close, as the loop's own text, while a text with no close, one that was cut
/// and one with nothing after the close go as the decode's, and a halt ends with no
/// reply. Perturbations, each in the loop: `rpartition` to `partition`; `close and`
/// dropped; the test of `said.strip()` dropped; the `finish` test dropped; the halt's
/// `end(None)` dropped.
#[test]
fn the_remember_loop_answers_with_what_follows_a_closed_thought() {
    let made = |name: &str, text: &str, finish: &str, end: Value, answer: &str| {
        (
            name.to_string(),
            json!({"text": "hello", "seated": true, "first_turn": true,
                   "made": text, "finish": finish}),
            json!(["seated", "first_turn", {"decode": [["user", ["hello"]]]}, {"end": end}]),
            answer.to_string(),
        )
    };
    let whole = json!({"decode": 1});
    let done = "completed";
    held_to(vec![
        made(
            "no close",
            "Blue.",
            done,
            whole.clone(),
            "answered: the answer",
        ),
        made(
            "a stray close and a second answer",
            "It is blue.\n</think>\n\nBlue.\n",
            done,
            json!({"text": "Blue."}),
            "answered the loop's text: Blue.",
        ),
        made(
            "two closes",
            "a</think>b</think>c",
            done,
            json!({"text": "c"}),
            "answered the loop's text: c",
        ),
        made(
            "a reply that quotes the mark loses its start",
            "The mark </think> ends a thought.",
            done,
            json!({"text": "ends a thought."}),
            "answered the loop's text: ends a thought.",
        ),
        made(
            "nothing after the close",
            "Blue.</think>\n",
            done,
            whole.clone(),
            "answered: the answer",
        ),
        made(
            "a text that was cut",
            "It is blue.</think>Bl",
            "length",
            whole,
            "answered: the answer",
        ),
        (
            "a halt".to_string(),
            json!({"text": "stop me", "seated": true, "first_turn": true, "decode": "directive"}),
            json!(["seated", "first_turn", {"decode": [["user", ["stop me"]]]}, {"end": null}]),
            "stopped by the directive".to_string(),
        ),
    ]);
}

/// **The /remember loop's conversation**: an ordinary line and a command's message, the
/// system message where nothing is seated in an empty context, the flush past three
/// quarters, and what is read back after it. Perturbations, each in the loop: `> full`
/// to `>= full`; `need` counted in characters; the block left out of `need`; `empty =
/// True` after a flush dropped; `not seated` dropped from the system message's test;
/// `is not None` dropped from the flush's test; the found block's cut dropped, before the
/// flush or after it; what the flush left, or the person's line, dropped from the room; the
/// room not held at zero; `and room` dropped; `RECALL_TURNS` 40 to 8; the run test dropped;
/// the `MARK` test dropped; `break` to `continue`; `if not lines` dropped; `// 4 * 3` to
/// `* 3 // 4`; `"ignore"` to `"replace"`; the lines left newest first; `except` narrowed
/// to `RecursionError`; the unknown size's `LAST` to `CLEARED`, its `""` to `LOST`, or its
/// empty block sent. Each fails here.
#[test]
fn the_remember_loop_clears_a_full_context_and_reads_the_conversation_back() {
    let system = |user: Value| json!([["system", [""]], ["user", user]]);
    let user = |user: Value| json!([["user", user]]);
    let cleared = |lines: &str| {
        format!(
            "[From the record]\nThe working context was cleared to make room. The last of this conversation:\n{lines}\n\n"
        )
    };
    let lost = "[From the record]\nThe working context was cleared to make room, and the conversation could not be read back.\n\n";
    let opening = |name: &str, seated: bool, delta: Value| {
        decodes(
            name,
            json!({"text": "hello", "seated": seated, "first_turn": true}),
            vec![json!("seated"), json!("first_turn")],
            delta,
        )
    };
    // A later turn that stays as it is.
    let kept = |name: &str, text: &str, fullness: Value| {
        decodes(
            name,
            json!({"text": text, "seated": false, "first_turn": false, "fullness": fullness}),
            vec![json!("seated"), json!("first_turn"), json!("fullness")],
            user(json!([text])),
        )
    };
    // A later turn flushed, with what was read back.
    let flushed =
        |name: &str, text: &str, seated: bool, fullness: Value, recall: Value, block: &str| {
            let delta = json!([block, text]);
            decodes(
                name,
                json!({"text": text, "seated": seated, "first_turn": false, "fullness": fullness,
                   "flush": [800, 0], "recall": recall}),
                vec![
                    json!("seated"),
                    json!("first_turn"),
                    json!("fullness"),
                    json!({"flush": 0}),
                    json!({"recall": 40}),
                ],
                if seated { user(delta) } else { system(delta) },
            )
        };
    // A later turn whose context holds nothing past the prompt: read back, with no flush.
    let empty =
        |name: &str, seated: bool, fullness: Value, prefix: u64, recall: Value, block: &str| {
            let delta = json!([block, "hello"]);
            decodes(
                name,
                json!({"text": "hello", "seated": seated, "first_turn": false,
                   "fullness": fullness, "prefix": prefix, "recall": recall}),
                vec![
                    json!("seated"),
                    json!("first_turn"),
                    json!("fullness"),
                    json!({"recall": 40}),
                ],
                if seated { user(delta) } else { system(delta) },
            )
        };
    // The same block where nothing was cleared: it does not say that anything was.
    let uncleared =
        |block: &str| block.replace("The working context was cleared to make room. ", "");
    // A later turn of an unknown size with nothing to read back: no block at all.
    let silent = |name: &str, seated: bool, recall: Value| {
        let delta = json!(["hello"]);
        decodes(
            name,
            json!({"text": "hello", "seated": seated, "first_turn": false,
                   "fullness": null, "recall": recall}),
            vec![
                json!("seated"),
                json!("first_turn"),
                json!("fullness"),
                json!({"recall": 40}),
            ],
            if seated { user(delta) } else { system(delta) },
        )
    };
    let event = |kind: &str, run: &str, content: &str| {
        json!({"kind": kind, "run": run, "turn": "t-1", "sequence": "1",
               "pairs": [["content", content]]})
    };
    let said = |kind: &str, run: &str, texts: &[&str]| {
        let blocks: Vec<Value> = texts
            .iter()
            .map(|t| json!({"type": "text", "text": t}))
            .collect();
        event(kind, run, &Value::Array(blocks).to_string())
    };
    let asked = |texts: &[&str]| said("message.user", "now", texts);
    let replied = |texts: &[&str]| said("message.assistant", "now", texts);
    let conversation = json!([
        said("message.user", "before", &["an earlier run's line"]),
        asked(&["[From the record]\nold block", "my dog is Rex"]),
        replied(&["Noted.", "Rex it is."]),
        event("message.user", "now", "not JSON"),
        event("message.user", "now", "{\"type\": \"text\"}"),
        event(
            "message.assistant",
            "now",
            "[{\"type\": \"thinking\", \"text\": \"hm\"}]"
        ),
        said("message.system", "now", &["a prompt"]),
        asked(&["[From the record]\nnothing else"]),
        asked(&["and he eats at six"]),
        {"kind": "turn.closed", "run": "now", "turn": "t-2", "sequence": "9", "pairs": []},
    ]);
    let read_back =
        cleared("user: my dog is Rex\nassistant: Noted.\nRex it is.\nuser: and he eats at six");
    let full = json!([900, 1000]);

    let row = "x".repeat(200);
    let block = format!("{FOUND}\n\n2026-12-20\n{row}\n\n");
    let command = decodes(
        "a command's block counts toward the room",
        json!({"text": "/remember dog", "seated": true, "first_turn": false,
               "query": [rows(json!([["2026-12-20T09:00:00Z-a", 1, row]]))],
               "fullness": [700, 1000], "flush": [700, 0], "recall": []}),
        vec![
            search(&["dog"], "", "~"),
            json!("seated"),
            json!("first_turn"),
            json!("fullness"),
            json!({"flush": 0}),
            json!({"recall": 40}),
        ],
        user(json!([lost, block, "/remember dog"])),
    );

    // A quarter of 403 tokens is 100, or 300 bytes: the block is cut there, and the line stands.
    let long = "\u{e9}".repeat(200);
    let whole = format!("{FOUND}\n\n2026-12-20\n{long}\n\n");
    let mut at = 300;
    while !whole.is_char_boundary(at) {
        at -= 1;
    }
    let shortened = decodes(
        "a found block is cut to a quarter of the context",
        json!({"text": "/remember dog", "seated": true, "first_turn": false,
               "query": [rows(json!([["2026-12-20T09:00:00Z-a", 1, long]]))],
               "fullness": [10, 403]}),
        vec![
            search(&["dog"], "", "~"),
            json!("seated"),
            json!("first_turn"),
            json!("fullness"),
        ],
        user(json!([format!("{}\n\n", &whole[..at]), "/remember dog"])),
    );

    // A prompt of 600 of 1000 tokens and a line of 5 leave 395: each block gets a quarter
    // of that, 98 tokens or 294 bytes, though a quarter of the context is 750.
    let much = "y".repeat(900);
    let found = format!("{FOUND}\n\n2026-12-20\n{much}\n\n");
    let crowded = |name: &str, left: u64, blocks: [String; 2]| {
        decodes(
            name,
            json!({"text": "/remember dog", "seated": true, "first_turn": false,
                   "query": [rows(json!([["2026-12-20T09:00:00Z-a", 1, much]]))],
                   "fullness": [900, 1000], "flush": [900, left], "recall": [asked(&[&much])]}),
            vec![
                search(&["dog"], "", "~"),
                json!("seated"),
                json!("first_turn"),
                json!("fullness"),
                json!({"flush": 0}),
                json!({"recall": 40}),
            ],
            user(json!([blocks[0], blocks[1], "/remember dog"])),
        )
    };
    let both = [
        cleared(&format!("user: {}", "y".repeat(294 - 6))),
        format!("{}\n\n", &found[..294]),
    ];
    assert!(
        600 + (both[0].len() + both[1].len()) / 3 + 5 < 1000 * 9 / 10,
        "both blocks at their bound leave room for a reply"
    );
    let none = [lost.to_string(), "\n\n".to_string()];

    held_to(vec![
        shortened,
        crowded("a long prompt: both blocks share what it leaves", 600, both),
        crowded("a prompt that leaves no room for either", 998, none),
        opening(
            "a first turn, nothing seated",
            false,
            system(json!(["hello"])),
        ),
        opening("a first turn, seated", true, user(json!(["hello"]))),
        kept("a later turn with room", "hello", json!([100, 1000])),
        kept("one token past the prompt", "hello", json!([1, 1000])),
        empty(
            "a stop after the flush, a prompt seated",
            true,
            json!([600, 1000]),
            600,
            conversation.clone(),
            &read_back,
        ),
        empty(
            "a stop after the flush, nothing seated",
            false,
            json!([0, 1000]),
            0,
            conversation.clone(),
            &read_back,
        ),
        // The prompt alone is past three quarters: a flush would free nothing.
        empty(
            "an empty context under a long prompt",
            true,
            json!([800, 1000]),
            800,
            json!([asked(&[&"e".repeat(900)])]),
            // 1000 less 800 less the line's 2: a quarter of 198 tokens is 49, or 147 bytes.
            &cleared(&format!("user: {}", "e".repeat(147 - 6))),
        ),
        empty(
            "an empty context, the record unreachable",
            true,
            json!([600, 1000]),
            600,
            json!(null),
            lost,
        ),
        empty(
            "no decode answered yet",
            false,
            json!(null),
            0,
            conversation.clone(),
            &uncleared(&read_back),
        ),
        empty(
            "no decode answered yet, a message past the bound",
            true,
            json!(null),
            600,
            json!([asked(&[&"d".repeat(20000)])]),
            &uncleared(&cleared(&format!("user: {}", "d".repeat(1500 - 6)))),
        ),
        // 799 bytes, the newline and 700 bytes are the bound of 1500, and one more is past it.
        empty(
            "no decode answered yet, two lines and their newline at the bound",
            true,
            json!(null),
            600,
            json!([
                asked(&[&"d".repeat(799 - 6)]),
                replied(&[&"e".repeat(700 - 11)])
            ]),
            &uncleared(&cleared(&format!(
                "user: {}\nassistant: {}",
                "d".repeat(799 - 6),
                "e".repeat(700 - 11)
            ))),
        ),
        empty(
            "no decode answered yet, the newline past the bound",
            true,
            json!(null),
            600,
            json!([
                asked(&[&"d".repeat(800 - 6)]),
                replied(&[&"e".repeat(700 - 11)])
            ]),
            &uncleared(&cleared(&format!("assistant: {}", "e".repeat(700 - 11)))),
        ),
        silent("no decode answered yet, and nothing said", false, json!([])),
        silent(
            "no decode answered yet, a search that found nothing before it",
            true,
            json!([{"kind": "turn.closed", "run": "now", "turn": "t-1", "sequence": "3",
                    "pairs": []}]),
        ),
        silent(
            "no decode answered yet, the record unreachable",
            true,
            json!(null),
        ),
        // Nine bytes need four tokens.
        kept("exactly three quarters", "abcdefghi", json!([746, 1000])),
        flushed(
            "one past three quarters",
            "abcdefghi",
            true,
            json!([747, 1000]),
            conversation.clone(),
            &read_back,
        ),
        flushed(
            "bytes, not characters, and nothing seated",
            "\u{e9}\u{e9}\u{e9}",
            false,
            json!([748, 1000]),
            conversation.clone(),
            &read_back,
        ),
        flushed(
            "recall null",
            "hello",
            true,
            full.clone(),
            json!(null),
            lost,
        ),
        flushed(
            "nothing recorded",
            "hello",
            false,
            full.clone(),
            json!([]),
            lost,
        ),
        flushed(
            "nothing of this run",
            "hello",
            true,
            full.clone(),
            json!([
                asked(&["earlier"]),
                {"kind": "turn.started", "run": "next", "turn": "t-1", "sequence": "1", "pairs": []},
            ]),
            lost,
        ),
        // Thirty bytes of room: thirteen used, then a message that does not fit ends it.
        flushed(
            "the newest kept",
            "hello",
            true,
            json!([100, 43]),
            json!([asked(&["a"]), asked(&[&"b".repeat(40)]), replied(&["ok"])]),
            &cleared("assistant: ok"),
        ),
        flushed(
            "the newest cut to the room",
            "hello",
            true,
            json!([100, 43]),
            json!([asked(&["a"]), asked(&[&"c".repeat(25)])]),
            &cleared(&format!("user: {}", "c".repeat(24))),
        ),
        // Nine bytes of room end inside the second character.
        flushed(
            "the cut inside a character",
            "hello",
            true,
            json!([100, 14]),
            json!([asked(&["\u{e9}\u{e9}\u{e9}"])]),
            &cleared("user: \u{e9}"),
        ),
        (
            "a flush the harness does not confirm".to_string(),
            json!({"text": "hello", "seated": false, "first_turn": false,
                   "fullness": [900, 1000], "flush": null}),
            json!(["seated", "first_turn", "fullness", {"flush": 0},
                   {"decode": user(json!(["hello"]))}, {"end": {"decode": 1}}]),
            "answered: the answer".to_string(),
        ),
        command,
    ]);
}

// `/find` (the Chat loop alone): a prepared query and the loop's own text.

/// Stands in a case for the plain list's `before`, which the design leaves to the
/// loop: any integer no nine-digit number reaches.
const EVERY: &str = "every number";
const FIND_LINES: &str = "/find takes one of these:\n/find conversations\n/find conversations before 9\n/find conversations locker code\n/find conversation 3\n/find conversation 3.15\n/add, /change and /remove are not there yet.";
const NO_CONVERSATION: &str = "No conversation is recorded yet.";

/// The cases held to the Chat loop: every ask and the answer. The plain list's
/// `before` reads as `EVERY`, and the runs asked for their numbers are read from
/// their JSON text, whose spacing the design does not state.
fn find_held_to(cases: Vec<Case>) {
    let inputs: Vec<Value> = cases
        .iter()
        .map(|(name, inputs, _, _)| json!({"name": name, "inputs": inputs}))
        .collect();
    let (ran, _) = run_cases(CHAT, &inputs);
    for ((name, _, asks, answer), (mut asked, said)) in cases.iter().zip(ran) {
        for ask in asked.as_array_mut().expect("the asks") {
            let Some(query) = ask.get_mut("query") else {
                continue;
            };
            if query[0] == "conversations"
                && query[1]["before"].as_i64().is_some_and(|b| b > 999_999_999)
            {
                query[1]["before"] = json!(EVERY);
            }
            if query[0] == "conversation_numbers" {
                let runs = text(&query[1]["runs"]);
                query[1]["runs"] = serde_json::from_str(&runs).expect("a JSON list");
            }
        }
        assert_eq!(&asked, asks, "{name}: {CHAT} asked otherwise");
        assert_eq!(&said, answer, "{name}");
    }
}

/// A `/find` pass: its asks and then the loop's own text, under a later turn of a
/// full context, so that a decode, a flush, a recall or a look at the context
/// would be seen among the asks.
fn find_ends(name: &str, line: &str, answers: Value, mut asks: Vec<Value>, sentence: &str) -> Case {
    asks.push(json!({"end": {"text": sentence}}));
    (
        name.to_string(),
        json!({"text": line, "seated": true, "first_turn": false, "fullness": [900, 1000],
               "flush": [900, 0], "recall": [], "query": answers}),
        Value::Array(asks),
        format!("answered the loop's text: {sentence}"),
    )
}

fn list_asked(before: Value) -> Value {
    json!({"query": ["conversations", {"before": before, "most": 15, "caller": "operator"}]})
}

fn open_asked(number: u64, place: u64) -> Value {
    json!({"query": ["conversation",
        {"number": number, "place": place, "most": 20, "caller": "operator"}]})
}

fn numbers_asked(runs: &[&str]) -> Value {
    json!({"query": ["conversation_numbers", {"runs": runs, "caller": "operator"}]})
}

fn listed(rows: Value) -> Value {
    json!({"columns": ["number", "run", "exchanges", "total", "subject"],
           "rows": rows, "more": false})
}

fn opened(rows: Value) -> Value {
    json!({"columns": ["run", "place", "total", "length", "text"], "rows": rows, "more": false})
}

fn numbered(rows: Value) -> Value {
    json!({"columns": ["run", "number"], "rows": rows, "more": false})
}

/// An opened conversation's rows from place `from`, one for each text, of `total`
/// exchanges, each as long as its text.
fn exchanges(run: &str, from: u64, total: u64, texts: &[String]) -> Value {
    Value::Array(
        texts
            .iter()
            .zip(from..)
            .map(|(said, place)| json!([run, place, total, said.chars().count(), said]))
            .collect(),
    )
}

/// What an opened conversation 3 shows: its header, its second line and the
/// exchanges, a blank line before each.
fn shown(header: &str, second: &str, from: u64, texts: &[String]) -> String {
    let mut out = format!("{header}\n{second}");
    for (said, place) in texts.iter().zip(from..) {
        out.push_str(&format!("\n\n3.{place}\n{said}"));
    }
    out
}

const RUN_A: &str = "2026-12-28T09:00:00.000Z-a-0000000000000003";
const RUN_B: &str = "2026-12-27T09:00:00.000Z-a-0000000000000002";
const RUN_C: &str = "2026-12-20T09:00:00.000Z-a-0000000000000001";

/// **`/find conversations`** asks the newest 15, or those before N, and shows the
/// table: the smallest and largest numbers shown, one row each with its subject's
/// white space made single spaces, the conversation to read and, above 1, the
/// older ones. No row has its own sentence. Perturbations, each in the loop: the
/// header's two numbers swapped; `%4d` to `%3d`; `%9d` to `%8d`; the subject's
/// white space kept; a null subject written as it stands; `To read one` naming the
/// smallest; `For older ones` kept at 1; `most` 16; a full stop left on the line.
#[test]
fn find_lists_conversations() {
    let two = listed(json!([
        [3, RUN_A, 40, 3, "The code for the Quillfen locker is 7194."],
        [
            2,
            RUN_B,
            6,
            3,
            "How do I prune\nthe pear\t\ttree  by the wall?"
        ],
    ]));
    let table = "Conversations 2 to 3 of 3, the newest first.\n No.  Date        Exchanges  Subject\n   3  2026-12-28         40  The code for the Quillfen locker is 7194.\n   2  2026-12-27          6  How do I prune the pear tree by the wall?\nTo read one: /find conversation 3\nFor older ones: /find conversations before 2";
    let all = listed(json!([
        [2, RUN_B, 1, 1234, null],
        [1, RUN_C, 12345, 1234, ""],
    ]));
    let bare = "Conversations 1 to 2 of 1234, the newest first.\n No.  Date        Exchanges  Subject\n   2  2026-12-27          1  (no subject)\n   1  2026-12-20      12345  (no subject)\nTo read one: /find conversation 2";
    let none = listed(json!([]));
    let plain = |name: &str, line: &str, answer: &Value, sentence: &str| {
        find_ends(
            name,
            line,
            json!([answer]),
            vec![list_asked(json!(EVERY))],
            sentence,
        )
    };
    let before = |line: &str, n: u64, answer: &Value, sentence: &str| {
        find_ends(
            line,
            line,
            json!([answer]),
            vec![list_asked(json!(n))],
            sentence,
        )
    };
    find_held_to(vec![
        plain("the list", "/find conversations", &two, table),
        plain(
            "any letter case, white space and a full stop",
            " \n\t/FiNd   CONVERSATIONS. \n",
            &two,
            table,
        ),
        plain(
            "null and empty subjects, down to 1",
            "/find conversations",
            &all,
            bare,
        ),
        plain("no row", "/find conversations", &none, NO_CONVERSATION),
        before("/find conversations before 4", 4, &two, table),
        before("/Find Conversations before 3.", 3, &all, bare),
        before(
            "/find conversations before 999999999",
            999_999_999,
            &two,
            table,
        ),
        before(
            "/find conversations before 1",
            1,
            &none,
            "There is no conversation before 1.",
        ),
    ]);
}

/// **`/find conversation N` and `N.P`** ask that conversation from a place and show
/// its header, what is shown of how many, each exchange under `N.P` after a blank
/// line, and `For more` only below the total; no row has a sentence for each form.
/// Perturbations, each in the loop: `exchanges` for one; `For more` kept at the
/// total, or naming the last shown; the places counted from 1 whatever P; the
/// blank line dropped; the sentence for no row chosen by the number alone.
#[test]
fn find_opens_a_conversation() {
    let said: Vec<String> = ["user: one\nassistant: two", "user: three", "user: four"]
        .map(String::from)
        .to_vec();
    let answer = |from: u64, total: u64, texts: &[String]| {
        json!([opened(exchanges(RUN_C, from, total, texts))])
    };
    let case = |line: &str, n: u64, p: u64, answers: Value, sentence: &str| {
        find_ends(line, line, answers, vec![open_asked(n, p)], sentence)
    };
    let part = shown(
        "No. 3  2026-12-20  40 exchanges",
        "Exchanges 1 to 3 of 40. For more: /find conversation 3.4",
        1,
        &said,
    );
    let tail = shown(
        "No. 3  2026-12-20  17 exchanges",
        "Exchanges 15 to 17 of 17.",
        15,
        &said,
    );
    let one = shown(
        "No. 3  2026-12-20  1 exchange",
        "Exchanges 1 to 1 of 1.",
        1,
        &said[..1],
    );
    let none = |line: &str, n: u64, p: u64, sentence: &str| {
        case(line, n, p, json!([opened(json!([]))]), sentence)
    };
    find_held_to(vec![
        case("/find conversation 3", 3, 1, answer(1, 40, &said), &part),
        case("/FIND Conversation 3.", 3, 1, answer(1, 40, &said), &part),
        case(
            "/find conversation 3.15",
            3,
            15,
            answer(15, 17, &said),
            &tail,
        ),
        case(
            " /find conversation 3.15.",
            3,
            15,
            answer(15, 17, &said),
            &tail,
        ),
        case(
            "/find conversation 3.1",
            3,
            1,
            answer(1, 1, &said[..1]),
            &one,
        ),
        none(
            "/find conversation 9",
            9,
            1,
            "There is no conversation 9. To see them all: /find conversations",
        ),
        none(
            "/find conversation 3.99",
            3,
            99,
            "There is no exchange 3.99. To see the conversation: /find conversation 3",
        ),
        none(
            "/find conversation 999999999.999999999",
            999_999_999,
            999_999_999,
            "There is no exchange 999999999.999999999. To see the conversation: /find conversation 999999999",
        ),
    ]);
}

/// **An opened conversation shows what fits**: exchanges while their UTF-8 bytes,
/// headings included, stay within 12000, the first always, and one longer than
/// 4000 ends with ` [cut]`. Perturbations, each in the loop: the bound counted in
/// characters; the headings left out; a later exchange taken after one did not
/// fit; the first left out where it alone is past the bound; `> 4000` to
/// `>= 4000`; the mark left off.
#[test]
fn find_shows_the_exchanges_that_fit() {
    let case = |name: &str, rows: Value, sentence: String| {
        find_ends(
            name,
            "/find conversation 3",
            json!([opened(rows)]),
            vec![open_asked(3, 1)],
            &sentence,
        )
    };
    let header = "No. 3  2026-12-20  40 exchanges";
    let upto = |last: u64| {
        format!(
            "Exchanges 1 to {last} of 40. For more: /find conversation 3.{}",
            last + 1
        )
    };
    let of = |count: usize, said: &str| -> Vec<String> { vec![said.to_string(); count] };
    let fits = |name: &str, said: Vec<String>, fit: usize| {
        case(
            name,
            exchanges(RUN_C, 1, 40, &said),
            shown(header, &upto(fit as u64), 1, &said[..fit]),
        )
    };
    let mut unequal = of(1, &"\u{e9}".repeat(4000));
    unequal.push("\u{e9}".repeat(4000));
    unequal.push("small".to_string());
    // 4000 characters, 16000 bytes.
    let huge = of(2, &"\u{1f600}".repeat(4000));
    // A row whose text was cut: its length says so.
    let cut = "c".repeat(4000);
    let marked = case(
        "cut above 4000 and not at it",
        json!([[RUN_C, 1, 2, 4001, cut], [RUN_C, 2, 2, 4000, cut],]),
        shown(
            header.replace("40 exchanges", "2 exchanges").as_str(),
            "Exchanges 1 to 2 of 2.",
            1,
            &[format!("{cut} [cut]"), cut.clone()],
        ),
    );
    let all: Vec<String> = of(20, "user: hi");
    find_held_to(vec![
        // Four of 2900 bytes are within 12000, five are not.
        fits("the bound", of(6, &"a".repeat(2900)), 4),
        // Four of 3000 bytes are 12000 before their headings.
        fits("the headings count", of(5, &"a".repeat(3000)), 3),
        fits("bytes, not characters", of(5, &"\u{e9}".repeat(1500)), 3),
        fits("none after one that does not fit", unequal, 1),
        fits("the first is always shown", huge, 1),
        fits("the twenty the query gives", all, 20),
        marked,
    ]);
}

/// **`/find conversations WORDS`** asks `search_said` as `/remember` does and then
/// the numbers of its runs, each once in their order, and shows the exchanges in
/// the query's order under their numbers. A run with no number shows its date
/// alone; numbers that do not come leave every date alone and no last line.
/// Perturbations, each in the loop: `most` 15 in the search; a run asked twice;
/// the numbers paired with the rows by position; the row's `frame` shown; the
/// words in the order typed; the retry dropped; the numbers asked again on
/// `interrupted`; the last line kept without numbers.
#[test]
fn find_searches_conversations() {
    let mut found = rows(json!([
        [RUN_A, 2, "user: the locker code\nassistant: Noted."],
        [RUN_C, 1, "user: a locker"],
        [RUN_A, 1, "assistant: code"],
    ]));
    found["frame"] = json!("Here is what you remember.");
    let both = search(&["locker", "code"], "", "~");
    let asked = numbers_asked(&[RUN_A, RUN_C]);
    let numbers = numbered(json!([[RUN_C, 1], [RUN_A, 3]]));
    let head = "Found in earlier conversations: locker, code.";
    let body = "\n\nNo. 3  2026-12-28\nuser: the locker code\nassistant: Noted.\n\nNo. 1  2026-12-20\nuser: a locker\n\nNo. 3  2026-12-28\nassistant: code";
    let whole = format!("{head}{body}\n\nTo read one: /find conversation 3");
    let dates = format!(
        "{head}\n\n2026-12-28\nuser: the locker code\nassistant: Noted.\n\n2026-12-20\nuser: a locker\n\n2026-12-28\nassistant: code"
    );
    let one_missing = format!(
        "{head}\n\nNo. 3  2026-12-28\nuser: the locker code\nassistant: Noted.\n\n2026-12-20\nuser: a locker\n\nNo. 3  2026-12-28\nassistant: code\n\nTo read one: /find conversation 3"
    );
    let line = "/find conversations code locker";
    let case = |name: &str, line: &str, answers: Value, sentence: &str| {
        find_ends(
            name,
            line,
            answers,
            vec![both.clone(), asked.clone()],
            sentence,
        )
    };
    let single = |name: &str, line: &str, words: &[&str]| {
        let named = words.join(", ");
        find_ends(
            name,
            line,
            json!([rows(json!([]))]),
            vec![search(words, "", "~")],
            &format!("Nothing in the record matches: {named}."),
        )
    };
    let interrupted = json!({"refused": "interrupted"});
    let three = "/find conversations pear locker code";
    find_held_to(vec![
        case("found", line, json!([found, numbers]), &whole),
        case(
            "any letter case and a full stop",
            "  /FIND Conversations Code LOCKER.",
            json!([found, numbers]),
            &whole,
        ),
        case(
            "a number that did not come",
            line,
            json!([found, numbered(json!([[RUN_A, 3]]))]),
            &one_missing,
        ),
        case(
            "no answer for the numbers",
            line,
            json!([found, null]),
            &dates,
        ),
        case(
            "the numbers refused",
            line,
            json!([found, {"refused": "bound"}]),
            &dates,
        ),
        case(
            "the numbers interrupted are not asked again",
            line,
            json!([found, interrupted]),
            &dates,
        ),
        find_ends(
            "interrupted, then fewer words",
            three,
            json!([interrupted, found, numbers]),
            vec![
                search(&["locker", "pear", "code"], "", "~"),
                search(&["locker", "pear"], "", "~"),
                asked.clone(),
            ],
            &format!(
                "Found in earlier conversations: locker, pear.{body}\n\nTo read one: /find conversation 3"
            ),
        ),
        single("nothing found", "/find conversations 7194", &["7194"]),
        single(
            "conversations never opens",
            "/find conversations 3.15",
            &["15"],
        ),
        single(
            "before with more after it is a search",
            "/find conversations before 9 pears",
            &["pears"],
        ),
        single(
            "another noun among the words",
            "/find conversations conversation",
            &["conversation"],
        ),
    ]);
}

/// **A search's when** is read as `/remember` reads it, and the header and the
/// sentence for nothing found name its span; no usable date and a bad date give
/// `/remember`'s sentences, and no usable word gives the lines of `/find`.
/// Perturbations, each in the loop: the when not read; the span left off either
/// sentence; the full stop left before the when; `NO_WORDS` of `/remember` for no
/// word; the search asked with no word.
#[test]
fn find_bounds_a_search_by_its_when_and_says_why_it_asks_none() {
    let shape = json!([{"run": "2026-12-28T08:00:00Z-now", "kinds": []}]);
    let found = rows(json!([[RUN_C, 1, "user: a locker"]]));
    let numbers = numbered(json!([[RUN_C, 1]]));
    let result = |span: &str| {
        format!(
            "Found in earlier conversations{span}: locker.\n\nNo. 1  2026-12-20\nuser: a locker\n\nTo read one: /find conversation 1"
        )
    };
    let since = |name: &str, line: &str| {
        find_ends(
            name,
            line,
            json!([found, numbers]),
            vec![
                search(&["locker"], "2026-12-20", "~"),
                numbers_asked(&[RUN_C]),
            ],
            &result(" since 2026-12-20"),
        )
    };
    let shaped = |name: &str, line: &str, asks: Vec<Value>, answers: Value, sentence: &str| {
        let mut case = find_ends(name, line, answers, asks, sentence);
        case.1["shape"] = shape.clone();
        case
    };
    let lines = |line: &str| find_ends(line, line, json!([]), vec![], FIND_LINES);
    let mut unknown = find_ends(
        "no usable date",
        "/find conversations locker yesterday",
        json!([]),
        vec![json!("session_shape")],
        NO_DATE,
    );
    unknown.1["shape"] = json!(null);
    find_held_to(vec![
        since(
            "since at the end",
            "/find conversations locker since 2026-12-20.",
        ),
        since(
            "since at the start",
            "/find conversations since 2026-12-20, locker",
        ),
        shaped(
            "yesterday",
            "/find conversations locker yesterday",
            vec![
                json!("session_shape"),
                search(&["locker"], "2026-12-27", "2026-12-28"),
                numbers_asked(&[RUN_C]),
            ],
            json!([found, numbers]),
            &result(" on 2026-12-27"),
        ),
        shaped(
            "last week, nothing found",
            "/find conversations last week locker",
            vec![
                json!("session_shape"),
                search(&["locker"], "2026-12-21", "~"),
            ],
            json!([rows(json!([]))]),
            "Nothing in the record since 2026-12-21 matches: locker.",
        ),
        unknown,
        find_ends(
            "a bad date",
            "/find conversations since 2026-02-30 locker",
            json!([]),
            vec![],
            "2026-02-30 is not a date.",
        ),
        lines("/find conversations what is it"),
        lines("/find conversations since 2026-12-20"),
        lines("/find conversations before"),
        lines("/find conversations before x"),
    ]);
}

/// **A query that does not run says so**, the search in `/remember`'s words,
/// unanswered or refused, and only the search asks again on
/// `interrupted`. Perturbations, each in the loop: a refused list or opening read
/// as no row; a null answer read as no row; the list or the opening asked again.
#[test]
fn find_says_that_a_query_did_not_run() {
    let not_run = |what: &str, reason: &str| {
        format!(
            "The {what} did not run ({reason}). This does not say that the record holds nothing."
        )
    };
    let looked = "look into the record";
    let forms: [(&str, &str, Value); 4] = [
        ("/find conversations", looked, list_asked(json!(EVERY))),
        ("/find conversations before 7", looked, list_asked(json!(7))),
        ("/find conversation 3.15", looked, open_asked(3, 15)),
        (
            "/find conversations locker",
            "search",
            search(&["locker"], "", "~"),
        ),
    ];
    let mut cases = Vec::new();
    for (line, what, asked) in forms {
        for (answer, reason) in [
            (json!(null), "no answer"),
            (json!({"refused": "bound"}), "bound"),
            // One word: the search too is not asked again.
            (json!({"refused": "interrupted"}), "interrupted"),
        ] {
            cases.push(find_ends(
                &format!("{line}: {reason}"),
                line,
                json!([answer]),
                vec![asked.clone()],
                &not_run(what, reason),
            ));
        }
    }
    let interrupted = json!({"refused": "interrupted"});
    cases.push(find_ends(
        "the search interrupted twice",
        "/find conversations pear locker code",
        json!([interrupted, interrupted]),
        vec![
            search(&["locker", "pear", "code"], "", "~"),
            search(&["locker", "pear"], "", "~"),
        ],
        &not_run("search", "interrupted"),
    ));
    cases.push(find_ends(
        "a question mark ends the line as a full stop does",
        "/find, conversations before 7?!",
        json!([{"refused": "bound"}]),
        vec![list_asked(json!(7))],
        &not_run(looked, "bound"),
    ));
    find_held_to(cases);
}

/// **Every other line that begins with `/find`, `/add`, `/change` or `/remove`**
/// ends with the lines of `/find` and asks nothing. Perturbations, each in the
/// loop: a wrong noun searched or decoded; a number of ten digits opened; `\d` for
/// `[0-9]`; a mark after `/add` taken for a word's letter; `/add`, `/change` or `/remove` left
/// to the model.
#[test]
fn find_answers_every_other_command_line_with_its_lines() {
    let cases = [
        "/find",
        "/find.",
        " \n /FIND \n",
        "/find locker",
        "/find locker conversations",
        "/find conversationz",
        "/find conversationsx 3",
        "/find conversation",
        "/find conversation.",
        "/find conversation locker",
        "/find conversation three",
        "/find conversation 3 4",
        "/find conversation 3 please",
        "/find conversation before 3",
        "/find conversation .5",
        "/find conversation 3.4.5",
        "/find conversation -3",
        "/find conversation 3,5",
        "/find conversation 1234567890",
        "/find conversation 3.1234567890",
        "/find conversation \u{663}",
        "/add",
        "/add this to the notes",
        "/add: the locker code is 7194",
        "/change, please",
        "/remove!",
        "/find?",
        "/ADD.\n",
        " /Change the locker code",
        "/change",
        "/remove conversation 3",
        "\n/ReMoVe\nit",
    ]
    .map(|line| find_ends(line, line, json!([]), vec![], FIND_LINES));
    find_held_to(cases.to_vec());
}

/// **A line that only looks like one of the four commands is the person's** and
/// is decoded as before, with no query. Perturbations, each in the loop: the
/// white space, mark or end after the word not asked for; the command matched past the
/// start of the line; the letters matched past ASCII.
#[test]
fn a_line_like_find_is_an_ordinary_line() {
    let cases = [
        "/finder conversations",
        "/findconversation 3",
        "/find-conversations",
        "/find/conversations",
        "/additional notes",
        "/address",
        "/changes since monday",
        "/removed the file",
        "Please /find conversations",
        "find conversations",
        "// find",
        "/f\u{131}nd conversations",
    ]
    .map(|line| {
        decodes(
            line,
            json!({"text": line, "seated": true, "first_turn": true}),
            vec![json!("seated"), json!("first_turn")],
            json!([["user", [line]]]),
        )
    });
    find_held_to(cases.to_vec());
}
