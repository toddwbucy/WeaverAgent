//! **The default loop's own test** (the Python loop's brief of 2026-11-29, L1): the
//! product's default loop, `loop-runner/default-wires.py` (which `create-agent.sh` lays
//! as each agent's loop), run by `loop-runner/runner.py`
//! under `/usr/bin/python3 -I -B -S` behind the loop relay, against a seat that answers
//! each case from `tests/fixtures/default-loop-expected.json` and records every ask with
//! its arguments and the delta's roles and texts. Each record and each answer is compared
//! whole with the one compose made when the fixture was recorded, so the default loop is
//! held to the loop the fixture was recorded from, which was compiled into the worker
//! until the Python loop's act removed it (L5): the fixture is now the one record of
//! that loop's behaviour, and changing it changes what the default loop is held to.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, BorrowedFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use weaver_harness::{
    LoopRelay, Recalled, RunShape, Seat, SessionShape, TurnError, TurnOutcome, place_child_ends,
};
use weaver_traits::{ContentBlock, Message, Role};
use weaver_types::{TurnContext, TurnKey};

const DEFAULT_LOOP: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../loop-runner/default-wires.py"
);
const RUNNER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../loop-runner/runner.py");
const EXPECTED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/default-loop-expected.json"
);
const PYTHON: &str = "/usr/bin/python3";
/// The fixture's case count, as recorded. The fixture is no longer re-recorded: its
/// recorder went with the compiled loop it recorded, so a case changes by hand.
const CASES: usize = 31;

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
        Sha256::digest(std::fs::read(wires).expect("the default loop"))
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

/// A seat answering one case's inputs, recording in the fixture's form.
struct Recording {
    inputs: Value,
    asked: RefCell<Vec<Value>>,
}

impl Recording {
    fn new(inputs: &Value) -> Recording {
        Recording {
            inputs: inputs.clone(),
            asked: RefCell::new(Vec::new()),
        }
    }
    fn ask(&self, ask: Value) {
        self.asked.borrow_mut().push(ask);
    }
    fn flag(&self, name: &str) -> bool {
        self.inputs[name].as_bool().expect(name)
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
    fn turn_context(&self) -> TurnContext {
        self.ask(json!("turn_context"));
        if self.flag("independent") {
            TurnContext::Independent
        } else {
            TurnContext::Continuous
        }
    }
    fn fullness(&self) -> Option<(u64, u64)> {
        self.ask(json!("fullness"));
        pair(&self.inputs["fullness"])
    }
    fn flush(&mut self, keep: u64) -> Option<(u64, u64)> {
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
    fn turn(&mut self, _request: &str, delta: Vec<Message>) -> Result<TurnOutcome, TurnError> {
        let messages: Vec<Value> = delta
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
            .collect();
        self.ask(json!({ "turn": messages }));
        Ok(seated_outcome())
    }
}

/// The seat's outcome for every turn, which the relay hands back as the pass's answer.
fn seated_outcome() -> TurnOutcome {
    TurnOutcome {
        turn: TurnKey("t-1".to_string()),
        emission: "the answer".to_string(),
        stopped: false,
        aborted: false,
        truncated: false,
        cut_at_capacity: false,
        unrecovered: Vec::new(),
    }
}

/// An answer as the recorder wrote it. **A turned answer is the seat's whole outcome**:
/// its turn key, `stopped`, `aborted`, `truncated`, `cut_at_capacity` and `unrecovered`
/// are compared with the seat's beside the emission the fixture records, so a relay that
/// rebuilt the outcome instead of returning the seat's own fails here.
fn answered(result: &Result<TurnOutcome, TurnError>, name: &str) -> String {
    match result {
        Ok(outcome) => {
            let seated = seated_outcome();
            assert_eq!(
                (
                    &outcome.turn,
                    outcome.stopped,
                    outcome.aborted,
                    outcome.truncated,
                    outcome.cut_at_capacity,
                    &outcome.unrecovered,
                ),
                (
                    &seated.turn,
                    seated.stopped,
                    seated.aborted,
                    seated.truncated,
                    seated.cut_at_capacity,
                    &seated.unrecovered,
                ),
                "{name}: the turn's outcome is not the seat's own"
            );
            format!("turned: {}", outcome.emission)
        }
        Err(TurnError::ChannelLost) => "ChannelLost".to_string(),
        Err(other) => format!("{other:?}"),
    }
}

/// **The default loop asks what compose asked and sends its delta byte for byte**, on
/// every recorded case, and the runner ends with its counts and no other line.
/// Perturbations, each in the default loop: `RECALL_TURNS` 4 to 3, the pressure ratio's
/// 5 to 4, one word of `CONTINUITY`, the independent branch's test negated, and
/// `QUOTE_BOUND` 600 to 599. Each fails here, as does a relay whose pass answers another
/// turn key or flips one of the outcome's flags.
#[test]
fn the_default_loop_asks_and_sends_what_compose_recorded() {
    let fixture: Value =
        serde_json::from_str(&std::fs::read_to_string(EXPECTED).expect("the fixture"))
            .expect("the fixture's JSON");
    assert_eq!(fixture["recorded_from"], "compose");
    let cases = fixture["cases"].as_array().expect("the cases");
    // Every recorded case, pinned: a fixture holding fewer cases holds the
    // default loop to less, and fails here.
    assert_eq!(cases.len(), CASES, "the fixture holds every recorded case");
    let (mut relay, lines, child) = wired(DEFAULT_LOOP);
    let mut turned = 0;
    for (index, case) in cases.iter().enumerate() {
        // Three names stand twice among the cases: the index names the one.
        let name = format!("case {index}, {}", case["name"].as_str().expect("a name"));
        let mut seat = Recording::new(&case["inputs"]);
        let answer = relay.pass(&mut seat, &text(&case["inputs"]["text"]));
        let asked = Value::Array(seat.asked.borrow().clone());
        assert_eq!(
            asked, case["asked"],
            "{name}: the default loop asked otherwise"
        );
        assert_eq!(answered(&answer, &name), text(&case["answer"]), "{name}");
        if asked
            .as_array()
            .and_then(|a| a.last())
            .is_some_and(|last| last.get("turn").is_some())
        {
            turned += 1;
        }
    }
    assert_eq!(String::from_utf8_lossy(&lines.0.borrow()), "", "no break");
    let (exited_clean, runner_said) = ended(relay, child);
    assert!(exited_clean, "the runner's exit: {runner_said}");
    assert_eq!(
        runner_said,
        format!(
            "{{\"loop\": \"end\", \"passes\": {}, \"turns\": {turned}, \"refused\": {}}}\n",
            cases.len(),
            cases.len() - turned
        ),
        "the runner refused no pass of its own and broke nothing"
    );
}
