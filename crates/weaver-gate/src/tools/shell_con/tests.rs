//! shell-con's execution, against a stand-in shell-con: a listener this suite
//! binds in a scratch folder, which answers each connection as the test
//! scripts it, and a plain folder holding `cgroup.kill` and `cgroup.events`
//! as shell-con's cgroup, as `tools/`'s refusal tests stand one in. The
//! shell-con's tools spawn nothing in the gate, so every test here is plain.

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
            "weaver-gate-shell-con-test-{}-{n}",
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

/// shell-con's cgroup, stood in: `cgroup.kill` empty and `cgroup.events`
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
/// shell-con by `SO_PEERCRED`.
fn grant(socket: &Path, tools: &[&str]) -> ShellConGrant {
    ShellConGrant {
        bash: tools
            .contains(&BASH_TOOL)
            .then_some(weaver_types::BashGrant {
                address_space_bytes: 4_294_967_296,
                processes: 1_024,
                open_files: 1_024,
                file_size_bytes: 1_073_741_824,
            }),
        socket: socket.to_path_buf(),
        uid: nix::unistd::getuid().as_raw(),
        python: Some(weaver_types::PythonGrant {
            interpreter: "/opt/weaver/python/bin/python3".into(),
            tree_sha256: "a".repeat(64),
            address_space_bytes: 4_294_967_296,
            processes: 1_024,
            open_files: 1_024,
            file_size_bytes: 1_073_741_824,
        }),
        clock_max_seconds: 240,
        tools: tools
            .iter()
            .map(|name| ToolName((*name).to_string()))
            .collect(),
        answer_bytes: 16_384,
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

/// The `files` line a shell-con sends before the answer of a call that ran,
/// its object one that changed nothing.
fn nothing_changed() -> String {
    format!(
        "{{\"files\":{{\"id\":\"{ID}\",\"count\":0,\"digest\":\"{}\",\"files\":[],\"left_out\":0,\"unread\":0}}}}",
        "e".repeat(64)
    )
}

/// `answer` as a shell-con of the contract sends it: the `files` line first
/// where it is a `result` or a `killed`.
fn with_its_files(answer: String) -> String {
    let ran = answer.starts_with("{\"result\":") || answer.starts_with("{\"killed\":");
    if ran {
        format!("{}\n{answer}", nothing_changed())
    } else {
        answer
    }
}

/// [`stand_in_as_sent`] of a shell-con of the contract ([`with_its_files`]).
fn stand_in(listener: UnixListener, await_cancel: bool, answer: Option<String>) -> Seen {
    stand_in_as_sent(listener, await_cancel, answer.map(with_its_files))
}

/// **The stand-in shell-con**: accepts one connection, reads the request line,
/// then, where `await_cancel`, waits up to two seconds for a cancel line, and
/// writes `answer` (nothing where it is `None`, closing at once), then
/// reports the lines it read and closes.
fn stand_in_as_sent(listener: UnixListener, await_cancel: bool, answer: Option<String>) -> Seen {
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
    grant: ShellConGrant,
}

impl Bench {
    fn new(tools: &[&str], populated: bool) -> Self {
        let scratch = Scratch::new();
        let socket = scratch.0.join("shell-con.sock");
        let (cgroup, cgroup_dir) = stand_in_cgroup(&scratch, populated);
        let grant = grant(&socket, tools);
        Self {
            _scratch: scratch,
            socket,
            cgroup,
            cgroup_dir,
            grant,
        }
    }

    /// A bench granted every tool shell-con has.
    fn all() -> Self {
        Self::new(&SHELL_CON_TOOLS, false)
    }

    fn listen(&self) -> UnixListener {
        UnixListener::bind(&self.socket).expect("the stand-in binds")
    }

    fn dial(&self) -> Dial<'_> {
        Dial {
            grant: &self.grant,
            cgroup: &self.cgroup,
            answer_wait: Duration::from_millis(300),
            files_wait: Duration::from_millis(300),
            loss_bound: Duration::from_millis(300),
            files_bound: Duration::from_millis(100),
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

    /// Whether the call ends the gate once its answer is sent.
    fn ends_gate(&self, execution: &ToolExecution) -> (ToolOutcome, bool) {
        let answer = self
            .call_with(execution, |_| {})
            .expect("the call is answered");
        let ends = answer.ends_gate();
        (answer.outcome, ends)
    }

    fn killed(&self) -> bool {
        std::fs::read(self.cgroup_dir.join("cgroup.kill")).expect("cgroup.kill reads") == b"1"
    }
}

/// The detail of an `Errored`, read as shell-con's shape.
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
fn a_clock_outside_the_range_refuses_with_nothing_dialled() {
    let bench = Bench::all();
    let listener = bench.listen();
    let ceiling = weaver_types::state_flow::SHELL_CON_MAX_CLOCK_MS;
    for clock in [0, ceiling + 1] {
        assert_refused(
            &bench.call(&execution(RUN_PYTHON_TOOL, code("1"), clock)),
            "outside shell-con's range",
        );
    }
    no_dial(&listener);
}

// --- The request line ---------------------------------------------------------

/// **The arguments reach shell-con byte for byte**, whatever they hold: the
/// gate parses none of them. Quotes, an escape of a NUL, a lone surrogate's
/// escape, text that is no JSON at all and 65,000 bytes all go through.
///
/// Perturbations: parse the arguments and write them again, and the spacing
/// and the surrogate are gone; put them in the line unescaped, and it is no
/// JSON.
#[test]
fn the_arguments_reach_shell_con_byte_for_byte() {
    let long = format!("{{\"code\":\"{}\"}}", "x".repeat(65_000 - 11));
    assert_eq!(long.len(), 65_000);
    for tool in SHELL_CON_TOOLS {
        for arguments in [
            "{ \"code\" : \"print(\\\"2\\\")\" }",
            "{\"path\":\"a\",\"content\":\"\\u0000\\n\"}",
            "{\"code\":\"\\ud800\"}",
            "not JSON \" \\ \n\t\u{0}\u{e9}\u{1f600}",
            "",
            &long,
        ] {
            let bench = Bench::all();
            let answer = format!("{{\"result\":{{\"id\":\"{ID}\"}}}}");
            let seen = stand_in(bench.listen(), false, Some(answer));
            bench.call(&ToolExecution {
                name: ToolName(tool.to_string()),
                arguments: arguments.to_string(),
                clock_ms: 5000,
            });
            let lines = seen.recv().expect("the stand-in reports");
            let request: serde_json::Value =
                serde_json::from_str(&lines[0]).expect("one JSON line");
            assert_eq!(
                request,
                serde_json::json!({"call": {
                    "id": ID,
                    "tool": tool,
                    "arguments": arguments,
                    "timeout_ms": 5000,
                }})
            );
        }
    }
}

// --- The dial ---------------------------------------------------------------

/// **A first dial that finds nobody is the loss** (contract section 7): the
/// cgroup is killed, the answer is `shell_con_lost`, and the gate ends.
/// Perturbation: answer it without the kill, as a refusal of the dial.
#[test]
fn a_dial_that_finds_nobody_is_the_loss() {
    let bench = Bench::all();
    let (outcome, ends) = bench.ends_gate(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
    assert_eq!(
        gate_word(&outcome),
        (ID.to_string(), "shell_con_lost".to_string())
    );
    assert!(bench.killed() && ends);
}

/// Perturbation: drop the uid comparison, and the stand-in reads the request.
#[test]
fn a_peer_of_another_uid_answers_shell_con_untrusted_with_nothing_sent() {
    let mut bench = Bench::all();
    bench.grant.uid = bench.grant.uid.wrapping_add(1);
    let seen = stand_in(bench.listen(), false, None);
    let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
    assert_eq!(
        gate_word(&outcome),
        (ID.to_string(), "shell_con_untrusted".to_string())
    );
    assert_eq!(
        seen.recv().expect("the stand-in reports"),
        Vec::<String>::new()
    );
}

// --- The answers carried ------------------------------------------------------

/// shell-con's object crosses as its own text, its members' order and its
/// spelling kept. Perturbation: re-serialize the object, and the order sorts.
#[test]
fn each_kind_crosses_as_the_shell_cons_own_object() {
    let result = format!(
        "{{\"id\":\"{ID}\",\"exit\":0,\"stdout\":\"2\\n\",\"stderr\":\"\",\"stdout_dropped\":0,\"stderr_dropped\":0,\"wall_ms\":41}}"
    );
    let refused = format!("{{\"id\":\"{ID}\",\"word\":\"tool_unknown\",\"detail\":\"no config\"}}");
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
        let bench = Bench::all();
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

/// **The cancel line goes for every call**: the gate knows no tool that runs
/// no program.
///
/// Perturbation: drop the cancel line, or send it for one tool alone, and the
/// stand-in sees one line.
#[test]
fn a_cancel_or_an_interrupt_sends_one_cancel_line_for_every_call() {
    let causes = [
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
    ];
    for (tool, (payload, word, by)) in causes
        .iter()
        .flat_map(|cause| SHELL_CON_TOOLS.map(|tool| (tool, cause.clone())))
    {
        let bench = Bench::all();
        let answer = format!("{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"{word}\",\"wall_ms\":60}}}}");
        let seen = stand_in(bench.listen(), true, Some(answer));
        let outcome = bench
            .call_with(&execution(tool, code("1"), 1000), control(payload))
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

/// **A result that crosses a cancel stands**: shell-con drops the cancel of a
/// call that starts no program, and its answer is the call's.
///
/// Perturbation: take any answer after a cancel line as a kill or a loss, and
/// the write's result is gone.
#[test]
fn a_result_that_crosses_the_cancel_stands() {
    let bench = Bench::all();
    let object = format!("{{\"id\":\"{ID}\",\"path\":\"a.py\",\"bytes\":1}}");
    let seen = stand_in(
        bench.listen(),
        true,
        Some(format!("{{\"result\":{object}}}")),
    );
    let outcome = bench
        .call_with(
            &execution(
                WRITE_FILE_TOOL,
                serde_json::json!({"path": "a.py", "content": "x"}),
                5000,
            ),
            control(Payload::ToolCancel),
        )
        .expect("answered")
        .outcome;
    assert_eq!(seen.recv().expect("the stand-in reports").len(), 2);
    assert_eq!(outcome, ToolOutcome::Result { content: object });
    assert!(!bench.killed());
}

// --- The loss -------------------------------------------------------------------

/// Each way shell-con is lost kills its cgroup before `shell_con_lost`, and
/// the answer ends the gate. Perturbations: answer `shell_con_lost` before the
/// kill, and `cgroup.kill` reads empty; leave `ends_gate` unset, and the gate
/// serves on.
#[test]
fn a_lost_shell_con_is_killed_whole_and_ends_the_gate() {
    let past_bound = format!(
        "{{\"result\":{{\"id\":\"{ID}\",\"stdout\":\"{}\"}}}}",
        "x".repeat(answer_bound(16_384) as usize)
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
        let bench = Bench::all();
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
        let (outcome, ends) = bench.ends_gate(&execution(RUN_PYTHON_TOOL, code("1"), 1));
        assert!(ends, "{why}: the gate ends");
        assert_eq!(
            gate_word(&outcome),
            (ID.to_string(), "shell_con_lost".to_string()),
            "{why}"
        );
        assert!(
            bench.killed(),
            "{why}: shell-con's cgroup is killed before the answer"
        );
        drop(listener);
    }
}

/// **The bound is the number and 1 KiB, and inclusive**: an answer line of
/// exactly the bound's bytes is carried, and one byte more is a loss, at both
/// ends of the range. The line's length past its object is white space
/// outside it, which the object's room does not count.
///
/// Perturbations: compare with `>=`, and the exact line is a loss; read four
/// captures as before, and the longer line is carried.
#[test]
fn a_line_of_the_bound_is_carried_and_one_byte_more_is_a_loss() {
    for number in [1_024u64, 61_440] {
        assert_eq!(answer_bound(number), number + 1_024);
        let object = format!("{{\"id\":\"{ID}\"}}");
        for over in [0usize, 1] {
            let mut bench = Bench::all();
            bench.grant.answer_bytes = number;
            let length = answer_bound(number) as usize + over;
            let pad = " ".repeat(length - format!("{{\"result\":{object}}}").len());
            let answer = format!("{{\"result\":{object}{pad}}}");
            assert_eq!(answer.len(), length);
            let _seen = stand_in(bench.listen(), false, Some(answer));
            let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
            if over == 0 {
                assert_eq!(
                    outcome,
                    ToolOutcome::Result {
                        content: object.clone()
                    }
                );
            } else {
                assert_lost(&bench, &outcome, "a line past the bound");
            }
        }
    }
    assert_eq!(answer_bound(u64::MAX), u64::MAX);
}

/// Perturbation: answer `shell_con_lost` where the cgroup does not empty, and
/// the call is answered.
#[test]
fn a_loss_that_cannot_be_contained_is_left_unanswered() {
    let bench = Bench::new(&[RUN_PYTHON_TOOL, WRITE_FILE_TOOL], true);
    let _seen = stand_in(bench.listen(), false, None);
    let ended = bench.call_with(&execution(RUN_PYTHON_TOOL, code("1"), 1000), |_| {});
    assert!(
        matches!(ended, Err(Unanswered::ShellConUncontained)),
        "{ended:?}"
    );
    assert!(bench.killed());
}

/// No raise of this suite installs a grant, so `execute` meets none: each
/// tool refuses by name with nothing dialled. Perturbation: fall through to a
/// dial with no grant, and there is no socket to answer `Refused`.
#[test]
fn with_no_grant_each_tool_refuses_by_name() {
    let (near, _far) = super::super::tests::pair();
    for tool in SHELL_CON_TOOLS {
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

/// Whether the call was taken as a loss: the word, and the cgroup killed.
fn assert_lost(bench: &Bench, outcome: &ToolOutcome, case: &str) {
    assert_eq!(
        gate_word(outcome).1,
        "shell_con_lost",
        "{case}: {outcome:?}"
    );
    assert!(bench.killed(), "{case}: the cgroup is killed");
}

/// **A `refused` with `id` `null` is shell-con's refusal, not a loss**
/// (contract section 3): its `busy`, `stopping`, `request_too_large` and
/// `request_late` carry no id, and a healthy shell-con that refuses must leave
/// both tools standing. The other three kinds still need the call's id.
/// Perturbation: drop the `null` arm, and each refusal kills shell-con.
#[test]
fn a_refused_with_id_null_is_carried_and_the_shell_con_kept() {
    for word in [
        "busy",
        "stopping",
        "request_too_large",
        "request_late",
        "request_malformed",
    ] {
        let bench = Bench::all();
        let inner = format!("{{\"id\":null,\"word\":\"{word}\",\"detail\":\"not now\"}}");
        let _seen = stand_in(
            bench.listen(),
            false,
            Some(format!("{{\"refused\":{inner}}}")),
        );
        let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
        assert_eq!(outcome, ToolOutcome::Refused { reason: inner }, "{word}");
        assert!(!bench.killed(), "{word}: shell-con is not killed");
    }
    for kind in ["result", "errored", "killed"] {
        let bench = Bench::all();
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
        let bench = Bench::all();
        let _seen = stand_in(bench.listen(), false, Some(answer));
        let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
        assert_lost(&bench, &outcome, case);
    }
}

/// **A `killed` by `cancel` or `unload` must match the cancel line sent**
/// (section 8.2): with no line sent neither word is one, and with one sent the
/// other word is not. Perturbation: key the check on the harness's cause
/// instead of the line, and a flow failure's `unload` is a loss; drop the
/// match, and each case is carried.
#[test]
fn a_killed_by_another_word_than_the_line_sent_is_a_loss() {
    for (payload, word) in [
        (None, "cancel"),
        (None, "unload"),
        (Some(Payload::ToolCancel), "unload"),
        (Some(interrupt(KillCause::Unload)), "cancel"),
    ] {
        let bench = Bench::all();
        let answer = format!("{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"{word}\"}}}}");
        let sent = payload.is_some();
        let seen = stand_in(bench.listen(), sent, Some(answer));
        let execution = execution(RUN_PYTHON_TOOL, code("1"), 5000);
        let outcome = bench
            .call_with(&execution, move |far| {
                if let Some(payload) = payload {
                    control(payload)(far);
                }
            })
            .expect("answered")
            .outcome;
        assert_eq!(
            seen.recv().expect("the stand-in reports").len(),
            if sent { 2 } else { 1 },
            "{word}"
        );
        assert_lost(&bench, &outcome, word);
    }
}

/// **A `killed` by `memory` is carried as it came**, with no line sent and
/// over either cancel line, which shell-con's answer crossed: the cause is
/// shell-con's own, the object is the partial, and shell-con is not lost.
///
/// Perturbations: take `memory` for no word of shell-con's and each is a loss;
/// take it only with no line sent and the two crossings are.
#[test]
fn a_killed_by_memory_is_carried_with_or_without_a_cancel_line() {
    for payload in [
        None,
        Some(Payload::ToolCancel),
        Some(interrupt(KillCause::Unload)),
        Some(interrupt(KillCause::FlowFailure)),
    ] {
        let bench = Bench::all();
        let answer = format!("{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"memory\",\"wall_ms\":60}}}}");
        let sent = payload.is_some();
        let seen = stand_in(bench.listen(), sent, Some(answer));
        let execution = execution(RUN_PYTHON_TOOL, code("1"), 5000);
        let outcome = bench
            .call_with(&execution, move |far| {
                if let Some(payload) = payload {
                    control(payload)(far);
                }
            })
            .expect("answered")
            .outcome;
        assert_eq!(
            seen.recv().expect("the stand-in reports").len(),
            if sent { 2 } else { 1 }
        );
        let ToolOutcome::Killed { by, partial } = outcome else {
            panic!("killed expected, got {outcome:?}");
        };
        assert_eq!(by, KillCause::Memory);
        assert!(partial.is_some_and(|text| text.contains("\"by\":\"memory\"")));
    }
}

/// **An unload, then a flow failure while shell-con answers**, names the
/// flow failure: the loop raises the cause it already holds. Perturbation:
/// drop the loop's raise, and the answer is `Unload`.
#[test]
fn an_unload_then_a_flow_failure_in_the_call_names_the_flow_failure() {
    let bench = Bench::all();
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
        let answer = format!("{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"unload\"}}}}");
        let _ = (&stream).write_all(format!("{}\n", with_its_files(answer)).as_bytes());
    });
    let outcome = bench
        .call_with(
            &execution(RUN_PYTHON_TOOL, code("1"), 1000),
            move |far: &crate::channel::Channel| {
                send_control(far, interrupt(KillCause::Unload));
                let cancel = heard.recv().expect("the cancel line reaches shell-con");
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
    let bench = Bench::all();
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

/// **A shell-con that drips bytes still hears the cancel**: the channel is
/// read on every pass, part of a line held or not. Perturbation: read the
/// channel only while no byte of the answer has come, and the drip runs on to
/// the bound, a loss.
#[test]
fn a_streaming_shell_con_still_hears_the_cancel() {
    let mut bench = Bench::all();
    bench.grant.answer_bytes = 61_440;
    let listener = bench.listen();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("the gate connects");
        stream.set_nonblocking(true).expect("non-blocking");
        let mut heard = Vec::new();
        let mut buffer = [0u8; 4096];
        // The request is the first line; a second is the cancel.
        while heard.iter().filter(|byte| **byte == b'\n').count() < 2 {
            // 64 bytes a millisecond reach the bound in about a second.
            if (&stream).write_all(&[b' '; 64]).is_err() {
                return;
            }
            match (&stream).read(&mut buffer) {
                Ok(0) => return,
                Ok(n) => heard.extend_from_slice(&buffer[..n]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(_) => return,
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        stream.set_nonblocking(false).expect("blocking");
        let answer = format!("{{\"killed\":{{\"id\":\"{ID}\",\"by\":\"cancel\"}}}}");
        let _ = (&stream).write_all(format!("{}\n", with_its_files(answer)).as_bytes());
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

/// **A shell-con whose backlog is full is lost within the wait**, with nothing
/// sent: the connect is bounded. Perturbation: a blocking connect, and the call
/// hangs past the test's five seconds.
#[test]
fn a_shell_con_that_never_accepts_is_lost_within_the_wait() {
    let bench = Bench::all();
    let held = full_backlog(&bench.socket);
    let (tell, answer) = mpsc::channel();
    let started = Instant::now();
    std::thread::spawn(move || {
        let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 100));
        let killed = bench.killed();
        let _ = tell.send((outcome, killed));
    });
    let (outcome, killed) = answer
        .recv_timeout(Duration::from_secs(5))
        .expect("the call is answered within five seconds");
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(gate_word(&outcome).1, "shell_con_lost", "{outcome:?}");
    assert!(killed, "the cgroup is killed");
    drop(held);
}

/// **A cause heard while the connect retries ends the call at once**:
/// `Killed` by the harness's own cause with no partial, nothing sent,
/// nothing killed, for either tool. Perturbation: retry without reading the
/// channel, and each call waits out its clock and the wait, answering
/// `shell_con_lost`.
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
        let bench = Bench::all();
        let held = full_backlog(&bench.socket);
        let started = Instant::now();
        let outcome = bench
            .call_with(&execution(tool, arguments, 3000), control(payload))
            .expect("answered")
            .outcome;
        assert!(started.elapsed() < Duration::from_secs(2), "{by:?} at once");
        assert_eq!(outcome, ToolOutcome::Killed { partial: None, by }, "{tool}");
        assert!(!bench.killed());
        drop(held);
    }
}

// --- The answer's room ----------------------------------------------------------

use super::super::delivery_tests::assert_delivers;
use super::super::fit::tests::{assert_sends, longest_message};

/// The bytes an outcome's text takes as the JSON string the number counts,
/// with the longest words the harness may set before any but a result.
fn as_counted(outcome: &ToolOutcome) -> usize {
    let (text, lead) = match outcome {
        ToolOutcome::Result { content } => (content, 0),
        ToolOutcome::Refused { reason } => (reason, weaver_types::TOOL_ANSWER_LEAD),
        ToolOutcome::Errored { detail } => (detail, weaver_types::TOOL_ANSWER_LEAD),
        ToolOutcome::Killed { partial, .. } => (
            partial.as_ref().expect("a partial"),
            weaver_types::TOOL_ANSWER_LEAD,
        ),
    };
    serde_json::to_string(text).expect("a string").len() + lead
}

/// An object of `kind` with the call's `id` that renders to exactly `room`
/// bytes of the message: a quote in a note costs four.
fn object_of(kind: &str, room: usize) -> String {
    let extra = match kind {
        "refused" | "errored" => ",\"word\":\"w\"",
        "killed" => ",\"by\":\"clock\"",
        _ => "",
    };
    let object = |note: &str| format!("{{ \"id\" : \"{ID}\"{extra},\"note\":\"{note}\"}}");
    let left = room - fit::rendered(&object(""));
    let object = object(&format!(
        "{}{}",
        "\\\"".repeat(left / 4),
        "n".repeat(left % 4)
    ));
    assert_eq!(fit::rendered(&object), room);
    object
}

/// **An answer of exactly the room passes, byte for byte, and one byte more
/// is a loss** (section 8.2), for each kind, at both ends of the range and the
/// default, through the dial. What passes fits its message and crosses it.
///
/// Perturbations: judge the fit with `<`, and the exact one is a loss; leave
/// the harness's words out of a kind's room, and its longer object passes;
/// write the object again, and its spacing is gone.
#[test]
fn an_answer_of_the_room_passes_and_one_byte_more_is_a_loss() {
    for number in [1_024u64, 16_384, 61_440] {
        for kind in ["result", "refused", "errored", "killed"] {
            let lead = if kind == "result" {
                0
            } else {
                weaver_types::TOOL_ANSWER_LEAD
            };
            let room = number as usize - 2 - lead;
            for over in [0usize, 1] {
                let mut bench = Bench::all();
                bench.grant.answer_bytes = number;
                let object = object_of(kind, room + over);
                let line = format!("{{\"{kind}\":{object}}}");
                let _seen = stand_in(bench.listen(), false, Some(line));
                let outcome = bench.call(&execution(RUN_PYTHON_TOOL, code("1"), 1000));
                if over == 1 {
                    assert_lost(&bench, &outcome, kind);
                    assert!(as_counted(&outcome) <= 1_024);
                    assert!(matches!(
                        &outcome,
                        ToolOutcome::Errored { detail } if detail.contains("past the answer's room")
                    ));
                    assert_delivers(outcome);
                    continue;
                }
                let text = match &outcome {
                    ToolOutcome::Result { content } => content,
                    ToolOutcome::Refused { reason } => reason,
                    ToolOutcome::Errored { detail } => detail,
                    ToolOutcome::Killed { partial, .. } => partial.as_ref().expect("a partial"),
                };
                assert_eq!(*text, object, "{kind} at {number}");
                assert_eq!(as_counted(&outcome), number as usize, "{kind}");
                assert!(!bench.killed(), "{kind}: shell-con is kept");
                assert_sends(&outcome);
                assert_delivers(outcome);
            }
        }
    }
}

/// **A killed partial of the room still sends after the flow failure's
/// upgrade**: the message's room is sized for the longest `by`, so what was
/// judged under `unload` holds when `send_answer` rewrites the word.
///
/// Perturbation: size the reserve with `unload`'s own word, and the exact
/// partial renders past the bound once upgraded.
#[test]
fn a_killed_partial_of_the_room_sends_after_the_upgrade() {
    let room = fit::Rooms::of(61_440).led;
    // `unload` is a byte longer than `clock`, so the note is a byte shorter.
    let object = object_of("killed", room - 1).replace("\"by\":\"clock\"", "\"by\":\"unload\"");
    assert_eq!(fit::rendered(&object), room);
    let line = format!("{{\"killed\":{object}}}");
    let rooms = Rooms::of(61_440);
    let outcome = carried(line.as_bytes(), ID, Some("unload"), rooms).expect("carried");
    let upgraded = upgrade(outcome.clone(), Some(KillCause::FlowFailure));
    assert!(matches!(
        upgraded,
        ToolOutcome::Killed {
            by: KillCause::FlowFailure,
            ..
        }
    ));
    assert_sends(&upgraded);
    assert!(longest_message(&upgraded).expect("it renders") <= weaver_types::MAX_ENVELOPE_BYTES);

    // On the channel: the flow failure is heard after the judgment, before
    // the send, and `send_answer` names it.
    let (gate, harness) = super::super::tests::pair();
    send_control(&harness, interrupt(KillCause::FlowFailure));
    super::super::send_answer(
        &gate,
        &exchange(),
        ExecutionAnswer {
            files: None,
            outcome,
            containment_deadline: None,
            ends_gate: false,
        },
        &std::collections::BTreeSet::new(),
    )
    .expect("the upgraded answer is sent");
    assert_eq!(
        harness.recv().expect("one message").payload,
        Payload::ToolAnswer(upgraded)
    );
}

/// **The gate shortens nothing of another's** (contract section 7): an object
/// past its room is a loss however it came to be, its streams long, its one
/// text long, or only its spacing.
///
/// Perturbations: cut or shorten any of them, or write it compactly, and it is
/// carried.
#[test]
fn an_object_past_its_room_is_never_rebuilt() {
    let long = "x".repeat(2_000);
    let id = format!("\"id\":\"{ID}\"");
    for answer in [
        format!("{{\"result\":{{{id},\"stdout\":\"{long}\",\"stdout_dropped\":0}}}}"),
        format!("{{\"result\":{{{id},\"path\":\"{long}\",\"bytes\":1}}}}"),
        format!("{{\"refused\":{{{id},\"word\":\"busy\",\"detail\":\"{long}\"}}}}"),
        format!("{{\"errored\":{{{id},\"word\":\"start_failed\",\"detail\":\"{long}\"}}}}"),
        format!("{{\"result\":{{{}{id}}}}}", " ".repeat(2_000)),
    ] {
        let reason = carried(answer.as_bytes(), ID, None, Rooms::LEAST).expect_err("past the room");
        assert!(
            reason.starts_with(
                "shell-con's answer is out of the contract's shape: it is past the answer's room of "
            ),
            "{reason}"
        );
        assert_sends(&gate_errored(ID, "shell_con_lost", &reason));
    }
}

/// **A loss quotes shell-con's text within the echo bound**, so a long
/// repeated key cannot carry the answer past its message.
///
/// Perturbation: quote the key whole, and the reason is past the bound.
#[test]
fn a_quoted_key_is_held_to_the_echo_bound() {
    let key = serde_json::Value::from("\u{1}".repeat(400)).to_string();
    let answer = format!("{{\"result\":{{\"id\":\"{ID}\",{key}:1,{key}:2}}}}");
    let reason = carried(answer.as_bytes(), ID, None, Rooms::LEAST).expect_err("a repeated key");
    assert!(
        reason.contains("[cut at 256 of 400 octets] repeats"),
        "{reason}"
    );
}

/// **This crate's own words keep to 1,024 whatever is declared** (section
/// 8.2): a `detail` of many escaped characters keeps its start, the bytes
/// gone counted in `detail_dropped`, and its refusals before any dial are
/// within the same.
///
/// Perturbations: answer the object as built, and it passes the number; leave
/// the count out, and the sum fails.
#[test]
fn the_gates_own_words_keep_to_the_least_number() {
    for unit in ["\u{1}", "\"", "\u{e9}"] {
        let detail = unit.repeat(1_000);
        let lost = gate_errored(ID, "shell_con_lost", &detail);
        assert_eq!(
            gate_word(&lost),
            (ID.to_string(), "shell_con_lost".to_string())
        );
        let counted = as_counted(&lost);
        assert!(counted <= 1_024 && counted + 8 > 1_024, "{counted}");
        let ToolOutcome::Errored { detail: own } = &lost else {
            panic!("an error, not {lost:?}");
        };
        let own: serde_json::Value = serde_json::from_str(own).expect("one object");
        let kept = own["detail"].as_str().expect("a string");
        assert!(detail.starts_with(kept) && !kept.is_empty());
        assert_eq!(
            kept.len() as u64 + own["detail_dropped"].as_u64().expect("a count"),
            detail.len() as u64
        );
    }
    let bench = Bench::new(&[RUN_PYTHON_TOOL], false);
    let stray = "\u{1}".repeat(2_000);
    let refused = bench.call(&execution(&stray, code("1"), 1000));
    assert_refused(&refused, "bytes dropped]");
    assert!(as_counted(&refused) <= 1_024, "{}", as_counted(&refused));
}

/// **The gate's own word answers even where its object cannot fit** (section
/// 8.2): an `id` longer than the least bound, which no call has, leaves the
/// `detail` no room, and the call is answered by the same word with a `null`
/// `id` and a fixed `detail`, within the bound.
///
/// Perturbation: expect the fit instead, and the gate panics.
#[test]
fn a_gate_word_that_cannot_fit_is_still_answered() {
    let lost = gate_errored(&"i".repeat(2_000), "shell_con_lost", "why");
    let ToolOutcome::Errored { detail } = &lost else {
        panic!("an error, not {lost:?}");
    };
    let own: serde_json::Value = serde_json::from_str(detail).expect("one object");
    assert_eq!(
        own,
        serde_json::json!({
            "id": null,
            "word": "shell_con_lost",
            "detail": "the gate's own account of this did not fit an answer"
        })
    );
    assert!(as_counted(&lost) <= 1_024, "{}", as_counted(&lost));
}

mod changed;
mod files;

/// **`bash` goes the way `run_python` goes** (`weaver-gate-Spec` section
/// 8.2): its `arguments` cross as they came, on the clock it was sent with,
/// the declared maximum and ceiling included, and shell-con's answer is judged
/// by the same code, so one object is carried or refused alike for both, its
/// members untouched. Without the grant it refuses by name with nothing
/// dialled.
///
/// Perturbations: leave `bash` out of `SHELL_CON_TOOLS`, and the bench is
/// refused; hold its clock under the shell's 60 s, and the request refuses;
/// judge its answer apart, and the two outcomes differ.
#[test]
fn a_bash_call_goes_the_way_a_run_python_call_does() {
    let result = format!(
        "{{\"result\":{{\"id\":\"{ID}\",\"exit\":0,\"stdout\":\"2\\n\",\"stderr\":\"\",\
         \"stdout_dropped\":0,\"stderr_dropped\":0,\"wall_ms\":41}}}}"
    );
    let arguments = "{\"command\":\"echo 2\"}";
    let carried = |tool: &str| {
        let bench = Bench::all();
        let seen = stand_in(bench.listen(), false, Some(result.clone()));
        let outcome = bench.call(&ToolExecution {
            name: ToolName(tool.to_string()),
            arguments: arguments.to_string(),
            clock_ms: 3_600_000,
        });
        // Judged first: a call refused here dials nobody, and the wait for
        // the stand-in would not end.
        assert!(matches!(outcome, ToolOutcome::Result { .. }), "{outcome:?}");
        let lines = seen.recv().expect("the stand-in reports");
        let request: serde_json::Value = serde_json::from_str(&lines[0]).expect("one JSON line");
        assert_eq!(
            request,
            serde_json::json!({"call": {
                "id": ID,
                "tool": tool,
                "arguments": arguments,
                "timeout_ms": 3_600_000,
            }})
        );
        outcome
    };
    let bash = carried(BASH_TOOL);
    assert!(matches!(&bash, ToolOutcome::Result { content } if content.contains("\"wall_ms\":41")));
    assert_eq!(bash, carried(RUN_PYTHON_TOOL));

    let without = Bench::new(&[RUN_PYTHON_TOOL, WRITE_FILE_TOOL], false);
    let listener = without.listen();
    let outcome = without.call(&execution(BASH_TOOL, code("1"), 1000));
    assert_refused(&outcome, "tool-set leaves it out");
    no_dial(&listener);
}
