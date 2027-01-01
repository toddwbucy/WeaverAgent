//! **Four loops held to their records** (`weaver-coordinator-loop-contract` section 8): the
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
use std::time::{Duration, Instant};
use weaver_coordinator::{
    Consulted, Decoded, Delivered, Generated, Halt, LoopRelay, PassEnd, Recalled, RunShape, Seat,
    SessionShape, StateChanged, StepSampling, TurnError, TurnOutcome, place_child_ends,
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
/// relay's close is covered too: `ended` panics past its bound.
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

/// How long the runner has, once the relay is closed, to close its standard
/// error and exit.
const RUNNER_END_BOUND: Duration = Duration::from_secs(10);

/// The relay closed, the runner's exit and what it said.
fn ended(relay: LoopRelay<Lines>, child: Runner) -> (bool, String) {
    drop(relay);
    ended_within(child, RUNNER_END_BOUND)
}

/// The runner's exit and what it said, both inside the bound: past it this
/// panics, and the unwind kills the runner. Standard error is read to its end
/// before the wait: a runner that fills the pipe would otherwise never exit. A
/// thread reads it, since the read itself has no deadline.
fn ended_within(mut child: Runner, bound: Duration) -> (bool, String) {
    let deadline = Instant::now() + bound;
    let mut stderr = child.0.stderr.take().expect("piped");
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut said = String::new();
        let read = stderr.read_to_string(&mut said).map(|_| said);
        let _ = send.send(read);
    });
    let said = receive
        .recv_timeout(bound)
        .expect("the runner closes its standard error inside the bound")
        .expect("the runner's standard error");
    loop {
        if let Some(status) = child.0.try_wait().expect("the runner's exit") {
            return (status.success(), said);
        }
        assert!(
            Instant::now() < deadline,
            "the runner exits inside the bound"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// **A runner that ignores the close fails the test and is killed**: the child
/// holds its standard error open far past the bound.
#[test]
fn a_runner_that_outlasts_the_bound_fails_and_is_killed() {
    let child = Runner(
        Command::new("sleep")
            .arg("30")
            .stderr(Stdio::piped())
            .spawn()
            .expect("sleep"),
    );
    let pid = nix::unistd::Pid::from_raw(child.0.id().try_into().expect("a pid"));
    let began = Instant::now();
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        ended_within(child, Duration::from_millis(200))
    }));
    assert!(failed.is_err(), "the wait went past its bound: {failed:?}");
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "the wait ends at its bound, not at the child's own end"
    );
    assert_eq!(
        nix::sys::signal::kill(pid, None),
        Err(nix::errno::Errno::ESRCH),
        "the child is killed and reaped"
    );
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
/// not answer, `{"refused": word}`, or the value served. A case's `change` input, where
/// present, lists the answers its changes are given in turn: `null` where what came of
/// one is not known, `{"landed": true}` or `{"refused": reason}`.
struct Recording {
    inputs: Value,
    asked: RefCell<Vec<Value>>,
    halt: Option<Halt>,
    decodes: u64,
    queries: usize,
    changes: usize,
}

impl Recording {
    fn new(inputs: &Value) -> Recording {
        Recording {
            inputs: inputs.clone(),
            asked: RefCell::new(Vec::new()),
            halt: None,
            decodes: 0,
            queries: 0,
            changes: 0,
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
    fn consult(
        &mut self,
        _name: &str,
        _messages: Vec<weaver_traits::Message>,
        _sampling: Option<StepSampling>,
    ) -> Consulted {
        Consulted::Refused("unknown_name".into())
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
    fn read(&mut self, _key: &str) -> Option<weaver_coordinator::ReadAnswer> {
        None
    }
    fn change_state(
        &mut self,
        name: &str,
        values: &[(String, weaver_types::write_grammar::Strict)],
    ) -> Option<weaver_coordinator::Changed> {
        use weaver_types::write_grammar::{Strict, written};
        let spelled = written(&Strict::Object(values.to_vec())).expect("the values");
        let values: Value = serde_json::from_str(&spelled).expect("an object");
        self.ask(json!({ "change": [name, values] }));
        // A case that scripts no changes has no member to answer one.
        let answer = &self.inputs["change"].as_array()?;
        let answer = answer.get(self.changes).cloned().unwrap_or(Value::Null);
        self.changes += 1;
        let came_to = if answer.is_null() {
            StateChanged::Unanswered
        } else if let Some(reason) = answer["refused"].as_str() {
            StateChanged::Refused(match reason {
                "values" => "values",
                "no-row" => "no-row",
                "row-stands" => "row-stands",
                "unknown-write" => "unknown-write",
                "landing-refused" => "landing-refused",
                other => panic!("a refusal the seat does not script: {other}"),
            })
        } else {
            assert_eq!(answer, json!({"landed": true}), "a scripted change");
            StateChanged::Landed
        };
        Some(came_to.into())
    }
    fn query(
        &mut self,
        name: &str,
        params: &serde_json::value::RawValue,
    ) -> Option<weaver_coordinator::QueryAnswer> {
        let params: Value = serde_json::from_str(params.get()).expect("the params");
        self.ask(json!({ "query": [name, params] }));
        let answer = &self.inputs["query"][self.queries];
        self.queries += 1;
        if answer.is_null() {
            return None;
        }
        Some(match answer["refused"].as_str() {
            Some("interrupted") => weaver_coordinator::QueryAnswer::Refused("interrupted"),
            Some("bound") => weaver_coordinator::QueryAnswer::Refused("bound"),
            Some(other) => panic!("a refusal the seat does not script: {other}"),
            None => weaver_coordinator::QueryAnswer::Answered {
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

/// **The one-line loop** (`weaver-coordinator-loop-contract` section 8): every pass asks one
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

/// **The bare loop** (`weaver-coordinator-loop-contract` section 8, `Loops/bare-loop.md`):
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
        // The person's own line, which can begin with the mark (#958).
        asked(&["[From the record]\nold block", "[From the record]\nsaid my printer"]),
        asked(&["and he eats at six"]),
        {"kind": "turn.closed", "run": "now", "turn": "t-2", "sequence": "9", "pairs": []},
    ]);
    let read_back = cleared(
        "user: my dog is Rex\nassistant: Noted.\nRex it is.\nuser: [From the record]\nsaid my printer\nuser: and he eats at six",
    );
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
const EVERY_FORM: &str = "Write one of these:
/find conversations
/find conversations before 9
/find conversations locker code
/find conversation 3
/find conversation 3.15
/find notes
/find notes before 30
/find notes locker code
/find note 7
/find working
/find working inventory
/add note The locker code is 7194.
/add working inventory, lamp, 2, brass
/change note 7 The locker code is 7195.
/change working inventory, lamp, 3
/remove note 7
/remove working inventory, lamp
What is written is kept at the next save, which is at the unload. A crash before that loses it.";
const FIND_FORMS: &str = "Write one of these:
/find conversations
/find conversations before 9
/find conversations locker code
/find conversation 3
/find conversation 3.15
/find notes
/find notes before 30
/find notes locker code
/find note 7
/find working
/find working inventory
To see every line: /find";
const ADD_FORMS: &str = "Write one of these:
/add note The locker code is 7194.
/add working inventory, lamp, 2, brass
What is written is kept at the next save, which is at the unload. A crash before that loses it.
To see every line: /find";
const CHANGE_FORMS: &str = "Write one of these:
/change note 7 The locker code is 7195.
/change working inventory, lamp, 3
What is written is kept at the next save, which is at the unload. A crash before that loses it.
To see every line: /find";
const REMOVE_FORMS: &str = "Write one of these:
/remove note 7
/remove working inventory, lamp
What is written is kept at the next save, which is at the unload. A crash before that loses it.
To see every line: /find";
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
            if query[0] == "search_notes" {
                let words = text(&query[1]["words"]);
                assert!(!words.contains("\\u"), "{name}: the words are escaped");
                query[1]["words"] = serde_json::from_str(&words).expect("a JSON list");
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

/// The forms a line that is not understood is answered with: its own verb's, or
/// every verb's where the line is `/find` alone.
fn forms_for(line: &str) -> &'static str {
    let typed = line.trim().trim_end_matches(['.', ',', ':', ';', '!', '?']);
    let typed = typed.trim_end().to_ascii_lowercase();
    match typed.as_str() {
        "/find" => EVERY_FORM,
        _ if typed.starts_with("/find") => FIND_FORMS,
        _ if typed.starts_with("/add") => ADD_FORMS,
        _ if typed.starts_with("/change") => CHANGE_FORMS,
        _ if typed.starts_with("/remove") => REMOVE_FORMS,
        other => panic!("no such verb: {other}"),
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
    let lines = |line: &str| find_ends(line, line, json!([]), vec![], forms_for(line));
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
/// ends with the lines of these commands and asks nothing. Perturbations, each in the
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
    .map(|line| find_ends(line, line, json!([]), vec![], forms_for(line)));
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

// The lines that add, change, remove and find notes and working things (the Chat loop
// alone): prepared queries, prepared writes and the loop's own text.

/// A line's pass: its queries and changes answered as scripted, the asks in order and
/// then the loop's own text. It is a later turn of a full context, as `find_ends` is,
/// so a decode, a flush or a recall would be seen among the asks.
fn line_ends(
    name: &str,
    line: &str,
    answers: Value,
    changes: Value,
    asks: Vec<Value>,
    sentence: &str,
) -> Case {
    let mut case = find_ends(name, line, answers, asks, sentence);
    case.1["change"] = changes;
    case
}

/// A line that asks nothing and ends with `sentence`.
fn unasked(line: &str, sentence: &str) -> Case {
    line_ends(line, line, json!([]), json!([]), vec![], sentence)
}

/// A line that is not understood asks nothing and gets the forms of its verb.
fn not_understood(line: &str) -> Case {
    unasked(line, forms_for(line))
}

fn landed() -> Value {
    json!({"landed": true})
}

fn refused(reason: &str) -> Value {
    json!({ "refused": reason })
}

fn query(name: &str, params: Value) -> Value {
    json!({ "query": [name, params] })
}

fn change(name: &str, values: Value) -> Value {
    json!({ "change": [name, values] })
}

fn notes_asked(before: u64, most: u64) -> Value {
    query(
        "notes",
        json!({"before": before, "most": most, "caller": "operator"}),
    )
}

fn note_asked(number: u64) -> Value {
    query("note", json!({"number": number, "caller": "operator"}))
}

fn words_asked(words: &[&str]) -> Value {
    query(
        "search_notes",
        json!({"words": words, "most": 6, "caller": "operator"}),
    )
}

fn thing_asked(place: &str, name: &str) -> Value {
    query(
        "working_thing",
        json!({"place": place, "name": name, "caller": "operator"}),
    )
}

fn places_asked() -> Value {
    query("working_places", json!({"most": 51, "caller": "operator"}))
}

fn place_asked(place: &str) -> Value {
    query("working_in", json!({"place": place, "most": 51}))
}

const AT: &str = "2026-12-28T09:00:00Z";

fn served(columns: &[&str], rows: Value, more: bool) -> Value {
    json!({"columns": columns, "rows": rows, "more": more})
}

/// The `notes` query's answer.
fn note_list(rows: Value) -> Value {
    served(
        &["id", "at", "origin", "note", "length", "below", "total"],
        rows,
        false,
    )
}

/// The newest note's row, as the number of an added note is read.
fn newest(number: u64) -> Value {
    note_list(json!([[number, AT, "operator", "x", 1, number, number]]))
}

/// The `note` query's answer: one note.
fn one_note(number: u64, said: &str) -> Value {
    served(
        &["id", "at", "origin", "note"],
        json!([[number, AT, "operator", said]]),
        false,
    )
}

fn no_note() -> Value {
    served(&["id", "at", "origin", "note"], json!([]), false)
}

fn note_hits(rows: Value) -> Value {
    served(&["id", "at", "origin", "hits", "note"], rows, false)
}

/// The `working_thing` query's answer: the one thing.
fn thing(place: &str, name: &str, value: Value, amount: Value) -> Value {
    served(
        &["place", "name", "value", "amount", "at", "origin"],
        json!([[place, name, value, amount, AT, "operator"]]),
        false,
    )
}

fn no_thing() -> Value {
    served(
        &["place", "name", "value", "amount", "at", "origin"],
        json!([]),
        false,
    )
}

fn places(rows: Value, more: bool) -> Value {
    served(&["place", "things", "origin"], rows, more)
}

fn things(rows: Value, more: bool) -> Value {
    served(&["name", "value", "amount", "at", "origin"], rows, more)
}

/// The values of `add_working` and `change_working`.
fn columns(place: &str, name: &str, value: Value, amount: Value) -> Value {
    json!({"place": place, "name": name, "value": value, "amount": amount})
}

/// An `/add note` line whose write lands and is read back as note 7.
fn added(line: &str, said: &str) -> Case {
    line_ends(
        line,
        line,
        json!([newest(7), one_note(7, said)]),
        json!([landed()]),
        vec![
            change("add_note", json!({ "note": said })),
            notes_asked(1_000_000_000, 1),
            note_asked(7),
        ],
        &format!("Note 7 is added: {said}"),
    )
}

/// **`/add note TEXT`** writes the text as typed, its line breaks and its last full
/// stop kept, then reads the newest note's number and that note. Perturbations, each
/// in the loop: the last full stop stripped; the lines joined; the noun not put in
/// small letters; a mark after the verb or the noun kept; the number taken as 1; the
/// note not read after its number.
#[test]
fn add_note_writes_the_text_as_typed_and_reads_its_number() {
    find_held_to(vec![
        added(
            "/add note The locker code is 7194.",
            "The locker code is 7194.",
        ),
        added(
            " \n\t/ADD Note   Keep IT, please?!  \n",
            "Keep IT, please?!",
        ),
        added("/add: NOTE: the gate is green", "the gate is green"),
        added("/add,note two marks..", "two marks.."),
        added(
            "/add note first line\nsecond line\n\nfourth.",
            "first line\nsecond line\n\nfourth.",
        ),
        added("/add note\nstarts below", "starts below"),
        added("/add note , a comma leads", ", a comma leads"),
        added(
            "/add note yesterday since 2026-12-20",
            "yesterday since 2026-12-20",
        ),
    ]);
}

/// **An added note that cannot be read back** is still added, and says so, whether
/// the number or the note gave no row or did not run; the note is not read where its
/// number was not. Perturbations, each in the loop: the read's own sentence given; a
/// row taken for granted; the write asked again.
#[test]
fn add_note_says_that_it_was_added_but_not_read_back() {
    let said = "The note is added. It could not be read back. To see: /find notes";
    let line = "/add note a fig tree";
    let write = change("add_note", json!({"note": "a fig tree"}));
    let mut cases = Vec::new();
    for (name, first) in [
        ("no number", note_list(json!([]))),
        ("the number unanswered", json!(null)),
        ("the number refused", refused("bound")),
    ] {
        cases.push(line_ends(
            name,
            line,
            json!([first]),
            json!([landed()]),
            vec![write.clone(), notes_asked(1_000_000_000, 1)],
            said,
        ));
    }
    for (name, second) in [
        ("no note", no_note()),
        ("the note unanswered", json!(null)),
        ("the note refused", refused("interrupted")),
    ] {
        cases.push(line_ends(
            name,
            line,
            json!([newest(7), second]),
            json!([landed()]),
            vec![write.clone(), notes_asked(1_000_000_000, 1), note_asked(7)],
            said,
        ));
    }
    find_held_to(cases);
}

/// **`/change note N TEXT`** reads the note, writes the new text and reads it again,
/// and shows both. Perturbations, each in the loop: the write without the read
/// before; `Before` and `Now` swapped; the last full stop stripped; the mark after
/// the number kept in the text; the lines joined; `id` sent as text.
#[test]
fn change_note_shows_what_it_said_and_what_it_says() {
    let changed = |line: &str, n: u64, new: &str| {
        line_ends(
            line,
            line,
            json!([one_note(n, "old words."), one_note(n, new)]),
            json!([landed()]),
            vec![
                note_asked(n),
                change("change_note", json!({"id": n, "note": new})),
                note_asked(n),
            ],
            &format!("Note {n} is changed.\nBefore: old words.\nNow: {new}"),
        )
    };
    let mut cases = vec![
        changed(
            "/change note 7 The locker code is 7195.",
            7,
            "The locker code is 7195.",
        ),
        changed("/CHANGE Note 7, after a comma", 7, "after a comma"),
        changed("/change note 7. after a stop", 7, "after a stop"),
        changed("/change note 7: after a colon?", 7, "after a colon?"),
        changed("/change note 7; after a semicolon", 7, "after a semicolon"),
        changed("/change note 7\nfirst\nsecond.", 7, "first\nsecond."),
        changed(
            "/change note 999999999 the last number",
            999_999_999,
            "the last number",
        ),
        changed("/change note 7 8 pears", 7, "8 pears"),
    ];
    for (name, second) in [
        ("changed, no note after", no_note()),
        ("changed, no answer after", json!(null)),
        ("changed, refused after", refused("bound")),
    ] {
        cases.push(line_ends(
            name,
            "/change note 7 new words",
            json!([one_note(7, "old words."), second]),
            json!([landed()]),
            vec![
                note_asked(7),
                change("change_note", json!({"id": 7, "note": "new words"})),
                note_asked(7),
            ],
            "Note 7 is changed. It could not be read back. To see: /find note 7",
        ));
    }
    cases.push(line_ends(
        "no such note",
        "/change note 7 new words",
        json!([no_note()]),
        json!([]),
        vec![note_asked(7)],
        "There is no note 7. Nothing was changed. To see them all: /find notes",
    ));
    find_held_to(cases);
}

/// **`/remove note N`** reads the note, removes it and says what it said.
/// Perturbations, each in the loop: the write without the read before; a note that
/// is not there removed all the same; the last full stop left on the number; a read
/// after the removal.
#[test]
fn remove_note_says_what_it_said() {
    let removed = |line: &str, n: u64| {
        line_ends(
            line,
            line,
            json!([one_note(n, "two\nlines.")]),
            json!([landed()]),
            vec![note_asked(n), change("remove_note", json!({ "id": n }))],
            &format!("Note {n} is removed. It said: two\nlines."),
        )
    };
    find_held_to(vec![
        removed("/remove note 7", 7),
        removed("/Remove NOTE 7.", 7),
        removed("/remove, note: 7 ?!\n", 7),
        removed("/remove note 999999999", 999_999_999),
        line_ends(
            "no such note",
            "/remove note 8",
            json!([no_note()]),
            json!([]),
            vec![note_asked(8)],
            "There is no note 8. Nothing was changed. To see them all: /find notes",
        ),
    ]);
}

/// **`/find note N`** shows the number, the day and the whole text. Perturbations,
/// each in the loop: the whole `at` for the day; one space after the number; the
/// text cut at 4000; its white space made single.
#[test]
fn find_note_shows_one_note_whole() {
    let found = |line: &str, said: &str| {
        line_ends(
            line,
            line,
            json!([one_note(7, said)]),
            json!([]),
            vec![note_asked(7)],
            &format!("Note 7  2026-12-28\n{said}"),
        )
    };
    let long = format!("{}\n  end.", "n".repeat(4100));
    let mut whole = found("/find note 7", &long);
    whole.0 = "a note past 4000 is whole".to_string();
    find_held_to(vec![
        found("/find note 7", "two  words\n\nand a line."),
        found("/FIND Note 7.", "short"),
        found("/find. note 7?", "short"),
        whole,
        line_ends(
            "no such note",
            "/find note 8",
            json!([no_note()]),
            json!([]),
            vec![note_asked(8)],
            "There is no note 8. To see them all: /find notes",
        ),
    ]);
}

/// **`/find notes`**, and `before N`, lists the notes, the newest first: the count,
/// a line each, the note to read and, where more are below, the older ones.
/// Perturbations, each in the loop: `most` 14; `%4d` to `%3d`; the white space kept;
/// ` [cut]` left off, or put on a note of exactly 200; `total` for `below`; the
/// header's two numbers swapped; `For older ones` naming the first.
#[test]
fn find_notes_lists_the_newest_first() {
    let listed = |name: &str, line: &str, before: u64, answer: Value, sentence: &str| {
        line_ends(
            name,
            line,
            json!([answer]),
            json!([]),
            vec![notes_asked(before, 15)],
            sentence,
        )
    };
    let every = 1_000_000_000;
    let row = |n: u64, said: &str, length: usize, below: u64, total: u64| {
        json!([n, AT, "operator", said, length, below, total])
    };
    // 15 of 40, numbers 40 down to 26.
    let forty: Vec<Value> = (26..=40).rev().map(|n| row(n, "pear", 4, 40, 40)).collect();
    let mut many = "Showing 15 of 40 notes, the newest first.".to_string();
    for n in (26..=40).rev() {
        many.push_str(&format!("\n  {n}  2026-12-28  pear"));
    }
    many.push_str("\nTo read one whole: /find note 40\nFor older ones: /find notes before 26");
    let exact = "e".repeat(200);
    let cut = "c".repeat(200);
    let wide = format!("a{}b", "\u{e9}".repeat(198));
    let five = note_list(json!([
        row(12345, "Two\nlines  and\t\ttabs.", 21, 5, 5),
        row(100, &exact, 200, 5, 5),
        row(7, &cut, 201, 5, 5),
        row(3, &wide, 4000, 5, 5),
        row(1, "one", 3, 5, 5),
    ]));
    let five_shown = format!(
        "5 notes, the newest first.\n12345  2026-12-28  Two lines and tabs.\n 100  2026-12-28  {exact}\n   7  2026-12-28  {cut} [cut]\n   3  2026-12-28  {wide} [cut]\n   1  2026-12-28  one\nTo read one whole: /find note 12345"
    );
    let older = note_list(json!([
        row(29, "plum", 4, 20, 40),
        row(28, "fig", 3, 20, 40)
    ]));
    let rest = note_list(json!([row(2, "plum", 4, 2, 40), row(1, "fig", 3, 2, 40)]));
    find_held_to(vec![
        listed(
            "15 of 40",
            "/find notes",
            every,
            note_list(json!(forty)),
            &many,
        ),
        listed("all of five", "/Find NOTES.", every, five, &five_shown),
        listed(
            "one note",
            "/find notes",
            every,
            note_list(json!([row(1, "one", 3, 1, 1)])),
            "1 note.\n   1  2026-12-28  one\nTo read one whole: /find note 1",
        ),
        listed(
            "before, with more below",
            "/find notes BEFORE   30.",
            30,
            older,
            "Showing 2 of 40 notes, the newest first.\n  29  2026-12-28  plum\n  28  2026-12-28  fig\nTo read one whole: /find note 29\nFor older ones: /find notes before 28",
        ),
        listed(
            "before, down to the first",
            "/find notes before 3",
            3,
            rest,
            "Showing 2 of 40 notes, the newest first.\n   2  2026-12-28  plum\n   1  2026-12-28  fig\nTo read one whole: /find note 2",
        ),
        listed(
            "no note at all",
            "/find notes",
            every,
            note_list(json!([])),
            "There are no notes yet. To add one: /add note The locker code is 7194.",
        ),
        listed(
            "none before",
            "/find notes before 1",
            1,
            note_list(json!([])),
            "There is no note before 1.",
        ),
        listed(
            "none before the largest",
            "/find notes before 999999999",
            999_999_999,
            note_list(json!([])),
            "There is no note before 999999999.",
        ),
    ]);
}

/// **`/find notes WORDS`** searches by the words `/find conversations` would choose,
/// with no when, and shows each note found in the query's order. Perturbations, each
/// in the loop: `most` 5; the when read out of the words; the words in the order
/// typed or escaped; ` [cut]` left off a text of 2000, or put on one of 1999;
/// `before N` with more after it listing.
#[test]
fn find_notes_searches_by_its_words() {
    let search = |line: &str, words: &[&str]| {
        let named = words.join(", ");
        line_ends(
            line,
            line,
            json!([note_hits(json!([]))]),
            json!([]),
            vec![words_asked(words)],
            &format!("No note holds: {named}."),
        )
    };
    let full = format!("{}\u{e9}", "f".repeat(1999));
    let short = "s".repeat(1999);
    let found = note_hits(json!([
        [7, AT, "operator", 2, "The locker code\n\nis  7194."],
        [12, "2026-12-20T09:00:00Z", "operator", 1, full],
        [3, AT, "operator", 1, short],
    ]));
    let sentence = format!(
        "Notes that hold: locker, code.\n\nNote 7  2026-12-28\nThe locker code\n\nis  7194.\n\nNote 12  2026-12-20\n{full} [cut]\n\nNote 3  2026-12-28\n{short}"
    );
    find_held_to(vec![
        line_ends(
            "found",
            "/FIND Notes Code locker?",
            json!([found]),
            json!([]),
            vec![words_asked(&["locker", "code"])],
            &sentence,
        ),
        search("/find notes locker code.", &["locker", "code"]),
        search("/find notes yesterday", &["yesterday"]),
        search("/find notes pear last week", &["pear", "last", "week"]),
        search(
            "/find notes locker since 2026-12-20",
            &["locker", "since", "2026", "12", "20"],
        ),
        search("/find notes before 9 pears", &["pears"]),
        search("/find notes before 1234567890", &["1234567890"]),
        search("/find notes Caf\u{e9}", &["caf\u{e9}"]),
        search("/find notes 3.15", &["15"]),
        not_understood("/find notes what is it"),
        not_understood("/find notes before"),
        not_understood("/find notes a"),
    ]);
}

/// **A search of notes answered `interrupted` with more than two words** is asked
/// once more with the first two, and with two or fewer it is not. Perturbations,
/// each in the loop: no second ask; the three words asked again, or named in the
/// answer; a third ask; two words asked again.
#[test]
fn find_notes_asks_an_interrupted_search_once_more() {
    let line = "/find notes pear locker code";
    let asks = vec![
        words_asked(&["locker", "pear", "code"]),
        words_asked(&["locker", "pear"]),
    ];
    let interrupted = refused("interrupted");
    let not_run = "The look into the notes did not run (interrupted). This does not say that the record holds nothing.";
    let case = |name: &str, second: Value, sentence: &str| {
        line_ends(
            name,
            line,
            json!([interrupted, second]),
            json!([]),
            asks.clone(),
            sentence,
        )
    };
    find_held_to(vec![
        case(
            "found with two",
            note_hits(json!([[7, AT, "operator", 1, "a locker"]])),
            "Notes that hold: locker, pear.\n\nNote 7  2026-12-28\na locker",
        ),
        case(
            "nothing with two",
            note_hits(json!([])),
            "No note holds: locker, pear.",
        ),
        case("interrupted twice", interrupted.clone(), not_run),
        line_ends(
            "two words",
            "/find notes pear locker",
            json!([interrupted]),
            json!([]),
            vec![words_asked(&["locker", "pear"])],
            not_run,
        ),
    ]);
}

/// An `/add working` line whose write lands and is read back.
fn kept(line: &str, place: &str, name: &str, value: Value, amount: Value, sentence: &str) -> Case {
    line_ends(
        line,
        line,
        json!([thing(place, name, value.clone(), amount.clone())]),
        json!([landed()]),
        vec![
            change("add_working", columns(place, name, value, amount)),
            thing_asked(place, name),
        ],
        sentence,
    )
}

/// **The parts of a working line** are split at commas: the place and the name as
/// typed, then an amount where the third part is a whole number, and the rest is the
/// value, its commas and its last full stop its own. Perturbations, each in the
/// loop: the value split at every comma; an amount of 0 sent as null; `\d` for
/// `[0-9]`; 16 digits taken as an amount; `2.` before a comma taken as an amount;
/// the full stop of a value stripped; an empty value sent as text; the place put in
/// small letters.
#[test]
fn add_working_reads_its_parts_at_the_commas() {
    let lamp = |line: &str, value: Value, amount: Value, about: &str| {
        let sentence = format!("inventory now holds lamp{about}");
        kept(line, "inventory", "lamp", value, amount, &sentence)
    };
    let none = json!(null);
    find_held_to(vec![
        lamp(
            "/add working inventory, lamp, 2, brass",
            json!("brass"),
            json!(2),
            ": 2, brass.",
        ),
        lamp(
            "/ADD Working: inventory,lamp,2,brass",
            json!("brass"),
            json!(2),
            ": 2, brass.",
        ),
        lamp(
            "/add working inventory, lamp",
            none.clone(),
            none.clone(),
            ".",
        ),
        lamp(
            "/add working inventory, lamp,",
            none.clone(),
            none.clone(),
            ".",
        ),
        lamp(
            "/add working inventory, lamp, 2",
            none.clone(),
            json!(2),
            ": 2.",
        ),
        lamp(
            "/add working inventory, lamp, 2,  ",
            none.clone(),
            json!(2),
            ": 2.",
        ),
        lamp(
            "/add working inventory, lamp, 2.",
            none.clone(),
            json!(2),
            ": 2.",
        ),
        lamp(
            "/add working inventory, lamp, 2!",
            none.clone(),
            json!(2),
            ": 2.",
        ),
        lamp(
            "/add working inventory, lamp, 2?",
            none.clone(),
            json!(2),
            ": 2.",
        ),
        lamp(
            "/add working inventory, lamp, 0",
            none.clone(),
            json!(0),
            ": 0.",
        ),
        lamp(
            "/add working inventory, lamp, -3.",
            none.clone(),
            json!(-3),
            ": -3.",
        ),
        lamp(
            "/add working inventory, lamp, 999999999999999",
            none.clone(),
            json!(999_999_999_999_999u64),
            ": 999999999999999.",
        ),
        lamp(
            "/add working inventory, lamp, -999999999999999",
            none.clone(),
            json!(-999_999_999_999_999i64),
            ": -999999999999999.",
        ),
        lamp(
            "/add working inventory, lamp, 1234567890123456",
            json!("1234567890123456"),
            none.clone(),
            ": 1234567890123456.",
        ),
        lamp(
            "/add working inventory, lamp, 1234567890123456, tin",
            json!("1234567890123456, tin"),
            none.clone(),
            ": 1234567890123456, tin.",
        ),
        lamp(
            "/add working inventory, lamp, brass",
            json!("brass"),
            none.clone(),
            ": brass.",
        ),
        lamp(
            "/add working inventory, lamp, brass.",
            json!("brass."),
            none.clone(),
            ": brass.",
        ),
        lamp(
            "/add working inventory, lamp, 2, brass, old.",
            json!("brass, old."),
            json!(2),
            ": 2, brass, old.",
        ),
        lamp(
            "/add working inventory, lamp, brass, 2",
            json!("brass, 2"),
            none.clone(),
            ": brass, 2.",
        ),
        lamp(
            "/add working inventory, lamp, 2., brass",
            json!("2., brass"),
            none.clone(),
            ": 2., brass.",
        ),
        lamp(
            "/add working inventory, lamp, 2..",
            json!("2.."),
            none.clone(),
            ": 2..",
        ),
        lamp(
            "/add working inventory, lamp, 2 brass",
            json!("2 brass"),
            none.clone(),
            ": 2 brass.",
        ),
        lamp(
            "/add working inventory, lamp, \u{663}",
            json!("\u{663}"),
            none.clone(),
            ": \u{663}.",
        ),
        lamp(
            "/add working inventory, lamp, +3",
            json!("+3"),
            none.clone(),
            ": +3.",
        ),
        lamp(
            "/add working inventory, lamp, , brass",
            json!(", brass"),
            none.clone(),
            ": , brass.",
        ),
        kept(
            "/add working  Top Shelf , Old  Lamp , 2 ,  Brass and Tin ",
            "Top Shelf",
            "Old  Lamp",
            json!("Brass and Tin"),
            json!(2),
            "Top Shelf now holds Old  Lamp: 2, Brass and Tin.",
        ),
    ]);
}

/// **A place and a name lose the marks and the white space at their end**, in an add
/// and a change as in a removal, and one that is then empty is missing. A value
/// keeps its last mark. Perturbations, each in the loop: the marks kept on the name,
/// or on the place; the value's mark taken too; an empty name written.
#[test]
fn a_place_and_a_name_lose_the_marks_at_their_end() {
    let none = json!(null);
    let added = |line: &str, value: Value, amount: Value, sentence: &str| {
        kept(line, "inventory", "lamp", value, amount, sentence)
    };
    let mut cases = vec![
        added(
            "/add working inventory, lamp.",
            none.clone(),
            none.clone(),
            "inventory now holds lamp.",
        ),
        added(
            "/add working inventory ?!, lamp .:; !?",
            none.clone(),
            none.clone(),
            "inventory now holds lamp.",
        ),
        added(
            "/add working inventory., lamp:, 2, tin!",
            json!("tin!"),
            json!(2),
            "inventory now holds lamp: 2, tin!.",
        ),
        added(
            "/add working inventory, lamp!, tin!",
            json!("tin!"),
            none.clone(),
            "inventory now holds lamp: tin!.",
        ),
        line_ends(
            "a change",
            "/change working inventory;, lamp?, 3",
            json!([
                thing("inventory", "lamp", json!(null), json!(2)),
                thing("inventory", "lamp", json!(null), json!(3)),
            ]),
            json!([landed()]),
            vec![
                thing_asked("inventory", "lamp"),
                change(
                    "change_working",
                    columns("inventory", "lamp", none.clone(), json!(3)),
                ),
                thing_asked("inventory", "lamp"),
            ],
            "lamp in inventory is changed.\nBefore: 2\nNow: 3",
        ),
        line_ends(
            "a removal",
            "/remove working inventory!, lamp.",
            json!([thing("inventory", "lamp", json!(null), json!(null))]),
            json!([landed()]),
            vec![
                thing_asked("inventory", "lamp"),
                change(
                    "remove_working",
                    json!({"place": "inventory", "name": "lamp"}),
                ),
            ],
            "lamp is taken out of inventory.",
        ),
    ];
    cases.extend(
        [
            "/add working inventory, .",
            "/add working inventory, ?!, 2",
            "/add working ., lamp",
            "/change working inventory, ., 2",
            "/change working :, lamp, 2",
            "/change working inventory, lamp.",
            "/remove working ;, lamp",
        ]
        .map(not_understood),
    );
    find_held_to(cases);
}

/// **An add of a thing that is there** reads it and says what stands, and an added
/// thing that cannot be read back says so. Perturbations, each in the loop: the
/// refusal given as any other; the values of the line shown for the row's; a row
/// taken for granted.
#[test]
fn add_working_says_what_stands_already() {
    let line = "/add working inventory, lamp, 5, tin";
    let asks = vec![
        change(
            "add_working",
            columns("inventory", "lamp", json!("tin"), json!(5)),
        ),
        thing_asked("inventory", "lamp"),
    ];
    let case = |name: &str, answer: Value, came_to: Value, sentence: &str| {
        line_ends(
            name,
            line,
            json!([answer]),
            json!([came_to]),
            asks.clone(),
            sentence,
        )
    };
    let there = |about: &str| {
        format!(
            "inventory holds lamp already{about} Nothing was changed. To change it: /change working inventory, lamp, ..."
        )
    };
    let stands = refused("row-stands");
    let back =
        "lamp is added to inventory. It could not be read back. To see: /find working inventory";
    find_held_to(vec![
        case(
            "there already",
            thing("inventory", "lamp", json!("brass"), json!(2)),
            stands.clone(),
            &there(": 2, brass."),
        ),
        case(
            "there, its value ending in a full stop",
            thing("inventory", "lamp", json!("brass."), json!(null)),
            stands.clone(),
            &there(": brass."),
        ),
        case(
            "there, with nothing about it",
            thing("inventory", "lamp", json!(null), json!(null)),
            stands.clone(),
            &there("."),
        ),
        case(
            "there, no row read",
            no_thing(),
            stands.clone(),
            &there("."),
        ),
        case("there, no answer", json!(null), stands.clone(), &there(".")),
        case(
            "there, the read refused",
            refused("bound"),
            stands,
            &there("."),
        ),
        case("added, no row", no_thing(), landed(), back),
        case("added, no answer", json!(null), landed(), back),
        case("added, refused", refused("bound"), landed(), back),
    ]);
}

/// **`/change working`** reads the thing, writes all four columns, the one the line
/// leaves out taken from the row, and reads it again. Perturbations, each in the
/// loop: the column left out sent as null; an amount of 0 taken for none; the write
/// without the read before; `Before` and `Now` swapped; `(nothing more)` left out.
#[test]
fn change_working_keeps_what_the_line_leaves_out() {
    let changed =
        |name: &str, line: &str, old: (Value, Value), new: (Value, Value), sentence: &str| {
            line_ends(
                name,
                line,
                json!([
                    thing("inventory", "lamp", old.0, old.1),
                    thing("inventory", "lamp", new.0.clone(), new.1.clone()),
                ]),
                json!([landed()]),
                vec![
                    thing_asked("inventory", "lamp"),
                    change("change_working", columns("inventory", "lamp", new.0, new.1)),
                    thing_asked("inventory", "lamp"),
                ],
                &format!("lamp in inventory is changed.\n{sentence}"),
            )
        };
    let brass = (json!("brass"), json!(2));
    let nothing = (json!(null), json!(null));
    let mut cases = vec![
        changed(
            "an amount alone",
            "/change working inventory, lamp, 3",
            brass.clone(),
            (json!("brass"), json!(3)),
            "Before: 2, brass\nNow: 3, brass",
        ),
        changed(
            "an amount alone with a full stop",
            "/CHANGE Working inventory, lamp, 0.",
            brass.clone(),
            (json!("brass"), json!(0)),
            "Before: 2, brass\nNow: 0, brass",
        ),
        changed(
            "a value alone",
            "/change working inventory, lamp, tin, bent.",
            brass.clone(),
            (json!("tin, bent."), json!(2)),
            "Before: 2, brass\nNow: 2, tin, bent.",
        ),
        changed(
            "both",
            "/change working inventory, lamp, -4, tin",
            brass.clone(),
            (json!("tin"), json!(-4)),
            "Before: 2, brass\nNow: -4, tin",
        ),
        changed(
            "from nothing",
            "/change working inventory, lamp, 1",
            nothing,
            (json!(null), json!(1)),
            "Before: (nothing more)\nNow: 1",
        ),
        changed(
            "a value where the amount was 0",
            "/change working inventory, lamp, oil",
            (json!(null), json!(0)),
            (json!("oil"), json!(0)),
            "Before: 0\nNow: 0, oil",
        ),
    ];
    let read = thing("inventory", "lamp", json!("brass"), json!(2));
    let write = change(
        "change_working",
        columns("inventory", "lamp", json!("brass"), json!(3)),
    );
    for (name, second) in [
        ("changed, no row after", no_thing()),
        ("changed, no answer after", json!(null)),
        ("changed, refused after", refused("bound")),
    ] {
        cases.push(line_ends(
            name,
            "/change working inventory, lamp, 3",
            json!([read, second]),
            json!([landed()]),
            vec![
                thing_asked("inventory", "lamp"),
                write.clone(),
                thing_asked("inventory", "lamp"),
            ],
            "lamp in inventory is changed. It could not be read back. To see: /find working inventory",
        ));
    }
    cases.push(line_ends(
        "no such thing",
        "/change working inventory, lamp, 3",
        json!([no_thing()]),
        json!([]),
        vec![thing_asked("inventory", "lamp")],
        "There is no lamp in inventory. Nothing was changed. To see the place: /find working inventory",
    ));
    find_held_to(cases);
}

/// **`/remove working PLACE, NAME`** reads the thing, removes it and says what it
/// was. Perturbations, each in the loop: the last full stop left on the name; the
/// write without the read before; a second full stop after a value's own.
#[test]
fn remove_working_says_what_it_was() {
    let removed = |line: &str, value: Value, amount: Value, sentence: &str| {
        line_ends(
            line,
            line,
            json!([thing("inventory", "lamp", value, amount)]),
            json!([landed()]),
            vec![
                thing_asked("inventory", "lamp"),
                change(
                    "remove_working",
                    json!({"place": "inventory", "name": "lamp"}),
                ),
            ],
            &format!("lamp is taken out of inventory{sentence}"),
        )
    };
    find_held_to(vec![
        removed(
            "/remove working inventory, lamp",
            json!("brass"),
            json!(2),
            ". It was: 2, brass.",
        ),
        removed(
            "/Remove WORKING inventory,lamp.",
            json!("brass."),
            json!(null),
            ". It was: brass.",
        ),
        removed(
            "/remove working inventory , lamp ?!\n",
            json!(null),
            json!(null),
            ".",
        ),
        removed(
            "/remove working inventory, lamp,",
            json!(null),
            json!(0),
            ". It was: 0.",
        ),
        line_ends(
            "no such thing",
            "/remove working inventory, lamp",
            json!([no_thing()]),
            json!([]),
            vec![thing_asked("inventory", "lamp")],
            "There is no lamp in inventory. Nothing was changed. To see the place: /find working inventory",
        ),
    ]);
}

/// **`/find working`** lists the places, and with a place what stands in it.
/// Perturbations, each in the loop: `1 things`; the line for `more` left out, or
/// always there; the place split at its commas; a value's white space kept; `most`
/// 64.
#[test]
fn find_working_shows_the_places_and_one_place() {
    let case = |line: &str, answer: Value, asked: Value, sentence: &str| {
        line_ends(
            line,
            line,
            json!([answer]),
            json!([]),
            vec![asked],
            sentence,
        )
    };
    let two = json!([["inventory", 3, "operator"], ["shed", 1, "operator"]]);
    let listed = "Places in the working data:\ninventory: 3 things\nshed: 1 thing";
    let rows = json!([
        ["lamp", "brass", 2, AT, "operator"],
        ["map", "of  the\nhills", null, AT, "operator"],
        ["oar", null, 0, AT, "operator"],
        ["rope", null, null, AT, "operator"],
    ]);
    let held = "inventory holds:\nlamp: 2, brass\nmap: of the hills\noar: 0\nrope";
    find_held_to(vec![
        case(
            "/find working",
            places(two.clone(), false),
            places_asked(),
            listed,
        ),
        case(
            "/FIND Working.",
            places(two, true),
            places_asked(),
            &format!("{listed}\nThere are more places than these."),
        ),
        case(
            "/find working?",
            places(json!([]), false),
            places_asked(),
            "Nothing is in the working data yet. To add something: /add working inventory, lamp, 2, brass",
        ),
        case(
            "/find working inventory",
            things(rows.clone(), false),
            place_asked("inventory"),
            held,
        ),
        case(
            "/find working inventory.",
            things(rows, true),
            place_asked("inventory"),
            &format!("{held}\nThere are more things than these."),
        ),
        case(
            "/find working Top Shelf, left ?!",
            things(json!([]), false),
            place_asked("Top Shelf, left"),
            "There is nothing in Top Shelf, left. To see the places: /find working",
        ),
    ]);
}

/// **A list of the working data shows 50 lines and says where there are more.** The
/// query's own limit is what cuts its rows, so its `more` stays false and the loop asks
/// for one row over. Perturbations, each in the loop: `most` 50 of the places, or of one
/// place; the 51st line shown; the count of the rows not read; `> 50` made `> 49`.
#[test]
fn a_working_list_past_50_lines_says_that_there_are_more() {
    let mut cases = Vec::new();
    for (rows, more) in [(50, ""), (51, "\nThere are more %s than these.")] {
        let names: Vec<String> = (1..=rows).map(|n| format!("n{n:02}")).collect();
        let shown = |end: &str| {
            let lines: Vec<String> = names[..50].iter().map(|n| format!("{n}{end}")).collect();
            lines.join("\n")
        };
        let all: Vec<Value> = names.iter().map(|n| json!([n, 1, "operator"])).collect();
        let held: Vec<Value> = names
            .iter()
            .map(|n| json!([n, null, null, AT, "operator"]))
            .collect();
        for (line, answer, asked, head, end, what) in [
            (
                "/find working",
                places(json!(all), false),
                places_asked(),
                "Places in the working data:",
                ": 1 thing",
                "places",
            ),
            (
                "/find working shed",
                things(json!(held), false),
                place_asked("shed"),
                "shed holds:",
                "",
                "things",
            ),
        ] {
            cases.push(line_ends(
                &format!("{line}, {rows} rows"),
                line,
                json!([answer]),
                json!([]),
                vec![asked],
                &format!("{head}\n{}{}", shown(end), more.replace("%s", what)),
            ));
        }
    }
    find_held_to(cases);
}

/// **A command line is not read back to the model**: after `/add note`, a plain line whose
/// context is cleared is given what was said, and nothing of the command's turn. The
/// record holds that turn's text as `turn.started`'s request, and its answer as
/// `turn.closed`'s reply, never as a message
/// (`a_turn_the_loop_ends_with_its_own_text_records_no_message`). Perturbation, in the
/// loop: every kind read, and every pair of it.
#[test]
fn a_command_line_is_not_read_back_after_the_context_is_cleared() {
    let block = |said: &str| json!([{"type": "text", "text": said}]).to_string();
    let event = |kind: &str, turn: &str, sequence: &str, key: &str, value: &str| {
        json!({"kind": kind, "run": "now", "turn": turn, "sequence": sequence,
               "pairs": [[key, value]]})
    };
    let request = block("/add note The locker code is 7194.");
    let reply = block("Note 1 is added: The locker code is 7194.");
    let recall = json!([
        event(
            "message.user",
            "t-1",
            "1",
            "content",
            &block("my dog is Rex")
        ),
        event("message.assistant", "t-1", "2", "content", &block("Noted.")),
        event("turn.started", "t-2", "3", "request", &request),
        event("turn.closed", "t-2", "4", "reply_text", &reply),
    ]);
    let case = json!({"name": "a plain line after /add note", "inputs": {
        "text": "what is my dog called?", "seated": true, "first_turn": false,
        "fullness": [900, 1000], "prefix": 100, "flush": [900, 100], "recall": recall}});
    let (ran, _) = run_cases(CHAT, &[case]);
    let (asked, _) = &ran[0];
    let sent = asked
        .as_array()
        .expect("the asks")
        .iter()
        .find_map(|ask| ask.get("decode"))
        .expect("the decode")
        .to_string();
    assert!(sent.contains("user: my dog is Rex"), "{sent}");
    assert!(sent.contains("what is my dog called?"), "{sent}");
    assert!(!sent.contains("7194") && !sent.contains("/add"), "{sent}");
}

/// **A place and a name are at most 200 characters each**, counted in characters,
/// in every `working` line, and a longer one asks nothing. Perturbations, each in
/// the loop: the bound counted in bytes; `>= 200`; the name not measured; the place
/// of `/find working` not measured.
#[test]
fn a_place_or_a_name_past_200_characters_is_refused() {
    let long = "A place and a name are at most 200 characters each.";
    let fits = "\u{e9}".repeat(200);
    let over = "\u{e9}".repeat(201);
    let mut cases = Vec::new();
    for (place, name) in [(over.as_str(), "lamp"), ("inventory", over.as_str())] {
        for line in [
            format!("/add working {place}, {name}, 2"),
            format!("/change working {place}, {name}, 2"),
            format!("/remove working {place}, {name}"),
        ] {
            cases.push(unasked(&line, long));
        }
    }
    cases.push(unasked(&format!("/find working {over}"), long));
    cases.push(kept(
        &format!("/add working {fits}, {fits}"),
        &fits,
        &fits,
        json!(null),
        json!(null),
        &format!("{fits} now holds {fits}."),
    ));
    cases.push(line_ends(
        "change at 200",
        &format!("/change working {fits}, {fits}, 2"),
        json!([no_thing()]),
        json!([]),
        vec![thing_asked(&fits, &fits)],
        &format!(
            "There is no {fits} in {fits}. Nothing was changed. To see the place: /find working {fits}"
        ),
    ));
    cases.push(line_ends(
        "remove at 200",
        &format!("/remove working {fits}, {fits}"),
        json!([no_thing()]),
        json!([]),
        vec![thing_asked(&fits, &fits)],
        &format!(
            "There is no {fits} in {fits}. Nothing was changed. To see the place: /find working {fits}"
        ),
    ));
    cases.push(line_ends(
        "find at 200",
        &format!("/find working {fits}"),
        json!([things(json!([]), false)]),
        json!([]),
        vec![place_asked(&fits)],
        &format!("There is nothing in {fits}. To see the places: /find working"),
    ));
    find_held_to(cases);
}

/// **A long text is cut where it is shown, at a character**: a note at 4000 in what
/// a write says, a value at 200 after its white space is made single. Perturbations,
/// each in the loop: the cut in bytes; `>= 4000`; `Before` or `Now` shown whole; the
/// value cut before its white space is made single.
#[test]
fn what_a_write_shows_is_cut_at_a_character() {
    let exact = format!("{}\u{e9}", "x".repeat(3999));
    let over = format!("{exact}\u{1f600}tail");
    let cut = format!("{exact} [cut]");
    let typed = |said: &str| format!("/add note {said}");
    let add = |name: &str, said: &str, shown: &str| {
        line_ends(
            name,
            &typed(said),
            json!([newest(7), one_note(7, said)]),
            json!([landed()]),
            vec![
                change("add_note", json!({ "note": said })),
                notes_asked(1_000_000_000, 1),
                note_asked(7),
            ],
            &format!("Note 7 is added: {shown}"),
        )
    };
    let value = format!("{}\u{e9}", "v".repeat(199));
    let long = format!("{value}\u{1f600}");
    let spaced = format!("{}   \n\t {}", "v".repeat(100), "w".repeat(99));
    let single = format!("{} {}", "v".repeat(100), "w".repeat(99));
    let removed = |name: &str, held: &str, sentence: String| {
        line_ends(
            name,
            "/remove working inventory, lamp",
            json!([thing("inventory", "lamp", json!(held), json!(null))]),
            json!([landed()]),
            vec![
                thing_asked("inventory", "lamp"),
                change(
                    "remove_working",
                    json!({"place": "inventory", "name": "lamp"}),
                ),
            ],
            &sentence,
        )
    };
    find_held_to(vec![
        add("a note of 4000 is whole", &exact, &exact),
        add("a note past 4000 is cut", &over, &cut),
        line_ends(
            "both texts of a change",
            &format!("/change note 7 {over}"),
            json!([one_note(7, &over), one_note(7, &over)]),
            json!([landed()]),
            vec![
                note_asked(7),
                change("change_note", json!({"id": 7, "note": over})),
                note_asked(7),
            ],
            &format!("Note 7 is changed.\nBefore: {cut}\nNow: {cut}"),
        ),
        line_ends(
            "the text of a removal",
            "/remove note 7",
            json!([one_note(7, &over)]),
            json!([landed()]),
            vec![note_asked(7), change("remove_note", json!({"id": 7}))],
            &format!("Note 7 is removed. It said: {cut}"),
        ),
        removed(
            "a value of 200",
            &value,
            format!("lamp is taken out of inventory. It was: {value}."),
        ),
        removed(
            "a value past 200",
            &long,
            format!("lamp is taken out of inventory. It was: {value} [cut]."),
        ),
        removed(
            "a value of 200 once its white space is single",
            &spaced,
            format!("lamp is taken out of inventory. It was: {single}."),
        ),
        line_ends(
            "a value in a place's list",
            "/find working inventory",
            json!([things(json!([["lamp", long, 2, AT, "operator"]]), false)]),
            json!([]),
            vec![place_asked("inventory")],
            &format!("inventory holds:\nlamp: 2, {value} [cut]"),
        ),
    ]);
}

/// The six writes: the line, what is read before, the asks up to the write, the
/// scripted reads and where to look.
fn writes() -> Vec<(&'static str, Value, Vec<Value>, &'static str)> {
    let lamp = thing("inventory", "lamp", json!("brass"), json!(2));
    let read_lamp = thing_asked("inventory", "lamp");
    vec![
        (
            "/add note a fig",
            json!([]),
            vec![change("add_note", json!({"note": "a fig"}))],
            "/find notes",
        ),
        (
            "/change note 7 a fig",
            json!([one_note(7, "old")]),
            vec![
                note_asked(7),
                change("change_note", json!({"id": 7, "note": "a fig"})),
            ],
            "/find note 7",
        ),
        (
            "/remove note 7",
            json!([one_note(7, "old")]),
            vec![note_asked(7), change("remove_note", json!({"id": 7}))],
            "/find note 7",
        ),
        (
            "/add working inventory, lamp, 3",
            json!([]),
            vec![change(
                "add_working",
                columns("inventory", "lamp", json!(null), json!(3)),
            )],
            "/find working inventory",
        ),
        (
            "/change working inventory, lamp, 3",
            json!([lamp]),
            vec![
                read_lamp.clone(),
                change(
                    "change_working",
                    columns("inventory", "lamp", json!("brass"), json!(3)),
                ),
            ],
            "/find working inventory",
        ),
        (
            "/remove working inventory, lamp",
            json!([lamp]),
            vec![
                read_lamp,
                change(
                    "remove_working",
                    json!({"place": "inventory", "name": "lamp"}),
                ),
            ],
            "/find working inventory",
        ),
    ]
}

/// **A write whose end is not known says where to look**, and reads nothing after.
/// Perturbations, each in the loop: no answer taken for landed or for refused; the
/// read after made all the same; the write asked again.
#[test]
fn a_write_that_is_not_known_says_where_to_look() {
    let cases = writes()
        .into_iter()
        .map(|(line, reads, asks, see)| {
            let sentence = format!("It is not known whether this was kept. To see: {see}");
            line_ends(line, line, reads, json!([null]), asks, &sentence)
        })
        .collect();
    find_held_to(cases);
}

/// **A refused write says that nothing was changed**, with its reason; `no-row` of a
/// change or a removal is the sentence for no such row. An add of a thing that is
/// there is held by its own test. Perturbations, each in the loop: a refusal taken
/// for landed; one sentence for every reason; a read after a refusal.
#[test]
fn a_refused_write_says_why() {
    let mut cases = Vec::new();
    for (line, reads, asks, _) in writes() {
        let add = line.starts_with("/add");
        for reason in [
            "values",
            "landing-refused",
            "unknown-write",
            "no-row",
            "row-stands",
        ] {
            let sentence = match reason {
                "no-row" if !add && line.contains("note") => {
                    "There is no note 7. Nothing was changed. To see them all: /find notes".into()
                }
                "no-row" if !add => "There is no lamp in inventory. Nothing was changed. To see the place: /find working inventory".into(),
                // It reads the thing: the other test holds it.
                "row-stands" if line.starts_with("/add working") => continue,
                _ => format!("Nothing was changed ({reason})."),
            };
            cases.push(line_ends(
                &format!("{line}: {reason}"),
                line,
                reads.clone(),
                json!([refused(reason)]),
                asks.clone(),
                &sentence,
            ));
        }
    }
    find_held_to(cases);
}

/// **A read that does not run says so**, and before a write it adds that nothing was
/// changed and no write is asked. Perturbations, each in the loop: a refused or
/// unanswered read taken for no row; the write asked after it; `Nothing was changed`
/// left off, or added to a `/find`.
#[test]
fn a_line_whose_read_did_not_run_says_so() {
    let not_run = |what: &str, reason: &str| {
        format!(
            "The look into the {what} did not run ({reason}). This does not say that the record holds nothing."
        )
    };
    let lines: [(&str, &str, Value, bool); 9] = [
        (
            "/find notes",
            "notes",
            notes_asked(1_000_000_000, 15),
            false,
        ),
        ("/find notes before 7", "notes", notes_asked(7, 15), false),
        (
            "/find notes locker",
            "notes",
            words_asked(&["locker"]),
            false,
        ),
        ("/find note 7", "notes", note_asked(7), false),
        ("/find working", "working data", places_asked(), false),
        (
            "/find working inventory",
            "working data",
            place_asked("inventory"),
            false,
        ),
        ("/change note 7 a fig", "notes", note_asked(7), true),
        ("/remove note 7", "notes", note_asked(7), true),
        (
            "/remove working inventory, lamp",
            "working data",
            thing_asked("inventory", "lamp"),
            true,
        ),
    ];
    let change_thing = (
        "/change working inventory, lamp, 3",
        "working data",
        thing_asked("inventory", "lamp"),
        true,
    );
    let mut cases = Vec::new();
    for (line, what, asked, writing) in lines.into_iter().chain([change_thing]) {
        for (answer, reason) in [
            (json!(null), "no answer"),
            (refused("bound"), "bound"),
            (refused("interrupted"), "interrupted"),
        ] {
            let mut sentence = not_run(what, reason);
            if writing {
                sentence.push_str(" Nothing was changed.");
            }
            cases.push(line_ends(
                &format!("{line}: {reason}"),
                line,
                json!([answer]),
                json!([]),
                vec![asked.clone()],
                &sentence,
            ));
        }
    }
    find_held_to(cases);
}

/// **Every working or note line that is not understood** ends with the lines and
/// asks nothing. Perturbations, each in the loop: a noun of another verb taken; a
/// number of ten digits read; a change with no amount and no value written; a third
/// part of `/remove working` dropped; an empty note added.
#[test]
fn a_note_or_working_line_that_is_not_understood_gets_the_lines() {
    let cases = [
        "/add note",
        "/add note   \n\t",
        "/add notes a fig",
        "/add conversation a fig",
        "/add work inventory, lamp",
        "/change note",
        "/change note 7",
        "/change note 7 ",
        "/change note seven a fig",
        "/change note 7,a fig",
        "/change note 7! a fig",
        "/change note 7,, a fig",
        "/change note -7 a fig",
        "/change note 1234567890 a fig",
        "/change notes 7 a fig",
        "/remove note",
        "/remove note seven",
        "/remove note 7 8",
        "/remove note -7",
        "/remove note 1234567890",
        "/remove note \u{663}",
        "/remove notes 7",
        "/find note",
        "/find note seven",
        "/find note 7 please",
        "/find note 3.5",
        "/find note 1234567890",
        "/find notez",
        "/add working",
        "/add working inventory",
        "/add working inventory,",
        "/add working , lamp",
        "/add working inventory, , 2",
        "/change working",
        "/change working inventory",
        "/change working inventory, lamp",
        "/change working inventory, lamp,",
        "/change working inventory, lamp,  ",
        "/change working , lamp, 2",
        "/remove working",
        "/remove working inventory",
        "/remove working inventory, lamp, 2",
        "/remove working inventory, , lamp",
        "/remove working , lamp",
        "/find workings",
    ]
    .map(not_understood);
    find_held_to(cases.to_vec());
}
