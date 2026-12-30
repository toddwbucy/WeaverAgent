//! The serve loop's suite. **Every test here is a cgroup instrument**: the
//! start stands the socket only in a delegated cgroup (step 5), so each runs a
//! scratch shell-con on a thread of its own, its `shell-con/` beneath the user
//! manager's delegated scope, `#[ignore]`d and run as
//! `systemd-run --user --scope -p Delegate=yes cargo test -p weaver-shell-con --locked -- --ignored`,
//! and outside a delegated scope it fails naming why, never passing by skip.
//! The judgments themselves are plain tests in `lines/tests.rs`.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::thread::JoinHandleExt;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{COMPARE, compare_time};
use crate::lines::{Answer, By};
use crate::scratch::{Prefix, SHELL_CON_UID, Scratch};

const ID: &str = "0123456789abcdef";

const SAVE: &str = r#"{"save":{"id":"0123456789abcdef","timeout_ms":120000}}"#;

/// shell-con on a thread of its own, returned once it has said `ready`.
fn stand(scratch: &Scratch) -> JoinHandle<(u8, String)> {
    let (read, write) = nix::unistd::pipe2(nix::fcntl::OFlag::O_CLOEXEC).unwrap();
    let (args, exe, layout) = (scratch.argv(), scratch.prefix.exe(), scratch.layout.clone());
    let store = scratch.store_fd();
    let thread = std::thread::spawn(move || {
        let mut log = Vec::new();
        let code = crate::start::run_as(
            &args,
            Some(&exe),
            SHELL_CON_UID,
            layout,
            store,
            Box::new(std::fs::File::from(write)),
            &mut log,
        );
        (code, String::from_utf8(log).unwrap())
    });
    let mut ready = String::new();
    std::fs::File::from(read)
        .read_to_string(&mut ready)
        .unwrap();
    if ready != "ready\n" {
        let (code, log) = thread.join().unwrap();
        panic!("shell-con did not stand: {ready:?}, exit {code}, log {log}");
    }
    thread
}

/// A scratch shell-con standing on a thread of its own.
struct Served {
    scratch: Scratch,
    thread: Option<JoinHandle<(u8, String)>>,
}

impl Served {
    /// A shell-con that stands with its folder laid empty, as after a raise.
    fn new(scratch: Scratch) -> Served {
        let served = Served::unlaid(scratch);
        let laid = served.lay(None);
        assert_eq!(laid["laid"]["files"], 0, "{laid}");
        served
    }

    fn unlaid(scratch: Scratch) -> Served {
        let thread = Some(stand(&scratch));
        Served { scratch, thread }
    }

    /// End this shell-con and stand another over the same store, with a folder
    /// as a new mount gives it: empty. The log of the one ended.
    fn restart(&mut self) -> String {
        let (code, log) = self.term();
        assert_eq!(code, 0, "{log}");
        let work = crate::scratch::Folder(self.scratch.layout.work.clone()).fd_and_forget();
        crate::empty::empty(&work, Instant::now() + Duration::from_secs(10)).unwrap();
        self.thread = Some(stand(&self.scratch));
        log
    }

    fn lay(&self, list: Option<&str>) -> Value {
        let list = list.map_or(Value::Null, Value::from);
        self.ask(&format!(
            r#"{{"lay":{{"id":"{ID}","list":{list},"timeout_ms":120000}}}}"#
        ))
    }

    fn save(&self) -> Value {
        self.ask(SAVE)
    }

    /// Save, and answer the list's sha.
    fn saved(&self) -> String {
        let saved = self.save();
        saved["saved"]["list"]
            .as_str()
            .unwrap_or_else(|| panic!("{saved}"))
            .to_string()
    }

    fn facts(&self) -> Value {
        let line = std::fs::read_to_string(self.scratch.layout.serve.join("files")).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn stored(&self, folder: &str, sha: &str) -> std::path::PathBuf {
        self.scratch.store().join(folder).join(sha)
    }

    fn stood() -> Served {
        Served::new(Scratch::delegated())
    }

    fn connect(&self) -> UnixStream {
        let stream = UnixStream::connect(self.scratch.layout.socket()).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        stream
    }

    /// One line to a new connection, then its one answer. The answer is read
    /// where the write fails too: `busy` is sent and the connection closed
    /// before a line is read.
    fn ask(&self, line: &str) -> Value {
        let mut stream = self.connect();
        let _ = stream.write_all(format!("{line}\n").as_bytes());
        answer(&stream)
    }

    /// [`Served::ask`] again while shell-con answers `busy`, within the
    /// containment's 15 seconds.
    fn ask_past_busy(&self, line: &str) -> Value {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let answer = self.ask(line);
            if answer["refused"]["word"] != "busy" || Instant::now() > deadline {
                return answer;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// `SIGTERM` to shell-con's thread, which holds it blocked, then its end.
    fn term(&mut self) -> (u8, String) {
        let thread = self.thread.take().expect("shell-con stands");
        // SAFETY: a signal to a thread that has not been joined. A shell-con
        // that has already ended answers no signal, and its join stands.
        unsafe { nix::libc::pthread_kill(thread.as_pthread_t(), nix::libc::SIGTERM) };
        thread.join().unwrap()
    }

    fn folder_is_empty(&self, folder: &std::path::Path) -> bool {
        std::fs::read_dir(folder).unwrap().next().is_none()
    }

    fn request_events(&self) -> String {
        std::fs::read_to_string(
            self.scratch
                .cgroup
                .as_ref()
                .unwrap()
                .request()
                .join("cgroup.events"),
        )
        .unwrap()
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        if self.thread.is_some() && !std::thread::panicking() {
            let (code, log) = self.term();
            assert_eq!(code, 0, "{log}");
        } else if self.thread.is_some() {
            let _ = self.term();
        }
    }
}

fn answer(stream: &UnixStream) -> Value {
    answered(stream).1
}

/// A connection's `files` line, where one came, and its answer. **Every
/// `result` and `killed` of a call has its line before it and no other answer
/// has one**, which this holds for every test that reads an answer.
fn answered(stream: &UnixStream) -> (Option<Value>, Value) {
    let mut reader = BufReader::new(stream);
    let mut read = || {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        serde_json::from_str::<Value>(&line).unwrap_or_else(|_| panic!("an answer line: {line:?}"))
    };
    let first = read();
    let (files, answer) = match first.get("files") {
        Some(files) => (Some(files.clone()), read()),
        None => (None, first),
    };
    let ran = answer.get("result").or_else(|| answer.get("killed"));
    assert_eq!(files.is_some(), ran.is_some(), "{files:?} before {answer}");
    if let (Some(files), Some(ran)) = (&files, ran) {
        assert_eq!(files["id"], ran["id"]);
        assert_eq!(files["count"], ran["files_changed"], "{answer}");
    }
    (files, answer)
}

fn run_line(code: &str, timeout_ms: u64) -> String {
    format!(
        r#"{{"call":{{"id":"{ID}","tool":"run_python","arguments":{},"timeout_ms":{timeout_ms}}}}}"#,
        Value::String(serde_json::json!({ "code": code }).to_string())
    )
}

fn bash_line(command: &str, timeout_ms: u64) -> String {
    format!(
        r#"{{"call":{{"id":"{ID}","tool":"bash","arguments":{},"timeout_ms":{timeout_ms}}}}}"#,
        Value::String(serde_json::json!({ "command": command }).to_string())
    )
}

/// A shell-con with `bash` elected, its two files the stand-in's
/// (`src/scratch/stand_in.c`), standing with its folder laid.
fn with_bash(tools: &str) -> Served {
    let mut scratch = Scratch::delegated();
    scratch.elect_bash(tools);
    Served::new(scratch)
}

/// The stand-in's answers to `command`, a line each.
fn told(served: &Served, command: &str) -> Vec<String> {
    let answer = served.ask(&bash_line(command, 30_000));
    let result = &answer["result"];
    assert_eq!(result["exit"], 0, "{answer}");
    result["stdout"]
        .as_str()
        .unwrap_or_else(|| panic!("{answer}"))
        .lines()
        .map(str::to_string)
        .collect()
}

fn write_line(path: &str, content: &str) -> String {
    let arguments = serde_json::json!({"path": path, "content": content}).to_string();
    format!(
        r#"{{"call":{{"id":"{ID}","tool":"write_file","arguments":{},"timeout_ms":5000}}}}"#,
        Value::String(arguments)
    )
}

/// A program that runs until something ends it, having said so.
const SPIN: &str = "import time\nprint('up', flush=True)\nwhile True:\n    time.sleep(0.05)\n";

/// Eight writers that keep the reader from finding stdout empty: each raises
/// the pipe to 1 MiB with `F_SETPIPE_SZ`, which needs no privilege, says on
/// stderr what it holds, then writes 64 KiB at a time until it is killed.
const FLOOD: &str = r#"import fcntl, os, sys
F_SETPIPE_SZ, F_GETPIPE_SZ = 1031, 1032
fcntl.fcntl(1, F_SETPIPE_SZ, 1 << 20)
sys.stderr.write("pipe %d\n" % fcntl.fcntl(1, F_GETPIPE_SZ))
sys.stderr.flush()
data = b"x" * (64 << 10)
for _ in range(15):
    if os.fork() == 0:
        break
while True:
    os.write(1, data)
"#;

/// A request's one answer line, read within `bound`: `None` where none came.
fn answer_within(stream: &UnixStream, bound: Duration) -> Option<Value> {
    stream.set_read_timeout(Some(bound)).unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    if line.starts_with("{\"files\":") {
        line.clear();
        reader.read_line(&mut line).ok()?;
    }
    Some(serde_json::from_str(&line).unwrap_or_else(|_| panic!("an answer line: {line:?}")))
}

/// Wait for a running program's first output: the answer stream is not read
/// before its end, so the test reads the request's cgroup instead.
fn wait_running(served: &Served) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !served.request_events().contains("populated 1") {
        assert!(Instant::now() < deadline, "the request did not start");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(300));
}

#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_program_runs_and_its_answer_follows_the_emptying() {
    let served = Served::stood();
    let code = "import os, sys\nopen(os.environ['TMPDIR'] + '/left', 'w').write('x')\nprint(1 + 1)\nsys.stderr.write('e')\n";
    let result = &served.ask(&run_line(code, 30_000))["result"];
    assert_eq!(result["id"], ID);
    assert_eq!(result["exit"], 0, "{result}");
    assert_eq!(result["stdout"], "2\n");
    assert_eq!(result["stderr"], "e");
    assert_eq!(result["stdout_dropped"], 0);
    assert!(served.folder_is_empty(&served.scratch.layout.tmp));
    assert!(served.request_events().contains("populated 0"));
    let exit = &served.ask(&run_line("raise SystemExit(3)", 30_000))["result"];
    assert_eq!(exit["exit"], 3);
    let own = &served.ask(&run_line(
        "import os, signal\nos.kill(os.getpid(), signal.SIGKILL)",
        30_000,
    ))["result"];
    assert_eq!(own["signal"], 9, "a signal of its own is a result: {own}");
    assert!(own.get("exit").is_none());
    let binary = &served.ask(&run_line(
        "import sys\nsys.stdout.buffer.write(b'\\xff\\x00')",
        30_000,
    ))["result"];
    assert_eq!(binary["stdout_base64"], "/wA=");
}

/// **A request starts with no signal blocked** (contract section 8.3, step
/// 3), though shell-con's own thread holds `SIGTERM`: the program reads an
/// empty mask, and its own child ends on `SIGTERM`, as `terminate()` sends
/// it, before the sleep it stands in is over.
///
/// Perturbation: leave the mask as the fork gives it, and the program reads
/// `SIGTERM` blocked.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_request_starts_with_no_signal_blocked() {
    let served = Served::stood();
    let code = "import os, signal, time\n\
        print(sorted(signal.pthread_sigmask(signal.SIG_BLOCK, [])), flush=True)\n\
        child = os.fork()\n\
        if child == 0: time.sleep(5); os._exit(7)\n\
        os.kill(child, signal.SIGTERM)\n\
        print(os.waitstatus_to_exitcode(os.waitpid(child, 0)[1]))\n";
    let result = &served.ask(&run_line(code, 30_000))["result"];
    assert_eq!(result["stdout"], "[]\n-15\n", "{result}");
}

/// **I2: no answer before the request's cgroup is empty.** Perturbation: drop
/// the kill and the sleeper holds `populated 1` past the answer, or the wait
/// passes its bound.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn no_answer_leaves_before_the_cgroup_is_empty() {
    let served = Served::stood();
    let code = "import os, time\nif os.fork() == 0:\n    time.sleep(120)\nprint('parent')\n";
    let began = Instant::now();
    let result = &served.ask(&run_line(code, 30_000))["result"];
    assert_eq!(result["stdout"], "parent\n", "{result}");
    assert!(
        served.request_events().contains("populated 0"),
        "the sleeper is gone"
    );
    assert!(began.elapsed() < Duration::from_secs(15));
}

#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn the_clock_kills_and_answers_killed_clock() {
    let served = Served::stood();
    let killed = &served.ask(&run_line(SPIN, 1_000))["killed"];
    assert_eq!(killed["by"], "clock", "{killed}");
    assert_eq!(killed["stdout"], "up\n");
    assert!(killed["wall_ms"].as_u64().unwrap() >= 1_000);
    assert!(served.request_events().contains("populated 0"));
}

/// The limit the memory instruments hold `request/` to, as admin holds it,
/// with no swap, and killed whole where `group`.
fn limit_memory(served: &Served, group: bool) {
    let request = served.scratch.cgroup.as_ref().unwrap().request();
    for (file, value) in [
        ("memory.max", "209715200"),
        ("memory.swap.max", "0"),
        ("memory.oom.group", if group { "1" } else { "0" }),
    ] {
        std::fs::write(request.join(file), value).unwrap();
    }
}

fn oom_kills(served: &Served) -> u64 {
    let request = served.scratch.cgroup.as_ref().unwrap().request();
    let events = std::fs::read_to_string(request.join("memory.events")).unwrap();
    crate::cgroup::oom_kills_of(&events).unwrap()
}

/// 400 MiB written, past the instruments' 200 MiB.
const TAKE: &str = "x = b'x' * (400 << 20)\n";

/// **A program past the limit on its memory is killed and answers `killed` by
/// `memory`** (contract section 3), with what it had written, and the next
/// call is served: the count before that call holds the kills before it.
///
/// Perturbations: answer the leader's signal and the first answer is a
/// `result`; compare the count against nothing and the second is `killed`.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_program_past_its_memory_is_killed_by_memory_and_the_next_is_served() {
    let served = Served::stood();
    limit_memory(&served, true);
    let code = format!("print('up', flush=True)\n{TAKE}print('past')");
    let answer = served.ask(&run_line(&code, 60_000));
    let killed = &answer["killed"];
    assert_eq!(killed["by"], "memory", "{answer}");
    assert_eq!(killed["stdout"], "up\n");
    assert!(served.request_events().contains("populated 0"));
    let next = served.ask(&run_line("print('next')", 60_000));
    assert_eq!(next["result"]["stdout"], "next\n", "{next}");
}

/// **At a shortage the program goes before shell-con** (contract section 8.2):
/// the program stands at 1000 while shell-con, which is this process here,
/// stands at 500, before the program, beside it and after it.
///
/// Perturbations: leave out the step to 1000 before the fork, or the step
/// back after it.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_program_stands_before_shell_con_at_a_shortage() {
    let mut scratch = Scratch::delegated();
    scratch.layout.oom_score_adj = "/proc/self/oom_score_adj".into();
    let served = Served::new(scratch);
    let at = |pid: &str| {
        let path = format!("/proc/{pid}/oom_score_adj");
        std::fs::read_to_string(path).unwrap().trim().to_string()
    };
    assert_eq!(at("self"), "500");
    let mut stream = served.connect();
    writeln!(stream, "{}", run_line(SPIN, 3_000)).unwrap();
    let procs = served.scratch.cgroup.as_ref().unwrap().request();
    let until = Instant::now() + Duration::from_secs(10);
    let program = loop {
        let held = std::fs::read_to_string(procs.join("cgroup.procs")).unwrap();
        if let Some(pid) = held.lines().next() {
            break pid.to_string();
        }
        assert!(Instant::now() < until, "no program stands");
        std::thread::sleep(Duration::from_millis(10));
    };
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!((at(&program), at("self")), ("1000".into(), "500".into()));
    assert_eq!(answer(&stream)["killed"]["by"], "clock");
    assert_eq!(at("self"), "500");
}

/// **A kill for memory of a child the program waited for reads `memory`**,
/// though the program then ended by itself: what it did was not what it was
/// written to do.
///
/// Perturbation: read the count only where the leader ended by a signal, and
/// the answer is a `result`.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_child_killed_for_memory_reads_memory_over_the_programs_own_exit() {
    let served = Served::stood();
    limit_memory(&served, false);
    let code = "import os\npid = os.fork()\nif pid == 0:\n    x = b'x' * (400 << 20)\n    \
                os._exit(0)\nos.waitpid(pid, 0)\nprint('parent done')";
    let answer = served.ask(&run_line(code, 60_000));
    assert_eq!(answer["killed"]["by"], "memory", "{answer}");
    assert_eq!(answer["killed"]["stdout"], "parent done\n");
}

/// **A clock that ended the program reads `clock`, though memory was passed
/// before it**: the word shell-con acted on stands.
///
/// Perturbation: let a grown count replace the clock's word.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_clock_after_a_kill_for_memory_reads_clock() {
    let served = Served::stood();
    limit_memory(&served, false);
    let code = format!(
        "import os\npid = os.fork()\nif pid == 0:\n    x = b'x' * (400 << 20)\n    \
         os._exit(0)\nos.waitpid(pid, 0)\n{SPIN}"
    );
    let answer = served.ask(&run_line(&code, 5_000));
    assert_eq!(answer["killed"]["by"], "clock", "{answer}");
    assert_eq!(answer["killed"]["stdout"], "up\n");
    assert!(oom_kills(&served) > 0, "the child was killed for memory");
}

/// **A flood yields to the clock.** The serve loop reads one chunk of each open
/// pipe a wake, so the clock, `SIGTERM`, the cancel and the leader's end are
/// judged between chunks. Three flooding requests each end within 100 ms of
/// their 2 s clock. Perturbation: read each pipe until it is empty, and a
/// request runs on past its clock while its writers keep the pipe full
/// (measured 2.0 to 7.1 s against a 2 s clock).
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_flooding_request_still_ends_by_its_clock() {
    let served = Served::stood();
    for _ in 0..3 {
        let mut stream = served.connect();
        writeln!(stream, "{}", run_line(FLOOD, 2_000)).unwrap();
        let got = answer_within(&stream, Duration::from_secs(30));
        let got = got.unwrap_or_else(|| panic!("no answer 30 s into a 2 s clock"));
        let killed = &got["killed"];
        assert_eq!(killed["by"], "clock", "{got}");
        let wall = killed["wall_ms"].as_u64().unwrap();
        assert!(wall < 2_100, "the request ran {wall} ms on a 2 s clock");
        assert!(
            killed["stderr"].as_str().unwrap().contains("pipe 1048576"),
            "the pipe was not raised: {got}"
        );
        assert!(killed["stdout_dropped"].as_u64().unwrap() > 0, "{got}");
        assert!(served.request_events().contains("populated 0"));
    }
}

/// **A flood yields to `SIGTERM`**: the unload ends a flooding request, then
/// shell-con, within 500 ms, three shell-cons in turn (about 5 ms measured).
/// Perturbation: as above, and the signal waits for the pipe to run empty
/// (measured 12 ms to 11.5 s).
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn sigterm_ends_a_flooding_request() {
    for _ in 0..3 {
        let mut served = Served::stood();
        let mut stream = served.connect();
        writeln!(stream, "{}", run_line(FLOOD, 120_000)).unwrap();
        wait_running(&served);
        let began = Instant::now();
        let (code, log) = served.term();
        let took = began.elapsed();
        assert!(took < Duration::from_millis(500), "SIGTERM took {took:?}");
        let got = answer_within(&stream, Duration::from_secs(30));
        let got = got.unwrap_or_else(|| panic!("no answer after SIGTERM"));
        assert_eq!(got["killed"]["by"], "unload", "{got}");
        assert_eq!(code, 0, "{log}");
        assert!(served.request_events().contains("populated 0"));
    }
}

#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_cancel_brings_the_clock_forward_with_its_by() {
    let served = Served::stood();
    for by in ["cancel", "unload"] {
        let mut stream = served.connect();
        writeln!(stream, "{}", run_line(SPIN, 120_000)).unwrap();
        wait_running(&served);
        writeln!(stream, r#"{{"cancel":{{"id":"{ID}","by":"{by}"}}}}"#).unwrap();
        let killed = &answer(&stream)["killed"];
        assert_eq!(killed["by"], by, "{killed}");
    }
    // A cancel for another id is dropped, and the clock ends the request.
    let mut stream = served.connect();
    writeln!(stream, "{}", run_line(SPIN, 1_500)).unwrap();
    wait_running(&served);
    writeln!(
        stream,
        r#"{{"cancel":{{"id":"fedcba9876543210","by":"cancel"}}}}"#
    )
    .unwrap();
    assert_eq!(answer(&stream)["killed"]["by"], "clock");
}

#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn the_gates_close_ends_the_request_with_no_answer() {
    let served = Served::stood();
    let mut stream = served.connect();
    writeln!(stream, "{}", run_line(SPIN, 120_000)).unwrap();
    wait_running(&served);
    drop(stream);
    // A connect while shell-con still contains the dropped request is
    // answered busy (R3); the next after it is served.
    let next = served.ask_past_busy(&run_line("print('next')", 30_000));
    assert_eq!(next["result"]["stdout"], "next\n", "{next}");
}

/// Perturbation: drop the turn-away and the second connection waits for the
/// first's end, then is served.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_second_connection_is_busy_while_one_runs() {
    let served = Served::stood();
    let mut first = served.connect();
    writeln!(
        first,
        "{}",
        run_line("import time\ntime.sleep(2)\nprint('done')", 30_000)
    )
    .unwrap();
    wait_running(&served);
    let busy = served.ask("{}");
    assert_eq!(busy["refused"]["word"], "busy", "{busy}");
    assert!(busy["refused"]["id"].is_null());
    assert_eq!(answer(&first)["result"]["stdout"], "done\n");
}

#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn no_line_in_ten_seconds_is_request_late() {
    let served = Served::stood();
    let stream = served.connect();
    let began = Instant::now();
    let late = answer(&stream);
    assert_eq!(late["refused"]["word"], "request_late", "{late}");
    assert!(began.elapsed() >= Duration::from_secs(9));
}

/// Every judgment of the line through the client, each with its word.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn the_refusals_reach_the_client_with_their_words() {
    let served = Served::stood();
    let word = |line: &str| {
        served.ask(line)["refused"]["word"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(word("not json"), "request_malformed");
    assert_eq!(word(&run_line("x", 0)), "timeout_refused");
    assert_eq!(
        word(&run_line("x", 1).replace("run_python", "bash")),
        "tool_unknown"
    );
    assert_eq!(
        word(&run_line("x", 1).replace("run_python", "write_file")),
        "arguments_refused"
    );
    assert_eq!(word(&write_line("../x", "x")), "path_refused");
    // A line of exactly the bound is read and judged, and one byte more is
    // refused.
    // The contract's number, written out so the constant is held to it.
    let bound: usize = 66_560;
    for (length, expected) in [
        (bound, "request_malformed"),
        (bound + 1, "request_too_large"),
    ] {
        assert_eq!(word(&"x".repeat(length)), expected, "{length}");
    }
}

/// **A cancel of a call that starts no program changes nothing** (contract
/// section 5): sent with the request, the write is made and its own answer
/// stands.
///
/// Perturbation: judge the bytes after the request line for a write, and the
/// answer is a kill or the path is not written.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_cancel_of_a_write_file_changes_nothing() {
    let served = Served::stood();
    let cancel = format!(r#"{{"cancel":{{"id":"{ID}","by":"cancel"}}}}"#);
    let answer = served.ask(&format!("{}\n{cancel}", write_line("a.txt", "kept\n")));
    assert_eq!(answer["result"]["bytes"], 5, "{answer}");
    let written = served.scratch.layout.work.join("a.txt");
    assert_eq!(std::fs::read_to_string(written).unwrap(), "kept\n");
}

/// **I6: a peer of another uid is closed with nothing sent.** The agent's uid
/// is named as another's, so the suite's own connection is the stranger's.
/// Perturbation: drop the uid check and the line is answered.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn another_uid_is_closed_with_nothing_sent() {
    let mut scratch = Scratch::delegated();
    let other = (nix::unistd::getuid().as_raw() + 1).to_string();
    scratch.set("--agent-uid", &other);
    let served = Served::unlaid(scratch);
    let mut stream = served.connect();
    let _ = writeln!(stream, "{}", run_line("print(1)", 1_000));
    let mut got = Vec::new();
    let _ = stream.read_to_end(&mut got);
    assert!(got.is_empty(), "{:?}", String::from_utf8_lossy(&got));
}

/// **`SIGTERM`**: a running request ends `killed` `unload`, shell-con
/// writes its end line, removes its socket and exits 0.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn sigterm_ends_a_running_request_and_the_shell_con() {
    let mut served = Served::stood();
    let mut stream = served.connect();
    writeln!(stream, "{}", run_line(SPIN, 120_000)).unwrap();
    wait_running(&served);
    let (code, log) = served.term();
    assert_eq!(answer(&stream)["killed"]["by"], "unload");
    assert_eq!(code, 0, "{log}");
    assert!(log.ends_with("weaver-shell-con: end stopping\n"), "{log}");
    assert!(log.starts_with("weaver-shell-con: start abi="), "{log}");
    assert!(!served.scratch.layout.socket().exists());
    assert!(served.request_events().contains("populated 0"));
}

#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn sigterm_while_a_line_is_awaited_answers_stopping() {
    let mut served = Served::stood();
    let stream = served.connect();
    std::thread::sleep(Duration::from_millis(200));
    let (code, _) = served.term();
    assert_eq!(answer(&stream)["refused"]["word"], "stopping");
    assert_eq!(code, 0);
}

#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_written_file_is_read_by_the_next_request() {
    let served = Served::stood();
    let write = write_line("pkg/data.txt", "kept\n");
    let wrote = served.ask(&write);
    assert_eq!(wrote["result"]["bytes"], 5, "{wrote}");
    let read = &served.ask(&run_line(
        "print(open('pkg/data.txt').read(), end='')",
        30_000,
    ))["result"];
    assert_eq!(read["stdout"], "kept\n", "{read}");
}

/// **The wall**: what a request reaches and what it does not (contract
/// section 8.3's layers). Perturbation: drop the request's Landlock step,
/// and what shell-con's own domain grants and the request's does not passes:
/// a read of the request cgroup's `cgroup.events` and a socket bound in the
/// socket's folder (shell-con's domain, which the request inherits, still
/// refuses the rest); drop the filter, and the network socket and `unshare`
/// pass.
///
/// **The scoping and the pathname-socket grant**, judged against listeners the
/// test binds outside both domains: a signal to the request's parent and a
/// connect to an abstract name are refused, and a connect by path succeeds
/// beneath the work folder and `/tmp` alone, refused beneath `/dev/shm` and
/// outside (measured 2026-12-20). A socket the request binds itself is reached
/// beneath `/dev/shm` as well (`own_shm`). Perturbation: drop either scope, or
/// the resolve right's grant or its handling, and its case flips. **The
/// child's steps 3 and 6**: the request leads its own session and holds no
/// descriptor above standard error. Perturbation: drop `setsid`, and it does
/// not lead one.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn the_request_is_walled() {
    use std::os::linux::net::SocketAddrExt;
    let served = Served::stood();
    let outside = crate::scratch::Folder::new("outside");
    // Listeners outside both domains: by path in the request's folders and in
    // one outside them, and one abstract.
    let listening = crate::scratch::Folder::new("listening");
    let by_path = listening.0.join("l.sock");
    let layout = &served.scratch.layout;
    let _listeners: Vec<_> = [&listening.0, &layout.work, &layout.tmp, &layout.shm]
        .into_iter()
        .map(|folder| std::os::unix::net::UnixListener::bind(folder.join("l.sock")).unwrap())
        .collect();
    let name = format!("weaver-shell-con-wall-{}", std::process::id());
    let address = std::os::unix::net::SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
    let _abstract_listener = std::os::unix::net::UnixListener::bind_addr(&address).unwrap();
    // A list that stands, for the program to reach for by its name.
    let list = served.saved();
    assert!(served.stored("lists", &list).exists());
    let code = format!(
        r##"import json, os, socket, subprocess, sys
r = {{}}
def open_fds():
    out = []
    for fd in range(3, 1024):
        try:
            os.fstat(fd)
            out.append(fd)
        except OSError:
            pass
    return out
r["fds"] = open_fds()
r["session_leader"] = os.getsid(0) == os.getpid()
def t(name, f):
    try:
        f()
        r[name] = "ok"
    except Exception as e:
        r[name] = type(e).__name__
def connect_at(folder):
    path = folder + "/c.sock"
    s = socket.socket(socket.AF_UNIX)
    s.bind(path)
    s.listen(1)
    c = socket.socket(socket.AF_UNIX)
    try:
        c.connect(path)
    finally:
        c.close()
        s.close()
        os.unlink(path)
def run_script():
    open("s.sh", "w").write("#!/bin/sh\n")
    os.chmod("s.sh", 0o755)
    subprocess.run(["./s.sh"], check=True)
t("inet", lambda: socket.socket(socket.AF_INET, socket.SOCK_STREAM))
t("inet6", lambda: socket.socket(socket.AF_INET6, socket.SOCK_DGRAM))
t("unix_pair", lambda: socket.socketpair())
t("unshare", lambda: os.unshare(os.CLONE_NEWUSER))
t("proc", lambda: open("/proc/self/status").read())
t("passwd", lambda: open("/etc/passwd").read())
t("serve", lambda: os.listdir({serve:?}))
t("keep", lambda: open({serve:?} + "/keep").read())
t("facts", lambda: open({serve:?} + "/files").read())
t("store", lambda: os.listdir({store:?}))
t("store_lists", lambda: os.listdir({store:?} + "/lists"))
t("store_list", lambda: open({store:?} + "/lists/" + {list:?}).read())
t("store_write", lambda: open({store:?} + "/x", "w").write("x"))
def chmod_held():
    # shell-con's held store, by the one name /proc would give it; a
    # number that shell-con holds nothing at is not found.
    met = set()
    for n in range(3, 256):
        try:
            os.chmod("/proc/%d/fd/%d" % (os.getppid(), n), 0o700)
            met.add("ok")
        except Exception as e:
            met.add(type(e).__name__)
    return sorted(met)
r["store_held"] = chmod_held()
t("cgroup", lambda: os.listdir("/sys/fs/cgroup"))
t("procs", lambda: open({procs:?}, "w").write("0"))
t("events", lambda: open({events:?}).read())
t("bind_serve", lambda: socket.socket(socket.AF_UNIX).bind({serve:?} + "/x.sock"))
t("outside", lambda: open({outside:?} + "/x", "w").write("x"))
t("exec_sh", lambda: subprocess.run(["/bin/sh", "-c", "true"]))
t("exec_work", run_script)
t("exec_self", lambda: subprocess.run([sys.executable, "-c", "pass"], check=True))
t("write_work", lambda: open("w.txt", "w").write("x"))
t("write_tmp", lambda: open(os.environ["TMPDIR"] + "/t", "w").write("x"))
t("urandom", lambda: os.urandom(8))
t("signal_parent", lambda: os.kill(os.getppid(), 0))
t("abstract", lambda: socket.socket(socket.AF_UNIX).connect("\0" + {name:?}))
def connect_to(folder):
    socket.socket(socket.AF_UNIX).connect(folder + "/l.sock")
t("connect_work", lambda: connect_to(os.getcwd()))
t("connect_tmp", lambda: connect_to(os.environ["TMPDIR"]))
t("connect_shm", lambda: connect_to({shm:?}))
t("connect_outside", lambda: socket.socket(socket.AF_UNIX).connect({by_path:?}))
t("own_shm", lambda: connect_at({shm:?}))
print(json.dumps(r, sort_keys=True))
"##,
        name = name,
        shm = served.scratch.layout.shm.display().to_string(),
        by_path = by_path.display().to_string(),
        serve = served.scratch.layout.serve.display().to_string(),
        store = served.scratch.store().display().to_string(),
        list = list,
        procs = served
            .scratch
            .cgroup
            .as_ref()
            .unwrap()
            .top
            .join("shell-con/serve/cgroup.procs")
            .display()
            .to_string(),
        events = served
            .scratch
            .cgroup
            .as_ref()
            .unwrap()
            .request()
            .join("cgroup.events")
            .display()
            .to_string(),
        outside = outside.0.display().to_string(),
    );
    let result = &served.ask(&run_line(&code, 60_000))["result"];
    let stdout = result["stdout"]
        .as_str()
        .unwrap_or_else(|| panic!("{result}"));
    let seen: Value = serde_json::from_str(stdout).unwrap_or_else(|_| panic!("{result}"));
    let expected = serde_json::json!({
        "inet": "PermissionError",
        "inet6": "PermissionError",
        "unix_pair": "ok",
        "unshare": "PermissionError",
        "proc": "PermissionError",
        "passwd": "PermissionError",
        "serve": "PermissionError",
        "keep": "PermissionError",
        "facts": "PermissionError",
        "store": "PermissionError",
        "store_lists": "PermissionError",
        "store_list": "PermissionError",
        "store_write": "PermissionError",
        "store_held": ["FileNotFoundError", "PermissionError"],
        "cgroup": "PermissionError",
        "procs": "PermissionError",
        "events": "PermissionError",
        "bind_serve": "PermissionError",
        "outside": "PermissionError",
        "exec_sh": "PermissionError",
        "exec_work": "PermissionError",
        "exec_self": "ok",
        "write_work": "ok",
        "write_tmp": "ok",
        "urandom": "ok",
        "signal_parent": "PermissionError",
        "abstract": "PermissionError",
        "connect_work": "ok",
        "connect_tmp": "ok",
        "connect_shm": "PermissionError",
        "connect_outside": "PermissionError",
        "own_shm": "ok",
        "fds": [],
        "session_leader": true,
    });
    assert_eq!(seen, expected, "stderr {}", result["stderr"]);
    assert!(std::fs::read_dir(&outside.0).unwrap().next().is_none());
}

/// Perturbation: drop a limit and its read answers shell-con's own.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn the_rlimits_hold_soft_and_hard() {
    let served = Served::stood();
    let code = r#"import json, resource
names = ["RLIMIT_AS", "RLIMIT_NPROC", "RLIMIT_NOFILE", "RLIMIT_FSIZE", "RLIMIT_CORE"]
out = {n: list(resource.getrlimit(getattr(resource, n))) for n in names}
try:
    soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
    resource.setrlimit(resource.RLIMIT_NOFILE, (soft, hard + 1))
    out["raise"] = "ok"
except ValueError:
    out["raise"] = "refused"
print(json.dumps(out))
"#;
    let result = &served.ask(&run_line(code, 30_000))["result"];
    let seen: Value = serde_json::from_str(result["stdout"].as_str().unwrap())
        .unwrap_or_else(|_| panic!("{result}"));
    assert_eq!(
        seen,
        serde_json::json!({
            "RLIMIT_AS": [4294967296u64, 4294967296u64],
            "RLIMIT_NPROC": [4096, 4096],
            "RLIMIT_NOFILE": [1024, 1024],
            "RLIMIT_FSIZE": [1073741824u64, 1073741824u64],
            "RLIMIT_CORE": [0, 0],
            "raise": "refused",
        })
    );
}

/// **A folder the request left closed is emptied, and the next request is
/// served** (section 6, step 5). Perturbation: drop the `fchmodat` and the
/// shell-con exits 1 at the emptying.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn closed_folders_are_emptied_and_the_next_request_served() {
    let served = Served::stood();
    let shm = served.scratch.layout.shm.display().to_string();
    let code = format!(
        "import os\nt = os.environ['TMPDIR']\nfor root in (t, {shm:?}):\n    os.mkdir(root + '/closed')\n    open(root + '/closed/f', 'w').write('x')\n    os.chmod(root + '/closed', 0o000)\n    os.mkdir(root + '/ro')\n    open(root + '/ro/f', 'w').write('x')\n    os.chmod(root + '/ro', 0o555)\nprint('left')\n"
    );
    let left = served.ask(&run_line(&code, 30_000));
    assert_eq!(left["result"]["stdout"], "left\n", "{left}");
    assert!(served.folder_is_empty(&served.scratch.layout.tmp));
    assert!(served.folder_is_empty(&served.scratch.layout.shm));
    assert_eq!(
        served.ask(&run_line("print(2)", 30_000))["result"]["stdout"],
        "2\n"
    );
}

/// **A failed exec is `start_failed`, not a result.** The interpreter's file
/// stands, its row and mode `0644`, so the start passes and the exec fails.
/// Perturbation: close every descriptor at step 6 in place of marking them,
/// and the standard library's report of the exec's failure is lost.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_failed_exec_is_start_failed() {
    let served = Served::new(Scratch::with_prefix(Prefix::with_mode(0o644)));
    let errored = &served.ask(&run_line("print(1)", 30_000))["errored"];
    assert_eq!(errored["word"], "start_failed", "{errored}");
    assert!(
        served.folder_is_empty(&served.scratch.layout.tmp),
        "the code's file is emptied"
    );
}

/// **A change of domain that is refused runs nothing** (contract section 8.3,
/// step 1): shell-con stands in a domain of ours, and the machine's policy holds
/// no `weaver_shell_t` for it, or SELinux is off. The program answers
/// `layer_failed` naming the two rules, its file is emptied, and shell-con serves
/// the next call. A machine that has the module loaded refuses it too, since this
/// suite runs in no domain that may enter that one. Perturbation: go on where the
/// change is refused, and the program runs.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_change_of_domain_that_is_refused_runs_nothing() {
    let scratch = Scratch::delegated();
    std::fs::write(
        &scratch.layout.own_domain,
        "unconfined_u:unconfined_r:weaver_shellcon_t:s0\0",
    )
    .unwrap();
    let served = Served::new(scratch);
    let errored = &served.ask(&run_line("open('ran','w')", 30_000))["errored"];
    assert_eq!(errored["word"], "layer_failed", "{errored}");
    let detail = errored["detail"].as_str().unwrap();
    for rule in [
        "allow weaver_shellcon_t self:process setcurrent",
        "allow weaver_shellcon_t weaver_shell_t:process dyntransition",
    ] {
        assert!(detail.contains(rule), "{detail}");
    }
    assert!(!served.scratch.layout.work.join("ran").exists());
    assert!(served.folder_is_empty(&served.scratch.layout.tmp));
    let written = served.ask(&write_line("a", "x"));
    assert!(written.get("result").is_some(), "{written}");
}

/// **An agent with `write_file` alone stands with no Python tree**, writes, and
/// refuses a `run_python` line as `tool_unknown`, starting nothing
/// (`weaver-shell-con-Spec` sections 3 and 4). Perturbation: judge the tree
/// whatever the vector elects, and shell-con does not stand.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn without_the_config_shell_con_stands_with_no_tree_and_starts_nothing() {
    let mut scratch = Scratch::delegated();
    scratch.without_python();
    assert!(!scratch.prefix.path().join("lib").exists());
    let served = Served::new(scratch);
    let written = served.ask(&write_line("a", "x"));
    assert!(written.get("result").is_some(), "{written}");
    let refused = served.ask(&run_line("print(1)", 5_000));
    assert_eq!(refused["refused"]["word"], "tool_unknown", "{refused}");
    assert!(served.folder_is_empty(&served.scratch.layout.tmp));
    assert!(served.request_events().contains("populated 0"));
}

/// Every entry beneath a folder: its path, its mode, and a file's bytes or a
/// link's target.
fn entries(root: &std::path::Path) -> Vec<(String, u32, Vec<u8>)> {
    use std::os::unix::fs::MetadataExt;
    let mut found = Vec::new();
    let mut left = vec![root.to_path_buf()];
    while let Some(folder) = left.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let meta = std::fs::symlink_metadata(&path).unwrap();
            let held = if meta.is_dir() {
                left.push(path.clone());
                Vec::new()
            } else if meta.is_symlink() {
                std::fs::read_link(&path)
                    .unwrap()
                    .into_os_string()
                    .into_encoded_bytes()
            } else {
                std::fs::read(&path).unwrap()
            };
            let name = path.strip_prefix(root).unwrap().display().to_string();
            found.push((name, meta.mode(), held));
        }
    }
    found.sort();
    found
}

/// **Lay, call, save, and a new shell-con over the same store lays every entry
/// as it was** (section 5). One list has one text, so a save straight after the
/// lay that names the same list says that no path, mode, time, size or content
/// differs.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_new_shell_con_lays_the_saved_list_as_it_was() {
    let mut served = Served::stood();
    let code = "import os\n\
        os.makedirs('a/empty')\n\
        open('a/f', 'w').write('one')\n\
        os.chmod('a/f', 0o700)\n\
        os.symlink('f', 'a/link')\n";
    let ran = served.ask(&run_line(code, 30_000));
    assert_eq!(ran["result"]["exit"], 0, "{ran}");
    let wrote = served.ask(&write_line("b.txt", "two\n"));
    assert!(wrote.get("result").is_some(), "{wrote}");
    let work = served.scratch.layout.work.clone();
    let before = entries(&work);
    let saved = served.save();
    assert_eq!(saved["saved"]["id"], ID, "{saved}");
    assert_eq!(saved["saved"]["files"], 2);
    assert_eq!(saved["saved"]["bytes"], 7);
    assert_eq!(saved["saved"]["skipped"], 0);
    let list = saved["saved"]["list"].as_str().unwrap().to_string();
    assert_eq!(served.facts()["list"], list.as_str());
    assert_eq!(served.facts()["folder"], 7);

    served.restart();
    assert!(entries(&work).is_empty());
    let laid = served.lay(Some(&list));
    assert_eq!(
        laid,
        serde_json::json!({"laid": {"id": ID, "files": 2, "bytes": 7}})
    );
    assert_eq!(served.facts()["list"], list.as_str());
    assert_eq!(served.facts()["folder"], 7);
    assert_eq!(entries(&work), before);
    assert_eq!(served.saved(), list);
    let read = served.ask(&run_line("print(open('a/link').read())", 30_000));
    assert_eq!(read["result"]["stdout"], "one\n", "{read}");
}

/// **A folder the program closed is saved, and comes back closed.** The mode of
/// the folder's own root is no line of the list.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_folder_closed_by_the_program_is_saved() {
    let served = Served::stood();
    let code = "import os\n\
        os.mkdir('in')\n\
        open('in/f', 'w').write('one')\n\
        os.chmod('in', 0)\n\
        os.chmod('.', 0)\n";
    let ran = served.ask(&run_line(code, 30_000));
    assert_eq!(ran["result"]["exit"], 0, "{ran}");
    let saved = served.save();
    assert_eq!(saved["saved"]["files"], 1, "{saved}");
}

/// **A list that `keep` names outlives the tidying of a shell-con that did not
/// lay it**, as an agent whose tool was taken away for a while needs, and one
/// `keep` does not name goes with the contents no other list names. The tidying
/// is done when the lay is answered, so no call waits for it.
///
/// Perturbations: tidy by nothing, and the second lay misses its list; tidy
/// never, and the list `keep` dropped stands.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn keep_says_which_lists_outlive_the_tidying_after_a_lay() {
    let mut served = Served::stood();
    let write = |served: &Served, path: &str, content: &str| {
        let wrote = served.ask_past_busy(&write_line(path, content));
        assert!(wrote.get("result").is_some(), "{wrote}");
    };
    write(&served, "both", "shared");
    write(&served, "f", "one");
    let first = served.saved();
    write(&served, "f", "two");
    let second = served.saved();
    let content = |text: &str| crate::list::Sha::of(text.as_bytes()).to_string();
    let (shared, one) = (content("shared"), content("one"));

    std::fs::write(served.scratch.keep(), format!("{first}\n{second}\n")).unwrap();
    served.restart();
    assert!(served.lay(Some(&second))["laid"].is_object());
    assert!(served.stored("lists", &first).exists());

    served.restart();
    let laid = served.lay(Some(&first));
    assert_eq!(laid["laid"]["files"], 2, "{laid}");

    std::fs::write(served.scratch.keep(), format!("{second}\n")).unwrap();
    served.restart();
    assert!(served.lay(Some(&second))["laid"].is_object());
    assert!(!served.stored("lists", &first).exists());
    assert!(!served.stored("files", &one).exists());
    assert!(served.stored("files", &shared).exists());

    std::fs::write(served.scratch.keep(), b"").unwrap();
    served.restart();
    assert!(served.lay(None)["laid"].is_object());
    assert!(!served.stored("lists", &second).exists());
    assert!(!served.stored("files", &shared).exists());
}

/// **The folder is compared in a shorter time where the agent is unloading**,
/// so the call's answer comes before the coordinator loop gives the gate up
/// (section 13). Perturbation: give every call the same time.
#[test]
fn an_unload_shortens_the_comparison() {
    let killed = |by| Answer::Killed {
        id: ID.to_string(),
        by,
        stdout: Default::default(),
        stderr: Default::default(),
        wall_ms: 0,
    };
    let lower = weaver_floor_number("LOWER_BOUND_MS");
    assert!(compare_time(&killed(By::Unload)).as_millis() * 2 < lower);
    for by in [By::Clock, By::Cancel] {
        assert_eq!(compare_time(&killed(by)), COMPARE);
    }
}

/// A number the floor declares, which this crate does not link.
fn weaver_floor_number(name: &str) -> u128 {
    let wire = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../weaver-types/src/wire.rs"
    ))
    .expect("the floor stands beside this crate");
    wire.split_once(&format!("pub const {name}: u64 = "))
        .and_then(|(_, rest)| rest.split_once(';'))
        .and_then(|(number, _)| number.replace('_', "").parse().ok())
        .expect("the floor declares it")
}

/// **An agent whose tool is taken away and given back finds every file as it
/// was** (section 12). Meanwhile no shell-con stands, and the two save points
/// taken name the list the run was loaded with, so `keep` names it for each.
/// In between a load goes back to an earlier
/// save point, so a shell-con tidies the store with the later one not laid.
///
/// Perturbation: tidy by the first line of `keep` alone, and the last lay
/// answers `list_missing`.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_tool_taken_away_and_given_back_finds_every_file_as_it_was() {
    let mut served = Served::stood();
    let code = "import os\n\
        os.makedirs('a/empty')\n\
        open('a/f', 'w').write('one')\n\
        os.utime('a/f', ns=(1, 1234567890123456789))\n\
        os.symlink('f', 'a/link')\n";
    let ran = served.ask(&run_line(code, 30_000));
    assert_eq!(ran["result"]["exit"], 0, "{ran}");
    let earlier = served.saved();
    let ran = served.ask(&run_line(
        "import os\nopen('b', 'wb').write(bytes(range(256)))\nos.chmod('b', 0o500)\n",
        30_000,
    ));
    assert_eq!(ran["result"]["exit"], 0, "{ran}");
    let work = served.scratch.layout.work.clone();
    let before = entries(&work);
    let held = served.saved();

    let keep = format!("{earlier}\n{held}\n{held}\n{held}\n");
    std::fs::write(served.scratch.keep(), keep).unwrap();
    served.restart();
    assert!(served.lay(Some(&earlier))["laid"].is_object());
    served.restart();
    let laid = served.lay(Some(&held));
    assert_eq!(laid["laid"]["files"], 2, "{laid}");
    assert_eq!(entries(&work), before);
    // One folder has one text, so its times are the same too.
    assert_eq!(served.saved(), held);
}

/// **A call and a save before the lay are refused `not_laid`, and a second lay
/// `already_laid`.** A refused call ran nothing.
///
/// Perturbation: drop either judgment, and its request is served.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn nothing_is_served_before_the_lay_and_one_lay_alone() {
    let served = Served::unlaid(Scratch::delegated());
    for line in [
        run_line("open('ran', 'w')", 30_000),
        write_line("a", "x"),
        SAVE.to_string(),
    ] {
        let refused = served.ask(&line);
        assert_eq!(refused["refused"]["word"], "not_laid", "{refused}");
        assert_eq!(refused["refused"]["id"], ID);
    }
    assert!(served.folder_is_empty(&served.scratch.layout.work));
    assert!(served.lay(None)["laid"].is_object());
    assert_eq!(served.lay(None)["refused"]["word"], "already_laid");
    assert!(served.ask(&write_line("a", "x")).get("result").is_some());
}

/// **A lay that fails leaves shell-con not laid**: a list that is not there,
/// and a content with a flipped byte. The gate ends such a shell-con.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_lay_that_fails_says_its_word_and_leaves_the_folder_not_laid() {
    let mut served = Served::stood();
    assert!(
        served
            .ask(&write_line("f", "bytes"))
            .get("result")
            .is_some()
    );
    let list = served.saved();
    let content = served.stored("files", &crate::list::Sha::of(b"bytes").to_string());
    std::fs::write(&content, b"bytez").unwrap();
    std::fs::write(served.scratch.keep(), format!("{list}\n")).unwrap();
    served.restart();
    for (asked, word) in [("0".repeat(64), "list_missing"), (list, "list_damaged")] {
        let failed = served.lay(Some(&asked));
        assert_eq!(failed["errored"]["word"], word, "{failed}");
        assert_eq!(failed["errored"]["id"], ID);
        assert_eq!(served.save()["refused"]["word"], "not_laid");
    }
}

/// **No program runs while the folder is saved** (W-I3): a call's child that
/// writes for ever is gone when the call is answered, so the save after it
/// meets a still folder.
///
/// Perturbation: drop the request's kill and wait, and the child writes on.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_save_that_follows_a_call_finds_no_process_of_it() {
    let served = Served::stood();
    let code = "import os\n\
        if os.fork() == 0:\n    \
            os.setsid()\n    \
            os.close(1)\n    \
            os.close(2)\n    \
            while True:\n        \
                open('grows', 'a').write('x')\n\
        while not os.path.exists('grows'):\n    \
            pass\n";
    let ran = served.ask(&run_line(code, 30_000));
    assert_eq!(ran["result"]["exit"], 0, "{ran}");
    let first = served.saved();
    assert!(served.request_events().contains("populated 0"));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(served.saved(), first);
}

/// A save is carried through though its client has gone, and shell-con serves
/// the next request.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_client_that_hangs_up_does_not_stop_a_save() {
    let served = Served::stood();
    assert!(served.ask(&write_line("f", "x")).get("result").is_some());
    let mut stream = served.connect();
    writeln!(stream, "{SAVE}").unwrap();
    drop(stream);
    assert!(
        served
            .ask_past_busy(&write_line("g", "y"))
            .get("result")
            .is_some()
    );
    let list = served.facts()["list"].as_str().unwrap().to_string();
    assert!(served.stored("lists", &list).exists());
    assert_eq!(served.facts()["folder"], 1);
}

/// **A facts file that cannot be written is a line in the log and no failure
/// of the save.** A folder stands at its name.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_facts_file_that_cannot_be_written_fails_no_save() {
    let mut served = Served::stood();
    let facts = served.scratch.layout.serve.join("files");
    std::fs::remove_file(&facts).unwrap();
    std::fs::create_dir(&facts).unwrap();
    assert!(served.save()["saved"].is_object());
    let (_, log) = served.term();
    assert!(log.contains("weaver-shell-con: the facts file: "), "{log}");
}

/// A save past `--store-bytes` answers `store_full`, and shell-con serves on.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_save_past_the_stores_limit_is_store_full() {
    let mut scratch = Scratch::delegated();
    scratch.set("--store-bytes", "67108864");
    let served = Served::new(scratch);
    let file = std::fs::File::create(served.scratch.layout.work.join("big")).unwrap();
    file.set_len(70 << 20).unwrap();
    let full = served.save();
    assert_eq!(full["errored"]["word"], "store_full", "{full}");
    assert!(served.ask(&write_line("f", "x")).get("result").is_some());
}

/// The changes a `files` line names, each as `what path`.
fn changed(files: &Value) -> Vec<String> {
    files["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            format!(
                "{} {}",
                entry["what"].as_str().unwrap(),
                entry["path"].as_str().unwrap()
            )
        })
        .collect()
}

/// One request's `files` line and answer.
fn ran(served: &Served, line: &str) -> (Value, Value) {
    let mut stream = served.connect();
    stream.write_all(format!("{line}\n").as_bytes()).unwrap();
    let (files, answer) = answered(&stream);
    (files.unwrap_or(Value::Null), answer)
}

/// **A write's list is its path and the folders made for it**, and a refused
/// write has none. Perturbation: send no line after a write.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_write_names_its_path_in_the_files_line() {
    let served = Served::stood();
    let (files, answer) = ran(&served, &write_line("pkg/a.txt", "kept\n"));
    assert_eq!(changed(&files), ["made pkg", "made pkg/a.txt"]);
    assert_eq!(answer["result"]["files_changed"], 2, "{answer}");
    assert!(answer["result"].get("files_unread").is_none());
    let (files, _) = ran(&served, &write_line("pkg/a.txt", "kept\n"));
    assert_eq!(
        (files["count"].as_u64(), changed(&files).len()),
        (Some(0), 0)
    );
    let (files, answer) = ran(&served, &write_line("pkg", "x"));
    assert_eq!(answer["refused"]["word"], "path_refused");
    assert_eq!(files, Value::Null);
}

/// **A program's list is what it changed**, a killed one's too, and a save
/// changes nothing. A program that writes the same bytes again changes
/// nothing. Perturbation: compare nothing after a program.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_program_names_what_it_changed() {
    let served = Served::stood();
    let (files, _) = ran(&served, &run_line("open('a', 'w').write('one')", 30_000));
    assert_eq!(changed(&files), ["made a"]);
    let (files, _) = ran(
        &served,
        &run_line(
            "import os\nopen('a', 'w').write('one')\nos.utime('a', (0, 0))",
            30_000,
        ),
    );
    assert_eq!(changed(&files), Vec::<String>::new());
    served.saved();
    let (files, answer) = ran(
        &served,
        &run_line(
            "import os, time\nos.rename('a', 'b c')\nwhile True: time.sleep(1)",
            2_000,
        ),
    );
    assert_eq!(answer["killed"]["by"], "clock", "{answer}");
    assert_eq!(changed(&files), ["removed a", "made b%20c"]);
}

/// **The lay's picture is what the first call is compared with**: what was
/// laid and not touched is not listed. Perturbation: take no picture at the
/// lay, and every laid file is listed as made.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn what_was_laid_is_not_listed() {
    let mut served = Served::stood();
    ran(&served, &write_line("laid/a", "x"));
    let list = served.saved();
    served.restart();
    assert!(served.lay(Some(&list))["laid"].is_object());
    let (files, _) = ran(&served, &run_line("open('new', 'w').close()", 30_000));
    assert_eq!(changed(&files), ["made new"]);
}

/// **An agent with `bash` alone stands with no Python tree, and a call runs
/// its command as one argument**: `--noprofile --norc -c -- <command>`, the text
/// whole, with the four variables and `PATH` the folder of names, no socket of
/// any family, and no file written beneath `/tmp`. The start line carries each
/// file's SHA-256 and no tree's.
///
/// Perturbations: write the command to a file, and `/tmp` holds it; give bash
/// the filter that lets `AF_UNIX` through; drop an option or a variable; leave
/// a file's sum off the start line.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn a_command_runs_as_one_argument_with_no_file_and_no_socket() {
    use sha2::{Digest, Sha256};
    let mut scratch = Scratch::delegated();
    scratch.elect_bash("bash");
    scratch.drop_python();
    let mut served = Served::new(scratch);
    let tmp = served.scratch.layout.tmp.display().to_string();
    let command = format!("args\nenv\nsockets\nlist {tmp}\n# \"q\" $x `y` \u{e9}");
    let seen = told(&served, &command);
    let layout = &served.scratch.layout;
    let mut expected = vec!["6 --noprofile --norc -c --".to_string()];
    expected.extend(command.lines().map(str::to_string));
    expected.extend([
        format!("HOME={}", layout.work.display()),
        "LANG=C.UTF-8".to_string(),
        format!("PATH={}", layout.names.display()),
        format!("TMPDIR={tmp}"),
    ]);
    expected.extend(["EACCES", "EACCES", "EACCES", "."].map(str::to_string));
    assert_eq!(seen, expected);
    assert!(served.folder_is_empty(&served.scratch.layout.tmp));
    let sum = |path: std::path::PathBuf| {
        Sha256::digest(std::fs::read(path).unwrap())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    };
    let (bash, busybox) = (
        sum(served.scratch.prefix.bash()),
        sum(served.scratch.prefix.busybox()),
    );
    let (code, log) = served.term();
    assert_eq!(code, 0, "{log}");
    let start = log.lines().next().unwrap();
    assert!(
        start.ends_with(&format!(" bash={bash} busybox={busybox}")),
        "{start}"
    );
    assert!(!start.contains("tree="), "{start}");
}

/// **Neither program can start the other's files or read them**, and both are
/// served by turns by one shell-con (contract section 8.3): each request's
/// domain is built from its own config alone. Each starts its own, so a
/// refusal is the wall's.
///
/// Perturbations: build each request's ruleset from every config, and each
/// starts the other's; leave the folder of names out of bash's, and it does
/// not list it.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn neither_program_can_start_or_read_the_others() {
    let served = with_bash("run_python,bash,write_file");
    let prefix = &served.scratch.prefix;
    let (bash, busybox) = (prefix.bash(), prefix.busybox());
    let interpreter = prefix.interpreter();
    let tree = prefix.path().join(crate::config::TREE);
    let names = &served.scratch.layout.names;
    let code = format!(
        r#"import os, subprocess, sys
def t(name, f):
    try:
        f()
        print(name, "ok")
    except Exception as e:
        print(name, type(e).__name__)
for path in [{bash:?}, {busybox:?}]:
    t("start", lambda: subprocess.run([path], check=True))
    t("read", lambda: open(path, "rb").read())
t("names", lambda: os.listdir({names:?}))
t("by name", lambda: subprocess.run([{names:?} + "/bash"], check=True))
t("own", lambda: subprocess.run([sys.executable, "-c", "pass"], check=True))
"#
    );
    let asked = format!(
        "exec {interpreter}\nread {interpreter}\nlist {tree}\nlist {tree}/bin\n\
         exec {bash}\nexec {busybox}\nexec {names}/sh\nread {busybox}\nlist {names}",
        interpreter = interpreter.display(),
        tree = tree.display(),
        bash = bash.display(),
        busybox = busybox.display(),
        names = names.display(),
    );
    for turn in 0..2 {
        let answer = served.ask(&run_line(&code, 30_000));
        assert_eq!(
            answer["result"]["stdout"],
            "start PermissionError\nread PermissionError\n\
             start PermissionError\nread PermissionError\n\
             names PermissionError\nby name PermissionError\nown ok\n",
            "turn {turn}: {answer}"
        );
        assert_eq!(
            told(&served, &asked),
            [
                "EACCES",
                "EACCES",
                "EACCES",
                "EACCES",
                "ran",
                "ran",
                "ran",
                "ok",
                "bash sh ."
            ],
            "turn {turn}"
        );
    }
}

/// **Each program runs under its own limits**, soft and hard alike: the two
/// configs' numbers differ, and each request reads its own.
///
/// Perturbation: give either config the other's limits.
#[test]
#[ignore = "a cgroup instrument: run under a delegated scope"]
fn each_program_runs_under_its_own_limits() {
    let served = with_bash("run_python,bash");
    let code = "import resource as r\n\
        for n in (r.RLIMIT_AS, r.RLIMIT_NPROC, r.RLIMIT_NOFILE, r.RLIMIT_FSIZE):\n\
        \x20   print('%d/%d' % r.getrlimit(n), end=' ')\n\
        print()\n";
    let python = served.ask(&run_line(code, 30_000));
    assert_eq!(
        python["result"]["stdout"],
        "4294967296/4294967296 4096/4096 1024/1024 1073741824/1073741824 \n",
        "{python}"
    );
    assert_eq!(
        told(&served, "limits"),
        ["2147483648/2147483648 2048/2048 512/512 536870912/536870912 "]
    );
}
