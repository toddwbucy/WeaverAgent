//! The runner's execution, against a stand-in runner: a listener this suite
//! binds in a scratch folder, which answers each connection as the test
//! scripts it, and a plain folder holding `cgroup.kill` and `cgroup.events`
//! as the runner's cgroup, as `tools/`'s refusal tests stand one in. The
//! runner's tools spawn nothing in the gate, so every test here is plain.

use super::*;
use std::io::{BufRead, ErrorKind, Read, Write};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use weaver_types::{OrganEnvelope, Payload, Position, ToolName};

/// A scratch folder, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "weaver-gate-runner-test-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir(&path).expect("the scratch folder is made");
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

std::thread_local! {
    /// [`answer_read`]'s hook: told when the answer is read, then held until
    /// acknowledged.
    static ANSWER_READ: std::cell::RefCell<Option<(mpsc::SyncSender<()>, mpsc::Receiver<()>)>> =
        const { std::cell::RefCell::new(None) };
}

/// **Held between the answer's read and the controls' drain** on this
/// thread, so a test can place a control in exactly that window.
pub(super) fn answer_read() {
    if let Some((reached, ack)) = ANSWER_READ.with(|slot| slot.borrow_mut().take()) {
        reached.send(()).expect("the test hears the answer read");
        ack.recv().expect("the test acknowledges");
    }
}

/// Arm [`answer_read`] for this thread's next call: the far ends, to hear
/// the read and to release it.
fn hold_at_answer_read() -> (mpsc::Receiver<()>, mpsc::SyncSender<()>) {
    let (reached, heard) = mpsc::sync_channel(1);
    let (release, ack) = mpsc::sync_channel(1);
    ANSWER_READ.with(|slot| assert!(slot.replace(Some((reached, ack))).is_none()));
    (heard, release)
}

/// The runner's cgroup, stood in: `cgroup.kill` empty and `cgroup.events`
/// reading `populated` as given.
fn stand_in_cgroup(scratch: &Scratch, populated: bool) -> (Tools, PathBuf) {
    let dir = scratch.0.join("cgroup");
    std::fs::create_dir(&dir).expect("the stand-in cgroup is made");
    std::fs::write(dir.join("cgroup.kill"), b"").expect("cgroup.kill stands");
    std::fs::write(
        dir.join("cgroup.events"),
        format!("populated {}\nfrozen 0\n", u8::from(populated)),
    )
    .expect("cgroup.events stands");
    let handle = std::fs::File::open(&dir).expect("the stand-in cgroup opens");
    (Tools::from_owned(handle.into()), dir)
}

/// A grant naming the suite's own uid, so a listener this suite binds is the
/// runner by `SO_PEERCRED`.
fn grant(socket: &Path, tools: &[&str]) -> RunnerGrant {
    RunnerGrant {
        socket: socket.to_path_buf(),
        uid: nix::unistd::getuid().as_raw(),
        interpreter: "/opt/weaver/python/bin/python3".into(),
        tree_sha256: "a".repeat(64),
        capture_bytes: 64 * 1024,
        clock_max_seconds: 240,
        tools: tools
            .iter()
            .map(|name| ToolName((*name).to_string()))
            .collect(),
    }
}

fn exchange() -> ExchangeId {
    super::super::tests::exchange()
}

/// The call's `id` for [`exchange`].
const ID: &str = "0000000000000001";

fn execution(tool: &str, arguments: serde_json::Value, clock_ms: u64) -> ToolExecution {
    ToolExecution {
        name: ToolName(tool.to_string()),
        arguments: arguments.to_string(),
        clock_ms,
    }
}

fn code(text: &str) -> serde_json::Value {
    serde_json::json!({"code": text})
}

/// What the stand-in saw on one connection: the lines it read, in order.
type Seen = mpsc::Receiver<Vec<String>>;

/// **The stand-in runner**: accepts one connection, reads the request line,
/// then, where `await_cancel`, waits up to two seconds for a cancel line, and
/// writes `answer` (nothing where it is `None`, closing at once), then
/// reports the lines it read and closes.
fn stand_in(listener: UnixListener, await_cancel: bool, answer: Option<String>) -> Seen {
    let (tell, seen) = mpsc::channel();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("the gate connects");
        let mut reader = std::io::BufReader::new(stream.try_clone().expect("the stream clones"));
        let mut lines = Vec::new();
        let mut first = String::new();
        if reader.read_line(&mut first).unwrap_or(0) > 0 {
            lines.push(first.trim_end().to_string());
        }
        if await_cancel {
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .expect("a read timeout sets");
            let mut second = String::new();
            if reader.read_line(&mut second).unwrap_or(0) > 0 {
                lines.push(second.trim_end().to_string());
            }
        }
        if let Some(answer) = answer {
            let _ = (&stream).write_all(format!("{answer}\n").as_bytes());
        }
        let _ = tell.send(lines);
    });
    seen
}

struct Bench {
    /// Held so the folder is removed when the bench drops.
    _scratch: Scratch,
    socket: PathBuf,
    cgroup: Tools,
    cgroup_dir: PathBuf,
    lost: AtomicBool,
    grant: RunnerGrant,
}

impl Bench {
    fn new(tools: &[&str], populated: bool) -> Self {
        let scratch = Scratch::new();
        let socket = scratch.0.join("runner.sock");
        let (cgroup, cgroup_dir) = stand_in_cgroup(&scratch, populated);
        let grant = grant(&socket, tools);
        Self {
            _scratch: scratch,
            socket,
            cgroup,
            cgroup_dir,
            lost: AtomicBool::new(false),
            grant,
        }
    }

    fn both() -> Self {
        Self::new(&[RUN_PYTHON_TOOL, WRITE_FILE_TOOL], false)
    }

    fn listen(&self) -> UnixListener {
        UnixListener::bind(&self.socket).expect("the stand-in binds")
    }

    fn dial(&self) -> Dial<'_> {
        Dial {
            grant: &self.grant,
            cgroup: &self.cgroup,
            lost: &self.lost,
            answer_wait: Duration::from_millis(300),
            loss_bound: Duration::from_millis(300),
        }
    }

    /// One call on a fresh channel pair, the harness's end kept for `harness`.
    fn call_with(
        &self,
        execution: &ToolExecution,
        harness: impl FnOnce(&crate::channel::Channel) + Send + 'static,
    ) -> Result<ExecutionAnswer, Unanswered> {
        let (near, far) = super::super::tests::pair();
        let worker = std::thread::spawn(move || {
            harness(&far);
            far
        });
        let answer = self
            .dial()
            .call(execution, Supervision::new(&near, &exchange()), &exchange());
        let _far = worker.join().expect("the harness thread ends");
        answer
    }

    fn call(&self, execution: &ToolExecution) -> ToolOutcome {
        self.call_with(execution, |_| {})
            .expect("the call is answered")
            .outcome
    }

    fn killed(&self) -> bool {
        std::fs::read(self.cgroup_dir.join("cgroup.kill")).expect("cgroup.kill reads") == b"1"
    }
}

/// The detail of an `Errored`, read as the runner's shape.
fn gate_word(outcome: &ToolOutcome) -> (String, String) {
    let ToolOutcome::Errored { detail } = outcome else {
        panic!("errored expected, got {outcome:?}");
    };
    let value: serde_json::Value = serde_json::from_str(detail).expect("the detail is JSON");
    (
        value["id"].as_str().expect("an id").to_string(),
        value["word"].as_str().expect("a word").to_string(),
    )
}

fn assert_refused(outcome: &ToolOutcome, fragment: &str) {
    let ToolOutcome::Refused { reason } = outcome else {
        panic!("refused expected, got {outcome:?}");
    };
    assert!(reason.contains(fragment), "{reason}");
}

/// Nothing connected to the listener: a non-blocking accept finds no one.
fn no_dial(listener: &UnixListener) {
    listener.set_nonblocking(true).expect("non-blocking sets");
    assert!(
        matches!(listener.accept(), Err(error) if error.kind() == ErrorKind::WouldBlock),
        "the gate dialled"
    );
}

// --- The gate's own refusals, nothing sent --------------------------------

/// Perturbation: drop the `grants` check, and the stand-in is dialled.
#[test]
fn a_tool_the_grant_leaves_out_refuses_with_nothing_dialled() {
    let bench = Bench::new(&[RUN_PYTHON_TOOL], false);
    let listener = bench.listen();
    let outcome = bench.call(&execution(
        WRITE_FILE_TOOL,
        serde_json::json!({"path": "a.py", "content": "x"}),
        1000,
    ));
    assert_refused(&outcome, "tool-set leaves it out");
    no_dial(&listener);
}

#[test]
fn arguments_out_of_shape_refuse_with_nothing_dialled() {
    let bench = Bench::both();
    let listener = bench.listen();
    for (tool, arguments, fragment) in [
        (RUN_PYTHON_TOOL, serde_json::json!({}), "no code string"),
        (
            RUN_PYTHON_TOOL,
            serde_json::json!({"code": 1}),
            "no code string",
        ),
        (
            RUN_PYTHON_TOOL,
            serde_json::json!({"code": "1", "timeout_ms": 5}),
            "does not take: timeout_ms",
        ),
        (
            RUN_PYTHON_TOOL,
            serde_json::json!(["code"]),
            "not one JSON object",
        ),
        (
            WRITE_FILE_TOOL,
            serde_json::json!({"path": "a"}),
            "no content string",
        ),
        (
            WRITE_FILE_TOOL,
            serde_json::json!({"path": "a", "content": "x", "base64": "eA=="}),
            "does not take: base64",
        ),
        (
            WRITE_FILE_TOOL,
            serde_json::json!({"path": 3, "content": "x"}),
            "no path string",
        ),
    ] {
        assert_refused(&bench.call(&execution(tool, arguments, 1000)), fragment);
    }
    no_dial(&listener);
}

#[test]
fn a_clock_outside_the_range_refuses_with_nothing_dialled() {
    let bench = Bench::both();
    let listener = bench.listen();
    let ceiling = weaver_types::state_flow::RUNNER_MAX_CLOCK_MS;
    for clock in [0, ceiling + 1] {
        assert_refused(
            &bench.call(&execution(RUN_PYTHON_TOOL, code("1"), clock)),
            "outside the runner's range",
        );
    }
    no_dial(&listener);
}

// --- The request lines ------------------------------------------------------

#[test]
fn the_request_lines_carry_the_call() {
    let bench = Bench::both();
    let answer = format!("{{\"result\":{{\"id\":\"{ID}\",\"exit\":0}}}}");
    let seen = stand_in(bench.listen(), false, Some(answer));
    bench.call(&execution(RUN_PYTHON_TOOL, code("print(1)\n"), 5000));
    let lines = seen.recv().expect("the stand-in reports");
    let request: serde_json::Value = serde_json::from_str(&lines[0]).expect("one JSON line");
    assert_eq!(
        request,
        serde_json::json!({"run_python": {"id": ID, "code": "print(1)\n", "timeout_ms": 5000}})
    );

    // The listener's path is free again once the stand-in's thread ends.
    std::fs::remove_file(&bench.socket).expect("the socket is removed");
    let answer = format!("{{\"result\":{{\"id\":\"{ID}\",\"path\":\"src/a.py\",\"bytes\":7}}}}");
    let seen = stand_in(bench.listen(), false, Some(answer));
    bench.call(&execution(
        WRITE_FILE_TOOL,
        serde_json::json!({"path": "src/a.py", "content": "h\u{e9}llo\n"}),
        2000,
    ));
    let lines = seen.recv().expect("the stand-in reports");
    let request: serde_json::Value = serde_json::from_str(&lines[0]).expect("one JSON line");
    assert_eq!(
        request,
        serde_json::json!({"write_file": {"id": ID, "path": "src/a.py", "base64": "aMOpbGxvCg==", "timeout_ms": 2000}})
    );
}

/// RFC 4648 section 10's vectors.
#[test]
fn base64_is_the_standard_alphabet_with_padding() {
    for (plain, encoded) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64(plain.as_bytes()), encoded, "{plain:?}");
    }
    assert_eq!(base64(&[0xff, 0xfe, 0xfd]), "//79");
}

// --- The dial ---------------------------------------------------------------

#[test]
fn no_socket_answers_runner_unreachable() {
    let bench = Bench::both();
    let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
    assert_eq!(
        gate_word(&outcome),
        (ID.to_string(), "runner_unreachable".to_string())
    );
    assert!(!bench.killed(), "nothing ran, so nothing is killed");
}

/// Perturbation: drop the uid comparison, and the stand-in reads the request.
#[test]
fn a_peer_of_another_uid_answers_runner_untrusted_with_nothing_sent() {
    let mut bench = Bench::both();
    bench.grant.uid = bench.grant.uid.wrapping_add(1);
    let seen = stand_in(bench.listen(), false, None);
    let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
    assert_eq!(
        gate_word(&outcome),
        (ID.to_string(), "runner_untrusted".to_string())
    );
    assert_eq!(
        seen.recv().expect("the stand-in reports"),
        Vec::<String>::new()
    );
}

// --- The answers carried ------------------------------------------------------

/// The runner's object crosses as its own text, its members' order and its
/// spelling kept. Perturbation: re-serialize the object, and the order sorts.
#[test]
fn each_kind_crosses_as_the_runners_own_object() {
    let result = format!(
        "{{\"id\":\"{ID}\",\"exit\":0,\"stdout\":\"2\\n\",\"stderr\":\"\",\"stdout_dropped\":0,\"stderr_dropped\":0,\"wall_ms\":41}}"
    );
    let refused =
        format!("{{\"id\":\"{ID}\",\"word\":\"code_too_large\",\"detail\":\"past 1 MiB\"}}");
    let errored =
        format!("{{\"id\":\"{ID}\",\"word\":\"start_failed\",\"detail\":\"no interpreter\"}}");
    let killed = format!(
        "{{\"id\":\"{ID}\",\"by\":\"clock\",\"stdout\":\"\",\"stderr\":\"\",\"stdout_dropped\":0,\"stderr_dropped\":0,\"wall_ms\":1004}}"
    );
    for (kind, object, expected) in [
        (
            "result",
            &result,
            ToolOutcome::Result {
                content: result.clone(),
            },
        ),
        (
            "refused",
            &refused,
            ToolOutcome::Refused {
                reason: refused.clone(),
            },
        ),
        (
            "errored",
            &errored,
            ToolOutcome::Errored {
                detail: errored.clone(),
            },
        ),
        (
            "killed",
            &killed,
            ToolOutcome::Killed {
                partial: Some(killed.clone()),
                by: KillCause::Clock,
            },
        ),
    ] {
        let bench = Bench::both();
        let _seen = stand_in(
            bench.listen(),
            false,
            Some(format!("{{\"{kind}\":{object}}}")),
        );
        assert_eq!(
            bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000)),
            expected,
            "{kind}"
        );
        assert!(!bench.killed(), "{kind}: an answer is no loss");
    }
}

// --- The cancel ---------------------------------------------------------------

fn control(payload: Payload) -> impl FnOnce(&crate::channel::Channel) + Send + 'static {
    move |far: &crate::channel::Channel| {
        std::thread::sleep(Duration::from_millis(50));
        far.send(&OrganEnvelope {
            exchange: exchange(),
            position: Position::Continue,
            payload,
        })
        .expect("the control is sent");
    }
}

/// Perturbation: drop the cancel line, and the stand-in sees one line.
#[test]
fn a_cancel_or_an_interrupt_sends_one_cancel_line_for_run_python() {
    for (payload, word, by) in [
        (Payload::ToolCancel, "cancel", KillCause::Cancel),
        (
            Payload::ToolInterrupt {
                by: KillCause::Unload,
            },
            "unload",
            KillCause::Unload,
        ),
        (
            Payload::ToolInterrupt {
                by: KillCause::FlowFailure,
            },
            "unload",
            KillCause::FlowFailure,
        ),
    ] {
        let bench = Bench::both();
        let answer = format!("{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"{word}\",\"wall_ms\":60}}}}");
        let seen = stand_in(bench.listen(), true, Some(answer));
        let outcome = bench
            .call_with(
                &execution(RUN_PYTHON_TOOL, code("1"), 1000),
                control(payload),
            )
            .expect("answered")
            .outcome;
        let lines = seen.recv().expect("the stand-in reports");
        assert_eq!(lines.len(), 2, "{lines:?}");
        let cancel: serde_json::Value = serde_json::from_str(&lines[1]).expect("JSON");
        assert_eq!(
            cancel,
            serde_json::json!({"cancel": {"id": ID, "by": word}})
        );
        let ToolOutcome::Killed {
            by: answered,
            partial,
        } = outcome
        else {
            panic!("killed expected, got {outcome:?}");
        };
        assert_eq!(answered, by, "the harness's own cause names the kill");
        assert!(partial.is_some_and(|text| text.contains("\"wall_ms\":60")));
    }
}

/// Perturbation: send the cancel line for both tools, and the stand-in sees
/// a second line.
#[test]
fn a_cancel_for_write_file_is_not_sent() {
    let bench = Bench::both();
    let answer = format!("{{\"result\":{{\"id\":\"{ID}\",\"path\":\"a.py\",\"bytes\":1}}}}");
    let seen = stand_in(bench.listen(), true, Some(answer.clone()));
    let outcome = bench
        .call_with(
            &execution(
                WRITE_FILE_TOOL,
                serde_json::json!({"path": "a.py", "content": "x"}),
                // Past the stand-in's two seconds of waiting for a line.
                5000,
            ),
            control(Payload::ToolCancel),
        )
        .expect("answered")
        .outcome;
    assert_eq!(seen.recv().expect("the stand-in reports").len(), 1);
    assert!(matches!(outcome, ToolOutcome::Result { .. }), "{outcome:?}");
}

// --- The loss -------------------------------------------------------------------

/// Each way the runner is lost kills its cgroup before `runner_lost`, and the
/// load's next call answers `runner_unreachable` with nothing dialled.
/// Perturbation: answer `runner_lost` before the kill, and `cgroup.kill`
/// reads empty; drop the latch, and the second listener is dialled.
#[test]
fn a_lost_runner_is_killed_whole_then_unreachable_for_the_load() {
    let past_bound = format!(
        "{{\"result\":{{\"id\":\"{ID}\",\"stdout\":\"{}\"}}}}",
        "x".repeat(answer_bound(64 * 1024) as usize)
    );
    for (why, answer, await_cancel) in [
        ("closed before its answer", None, false),
        ("past the answer bound", Some(past_bound), false),
        ("silent past the wait", None, true),
        (
            "two members",
            Some(format!(
                "{{\"result\":{{\"id\":\"{ID}\"}},\"refused\":{{\"id\":\"{ID}\",\"word\":\"busy\"}}}}"
            )),
            false,
        ),
        (
            "another id",
            Some("{\"result\":{\"id\":\"00000000000000ff\"}}".to_string()),
            false,
        ),
        (
            "a kind not named",
            Some(format!("{{\"done\":{{\"id\":\"{ID}\"}}}}")),
            false,
        ),
        (
            "a cancel's by with no cancel sent",
            Some(format!(
                "{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"cancel\"}}}}"
            )),
            false,
        ),
        (
            "a refusal with no word",
            Some(format!("{{\"refused\":{{\"id\":\"{ID}\"}}}}")),
            false,
        ),
    ] {
        let bench = Bench::both();
        let listener = bench.listen();
        let held = listener.try_clone().expect("the listener clones");
        let _seen = if await_cancel {
            // Accept and hold the connection open, answering nothing.
            let (tell, seen) = mpsc::channel::<Vec<String>>();
            std::thread::spawn(move || {
                let (stream, _) = held.accept().expect("the gate connects");
                std::thread::sleep(Duration::from_secs(2));
                drop(stream);
                let _ = tell.send(Vec::new());
            });
            seen
        } else {
            stand_in(held, false, answer)
        };
        let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1));
        assert_eq!(
            gate_word(&outcome),
            (ID.to_string(), "runner_lost".to_string()),
            "{why}"
        );
        assert!(
            bench.killed(),
            "{why}: the runner's cgroup is killed before the answer"
        );
        let again = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
        assert_eq!(gate_word(&again).1, "runner_unreachable", "{why}");
        no_dial(&listener);
    }
}

/// The bound is inclusive: an answer line of exactly the bound's bytes is
/// carried. Perturbation: compare with `>=`, and it is a loss.
#[test]
fn an_answer_of_exactly_the_bound_is_carried() {
    let bench = Bench::both();
    let frame = format!("{{\"result\":{{\"id\":\"{ID}\",\"stdout\":\"\"}}}}");
    let pad = answer_bound(64 * 1024) as usize - frame.len();
    let answer = format!(
        "{{\"result\":{{\"id\":\"{ID}\",\"stdout\":\"{}\"}}}}",
        "x".repeat(pad)
    );
    assert_eq!(answer.len() as u64, answer_bound(64 * 1024));
    let _seen = stand_in(bench.listen(), false, Some(answer));
    let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
    assert!(matches!(outcome, ToolOutcome::Result { .. }), "{outcome:?}");
}

/// Perturbation: answer `runner_lost` where the cgroup does not empty, and
/// the call is answered.
#[test]
fn a_loss_that_cannot_be_contained_is_left_unanswered() {
    let bench = Bench::new(&[RUN_PYTHON_TOOL, WRITE_FILE_TOOL], true);
    let _seen = stand_in(bench.listen(), false, None);
    let ended = bench.call_with(&execution(RUN_PYTHON_TOOL, code("1"), 1000), |_| {});
    assert!(matches!(ended, Err(Unanswered::Uncontained)), "{ended:?}");
    assert!(bench.killed());
}

#[test]
fn the_answer_bound_is_four_captures_and_64_kib() {
    assert_eq!(answer_bound(1024 * 1024), 4 * 1024 * 1024 + 64 * 1024);
    assert_eq!(answer_bound(u64::MAX), u64::MAX);
}

/// No raise of this suite installs a grant, so `execute` meets none: each
/// tool refuses by name with nothing dialled. Perturbation: fall through to a
/// dial with no grant, and there is no socket to answer `Refused`.
#[test]
fn with_no_grant_each_tool_refuses_by_name() {
    let (near, _far) = super::super::tests::pair();
    for tool in RUNNER_TOOLS {
        let answer = execute(
            &execution(tool, code("1"), 1000),
            &near,
            &exchange(),
            &std::collections::BTreeSet::new(),
        )
        .expect("answered");
        assert_refused(&answer.outcome, &format!("so {tool} is not held"));
    }
}

// --- The review round of 2026-12-21 ---------------------------------------------

/// Send one control on the harness's end at once.
fn send_control(far: &crate::channel::Channel, payload: Payload) {
    far.send(&OrganEnvelope {
        exchange: exchange(),
        position: Position::Continue,
        payload,
    })
    .expect("the control is sent");
}

fn interrupt(by: KillCause) -> Payload {
    Payload::ToolInterrupt { by }
}

/// Whether the call was taken as a loss: the cgroup killed and the latch set.
fn assert_lost(bench: &Bench, outcome: &ToolOutcome, case: &str) {
    assert_eq!(gate_word(outcome).1, "runner_lost", "{case}: {outcome:?}");
    assert!(bench.killed(), "{case}: the cgroup is killed");
    assert!(
        bench.lost.load(Ordering::SeqCst),
        "{case}: the latch is set"
    );
}

/// **A `refused` with `id` `null` is the runner's refusal, not a loss**
/// (contract section 3): its `busy`, `stopping`, `request_too_large` and
/// `request_late` carry no id, and a healthy runner that refuses must leave
/// both tools standing. The other three kinds still need the call's id.
/// Perturbation: drop the `null` arm, and each refusal kills the runner.
#[test]
fn a_refused_with_id_null_is_carried_and_the_runner_kept() {
    for word in [
        "busy",
        "stopping",
        "request_too_large",
        "request_late",
        "request_malformed",
    ] {
        let bench = Bench::both();
        let inner = format!("{{\"id\":null,\"word\":\"{word}\",\"detail\":\"not now\"}}");
        let _seen = stand_in(
            bench.listen(),
            false,
            Some(format!("{{\"refused\":{inner}}}")),
        );
        let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
        assert_eq!(outcome, ToolOutcome::Refused { reason: inner }, "{word}");
        assert!(!bench.killed(), "{word}: the runner is not killed");
        assert!(
            !bench.lost.load(Ordering::SeqCst),
            "{word}: nothing is latched"
        );
    }
    for kind in ["result", "errored", "killed"] {
        let bench = Bench::both();
        let answer = format!("{{\"{kind}\":{{\"id\":null,\"word\":\"x\",\"by\":\"clock\"}}}}");
        let _seen = stand_in(bench.listen(), false, Some(answer));
        let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
        assert_lost(&bench, &outcome, kind);
    }
}

/// **A key repeated in the answer or its object is a loss** (section 8.2): a
/// map keeping the last would let a second `id` or `by` pass the shape
/// check. The kind twice is two members, refused as any two are.
/// Perturbation: ignore the object's repeat, and the cases with the
/// acceptable value first are carried.
#[test]
fn an_answer_that_repeats_a_key_is_a_loss() {
    for (case, answer) in [
        (
            "the kind twice",
            format!("{{\"result\":{{\"id\":\"{ID}\"}},\"result\":{{\"id\":\"{ID}\"}}}}"),
        ),
        (
            "id twice, another's first",
            format!("{{\"result\":{{\"id\":\"00000000000000ff\",\"id\":\"{ID}\"}}}}"),
        ),
        (
            "by twice",
            format!("{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"cancel\",\"by\":\"clock\"}}}}"),
        ),
        // The call's own first: a read of the first would pass these.
        (
            "id twice, the call's first",
            format!("{{\"result\":{{\"id\":\"{ID}\",\"id\":\"00000000000000ff\"}}}}"),
        ),
        (
            "by twice, the clock first",
            format!("{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"clock\",\"by\":\"cancel\"}}}}"),
        ),
    ] {
        let bench = Bench::both();
        let _seen = stand_in(bench.listen(), false, Some(answer));
        let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
        assert_lost(&bench, &outcome, case);
    }
}

/// **A `killed` by `cancel` or `unload` must match the cancel line sent**
/// (section 8.2): a cancel for a `write_file` sends no line, so a runner
/// answering it `killed` by `cancel` is out of shape. Perturbation: key the
/// check on the harness's cause instead of the line, and it is carried.
#[test]
fn a_killed_with_no_cancel_line_sent_is_a_loss() {
    for (payload, word) in [
        (Payload::ToolCancel, "cancel"),
        (interrupt(KillCause::Unload), "unload"),
    ] {
        let bench = Bench::both();
        let answer = format!("{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"{word}\"}}}}");
        let seen = stand_in(bench.listen(), true, Some(answer));
        let outcome = bench
            .call_with(
                &execution(
                    WRITE_FILE_TOOL,
                    serde_json::json!({"path": "a.py", "content": "x"}),
                    5000,
                ),
                control(payload),
            )
            .expect("answered")
            .outcome;
        assert_eq!(
            seen.recv().expect("the stand-in reports").len(),
            1,
            "{word}"
        );
        assert_lost(&bench, &outcome, word);
    }
}

/// **An unload, then a flow failure while the runner answers**, names the
/// flow failure: the loop raises the cause it already holds. Perturbation:
/// drop the loop's raise, and the answer is `Unload`.
#[test]
fn an_unload_then_a_flow_failure_in_the_call_names_the_flow_failure() {
    let bench = Bench::both();
    let listener = bench.listen();
    let (cancel_heard, heard) = mpsc::channel();
    let (go, release) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("the gate connects");
        let mut reader = std::io::BufReader::new(stream.try_clone().expect("the stream clones"));
        let mut line = String::new();
        reader.read_line(&mut line).expect("the request");
        line.clear();
        reader.read_line(&mut line).expect("the cancel");
        cancel_heard.send(line).expect("the test hears the cancel");
        release.recv().expect("released");
        let answer = format!("{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"unload\"}}}}\n");
        let _ = (&stream).write_all(answer.as_bytes());
    });
    let outcome = bench
        .call_with(
            &execution(RUN_PYTHON_TOOL, code("1"), 1000),
            move |far: &crate::channel::Channel| {
                send_control(far, interrupt(KillCause::Unload));
                let cancel = heard.recv().expect("the cancel line reaches the runner");
                assert!(cancel.contains("\"unload\""), "{cancel}");
                send_control(far, interrupt(KillCause::FlowFailure));
                // Many of the loop's ten-millisecond passes, so the loop and
                // not the drain reads it.
                std::thread::sleep(Duration::from_millis(200));
                go.send(()).expect("the stand-in answers");
            },
        )
        .expect("answered")
        .outcome;
    assert!(
        matches!(
            outcome,
            ToolOutcome::Killed {
                by: KillCause::FlowFailure,
                ..
            }
        ),
        "{outcome:?}"
    );
}

/// **A flow failure heard after the answer is read, before it is sent**,
/// names the flow failure: the drain before the answer raises it.
/// Perturbation: answer with the cause the loop held, ignoring the drain's,
/// and the answer is `Unload`.
#[test]
fn a_flow_failure_after_the_answer_is_read_names_the_flow_failure() {
    let bench = Bench::both();
    let answer = format!("{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"unload\"}}}}");
    let _seen = stand_in(bench.listen(), true, Some(answer));
    let (read, release) = hold_at_answer_read();
    let outcome = bench
        .call_with(
            &execution(RUN_PYTHON_TOOL, code("1"), 1000),
            move |far: &crate::channel::Channel| {
                send_control(far, interrupt(KillCause::Unload));
                read.recv().expect("the answer is read");
                send_control(far, interrupt(KillCause::FlowFailure));
                release.send(()).expect("released");
            },
        )
        .expect("answered")
        .outcome;
    assert!(
        matches!(
            outcome,
            ToolOutcome::Killed {
                by: KillCause::FlowFailure,
                ..
            }
        ),
        "{outcome:?}"
    );
}

impl Bench {
    /// A bench whose grant's capture bound is `capture_bytes`.
    fn capturing(capture_bytes: u64) -> Self {
        let mut bench = Self::both();
        bench.grant.capture_bytes = capture_bytes;
        bench
    }
}

/// **A long answer is read in linear time**, within the clock and its wait:
/// 16 MiB arriving in chunks is carried. Perturbation: search the whole
/// buffer at each chunk, and the wait passes before the newline is found.
#[test]
fn a_long_answer_is_carried_within_the_wait() {
    let bench = Bench::capturing(4 * 1024 * 1024);
    let stdout = "x".repeat(16 * 1024 * 1024);
    let answer = format!("{{\"result\":{{\"id\":\"{ID}\",\"stdout\":\"{stdout}\"}}}}");
    let _seen = stand_in(bench.listen(), false, Some(answer));
    let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 2000));
    assert!(
        matches!(outcome, ToolOutcome::Result { .. }),
        "{:?}",
        gate_word(&outcome)
    );
}

/// **A runner that streams still hears the cancel**: the channel is read on
/// every pass, not only on a pass that read nothing, so a stand-in writing
/// whitespace as fast as it can is cancelled, and answers. Perturbation:
/// skip the channel after a pass that read bytes, and the stream runs to the
/// bound, a loss.
#[test]
fn a_streaming_runner_still_hears_the_cancel() {
    let bench = Bench::capturing(16 * 1024 * 1024);
    let listener = bench.listen();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("the gate connects");
        stream.set_nonblocking(true).expect("non-blocking");
        let spaces = vec![b' '; 64 * 1024];
        let mut heard = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            match (&stream).write(&spaces) {
                Ok(_) => {}
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(_) => return,
            }
            match (&stream).read(&mut buffer) {
                Ok(0) => return,
                Ok(n) => heard.extend_from_slice(&buffer[..n]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(_) => return,
            }
            // The request is the first line; a second is the cancel.
            if heard.iter().filter(|byte| **byte == b'\n').count() >= 2 {
                break;
            }
        }
        stream.set_nonblocking(false).expect("blocking");
        let answer = format!("{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"cancel\"}}}}\n");
        let _ = (&stream).write_all(answer.as_bytes());
    });
    let outcome = bench
        .call_with(
            &execution(RUN_PYTHON_TOOL, code("1"), 30_000),
            |far: &crate::channel::Channel| {
                std::thread::sleep(Duration::from_millis(20));
                send_control(far, Payload::ToolCancel);
            },
        )
        .expect("answered")
        .outcome;
    assert!(
        matches!(
            outcome,
            ToolOutcome::Killed {
                by: KillCause::Cancel,
                ..
            }
        ),
        "{outcome:?}"
    );
}

/// A listener at `path` whose backlog is full: connections it never
/// accepts, held as long as the pair is.
fn full_backlog(path: &Path) -> (std::os::fd::OwnedFd, Vec<std::os::fd::OwnedFd>) {
    use nix::sys::socket::{
        AddressFamily, Backlog, SockFlag, SockType, UnixAddr, bind, connect, listen, socket,
    };
    let listener = socket(
        AddressFamily::Unix,
        SockType::Stream,
        SockFlag::SOCK_CLOEXEC,
        None,
    )
    .expect("a socket");
    let address = UnixAddr::new(path).expect("an address");
    bind(listener.as_raw_fd(), &address).expect("the stand-in binds");
    listen(&listener, Backlog::new(0).expect("a backlog")).expect("it listens");
    let mut queued = Vec::new();
    loop {
        let filler = socket(
            AddressFamily::Unix,
            SockType::Stream,
            SockFlag::SOCK_CLOEXEC | SockFlag::SOCK_NONBLOCK,
            None,
        )
        .expect("a filler");
        match connect(filler.as_raw_fd(), &address) {
            Ok(()) => queued.push(filler),
            Err(nix::errno::Errno::EAGAIN) => break,
            Err(errno) => panic!("the filler's connect: {errno}"),
        }
        assert!(queued.len() < 64, "the backlog fills");
    }
    (listener, queued)
}

/// **A runner whose backlog is full is unreachable within the wait**, with
/// nothing sent and nothing killed: the connect is bounded. Perturbation: a
/// blocking connect, and the call hangs past the test's five seconds.
#[test]
fn a_runner_that_never_accepts_is_unreachable_within_the_wait() {
    let bench = Bench::both();
    let held = full_backlog(&bench.socket);
    let (tell, answer) = mpsc::channel();
    let started = Instant::now();
    std::thread::spawn(move || {
        let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 100));
        let killed = bench.killed();
        let lost = bench.lost.load(Ordering::SeqCst);
        let _ = tell.send((outcome, killed, lost));
    });
    let (outcome, killed, lost) = answer
        .recv_timeout(Duration::from_secs(5))
        .expect("the call is answered within five seconds");
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(gate_word(&outcome).1, "runner_unreachable", "{outcome:?}");
    assert!(!killed && !lost, "nothing killed, nothing latched");
    drop(held);
}

/// **A cause heard while the connect retries ends the call at once**:
/// `Killed` by the harness's own cause with no partial, nothing sent,
/// nothing killed, for either tool. Perturbation: retry without reading the
/// channel, and each call waits out its clock and the wait, answering
/// `runner_unreachable`.
#[test]
fn a_cause_heard_while_the_connect_retries_ends_the_call() {
    for (tool, arguments, payload, by) in [
        (
            RUN_PYTHON_TOOL,
            code("1"),
            Payload::ToolCancel,
            KillCause::Cancel,
        ),
        (
            RUN_PYTHON_TOOL,
            code("1"),
            interrupt(KillCause::FlowFailure),
            KillCause::FlowFailure,
        ),
        (
            WRITE_FILE_TOOL,
            serde_json::json!({"path": "a.py", "content": "x"}),
            interrupt(KillCause::Unload),
            KillCause::Unload,
        ),
    ] {
        let bench = Bench::both();
        let held = full_backlog(&bench.socket);
        let started = Instant::now();
        let outcome = bench
            .call_with(&execution(tool, arguments, 3000), control(payload))
            .expect("answered")
            .outcome;
        assert!(started.elapsed() < Duration::from_secs(2), "{by:?} at once");
        assert_eq!(outcome, ToolOutcome::Killed { partial: None, by }, "{tool}");
        assert!(!bench.killed() && !bench.lost.load(Ordering::SeqCst));
        drop(held);
    }
}
