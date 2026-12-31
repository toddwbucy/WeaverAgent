//! The built binary driven over two `SOCK_SEQPACKET` pairs placed at
//! descriptors 3 and 4, as the worker's fork places them, with the floor's
//! wire types on the harness's side. The harness's own steps are followed:
//! admit, open, generations, then the decode end dropped before the release
//! (`crates/weaver-coordinator/src/lifecycle.rs`, `release_spu`).

use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};

use nix::sys::socket::{AddressFamily, MsgFlags, SockFlag, SockType, recv, send, socketpair};
use weaver_spu_stub::{PATTERN, SIZE_BUDGET};
use weaver_traits::{ContentBlock, Message, Role};
use weaver_types::{
    DECODE_MESSAGE_BOUND, ExchangeId, Generation, LifecycleAnswer, MAX_ENVELOPE_BYTES, Opener,
    OrganEnvelope, Payload, Position, Sampling, SegmentPreamble, SessionId, TokenAnswer,
    TokenDirective, TokenRefusal, TurnKey,
};

const STUB: &str = env!("CARGO_BIN_EXE_weaver-spu-stub");

struct Stub {
    child: Child,
    lifecycle: Option<OwnedFd>,
    decode: Option<OwnedFd>,
    ordinal: u64,
}

fn pair() -> (OwnedFd, OwnedFd) {
    socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("a seqpacket pair")
}

fn spawn() -> Stub {
    let (lifecycle, child_lifecycle) = pair();
    let (decode, child_decode) = pair();
    let (l, d) = (child_lifecycle.as_raw_fd(), child_decode.as_raw_fd());
    let mut command = Command::new(STUB);
    command.args(["--headroom-bytes", "536870912"]);
    // SAFETY: only async-signal-safe calls between fork and exec. Both ends
    // are first copied above 10, so a source already at 3 or 4 is not
    // overwritten by the other's dup2, and dup2 clears close-on-exec on the
    // placed numbers.
    unsafe {
        command.pre_exec(move || {
            let l = libc::fcntl(l, libc::F_DUPFD_CLOEXEC, 10);
            let d = libc::fcntl(d, libc::F_DUPFD_CLOEXEC, 10);
            if l < 0 || d < 0 || libc::dup2(l, 3) < 0 || libc::dup2(d, 4) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = command.spawn().expect("the stub starts");
    drop(child_lifecycle);
    drop(child_decode);
    Stub {
        child,
        lifecycle: Some(lifecycle),
        decode: Some(decode),
        ordinal: 0,
    }
}

fn datagram(end: BorrowedFd<'_>) -> Vec<u8> {
    let mut buffer = vec![0u8; MAX_ENVELOPE_BYTES];
    let read = recv(end.as_raw_fd(), &mut buffer, MsgFlags::MSG_TRUNC).expect("a datagram");
    assert!(
        read <= MAX_ENVELOPE_BYTES,
        "no datagram passes the envelope"
    );
    assert!(read > 0, "the stub closed its end");
    buffer.truncate(read);
    buffer
}

impl Stub {
    fn lifecycle(&self) -> BorrowedFd<'_> {
        self.lifecycle.as_ref().expect("the lifecycle end").as_fd()
    }

    fn decode(&self) -> BorrowedFd<'_> {
        self.decode.as_ref().expect("the decode end").as_fd()
    }

    /// One lifecycle exchange, the answer checked to close the same one.
    fn exchange(&mut self, directive: serde_json::Value) -> Payload {
        self.ordinal += 1;
        let envelope = serde_json::json!({
            "exchange": { "opener": "coordinator", "ordinal": self.ordinal },
            "position": "open",
            "payload": { "kind": "directive", "body": directive },
        });
        let envelope: OrganEnvelope =
            serde_json::from_value(envelope).expect("the directive is the floor's");
        let body = serde_json::to_vec(&envelope).unwrap();
        send(self.lifecycle().as_raw_fd(), &body, MsgFlags::empty()).expect("sends");
        let answer: OrganEnvelope =
            serde_json::from_slice(&datagram(self.lifecycle())).expect("an envelope");
        assert_eq!(
            answer.exchange,
            ExchangeId {
                opener: Opener::Coordinator,
                ordinal: self.ordinal
            }
        );
        assert_eq!(answer.position, Position::Close);
        answer.payload
    }

    fn admit(&mut self) {
        let answered = self.exchange(serde_json::json!({
            "kind": "admit",
            "instruction": { "decoder": {
                "model-binding": { "artifact": "/models/none.gguf", "devices": [0] },
                "residual-readout-election": false,
                "tunable-values": { "context-capacity": 32768.0, "max-tokens-per-turn": 512.0 },
            }},
        }));
        assert_eq!(answered, Payload::Answer(LifecycleAnswer::Admitted));
    }

    fn send_directive(&self, directive: &TokenDirective) {
        let body = serde_json::to_vec(directive).unwrap();
        send(self.decode().as_raw_fd(), &body, MsgFlags::empty()).expect("sends");
    }

    /// One decode message, a segment series reassembled; also its size.
    fn reply(&self) -> (Vec<u8>, usize) {
        let first = datagram(self.decode());
        let value: serde_json::Value = serde_json::from_slice(&first).unwrap_or_default();
        let Some(object) = value.as_object().filter(|o| !o.contains_key("kind")) else {
            let len = first.len();
            return (first, len);
        };
        assert_eq!(object.len(), 2, "a preamble is two members");
        let preamble: SegmentPreamble = serde_json::from_slice(&first).expect("a preamble");
        let bytes = preamble.bytes as usize;
        assert!(bytes > MAX_ENVELOPE_BYTES && bytes <= DECODE_MESSAGE_BOUND);
        assert_eq!(preamble.segments, bytes.div_ceil(MAX_ENVELOPE_BYTES) as u64);
        let mut whole = Vec::with_capacity(bytes);
        for _ in 0..preamble.segments {
            whole.extend_from_slice(&datagram(self.decode()));
        }
        assert_eq!(whole.len(), bytes);
        (whole, bytes)
    }

    fn answer(&self) -> TokenAnswer {
        serde_json::from_slice(&self.reply().0).expect("a decode answer")
    }

    fn open(&self) {
        let session = SessionId("s-1".to_string());
        let system = Message {
            role: Role::System,
            content: vec![ContentBlock::Text {
                text: "You are a stub.".to_string(),
            }],
        };
        self.send_directive(&TokenDirective::Open {
            session: session.clone(),
            messages: vec![system],
            column_ask: false,
        });
        let TokenAnswer::Opened(opened) = self.answer() else {
            panic!("Open answers Opened");
        };
        // The harness's open evidence check, restated
        // (`crates/weaver-coordinator/src/open_evidence.rs`).
        assert_eq!(opened.session, session);
        assert_eq!(opened.terminal_tokens, 1);
        assert!(opened.prefix_tokens <= opened.capacity);
        assert_eq!(opened.capacity, 32_768);
        assert_eq!(opened.generation_limit, 512);
        let request: serde_json::Value = serde_json::from_str(opened.request.get()).unwrap();
        let request = request.as_object().unwrap();
        assert_eq!(request.len(), 2);
        let rendered = request["rendered"].as_str().unwrap();
        assert!(request["template"].is_string());
        let measurement: serde_json::Value =
            serde_json::from_str(opened.measurement.get()).unwrap();
        let measurement = measurement.as_object().unwrap();
        let mut keys: Vec<&str> = measurement.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "adapter",
                "blocks",
                "device",
                "engine",
                "model",
                "prefix_token_ids",
                "weights_hash"
            ]
        );
        assert!(measurement["adapter"].is_null());
        assert_eq!(
            measurement["prefix_token_ids"].as_array().unwrap().len() as u64,
            opened.prefix_tokens
        );
        assert_eq!(
            measurement["blocks"],
            serde_json::json!([{ "label": "identity-prefix", "start": 0, "end": rendered.len() }])
        );
    }

    fn generate(&self, text: &str) -> (Generation, usize) {
        self.send_directive(&TokenDirective::AppendAndGenerate {
            turn: TurnKey("t-1".to_string()),
            delta: vec![Message {
                role: Role::User,
                content: vec![ContentBlock::Text {
                    text: text.to_string(),
                }],
            }],
            tool_schemas: Vec::new(),
            sampling: Sampling {
                temperature: 0.7,
                top_k: 40,
                top_p: 0.95,
                repetition_penalty: 1.1,
                repetition_window: 64,
                seed: 11,
            },
            max_tokens: 512,
            scale: None,
        });
        let (bytes, size) = self.reply();
        let TokenAnswer::Generated(generation) =
            serde_json::from_slice(&bytes).expect("a decode answer")
        else {
            panic!("AppendAndGenerate answers Generated");
        };
        // Each output token's bytes of the emission, which sum to it, as the
        // real SPU's.
        let measurement: serde_json::Value =
            serde_json::from_str(generation.measurement.get()).unwrap();
        assert_eq!(
            measurement["output_token_bytes"],
            serde_json::json!([generation.emission.len()])
        );
        assert_eq!(measurement["output_tokens"].as_array().unwrap().len(), 1);
        (generation, size)
    }

    /// The harness's release: the decode end first, then `Release`, then the
    /// lifecycle end; the stub's exit status.
    fn release(mut self) -> std::process::ExitStatus {
        drop(self.decode.take());
        let answered = self.exchange(serde_json::json!({ "kind": "release" }));
        assert_eq!(answered, Payload::Answer(LifecycleAnswer::Released));
        drop(self.lifecycle.take());
        self.child.wait().expect("the stub is reaped")
    }
}

fn is_pattern(text: &str) -> bool {
    text.bytes().enumerate().all(|(i, b)| b == PATTERN[i % 16])
}

#[test]
fn admit_open_generate_flush_cancel_release() {
    let mut stub = spawn();
    stub.admit();
    stub.open();

    let (one_mib, _) = stub.generate("fill size:1048576 please");
    assert_eq!(one_mib.emission.len(), 1_048_576);
    assert!(is_pattern(&one_mib.emission));
    assert_eq!(one_mib.finish, weaver_types::Finish::Completed);
    assert!(one_mib.content.is_empty());
    assert!(one_mib.resident <= one_mib.capacity);

    let (plain, _) = stub.generate("hello");
    assert_eq!(plain.emission.len(), 64);
    assert!(is_pattern(&plain.emission));

    let (twenty, _) = stub.generate("size:20");
    assert_eq!(twenty.emission, "0123456789abcdef0123");

    let (calling, _) = stub.generate(r#"size:20 call:run_python {"code":"1"}"#);
    let [ContentBlock::ToolCall(call)] = calling.content.as_slice() else {
        panic!("one call: {:?}", calling.content);
    };
    assert_eq!(
        (call.name.as_str(), call.arguments.as_str()),
        ("run_python", r#"{"code":"1"}"#)
    );

    let (capped, frame) = stub.generate("size:99999999");
    assert_eq!(capped.emission.len(), SIZE_BUDGET);
    assert_eq!(SIZE_BUDGET, 8_126_464);
    assert!(is_pattern(&capped.emission));
    assert!(frame <= DECODE_MESSAGE_BOUND);

    let (padded, _) = stub.generate("size:10 request:1000");
    let request: serde_json::Value = serde_json::from_str(padded.request.get()).unwrap();
    let pad = request["pad"].as_str().expect("a pad");
    assert_eq!(pad.len(), 1000);
    assert!(is_pattern(pad));
    assert_eq!(padded.emission.len(), 10);

    stub.send_directive(&TokenDirective::Flush {
        keep: 0,
        scale: None,
    });
    let TokenAnswer::Flushed {
        resident_after,
        scale,
        ..
    } = stub.answer()
    else {
        panic!("Flush answers Flushed");
    };
    assert_eq!(resident_after, 1, "the flush stops at the identity prefix");
    assert_eq!(scale, None);

    stub.send_directive(&TokenDirective::Cancel {
        turn: TurnKey("t-1".to_string()),
    });
    assert_eq!(stub.answer(), TokenAnswer::AtRest);

    stub.send_directive(&TokenDirective::Open {
        session: SessionId("s-2".to_string()),
        messages: Vec::new(),
        column_ask: false,
    });
    let refused: TokenRefusal = serde_json::from_slice(&stub.reply().0).expect("a refusal");
    assert_eq!(refused, TokenRefusal::OutOfOrder);

    let status = stub.release();
    assert_eq!(status.code(), Some(0));
}

#[test]
fn a_lifecycle_closed_before_any_admit_exits_zero() {
    let mut stub = spawn();
    // An answer proves that the entry is behind it: an end closed before that
    // is a worker that has gone, which refuses.
    let _ = stub.exchange(serde_json::json!({ "kind": "release" }));
    drop(stub.decode.take());
    drop(stub.lifecycle.take());
    assert_eq!(stub.child.wait().unwrap().code(), Some(0));
}

#[test]
fn a_release_before_admit_is_out_of_order() {
    let mut stub = spawn();
    let answered = stub.exchange(serde_json::json!({ "kind": "release" }));
    assert_eq!(
        answered,
        Payload::Refusal(weaver_types::LifecycleRefusal::OutOfOrder)
    );
    drop(stub.decode.take());
    drop(stub.lifecycle.take());
    assert_eq!(stub.child.wait().unwrap().code(), Some(0));
}

#[test]
fn an_unknown_parameter_refuses_to_serve() {
    let status = Command::new(STUB)
        .arg("--model")
        .stderr(std::process::Stdio::null())
        .status()
        .expect("the stub runs");
    assert_eq!(status.code(), Some(1));
}

/// **The stub dies with the thread that started it, though both ends stay open
/// and it never reads them again**, as the real SPU does. Perturbation: drop
/// the arming in `die_with_the_worker`.
#[test]
fn the_stub_dies_with_the_thread_that_started_it() {
    use std::os::unix::process::ExitStatusExt;

    let mut stub = std::thread::spawn(|| {
        let mut stub = spawn();
        // An answer proves that the entry is behind it.
        stub.admit();
        stub
    })
    .join()
    .expect("the starting thread");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let status = loop {
        if let Some(status) = stub.child.try_wait().expect("a child of ours") {
            break status;
        }
        if std::time::Instant::now() >= deadline {
            let _ = stub.child.kill();
            let _ = stub.child.wait();
            panic!("the stub outlived the thread that started it");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert_eq!(status.signal(), Some(libc::SIGKILL), "{status:?}");
}
