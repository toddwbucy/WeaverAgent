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
/// carried. Perturbation: compare with `>=`, and it is a loss. **The line is
/// far past the harness's message, so what crosses is cut to fit it**: the
/// start of its stdout, with the rest counted. Perturbation: carry the
/// object uncut, and the send is the channel's fault.
#[test]
fn an_answer_of_exactly_the_bound_is_carried() {
    let bench = Bench::both();
    let answer = |stdout: &str| {
        format!("{{\"result\":{{\"id\":\"{ID}\",\"stdout\":\"{stdout}\",\"stdout_dropped\":0}}}}")
    };
    let pad = answer_bound(64 * 1024) as usize - answer("").len();
    let answer = answer(&"x".repeat(pad));
    assert_eq!(answer.len() as u64, answer_bound(64 * 1024));
    let _seen = stand_in(bench.listen(), false, Some(answer));
    let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
    let ToolOutcome::Result { content } = &outcome else {
        panic!("a result expected, got {:?}", gate_word(&outcome));
    };
    let carried: serde_json::Value = serde_json::from_str(content).expect("one JSON object");
    let kept = carried["stdout"].as_str().expect("a plain stdout");
    assert!(!kept.is_empty() && kept.bytes().all(|byte| byte == b'x'));
    assert_eq!(
        kept.len() as u64 + carried["stdout_dropped"].as_u64().expect("a count"),
        pad as u64
    );
    assert_delivers(outcome);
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
/// Perturbation for the cut: carry the object uncut, and the send faults.
#[test]
fn a_long_answer_is_carried_within_the_wait() {
    let bench = Bench::capturing(4 * 1024 * 1024);
    let stdout = "x".repeat(16 * 1024 * 1024);
    let answer =
        format!("{{\"result\":{{\"id\":\"{ID}\",\"stdout\":\"{stdout}\",\"stdout_dropped\":7}}}}");
    let _seen = stand_in(bench.listen(), false, Some(answer));
    let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 2000));
    let ToolOutcome::Result { content } = &outcome else {
        panic!("a result expected, got {:?}", gate_word(&outcome));
    };
    // **What crosses is the start of it, cut to the message**, the rest
    // added to the runner's own count.
    let carried: serde_json::Value = serde_json::from_str(content).expect("one JSON object");
    let kept = carried["stdout"].as_str().expect("a plain stdout");
    assert!(stdout.starts_with(kept) && !kept.is_empty());
    assert_eq!(
        kept.len() as u64 + carried["stdout_dropped"].as_u64().expect("a count"),
        stdout.len() as u64 + 7
    );
    assert_delivers(outcome);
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

// --- The answer cut to its message (the operator's approval of 2026-12-24) -------

use super::super::delivery_tests::assert_delivers;
use super::super::fit::tests::{assert_sends, longest_message};

/// Standard base64 with padding, decoded strictly: whole groups, the
/// alphabet alone, and padding ending the last group alone.
fn unbase64(text: &str) -> Vec<u8> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    assert_eq!(text.len() % 4, 0, "whole groups");
    let groups = text.len() / 4;
    let mut out = Vec::with_capacity(groups * 3);
    for (index, group) in text.as_bytes().chunks(4).enumerate() {
        let padding = group.iter().rev().take_while(|byte| **byte == b'=').count();
        assert!(
            padding <= 2 && (padding == 0 || index + 1 == groups),
            "padding ends the last group alone"
        );
        let mut bits = 0u32;
        for byte in &group[..4 - padding] {
            let value = ALPHABET
                .iter()
                .position(|letter| letter == byte)
                .expect("the alphabet alone");
            bits = (bits << 6) | value as u32;
        }
        bits <<= 6 * padding;
        out.extend_from_slice(&bits.to_be_bytes()[1..4 - padding]);
    }
    out
}

/// One captured stream as an answer carries it.
#[derive(Debug, Clone, PartialEq)]
struct Captured {
    /// The program's bytes the answer keeps.
    bytes: Vec<u8>,
    /// Whether the `_base64` member carries them.
    base64: bool,
    /// The answer's `_dropped` count.
    dropped: u64,
}

impl Captured {
    fn plain(text: &str) -> Self {
        Self {
            bytes: text.as_bytes().to_vec(),
            base64: false,
            dropped: 0,
        }
    }

    fn encoded(bytes: &[u8]) -> Self {
        Self {
            bytes: bytes.to_vec(),
            base64: true,
            dropped: 0,
        }
    }

    fn dropping(mut self, dropped: u64) -> Self {
        self.dropped = dropped;
        self
    }

    /// The stream's member, as the runner writes it.
    fn member(&self, name: &str) -> String {
        if self.base64 {
            format!("\"{name}_base64\":\"{}\"", base64(&self.bytes))
        } else {
            let text = std::str::from_utf8(&self.bytes).expect("a plain stream is UTF-8");
            format!("\"{name}\":{}", serde_json::Value::from(text))
        }
    }

    /// The stream `name` of a carried object.
    fn of(object: &serde_json::Value, name: &str) -> Self {
        let encoded = format!("{name}_base64");
        let (bytes, base64) = match (object.get(name), object.get(&encoded)) {
            (Some(plain), None) => (plain.as_str().expect("a string").as_bytes().to_vec(), false),
            (None, Some(encoded)) => (unbase64(encoded.as_str().expect("a string")), true),
            other => panic!("one member for {name}, got {other:?}"),
        };
        Self {
            bytes,
            base64,
            dropped: object[format!("{name}_dropped")].as_u64().expect("a count"),
        }
    }
}

/// A `run_python` answer's object in the runner's own member order, `lead`
/// its `exit` or its `by`.
fn ran(lead: &str, stdout: &Captured, stderr: &Captured) -> String {
    format!(
        "{{\"id\":\"{ID}\",{lead},{},{},\"stdout_dropped\":{},\"stderr_dropped\":{},\"wall_ms\":41}}",
        stdout.member("stdout"),
        stderr.member("stderr"),
        stdout.dropped,
        stderr.dropped,
    )
}

/// The object an outcome carries.
fn own(outcome: &ToolOutcome) -> &str {
    match outcome {
        ToolOutcome::Result { content } => content,
        ToolOutcome::Refused { reason } => reason,
        ToolOutcome::Errored { detail } => detail,
        ToolOutcome::Killed { partial, .. } => partial.as_deref().expect("a partial"),
    }
}

/// The room the two streams of `ran(lead, ..)` share: the message's room
/// less the object with both streams empty and both counts at 20 digits,
/// computed here apart from the code under test.
fn shared_room(lead: &str, stdout: &Captured, stderr: &Captured) -> usize {
    let empty = |stream: &Captured| Captured {
        bytes: Vec::new(),
        base64: stream.base64,
        dropped: u64::MAX,
    };
    let frame = ran(lead, &empty(stdout), &empty(stderr));
    let escaped = serde_json::to_string(&frame).expect("a string renders");
    fit::ROOM - (escaped.len() - 2)
}

/// **One answer past the message, carried, with every invariant of the cut
/// asserted**: it leaves in one message whatever carries it; each stream
/// keeps its member's kind; stdout keeps a start and stderr an end of what
/// was sent; kept and dropped together are unchanged; and the object is the
/// runner's own but for the two streams and their counts, member for member
/// in the runner's order. Answers what the cut kept.
fn cut_of(kind: &str, lead: &str, stdout: &Captured, stderr: &Captured) -> (Captured, Captured) {
    let sent = ran(lead, stdout, stderr);
    assert!(!fit::fits(&sent), "the case is past the message");
    let line = format!("{{\"{kind}\":{sent}}}");
    let outcome = carried(line.as_bytes(), ID, None).expect("the answer is carried");
    assert_sends(&outcome);
    let text = own(&outcome);
    let object: serde_json::Value = serde_json::from_str(text).expect("one JSON object");
    let kept = (
        Captured::of(&object, "stdout"),
        Captured::of(&object, "stderr"),
    );
    for (name, sent, kept) in [("stdout", stdout, &kept.0), ("stderr", stderr, &kept.1)] {
        assert_eq!(kept.base64, sent.base64, "{name} keeps its member's kind");
        assert_eq!(
            kept.bytes.len() as u64 + kept.dropped,
            sent.bytes.len() as u64 + sent.dropped,
            "{name}: kept and dropped together are unchanged"
        );
        if !kept.base64 {
            std::str::from_utf8(&kept.bytes).expect("a plain stream stays UTF-8");
        }
    }
    assert!(
        stdout.bytes.starts_with(&kept.0.bytes),
        "stdout keeps a start"
    );
    assert!(stderr.bytes.ends_with(&kept.1.bytes), "stderr keeps an end");
    assert_eq!(
        text,
        ran(lead, &kept.0, &kept.1),
        "the rest is the runner's own"
    );
    // The cut is no deeper than its reserve: both counts at 20 digits, and
    // one character or one group short in each stream.
    assert!(
        fit::rendered(text) + 64 > fit::ROOM,
        "the room is used: {} of {}",
        fit::rendered(text),
        fit::ROOM
    );
    assert_delivers(outcome);
    kept
}

/// **An answer that fits its message is never rebuilt**: it crosses byte
/// for byte, its spacing and its escapes the runner's own, up to exactly the
/// room. One byte more and it is cut.
///
/// Perturbation: rebuild every answer, and the spaced object's bytes
/// change; judge the fit with `<`, and the exact one is cut.
#[test]
fn an_answer_that_fits_is_never_rebuilt() {
    let spaced = format!(
        "{{ \"id\" : \"{ID}\", \"exit\":0,\"stdout\":\"\\u0041\\/\\n\" ,\"stderr\":\"\", \"wall_ms\":41 }}"
    );
    let outcome = carried(format!("{{\"result\":{spaced}}}").as_bytes(), ID, None);
    assert_eq!(
        outcome,
        Ok(ToolOutcome::Result {
            content: spaced.clone()
        })
    );

    let nothing = Captured::plain("");
    let fill = fit::ROOM - fit::rendered(&ran("\"exit\":0", &nothing, &nothing));
    let exact = ran("\"exit\":0", &Captured::plain(&"x".repeat(fill)), &nothing);
    assert_eq!(fit::rendered(&exact), fit::ROOM);
    let outcome = carried(format!("{{\"result\":{exact}}}").as_bytes(), ID, None)
        .expect("the answer is carried");
    assert_eq!(own(&outcome), exact);
    assert_sends(&outcome);
    assert_delivers(outcome);

    let stdout = Captured::plain(&"x".repeat(fill + 1));
    let (kept, _) = cut_of("result", "\"exit\":0", &stdout, &nothing);
    assert!(kept.dropped > 0, "one byte past the room is cut");
}

/// **A character is charged what it costs in the message**: escaped inside
/// the runner's object and again inside the message, a quote takes four
/// bytes and a line feed three, and the cut keeps exactly as many as the
/// shared room holds.
///
/// Perturbation: charge a character its raw bytes, or its single escape,
/// and the kept count is too large and the send faults; charge every
/// character the worst cost, and the kept count is too small.
#[test]
fn quotes_and_line_feeds_are_cut_by_what_they_cost() {
    let nothing = Captured::plain("");
    let lead = "\"exit\":0";

    let quotes = Captured::plain(&"\"".repeat(100_000));
    let room = shared_room(lead, &quotes, &nothing);
    let (kept, rest) = cut_of("result", lead, &quotes, &nothing);
    assert_eq!(kept.bytes.len(), room / 4);
    assert_eq!(rest, nothing);

    // Both streams line feeds: stdout is sure of half, and stderr takes
    // what stdout's whole characters leave.
    let feeds = Captured::plain(&"\n".repeat(100_000));
    let room = shared_room(lead, &feeds, &feeds);
    let (head, tail) = cut_of("result", lead, &feeds, &feeds);
    assert_eq!(head.bytes.len(), room / 2 / 3);
    assert_eq!(tail.bytes.len(), (room - head.bytes.len() * 3) / 3);

    // Stderr alone, of backslashes: four bytes each, the end kept.
    let slashes = Captured::plain(&"\\".repeat(100_000));
    let room = shared_room(lead, &nothing, &slashes);
    let (rest, kept) = cut_of("result", lead, &nothing, &slashes);
    assert_eq!(kept.bytes.len(), room / 4);
    assert_eq!(rest, nothing);
}

/// **A cut never splits a character**: text of two-, three- and four-byte
/// characters, set off by one byte so the cut cannot fall on a boundary by
/// luck, is cut on a whole character at stdout's end and at stderr's start.
///
/// Perturbation: cut on a byte count, and the slice is inside a character.
#[test]
fn a_multibyte_character_is_never_split() {
    for sample in ["\u{e9}", "\u{20ac}", "\u{1f600}"] {
        let width = sample.len();
        let stdout = Captured::plain(&format!("x{}", sample.repeat(120_000 / width)));
        let stderr = Captured::plain(&format!("{}y", sample.repeat(120_000 / width)));
        let (head, tail) = cut_of("result", "\"exit\":0", &stdout, &stderr);
        assert_eq!(head.bytes.len() % width, 1, "{sample}: stdout ends whole");
        assert_eq!(tail.bytes.len() % width, 1, "{sample}: stderr starts whole");
        assert!(head.dropped > 0 && tail.dropped > 0);
    }
}

/// **A base64 stream is cut on whole groups and counted in decoded bytes**:
/// what is kept is still base64, decoding to a start of stdout's bytes and
/// an end of stderr's, for a stream of each padding.
///
/// Perturbation: cut on a character count that is no multiple of four, and
/// the strict decode fails; count the base64's own characters as dropped,
/// and kept and dropped no longer sum.
#[test]
fn a_base64_stream_is_cut_on_whole_groups() {
    for length in [90_000usize, 90_001, 90_002] {
        let bytes: Vec<u8> = (0..length).map(|index| (index % 251) as u8).collect();
        let stdout = Captured::encoded(&bytes);
        let stderr = Captured::encoded(&bytes);
        let room = shared_room("\"exit\":0", &stdout, &stderr);
        let (head, tail) = cut_of("result", "\"exit\":0", &stdout, &stderr);
        // Whole groups of the half: three bytes for each four characters.
        assert_eq!(head.bytes.len(), room / 2 / 4 * 3);
        // The end's groups align from the start, so it holds the last
        // group's one, two or three bytes.
        let groups = (room - head.bytes.len() / 3 * 4) / 4;
        let last = if length % 3 == 0 { 3 } else { length % 3 };
        assert_eq!(tail.bytes.len(), (groups - 1) * 3 + last);
    }
    // One stream plain and the other base64, each keeping its kind.
    let plain = Captured::plain(&"line\n".repeat(30_000));
    let encoded = Captured::encoded(&vec![1u8; 100_000]);
    cut_of("result", "\"signal\":9", &plain, &encoded);
    cut_of("result", "\"signal\":9", &encoded, &plain);
}

/// **Each stream is sure of half the room and takes what the other does not
/// use**: a short stderr crosses whole beside a long stdout, and a short
/// stdout beside a long stderr, the long one taking all the rest. A stream
/// that is not cut keeps its count as the runner sent it.
///
/// Perturbation: give each stream its half and no more, and the long
/// stream keeps half as much; give stdout the whole room, and the short
/// stderr is cut away.
#[test]
fn each_stream_takes_what_the_other_does_not_use() {
    let lead = "\"exit\":1";
    let long = Captured::plain(&"0123456789".repeat(20_000));
    let short = Captured::plain("Traceback (most recent call last):\nValueError: 7\n").dropping(3);

    // What the short stream takes in the message, by `serde_json` itself:
    // rendered inside the object, then inside the message, less the frame.
    let once = serde_json::to_string("Traceback (most recent call last):\nValueError: 7\n")
        .expect("a string renders");
    let taken = serde_json::to_string(&once)
        .expect("a string renders")
        .len()
        - 6;
    assert_eq!(
        taken,
        short.bytes.len() + 4,
        "two line feeds, three bytes each"
    );

    let room = shared_room(lead, &long, &short);
    let (head, tail) = cut_of("result", lead, &long, &short);
    assert_eq!(
        tail, short,
        "the short stderr crosses whole, its count kept"
    );
    assert_eq!(head.bytes.len(), room - taken);

    let (head, tail) = cut_of("result", lead, &short, &long);
    assert_eq!(
        head, short,
        "the short stdout crosses whole, its count kept"
    );
    assert_eq!(tail.bytes.len(), room - taken);

    // Both long: each has its half.
    let (head, tail) = cut_of("result", lead, &long, &long);
    assert_eq!(head.bytes.len(), room / 2);
    assert_eq!(tail.bytes.len(), room - room / 2);
}

/// **Stdout keeps its start and stderr its end**: the first line the
/// program printed and the last line of its error both cross, whatever lies
/// between is what is dropped.
///
/// Perturbation: keep stderr's start, and the error's last line is gone.
#[test]
fn stdout_keeps_its_start_and_stderr_its_end() {
    let filler = "a line of output that fills the stream\n".repeat(4_000);
    let stdout = Captured::plain(&format!(
        "first line of stdout\n{filler}last line of stdout\n"
    ));
    let stderr = Captured::plain(&format!(
        "Traceback (most recent call last):\n{filler}ZeroDivisionError: division by zero\n"
    ));
    let (head, tail) = cut_of("result", "\"exit\":1", &stdout, &stderr);
    let (head, tail) = (
        String::from_utf8(head.bytes).expect("UTF-8"),
        String::from_utf8(tail.bytes).expect("UTF-8"),
    );
    assert!(head.starts_with("first line of stdout\n"));
    assert!(!head.contains("last line of stdout"));
    assert!(tail.ends_with("ZeroDivisionError: division by zero\n"));
    assert!(!tail.contains("Traceback"));
}

/// **What this crate cuts is added to the runner's own count**, which
/// already counts what the runner's drain discarded, and the sum saturates.
///
/// Perturbation: write the cut's count alone, and the runner's is lost;
/// add with a plain `+`, and the last case overflows.
#[test]
fn what_is_cut_is_added_to_the_runners_count() {
    let long = Captured::plain(&"x".repeat(200_000));
    let stdout = long.clone().dropping(5_000_000);
    let stderr = long.clone().dropping(u64::from(u32::MAX) + 9);
    let (head, tail) = cut_of("result", "\"exit\":0", &stdout, &stderr);
    assert!(head.dropped > 5_000_000 && tail.dropped > u64::from(u32::MAX) + 9);

    let sent = ran(
        "\"exit\":0",
        &long.clone().dropping(u64::MAX - 1),
        &Captured::plain(""),
    );
    let outcome = carried(format!("{{\"result\":{sent}}}").as_bytes(), ID, None)
        .expect("the answer is carried");
    let object: serde_json::Value = serde_json::from_str(own(&outcome)).expect("JSON");
    assert_eq!(object["stdout_dropped"].as_u64(), Some(u64::MAX));
    assert_sends(&outcome);
}

/// **A killed partial is cut as a result is, and still sends after the
/// flow failure's upgrade**: the room is sized for the longest `by`, so the
/// cut made under `unload` holds when `send_answer` rewrites the word.
/// An exact fit under `unload` is the sharpest case, and a partial past the
/// room the common one, upgraded here on the real channel.
///
/// Perturbation: size the reserve with `unload`'s own word, and the exact
/// partial renders past the bound once upgraded.
#[test]
fn a_killed_partial_is_cut_and_sends_after_the_upgrade() {
    let nothing = Captured::plain("");
    let lead = "\"by\":\"unload\"";
    let fill = fit::ROOM - fit::rendered(&ran(lead, &nothing, &nothing));
    let long = Captured::plain(&"\t".repeat(90_000));
    for (stdout, stderr, cut) in [
        (Captured::plain(&"x".repeat(fill)), nothing.clone(), false),
        (long.clone(), long.clone(), true),
    ] {
        let sent = ran(lead, &stdout, &stderr);
        let line = format!("{{\"killed\":{sent}}}");
        let outcome = carried(line.as_bytes(), ID, Some("unload")).expect("carried");
        let ToolOutcome::Killed {
            partial: Some(partial),
            by: KillCause::Unload,
        } = &outcome
        else {
            panic!("a kill by unload expected, got {outcome:?}");
        };
        assert_eq!(*partial != sent, cut);
        let upgraded = upgrade(outcome.clone(), Some(KillCause::FlowFailure));
        assert!(matches!(
            upgraded,
            ToolOutcome::Killed {
                by: KillCause::FlowFailure,
                ..
            }
        ));
        assert_sends(&upgraded);
        if !cut {
            // The exact fit fills the longest message to the byte.
            assert_eq!(fit::rendered(partial), fit::ROOM);
            assert_eq!(longest_message(&upgraded), Ok(MAX_ENVELOPE_BYTES));
        }

        // On the channel: the flow failure is heard after the cut, before
        // the send, and `send_answer` names it.
        let (gate, harness) = super::super::tests::pair();
        send_control(&harness, interrupt(KillCause::FlowFailure));
        super::super::send_answer(
            &gate,
            &exchange(),
            ExecutionAnswer {
                outcome,
                containment_deadline: None,
            },
            &std::collections::BTreeSet::new(),
        )
        .expect("the upgraded answer is sent");
        assert_eq!(
            harness.recv().expect("one message").payload,
            Payload::ToolAnswer(upgraded)
        );
    }
    // The clock's kill is cut the same way.
    cut_of("killed", "\"by\":\"clock\"", &long, &long);
}

/// **An answer past the message that cannot be cut is out of the contract's
/// shape, a loss naming the bound**: a kind that carries no stream, a
/// `result` with none, a stream carried twice or not as a string or not as
/// base64, a count that is absent or no count where its stream is cut, and
/// other members that leave no room.
///
/// Perturbation: carry any of them uncut, and the send is the channel's
/// fault; cut a stream whose count is absent, and nothing counts the cut.
#[test]
fn an_answer_that_cannot_be_cut_is_a_loss() {
    let long = "x".repeat(70_000);
    let id = format!("\"id\":\"{ID}\"");
    for (case, answer, why) in [
        (
            "a refused past the message",
            format!("{{\"refused\":{{{id},\"word\":\"busy\",\"detail\":\"{long}\"}}}}"),
            "its kind carries no stream to cut",
        ),
        (
            "an errored past the message",
            format!("{{\"errored\":{{{id},\"word\":\"start_failed\",\"detail\":\"{long}\"}}}}"),
            "its kind carries no stream to cut",
        ),
        (
            "a write's result past the message",
            format!("{{\"result\":{{{id},\"path\":\"{long}\",\"bytes\":1}}}}"),
            "it carries no stream to cut",
        ),
        (
            "a stream carried twice",
            format!(
                "{{\"result\":{{{id},\"stdout\":\"{long}\",\"stdout_base64\":\"\",\"stdout_dropped\":0}}}}"
            ),
            "it carries both stdout and stdout_base64",
        ),
        (
            "a stream that is no string",
            format!("{{\"result\":{{{id},\"stderr\":[\"{long}\"],\"stderr_dropped\":0}}}}"),
            "its stderr is not a string",
        ),
        (
            "a base64 stream of no whole groups",
            format!("{{\"result\":{{{id},\"stdout_base64\":\"{long}xx\",\"stdout_dropped\":0}}}}"),
            "its stdout_base64 is not base64",
        ),
        (
            "a base64 stream outside the alphabet",
            format!(
                "{{\"result\":{{{id},\"stdout_base64\":\"{long}-_==\",\"stdout_dropped\":0}}}}"
            ),
            "its stdout_base64 is not base64",
        ),
        // Whole groups of the alphabet's own length, so only the padding
        // rule refuses each: a padded group that is not the last, and a last
        // group of three padding characters.
        (
            "a base64 stream padded inside",
            format!(
                "{{\"result\":{{{id},\"stdout_base64\":\"{long}QQ==xxxx\",\"stdout_dropped\":0}}}}"
            ),
            "its stdout_base64 is not base64",
        ),
        (
            "a base64 stream of three padding characters",
            format!(
                "{{\"result\":{{{id},\"stdout_base64\":\"{long}x===\",\"stdout_dropped\":0}}}}"
            ),
            "its stdout_base64 is not base64",
        ),
        (
            "no count for the stream cut",
            format!("{{\"result\":{{{id},\"stdout\":\"{long}\"}}}}"),
            "its stdout_dropped is not a count",
        ),
        (
            "a count that is a string",
            format!(
                "{{\"killed\":{{{id},\"by\":\"clock\",\"stderr\":\"{long}\",\"stderr_dropped\":\"0\"}}}}"
            ),
            "its stderr_dropped is not a count",
        ),
        (
            "a count below zero",
            format!("{{\"result\":{{{id},\"stdout\":\"{long}\",\"stdout_dropped\":-1}}}}"),
            "its stdout_dropped is not a count",
        ),
        (
            "a count that is a fraction",
            format!("{{\"result\":{{{id},\"stdout\":\"{long}\",\"stdout_dropped\":1.5}}}}"),
            "its stdout_dropped is not a count",
        ),
        (
            "other members that leave no room",
            format!(
                "{{\"result\":{{{id},\"stdout\":\"\",\"stdout_dropped\":0,\"note\":\"{long}\"}}}}"
            ),
            "its other members leave its streams no room",
        ),
    ] {
        let reason = carried(answer.as_bytes(), ID, None).expect_err(case);
        assert!(
            reason.starts_with("the runner's answer is out of the contract's shape: it is past the message's bound of 65536 bytes, and "),
            "{case}: {reason}"
        );
        assert!(reason.ends_with(why), "{case}: {reason}");
        // The loss's own answer is the gate's word, and it sends.
        assert_sends(&gate_errored(ID, "runner_lost", &reason));
    }

    // Through the dial: the loss is contained and latched as any is.
    let bench = Bench::both();
    let answer = format!("{{\"result\":{{{id},\"stdout\":\"{long}\"}}}}");
    let _seen = stand_in(bench.listen(), false, Some(answer));
    let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
    assert_lost(&bench, &outcome, "no count for the stream cut");
    assert_delivers(outcome);
}

/// **A count the cut does not need may be absent**: only the stream that is
/// cut has its count rewritten, so a short stderr with no `stderr_dropped`
/// crosses beside a stdout that is cut and counted.
///
/// Perturbation: demand both counts of every answer cut, and this is a loss.
#[test]
fn a_count_the_cut_does_not_need_may_be_absent() {
    let long = "x".repeat(70_000);
    let answer = format!(
        "{{\"result\":{{\"id\":\"{ID}\",\"stdout\":\"{long}\",\"stderr\":\"oops\\n\",\"stdout_dropped\":0}}}}"
    );
    let outcome = carried(answer.as_bytes(), ID, None).expect("the answer is carried");
    let object: serde_json::Value = serde_json::from_str(own(&outcome)).expect("JSON");
    assert_eq!(object["stderr"], "oops\n");
    assert!(object.get("stderr_dropped").is_none());
    let kept = object["stdout"].as_str().expect("a string").len() as u64;
    assert_eq!(
        kept + object["stdout_dropped"].as_u64().expect("a count"),
        70_000
    );
    assert_sends(&outcome);
}

/// **The largest capture the contract allows is cut to one message**: 16
/// MiB in each stream, stdout of line feeds, which the answer line carries
/// at twice their bytes, and stderr plain with its last line the error.
///
/// Perturbation: carry the object uncut, and the send faults.
#[test]
fn the_largest_capture_is_cut_to_one_message() {
    const CAPTURE: usize = 16 * 1024 * 1024;
    let last = "MemoryError: the last line\n";
    let stdout = Captured::plain(&"\n".repeat(CAPTURE)).dropping(1 << 40);
    let stderr = Captured::plain(&format!("{}{last}", "e".repeat(CAPTURE - last.len())));
    let (head, tail) = cut_of("result", "\"exit\":1", &stdout, &stderr);
    assert!(head.bytes.len() > 10_000 && head.dropped > 1 << 40);
    assert!(tail.bytes.ends_with(last.as_bytes()) && tail.bytes.len() > 30_000);
}

/// **A refusal or a loss quotes the caller's or the runner's text within
/// the echo bound**, so a long member name or a long repeated key cannot
/// carry the answer past its message.
///
/// Perturbation: quote the name whole, and the answer does not send.
#[test]
fn a_quoted_name_is_held_to_the_echo_bound() {
    let name = "\u{1}".repeat(40_000);
    let arguments = serde_json::json!({"code": "1", name.as_str(): 1}).to_string();
    let reason = request_line(RUN_PYTHON_TOOL, ID, &arguments, 1000).expect_err("a stray member");
    assert!(reason.contains("does not take: \u{1}"), "{}", reason.len());
    assert!(reason.contains("[cut at 256 of 40000 octets]"));
    assert_sends(&ToolOutcome::Refused { reason });

    let key = serde_json::Value::from(name.as_str()).to_string();
    let answer = format!("{{\"result\":{{\"id\":\"{ID}\",{key}:1,{key}:2}}}}");
    let reason = carried(answer.as_bytes(), ID, None).expect_err("a repeated key");
    assert!(reason.contains("[cut at 256 of 40000 octets] repeats"));
    assert_sends(&gate_errored(ID, "runner_lost", &reason));
}
