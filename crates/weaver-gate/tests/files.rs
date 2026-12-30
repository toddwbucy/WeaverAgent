//! conforms: gate-closure-is-death
//!
//! The lay and the save of the agent's files through the running gate, against
//! a stand-in shell-con (`weaver-gate-Spec` section 8.2). The cgroup mount's
//! root stands at descriptor 5 where no kill is reached, and a scratch cgroup
//! where one is.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;

use common::{
    ScratchFile, ScratchTools, ask, bound_receives, instruction, place_inherited, plain_tools,
    scratch, seqpacket_pair, tell, wait_bounded,
};
use nix::sys::socket::{MsgFlags, recv, send};
use weaver_types::{
    ExchangeId, FilesOutcome, FilesWord, LifecycleAnswer, LifecycleDirective, LifecycleRefusal,
    Opener, OrganEnvelope, Payload, Position, ShellConGrant, ToolExecution, ToolName, ToolOutcome,
};

const LIST: &str = "5555555555555555555555555555555555555555555555555555555555555555";

/// The line a gate that lost shell-con writes last.
const LOST: &str = r#"{"fault":"shell_con_lost"}"#;

/// What the stand-in does with one connection: answer with the line, `{id}`
/// standing for the request's, close at once, or hold it open.
#[derive(Clone)]
enum Act {
    Answer(&'static str),
    Close,
    Hold,
}

const LAID: Act = Act::Answer(r#"{"laid":{"id":"{id}","files":0,"bytes":0}}"#);

/// One gate with its stand-in shell-con and its channel.
struct Bench {
    harness: OwnedFd,
    child: Child,
    log: ScratchFile,
    gate: common::Scratch,
    shell_con: common::Scratch,
    /// Each request the stand-in read, with whether the gate's socket stood
    /// then.
    read: mpsc::Receiver<(String, bool)>,
    next: u64,
}

impl Bench {
    /// A gate with `cgroup` at descriptor 5, and a stand-in taking one
    /// connection for each act.
    fn new(name: &str, cgroup: RawFd, acts: Vec<Act>) -> Self {
        let gate = scratch("files", name);
        let shell_con = scratch("files-sc", name);
        let listener = UnixListener::bind(&*shell_con).expect("the stand-in binds");
        let (tell_read, read) = mpsc::channel();
        let bound: PathBuf = gate.to_path_buf();
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for act in acts {
                let (stream, _) = listener.accept().expect("the gate connects");
                let mut line = String::new();
                BufReader::new(&stream)
                    .read_line(&mut line)
                    .expect("a request line");
                let request: serde_json::Value =
                    serde_json::from_str(&line).expect("the request is JSON");
                let id = request
                    .as_object()
                    .and_then(|object| object.values().next())
                    .and_then(|body| body["id"].as_str())
                    .expect("an id")
                    .to_string();
                let _ = tell_read.send((line.trim_end().to_string(), bound.exists()));
                match act {
                    Act::Answer(answer) => {
                        let _ = writeln!(&stream, "{}", answer.replace("{id}", &id));
                    }
                    Act::Close => {}
                    Act::Hold => held.push(stream),
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(30));
        });
        let log = ScratchFile(std::env::temp_dir().join(format!(
            "weaver-gate-files-{}-{name}.log",
            std::process::id()
        )));
        let _ = std::fs::remove_file(&log.0);
        let stderr = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&log.0)
            .expect("a child log file");
        let tools = plain_tools();
        let (harness, child_end) = seqpacket_pair();
        let mut command = Command::new(env!("CARGO_BIN_EXE_weaver-gate"));
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::from(stderr));
        place_inherited(
            &mut command,
            &[child_end.as_raw_fd(), tools.as_raw_fd(), cgroup],
        );
        let child = command.spawn().expect("the binary starts");
        drop(child_end);
        bound_receives(&harness, 20);
        Self {
            harness,
            child,
            log,
            gate,
            shell_con,
            read,
            next: 1,
        }
    }

    fn ordinal(&mut self) -> u64 {
        self.next += 1;
        self.next - 1
    }

    fn directive(&mut self, directive: LifecycleDirective) -> Payload {
        let ordinal = self.ordinal();
        ask(&self.harness, ordinal, directive).payload
    }

    fn raise(&mut self, granted: bool, files: Option<&str>) -> Payload {
        let grant = ShellConGrant {
            bash: None,
            tools: vec![ToolName("run_python".into())],
            socket: self.shell_con.to_path_buf(),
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
            answer_bytes: 16_384,
        };
        let raise = LifecycleDirective::Raise {
            instruction: instruction(),
            socket: self.gate.to_path_buf(),
            shell: None,
            shell_con: granted.then_some(grant),
            files: files.map(str::to_string),
        };
        self.directive(raise)
    }

    /// One exchange the coordinator loop opens with `payload`.
    fn open(&mut self, payload: Payload) -> Payload {
        let envelope = OrganEnvelope {
            exchange: ExchangeId {
                opener: Opener::Coordinator,
                ordinal: self.ordinal(),
            },
            position: Position::Open,
            payload,
        };
        let body = serde_json::to_vec(&envelope).expect("an envelope encodes");
        send(self.harness.as_raw_fd(), &body, MsgFlags::empty()).expect("sent");
        let mut buffer = vec![0u8; weaver_types::MAX_ENVELOPE_BYTES];
        let read = recv(self.harness.as_raw_fd(), &mut buffer, MsgFlags::empty()).expect("answer");
        serde_json::from_slice::<OrganEnvelope>(&buffer[..read])
            .expect("the answer is an envelope")
            .payload
    }

    fn save(&mut self) -> Payload {
        self.open(Payload::FilesSave)
    }

    fn read(&self) -> (String, bool) {
        self.read
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the stand-in read a request")
    }

    /// The gate's exit and everything it wrote, the channel closed first.
    fn end(self) -> (bool, String) {
        let Self {
            harness,
            mut child,
            log,
            ..
        } = self;
        drop(harness);
        let status = wait_bounded(&mut child, 30, "the gate");
        let written = std::fs::read_to_string(&log.0).expect("the log reads");
        (status.success(), written)
    }
}

const SAVED: Act = Act::Answer(
    r#"{"saved":{"id":"{id}","list":"5555555555555555555555555555555555555555555555555555555555555555","files":2,"bytes":9,"skipped":0}}"#,
);

fn saved() -> Payload {
    Payload::FilesSaved(FilesOutcome::Saved {
        list: LIST.into(),
        files: 2,
        bytes: 9,
        skipped: 0,
    })
}

const OUT_OF_ORDER: Payload = Payload::Refusal(LifecycleRefusal::OutOfOrder);

/// **The files are laid before the gate binds** (`weaver-shell-con-Spec`
/// section 12.1, W-I4): at the lay no socket stands, and after `GateReady` it
/// does. Perturbation: lay after the bind.
#[test]
fn the_files_are_laid_before_the_socket_is_bound() {
    for (name, files, written) in [
        ("laid-list", Some(LIST), format!("\"{LIST}\"")),
        ("laid-none", None, "null".to_string()),
    ] {
        let cgroup = plain_tools();
        let mut bench = Bench::new(name, cgroup.as_raw_fd(), vec![LAID]);
        let raised = bench.raise(true, files);
        assert_eq!(raised, Payload::Answer(LifecycleAnswer::GateReady));
        let (line, bound) = bench.read();
        assert!(!bound, "the socket stood at the lay");
        assert_eq!(
            line,
            format!(
                "{{\"lay\":{{\"id\":\"0000000000000001\",\"list\":{written},\"timeout_ms\":120000}}}}"
            )
        );
        assert!(bench.gate.exists());
        bench.end();
    }
}

/// **A lay that fails refuses the raise** by each word shell-con may give, the
/// word on the gate's standard error and no socket bound. Perturbation: bind
/// whatever the lay answered.
#[test]
fn a_lay_that_fails_refuses_the_raise() {
    for word in [
        "store_full",
        "store_failed",
        "list_missing",
        "list_damaged",
        "folder_full",
        "time_out",
    ] {
        let answer: &'static str = Box::leak(
            format!(r#"{{"errored":{{"id":"{{id}}","word":"{word}","detail":"why"}}}}"#)
                .into_boxed_str(),
        );
        let cgroup = plain_tools();
        let mut bench = Bench::new(
            &format!("refused-{word}"),
            cgroup.as_raw_fd(),
            vec![Act::Answer(answer)],
        );
        let raised = bench.raise(true, Some(LIST));
        assert_eq!(
            raised,
            Payload::Refusal(LifecycleRefusal::BoundaryUnverified),
            "{word}"
        );
        assert!(!bench.gate.exists(), "{word}: nothing is bound");
        let (clean, written) = bench.end();
        assert!(clean, "{word}: the gate is not ended by it");
        assert!(
            written.contains(&format!("\"word\":\"{word}\"")),
            "{written}"
        );
        assert!(!written.contains(LOST), "{written}");
    }
}

/// **A save is answered from raised, draining and lowered**, and refused out
/// of order before the raise. Perturbation: answer it from raised alone.
#[test]
fn a_save_is_answered_from_every_position_past_the_raise() {
    let cgroup = plain_tools();
    let mut bench = Bench::new(
        "positions",
        cgroup.as_raw_fd(),
        vec![LAID, SAVED, SAVED, SAVED],
    );
    assert_eq!(bench.save(), OUT_OF_ORDER, "before the raise");
    bench.raise(true, None);
    assert_eq!(bench.save(), saved(), "raised");
    assert_eq!(
        bench.directive(LifecycleDirective::Quiesce),
        Payload::Answer(LifecycleAnswer::GateQuiesced)
    );
    assert_eq!(bench.save(), saved(), "draining");
    assert_eq!(
        bench.directive(LifecycleDirective::Lower),
        Payload::Answer(LifecycleAnswer::GateStopped)
    );
    assert_eq!(bench.save(), saved(), "lowered");
    bench.read();
    let (line, _) = bench.read();
    assert_eq!(
        line,
        "{\"save\":{\"id\":\"0000000000000003\",\"timeout_ms\":120000}}"
    );
    bench.end();
}

/// A gate that holds no shell-con has nothing to save.
#[test]
fn a_save_with_no_shell_con_granted_is_out_of_order() {
    let cgroup = plain_tools();
    let mut bench = Bench::new("ungranted", cgroup.as_raw_fd(), Vec::new());
    bench.raise(false, None);
    assert_eq!(bench.save(), OUT_OF_ORDER);
    bench.end();
}

/// **A save that fails answers its word and the gate serves on.**
#[test]
fn a_save_that_fails_answers_its_word() {
    let cgroup = plain_tools();
    let failed = Act::Answer(r#"{"errored":{"id":"{id}","word":"store_full","detail":"no room"}}"#);
    let mut bench = Bench::new("failed", cgroup.as_raw_fd(), vec![LAID, failed, SAVED]);
    bench.raise(true, None);
    assert_eq!(
        bench.save(),
        Payload::FilesSaved(FilesOutcome::Failed {
            word: FilesWord::StoreFull,
            detail: "no room".into()
        })
    );
    assert_eq!(bench.save(), saved());
    bench.end();
}

/// **The wait of a save hears the channel close**, and the gate ends without
/// waiting out its bound. Perturbation: wait without reading the channel.
#[test]
fn a_channel_closed_during_a_save_ends_the_gate() {
    let cgroup = plain_tools();
    let mut bench = Bench::new("closed", cgroup.as_raw_fd(), vec![LAID, Act::Hold]);
    bench.raise(true, None);
    let ordinal = bench.ordinal();
    let envelope = OrganEnvelope {
        exchange: ExchangeId {
            opener: Opener::Coordinator,
            ordinal,
        },
        position: Position::Open,
        payload: Payload::FilesSave,
    };
    let body = serde_json::to_vec(&envelope).expect("encodes");
    send(bench.harness.as_raw_fd(), &body, MsgFlags::empty()).expect("sent");
    bench.read();
    bench.read();
    let (clean, written) = bench.end();
    assert!(clean, "{written}");
}

/// **A loss that cannot be contained still says the files are gone**: nothing
/// is answered, and the gate's last line is the loss's. The cgroup mount's root
/// has no `cgroup.kill`.
#[test]
fn an_uncontained_loss_ends_with_the_losss_line() {
    let cgroup = plain_tools();
    let mut bench = Bench::new("uncontained", cgroup.as_raw_fd(), vec![LAID, Act::Close]);
    bench.raise(true, None);
    let ordinal = bench.ordinal();
    tell(&bench.harness, ordinal, LifecycleDirective::Observe);
    let mut buffer = vec![0u8; weaver_types::MAX_ENVELOPE_BYTES];
    recv(bench.harness.as_raw_fd(), &mut buffer, MsgFlags::empty()).expect("answered");
    let envelope = OrganEnvelope {
        exchange: ExchangeId {
            opener: Opener::Coordinator,
            ordinal: 9,
        },
        position: Position::Open,
        payload: Payload::FilesSave,
    };
    let body = serde_json::to_vec(&envelope).expect("encodes");
    send(bench.harness.as_raw_fd(), &body, MsgFlags::empty()).expect("sent");
    let read = recv(bench.harness.as_raw_fd(), &mut buffer, MsgFlags::empty()).expect("a read");
    assert_eq!(read, 0, "the gate ends unanswered");
    let (clean, written) = bench.end();
    assert!(!clean);
    assert_eq!(written.lines().last(), Some(LOST), "{written}");
}

/// **shell-con's loss ends the gate, at a call, a save and a lay**
/// (`weaver-shell-con-Spec` section 12.4): the exchange is answered
/// `shell_con_lost`, the gate's last line says so, and it exits with a
/// failure. Perturbations: serve on after the answer; write another line after
/// the loss's.
#[test]
#[ignore = "kills a scratch cgroup: needs a delegated cgroup scope"]
fn tools_a_lost_shell_con_ends_the_gate_at_a_call_a_save_and_a_lay() {
    for case in ["call", "save", "lay"] {
        let cgroup = ScratchTools::new();
        let acts = match case {
            "lay" => vec![Act::Close],
            _ => vec![LAID, Act::Close],
        };
        let mut bench = Bench::new(&format!("lost-{case}"), cgroup.dir.as_raw_fd(), acts);
        let raised = bench.raise(true, None);
        match case {
            "lay" => assert_eq!(
                raised,
                Payload::Refusal(LifecycleRefusal::BoundaryUnverified)
            ),
            "save" => {
                let Payload::FilesSaved(FilesOutcome::Failed { word, .. }) = bench.save() else {
                    panic!("a failed save expected");
                };
                assert_eq!(word, FilesWord::ShellConLost);
            }
            _ => {
                let answer = bench.open(Payload::Tool(ToolExecution {
                    name: ToolName("run_python".into()),
                    arguments: r#"{"code":"1"}"#.into(),
                    clock_ms: 1000,
                }));
                let Payload::ToolAnswer(ToolOutcome::Errored { detail }) = answer else {
                    panic!("the loss expected, got {answer:?}");
                };
                assert!(detail.contains("\"shell_con_lost\""), "{detail}");
            }
        }
        // The gate exits of itself, its channel still open.
        let mut buffer = [0u8; 16];
        let read = recv(bench.harness.as_raw_fd(), &mut buffer, MsgFlags::empty());
        assert_eq!(read, Ok(0), "{case}");
        let (clean, written) = bench.end();
        assert!(!clean, "{case}");
        assert_eq!(written.lines().last(), Some(LOST), "{case}: {written}");
    }
}

/// **No save is answered while an execution is open**: it is out of order, and
/// the call goes on.
#[test]
fn a_save_during_a_call_is_out_of_order() {
    let cgroup = plain_tools();
    let mut bench = Bench::new("open-call", cgroup.as_raw_fd(), vec![LAID, Act::Hold]);
    bench.raise(true, None);
    let call = OrganEnvelope {
        exchange: ExchangeId {
            opener: Opener::Coordinator,
            ordinal: bench.ordinal(),
        },
        position: Position::Open,
        payload: Payload::Tool(ToolExecution {
            name: ToolName("run_python".into()),
            arguments: r#"{"code":"1"}"#.into(),
            clock_ms: 20_000,
        }),
    };
    let body = serde_json::to_vec(&call).expect("encodes");
    send(bench.harness.as_raw_fd(), &body, MsgFlags::empty()).expect("sent");
    bench.read();
    bench.read();
    assert_eq!(bench.save(), OUT_OF_ORDER);
    bench.end();
}
