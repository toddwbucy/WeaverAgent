//! Test-only: the loop relay's suite (#118), against `weaver-coordinator-loop-contract`.
//! The far end of a `SOCK_SEQPACKET` pair plays the loop, frame by frame, in a scoped
//! thread, and a stand-in seat records every call the relay makes.

use super::*;
use crate::engine::{Consulted, Delivered, Generated, Halt};
use crate::state::{ReadAnswer, RunShape};
use crate::state_change::{Changed, StateChanged};
use nix::sys::socket::{AddressFamily, Shutdown, SockFlag, SockType, shutdown, socketpair};
use std::cell::RefCell;
use std::rc::Rc;
use std::thread;
use weaver_types::{DECODE_MESSAGE_BOUND, TokenRefusal, TurnKey};

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const PREFIX: &str = "weaver-coordinator: the loop relay broke: ";
const HELLO_PREFIX: &str = "weaver-coordinator: the loop relay refused the loop's hello: ";

// ---- The reasons, read back.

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

impl Lines {
    fn text(&self) -> String {
        String::from_utf8(self.0.borrow().clone()).expect("ASCII reasons")
    }
}

// ---- The loop's end.

struct Far {
    end: OwnedFd,
}

impl Far {
    fn send(&self, text: &str) {
        self.send_bytes(text.as_bytes());
    }
    fn send_bytes(&self, bytes: &[u8]) {
        let slices = [IoSlice::new(bytes)];
        sendmsg::<()>(
            self.end.as_raw_fd(),
            &slices,
            &[],
            MsgFlags::MSG_NOSIGNAL,
            None,
        )
        .expect("the loop's send");
    }
    /// One raw message, or None after `ms` or at end of file.
    fn raw(&self, ms: u16) -> Option<Vec<u8>> {
        let mut fds = [PollFd::new(self.end.as_fd(), PollFlags::POLLIN)];
        if poll(&mut fds, ms).ok()? == 0 {
            return None;
        }
        let mut buffer = vec![0u8; 2 * MAX_ENVELOPE_BYTES];
        let mut slices = [IoSliceMut::new(&mut buffer)];
        let read = recvmsg::<()>(
            self.end.as_raw_fd(),
            &mut slices,
            None,
            MsgFlags::MSG_DONTWAIT,
        )
        .ok()?
        .bytes;
        if read == 0 {
            return None;
        }
        buffer.truncate(read);
        Some(buffer)
    }
    /// One frame, its series reassembled, with the count of messages it took.
    fn frame_counted(&self) -> Option<(Value, usize)> {
        let first = self.raw(3000)?;
        let value: Value = serde_json::from_slice(&first).ok()?;
        if value.get("kind").is_some() {
            return Some((value, 1));
        }
        let segments = value["segments"].as_u64()? as usize;
        let mut whole = Vec::new();
        for _ in 0..segments {
            whole.extend_from_slice(&self.raw(3000)?);
        }
        Some((serde_json::from_slice(&whole).ok()?, 1 + segments))
    }
    fn frame(&self) -> Option<Value> {
        self.frame_counted().map(|(value, _)| value)
    }
    fn ask(&self, pass: u64, tag: u64, name: &str, extra: &str) {
        self.send(&format!(
            r#"{{"kind":"ask","pass":{pass},"tag":{tag},"ask":"{name}"{extra}}}"#
        ));
    }
    /// One decode of `text` as a user message under `tag`, with the load's
    /// sampling and adapter.
    fn decode(&self, pass: u64, tag: u64, text: &str) {
        let delta = json!([{"role": "user", "content": [{"type": "text", "text": text}]}]);
        self.send(&format!(
            r#"{{"kind":"ask","pass":{pass},"tag":{tag},"ask":"decode","delta":{delta},"sampling":null,"adapter":null,"scale":null}}"#
        ));
    }
    /// `end` under `tag` with `reply` as written.
    fn end(&self, pass: u64, tag: u64, reply: &str) {
        self.send(&format!(
            r#"{{"kind":"ask","pass":{pass},"tag":{tag},"ask":"end","reply":{reply}}}"#
        ));
    }
    /// The loop of one decode: a decode under `tag`, its return read, and the
    /// `end` naming it under `tag + 1`.
    fn turn(&self, pass: u64, tag: u64, text: &str) {
        self.decode(pass, tag, text);
        let back = self.frame().expect("the decode's return");
        let n = back["value"]["decode"]
            .as_u64()
            .expect("the decode's index");
        self.end(pass, tag + 1, &format!(r#"{{"decode":{n}}}"#));
    }
    fn refuse(&self, pass: u64) {
        self.send(&format!(r#"{{"kind":"refuse","pass":{pass}}}"#));
    }
    /// After `ms` the loop's side shuts its end, so a relay that waits past its
    /// bound ends with another reason instead of waiting for good.
    fn close_after(&self, ms: u64) {
        thread::sleep(Duration::from_millis(ms));
        let _ = shutdown(self.end.as_raw_fd(), Shutdown::Both);
    }
}

fn hello_text() -> String {
    format!(r#"{{"kind":"hello","version":"weaver-loop/8","wires_sha256":"{DIGEST}"}}"#)
}

fn quick() -> Bounds {
    Bounds {
        hello: Duration::from_millis(400),
        pass: Duration::from_millis(400),
        stop: Duration::from_millis(100),
        asks: LOOP_PASS_ASKS,
        decodes: weaver_types::laid_loop::DECODES_DEFAULT,
        consults: weaver_types::laid_loop::CONSULTS_DEFAULT,
    }
}

/// The contract's bounds, for the tests that do not wait for a bound to pass: a loaded
/// machine slows their round trips, and only the tests of the bound need a short one.
fn wide() -> Bounds {
    Bounds::contract(weaver_types::laid_loop::DECODES_DEFAULT)
}

fn pair() -> (OwnedFd, Far) {
    let (near, far) = socketpair(
        AddressFamily::Unix,
        SockType::SeqPacket,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .expect("pair");
    (near, Far { end: far })
}

/// A relay that has read a good `hello`, its far end, and its reasons.
fn made(bounds: Bounds) -> (LoopRelay<Lines>, Far, Lines) {
    let (near, far) = pair();
    far.send(&hello_text());
    let lines = Lines::default();
    let relay = LoopRelay::make_bounded(near, DIGEST, lines.clone(), bounds).expect("made");
    (relay, far, lines)
}

/// One pass, the loop's side scripted in a scoped thread.
fn drive<T: Send>(
    relay: &mut LoopRelay<Lines>,
    far: &Far,
    seat: &mut Stand,
    text: &str,
    script: impl FnOnce(&Far) -> T + Send,
) -> (Result<TurnOutcome, TurnError>, T) {
    thread::scope(|scope| {
        let loop_side = scope.spawn(|| script(far));
        let result = relay.pass(seat, text);
        (result, loop_side.join().expect("the loop's side"))
    })
}

/// A break of an open pass, or one standing before it.
fn broke(result: &Result<TurnOutcome, TurnError>) -> bool {
    matches!(result, Err(TurnError::LoopBroken { .. }))
}

fn lost(result: &Result<TurnOutcome, TurnError>) -> bool {
    matches!(result, Err(TurnError::ChannelLost))
}

/// The loop's refusal: the turn's outcome, closed stopped by the loop.
fn refused(result: &Result<TurnOutcome, TurnError>) -> bool {
    matches!(result, Ok(outcome) if outcome.delivered == Delivered::LoopRefused)
}

// ---- The stand-in seat.

#[derive(Debug, Clone, PartialEq)]
enum Call {
    /// The request the relay opened the pass with.
    Open(String),
    Flush(u64),
    Recall(Option<u64>),
    Shape,
    /// A write's key and the value's spelling.
    Write(String, String),
    /// A read's key.
    Read(String),
    /// A query's name and its `params` as the relay spelled them.
    Query(String, String),
    Change(String, Vec<(String, Strict)>),
    /// The delta's messages, the step's sampling and its adapter.
    Decode(
        Vec<(String, Vec<String>)>,
        Option<StepSampling>,
        Option<String>,
    ),
    /// The name asked, the messages and the step's sampling.
    Consult(String, Vec<(String, Vec<String>)>, Option<StepSampling>),
    Close(PassEnd),
}

/// How the stand-in answers a decode: a generation, or the halt it names.
#[derive(Clone, Copy)]
enum Answer {
    Done,
    Halt(Halt),
}

/// One `loop.ask` the relay asked the seat to record.
#[derive(Debug, Clone, PartialEq)]
struct Asked {
    ask: String,
    tag: u64,
    arguments: Value,
    value: Value,
    /// The arguments and the value as the relay rendered them, byte for byte.
    rendered: (String, String),
    /// The write a found read answered, as the relay handed it.
    written: Option<weaver_trace::Written>,
    /// A query's mark, as the relay handed it.
    origin: Option<weaver_trace::Origin>,
}

/// The seat's reads take `&self`, so they are told apart by their answers;
/// its asks record their arguments. It holds the pass's halt as the engine
/// does: once a decode answers a halt, every later decode answers it too.
struct Stand {
    calls: Vec<Call>,
    /// The reads, which take `&self`, by name in the order the relay made them.
    reads: RefCell<Vec<&'static str>>,
    /// Each `loop.ask`, in order.
    asked: Vec<Asked>,
    seated: bool,
    first_turn: bool,
    fullness: Option<(u64, u64)>,
    flush: Option<(u64, u64)>,
    recall: Option<Vec<Recalled>>,
    shape: Option<SessionShape>,
    answer: Answer,
    /// The pass's halt, sticky.
    halt: Option<Halt>,
    /// A halt the harness hears in the relay's first wait on the loop, as a
    /// stop directive heard there halts the pass.
    halt_on_wait: Option<Halt>,
    /// The answered ask, from 1, after which a stop directive is heard.
    stop_at_ask: Option<u64>,
    /// The relay's waits on the loop through the seat.
    waits: usize,
    decodes: u64,
    /// What a consult comes to on an open pass.
    consult: Consulted,
    /// Time the seat takes in `consult`, which is the model's and not the
    /// loop's.
    consult_takes: Duration,
    /// Time the seat takes in `seated`, which is the harness's and not the loop's.
    slow: Duration,
    /// What a `recall`, a `shape` and a `read` take, answered or not.
    state_takes: Duration,
    /// Whether each generation answers as one a held graceful leave cut.
    cut: bool,
    /// Time the harness spends on a wake of its own in the relay's first
    /// wait on the loop, which is the harness's and not the loop's.
    heard_for: Duration,
    /// Whether the record refuses every `loop.ask`, as a latched one does.
    refuse_record: bool,
    /// Whether a `write`'s `state.write` is refused by the record, as a
    /// latched one refuses it.
    refuse_write: bool,
    /// Whether a `read` finds the member silent.
    silent_member: bool,
    /// What a change comes to.
    change: Changed,
    /// What a `query` answers, `None` the member's silence.
    query: Option<QueryAnswer>,
    /// Time the seat takes in `query`, which the pass's bound counts.
    query_takes: Duration,
    /// The scale each `fullness`, `flush` and `decode` reached the seat with,
    /// by ask, in order.
    scales: RefCell<Vec<(&'static str, Option<f32>)>>,
}

fn stand() -> Stand {
    Stand {
        scales: RefCell::new(Vec::new()),
        calls: Vec::new(),
        reads: RefCell::new(Vec::new()),
        asked: Vec::new(),
        seated: true,
        first_turn: false,
        fullness: Some((7, 100)),
        flush: Some((50, 3)),
        recall: Some(vec![Recalled {
            kind: "message.user".to_string(),
            run: "r-1".to_string(),
            turn: Some("t-2".to_string()),
            sequence: "9".to_string(),
            pairs: vec![(
                "content".to_string(),
                r#"[{"type":"text","text":"hi"}]"#.to_string(),
            )],
        }]),
        shape: Some(SessionShape {
            runs: vec![RunShape {
                run: "r-1".to_string(),
                kinds: vec![("turn.closed".to_string(), 3), ("load".to_string(), 1)],
            }],
        }),
        answer: Answer::Done,
        query: Some(QueryAnswer::Answered {
            value: serde_json::value::RawValue::from_string(
                r#"{"columns":["value"],"rows":[[{"b":1,"a":2}]],"more":false}"#.to_string(),
            )
            .expect("a value"),
            origin: Some(AnswerOrigin::Held(weaver_trace::Origin::Model)),
        }),
        query_takes: Duration::ZERO,
        halt: None,
        halt_on_wait: None,
        stop_at_ask: None,
        waits: 0,
        decodes: 0,
        consult: Consulted::Answered {
            text: "another's answer".to_string(),
            finish: weaver_types::Finish::Length,
        },
        consult_takes: Duration::ZERO,
        slow: Duration::ZERO,
        state_takes: Duration::ZERO,
        cut: false,
        heard_for: Duration::ZERO,
        refuse_record: false,
        refuse_write: false,
        silent_member: false,
        change: StateChanged::Landed.into(),
    }
}

fn key() -> TurnKey {
    TurnKey("t-1".to_string())
}

fn outcome(delivered: Delivered, emission: &str, aborted: bool) -> TurnOutcome {
    TurnOutcome {
        delivered,
        turn: key(),
        emission: emission.to_string(),
        stopped: false,
        aborted,
        truncated: false,
        cut_at_capacity: false,
        unrecovered: Vec::new(),
    }
}

fn the_report() -> weaver_types::FaultReport {
    serde_json::from_str(r#"{"case":"listener_lost","account":{}}"#).expect("a report")
}

fn messages_of(delta: &[Message]) -> Vec<(String, Vec<String>)> {
    delta
        .iter()
        .map(|message| {
            let role = match message.role {
                Role::System => "system",
                Role::User => "user",
                _ => "other",
            };
            let texts = message
                .content
                .iter()
                .map(|block| match block {
                    ContentBlock::Text { text } => text.clone(),
                    _ => "(other)".to_string(),
                })
                .collect();
            (role.to_string(), texts)
        })
        .collect()
}

impl Seat for Stand {
    fn first_turn(&self) -> bool {
        self.reads.borrow_mut().push("first_turn");
        self.first_turn
    }
    fn seated(&self) -> bool {
        self.reads.borrow_mut().push("seated");
        thread::sleep(self.slow);
        self.seated
    }
    fn fullness(&self, scale: Option<f32>) -> Option<(u64, u64)> {
        self.reads.borrow_mut().push("fullness");
        self.scales.borrow_mut().push(("fullness", scale));
        self.fullness
    }
    fn prefix(&self, scale: Option<f32>) -> u64 {
        self.scales.borrow_mut().push(("prefix", scale));
        3
    }
    fn flush(&mut self, keep: u64, scale: Option<f32>) -> Option<(u64, u64)> {
        self.calls.push(Call::Flush(keep));
        self.scales.borrow_mut().push(("flush", scale));
        self.flush
    }
    fn recall(&mut self, last_turns: Option<u64>) -> Option<Vec<Recalled>> {
        self.calls.push(Call::Recall(last_turns));
        thread::sleep(self.state_takes);
        self.recall.clone()
    }
    fn session_shape(&mut self) -> Option<SessionShape> {
        self.calls.push(Call::Shape);
        thread::sleep(self.state_takes);
        self.shape.clone()
    }
    // **The stand-in holds what it was written**: a read answers the newest
    // write of its key among the seat's calls, spliced, as the member does.
    fn write(&mut self, key: &str, value: &serde_json::value::RawValue) -> Option<bool> {
        self.calls
            .push(Call::Write(key.to_string(), value.get().to_string()));
        if self.refuse_write {
            self.halt.get_or_insert(Halt::Lost);
            return None;
        }
        Some(true)
    }
    fn read(&mut self, key: &str) -> Option<ReadAnswer> {
        let newest = self.calls.iter().rev().find_map(|call| match call {
            Call::Write(k, v) if k == key => Some(v.clone()),
            _ => None,
        });
        self.calls.push(Call::Read(key.to_string()));
        thread::sleep(self.state_takes);
        if self.silent_member {
            return None;
        }
        Some(match newest {
            Some(value) => ReadAnswer::Found {
                value: serde_json::value::RawValue::from_string(value).expect("a written value"),
                written: weaver_trace::Written {
                    run: "r-1".into(),
                    sequence: 7,
                    landed: Some(3),
                },
            },
            None => ReadAnswer::Absent,
        })
    }
    fn query(&mut self, name: &str, params: &serde_json::value::RawValue) -> Option<QueryAnswer> {
        self.calls
            .push(Call::Query(name.to_string(), params.get().to_string()));
        thread::sleep(self.query_takes);
        self.query.clone()
    }
    fn change_state(&mut self, name: &str, values: &[(String, Strict)]) -> Option<Changed> {
        self.calls
            .push(Call::Change(name.to_string(), values.to_vec()));
        thread::sleep(self.query_takes);
        if self.refuse_write {
            self.halt.get_or_insert(Halt::Lost);
            return None;
        }
        Some(self.change.clone())
    }
    fn open_pass(&mut self, request: &str) -> Result<TurnKey, TurnError> {
        self.calls.push(Call::Open(request.to_string()));
        self.halt = None;
        self.decodes = 0;
        Ok(key())
    }
    fn decode(
        &mut self,
        delta: Vec<Message>,
        sampling: Option<StepSampling>,
        adapter: Option<&str>,
        scale: Option<f32>,
    ) -> Decoded {
        self.scales.borrow_mut().push(("decode", scale));
        self.calls.push(Call::Decode(
            messages_of(&delta),
            sampling,
            adapter.map(str::to_string),
        ));
        self.decodes += 1;
        let decode = self.decodes;
        if let Answer::Halt(halted) = self.answer
            && self.halt.is_none()
        {
            self.halt = Some(halted);
        }
        match self.halt {
            Some(halted) => Decoded::Halted { decode, halted },
            None => Decoded::Generated(Generated {
                decode,
                text: "the answer".to_string(),
                finish: weaver_types::Finish::Completed,
                resident: 7,
                capacity: 100,
                cut: self.cut,
            }),
        }
    }
    fn consult(
        &mut self,
        name: &str,
        messages: Vec<Message>,
        sampling: Option<StepSampling>,
    ) -> Consulted {
        self.calls.push(Call::Consult(
            name.to_string(),
            messages_of(&messages),
            sampling,
        ));
        thread::sleep(self.consult_takes);
        match self.halt {
            Some(halted) => Consulted::Halted(halted),
            None => self.consult.clone(),
        }
    }
    /// The engine's close, as far as the relay meets it: a halted pass
    /// answers its halt's close whatever its end, a break among them, and a break
    /// of an open pass answers `LoopBroken` (`weaver-coordinator-loop-contract` section 3.3, invariant
    /// 11). The engine's own tests hold the closes themselves.
    fn close_pass(&mut self, end: PassEnd) -> Result<TurnOutcome, TurnError> {
        self.calls.push(Call::Close(end.clone()));
        match (self.halt, &end) {
            (Some(Halt::Directive), _) => Ok(outcome(Delivered::Nothing, "", true)),
            (Some(Halt::Unload), _) => Ok(outcome(Delivered::Unloaded, "", false)),
            (Some(Halt::Refused), _) => Err(TurnError::Refused {
                turn: key(),
                refusal: TokenRefusal::NotOpen,
            }),
            (Some(Halt::Faulted), _) => Err(TurnError::Faulted {
                turn: key(),
                report: the_report(),
            }),
            (Some(Halt::Unlicensed), _) => Err(TurnError::Unlicensed { turn: key() }),
            (Some(Halt::Lost), _) => Err(TurnError::ChannelLost),
            (None, PassEnd::Decode(_)) => Ok(outcome(Delivered::Answer, "the answer", false)),
            (None, PassEnd::Text(text)) => Ok(outcome(Delivered::LoopText, text, false)),
            (None, PassEnd::Ended) => Ok(outcome(Delivered::Nothing, "", false)),
            (None, PassEnd::Capped(cap)) => Ok(outcome(Delivered::Capped(*cap), "", false)),
            (None, PassEnd::Refused) => Ok(outcome(Delivered::LoopRefused, "", false)),
            (None, PassEnd::Turn) => panic!("the relay never closes loop 0's turn"),
            (None, PassEnd::Broken(_)) => Err(TurnError::LoopBroken { turn: Some(key()) }),
        }
    }
    fn stopped(&self) -> bool {
        self.halt == Some(Halt::Directive)
    }
    fn halted(&self) -> bool {
        self.halt.is_some()
    }
    fn record_ask(
        &mut self,
        ask: &str,
        tag: u64,
        arguments: &serde_json::value::RawValue,
        value: &serde_json::value::RawValue,
        written: Option<&weaver_trace::Written>,
        origin: Option<weaver_trace::Origin>,
    ) -> bool {
        self.asked.push(Asked {
            ask: ask.to_string(),
            tag,
            arguments: serde_json::from_str(arguments.get()).expect("raw JSON parses"),
            value: serde_json::from_str(value.get()).expect("raw JSON parses"),
            rendered: (arguments.get().to_string(), value.get().to_string()),
            written: written.cloned(),
            origin,
        });
        if self.stop_at_ask == Some(self.asked.len() as u64) {
            self.halt = Some(Halt::Directive);
        }
        // As `Ports` does: a `loop.ask` the record did not take halts the
        // pass lost.
        if self.refuse_record {
            self.halt.get_or_insert(Halt::Lost);
            return false;
        }
        true
    }
    fn wait_loop(&mut self, end: BorrowedFd<'_>, events: PollFlags, until: Instant) -> LoopWait {
        self.waits += 1;
        // **The halt is heard while the relay waits to read**, the wait a
        // loop's ask arrives in, never on a send's wait: a relay whose read
        // stopped waiting through the seat must fail the test that sets it.
        if events.contains(PollFlags::POLLIN)
            && let Some(halted) = self.halt_on_wait.take()
        {
            if self.halt.is_none() {
                self.halt = Some(halted);
            }
            if self.stopped() {
                return LoopWait::Stopped(std::time::Duration::ZERO);
            }
            return LoopWait::Heard(std::time::Duration::ZERO);
        }
        if self.waits == 1 && !self.heard_for.is_zero() {
            std::thread::sleep(self.heard_for);
            return LoopWait::Heard(self.heard_for);
        }
        wait_alone(end, events, until)
    }
}

// ---- Making the relay: the hello (the contract's section 3.1).

#[test]
fn the_hello_is_read_when_the_relay_is_made() {
    let (_relay, _far, lines) = made(wide());
    assert_eq!(lines.text(), "", "a good hello names nothing");
}

#[test]
fn no_hello_within_its_bound_refuses_the_making() {
    let (near, _far) = pair();
    let lines = Lines::default();
    let started = Instant::now();
    let refused = LoopRelay::make_bounded(near, DIGEST, lines.clone(), quick()).err();
    assert_eq!(
        refused,
        Some(HelloRefused {
            reason: "the bound expired in a read".to_string()
        })
    );
    assert!(started.elapsed() >= Duration::from_millis(400));
    assert_eq!(
        lines.text(),
        format!("{HELLO_PREFIX}the bound expired in a read\n")
    );
}

#[test]
fn a_loop_that_closes_before_its_hello_refuses_the_making() {
    let (near, far) = pair();
    drop(far);
    let refused = LoopRelay::make_bounded(near, DIGEST, Lines::default(), wide()).err();
    assert_eq!(
        refused.map(|r| r.reason).as_deref(),
        Some("the loop's end of the pair closed")
    );
}

// ---- The frames file, read by the relay and the board client alike.

fn case_bytes(case: &Value) -> Vec<u8> {
    match case["text"].as_str() {
        Some(text) => text.as_bytes().to_vec(),
        None => {
            let hex = case["bytes_hex"].as_str().expect("text or bytes_hex");
            (0..hex.len() / 2)
                .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex"))
                .collect()
        }
    }
}

/// What the relay makes of one case: "valid", or its reason.
fn verdict_of(case: &Value) -> String {
    let bytes = case_bytes(case);
    if case["phase"] == "hello" {
        let (near, far) = pair();
        far.send_bytes(&bytes);
        let lines = Lines::default();
        return match LoopRelay::make_bounded(near, DIGEST, lines.clone(), wide()) {
            Ok(_) if lines.text().is_empty() => "valid".to_string(),
            Ok(_) => format!("made, but said {}", lines.text()),
            Err(refused) if lines.text() == format!("{HELLO_PREFIX}{}\n", refused.reason) => {
                refused.reason
            }
            Err(refused) => format!("refused {refused:?}, but said {}", lines.text()),
        };
    }
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let goes_on = case["verdict"] == "valid" && case["ends"] != json!(true);
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.send_bytes(&bytes);
        if goes_on && far.frame().is_some() {
            far.refuse(1);
        }
    });
    let said = lines.text();
    if !said.is_empty() {
        if !broke(&result) {
            return format!("named {said} but answered {result:?}");
        }
        if !matches!(seat.calls.last(), Some(Call::Close(PassEnd::Broken(reason))) if format!("{PREFIX}{reason}\n") == said)
        {
            return format!("named {said} but closed {:?}", seat.calls.last());
        }
        return said
            .strip_prefix(PREFIX)
            .and_then(|t| t.strip_suffix('\n'))
            .unwrap_or(&said)
            .to_string();
    }
    // **An ending case closes as its frame says**, before the next pass
    // shows the relay usable: an empty text is the loop's text, never the
    // `ended` close.
    if case["ends"] == json!(true) {
        let frame: Value = serde_json::from_slice(&bytes).expect("an ending case parses");
        let expected = match (frame["kind"].as_str(), &frame["reply"]) {
            (Some("refuse"), _) => PassEnd::Refused,
            (Some("ask"), Value::Null) => PassEnd::Ended,
            (Some("ask"), reply) => PassEnd::Text(
                reply["text"]
                    .as_str()
                    .expect("an ending case's reply is a text")
                    .to_string(),
            ),
            other => panic!("an ending case this test does not read: {other:?}"),
        };
        if !matches!(seat.calls.last(), Some(Call::Close(end)) if *end == expected) {
            return format!(
                "valid, but closed {:?} rather than {expected:?}",
                seat.calls.last()
            );
        }
    }
    let (again, _) = drive(&mut relay, &far, &mut seat, "y", |far| {
        far.frame().expect("pass 2");
        far.refuse(2);
    });
    if refused(&again) && lines.text().is_empty() {
        "valid".to_string()
    } else {
        format!("valid, but the next pass gave {again:?}")
    }
}

#[test]
fn every_frame_of_the_frames_file_meets_its_verdict() {
    let file: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/loop-frames.json"
    )))
    .expect("the frames file");
    let cases = file["cases"].as_array().expect("cases");
    assert!(cases.len() >= 80, "the file holds every case");
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let said = verdict_of(case);
            let verdict = case["verdict"].as_str().expect("a verdict");
            (said != verdict)
                .then(|| format!("{}: expected {verdict:?}, got {said:?}", case["name"]))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// ---- Each listed ask reaches its seat call, with its arguments (invariant 5).

const RECALLED: &str = r#"[{"kind": "message.user", "run": "r-1", "turn": "t-2", "sequence": "9", "pairs": [["content", "[{\"type\":\"text\",\"text\":\"hi\"}]"]]}]"#;

/// **Each listed ask reaches its seat call, returns its value, and is
/// recorded once** (the contract's section 2.2 and invariants 8 and 9): the
/// turn opens with the pass's text before the `pass` frame, every answered
/// ask asks the seat for one `loop.ask` carrying its name, its tag, its
/// arguments and the value the `return` carries, and the `end` asks for
/// none and closes the turn naming the decode. The temperature is one an
/// `f32` cannot hold, 0.7: the seat is handed the carried `f32` and the
/// record keeps the double the relay parsed. Perturbations: drop the
/// `loop.ask`, record it for `end`, record a value other than the one
/// returned, or record the carried temperature widened back; each fails
/// here. The `fullness` row's rendering is pinned byte for byte: render the
/// members with `serde_json::to_string_pretty` and that pin fails.
#[test]
fn each_listed_ask_reaches_its_seat_call_and_returns_its_value() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let script = [
        ("seated", ""),
        ("first_turn", ""),
        ("fullness", r#","scale":0.5"#),
        ("flush", r#","keep":1,"scale":null"#),
        ("recall", r#","last_turns":null"#),
        ("recall", r#","last_turns":4"#),
        ("shape", ""),
        (
            "decode",
            r#","delta":[{"role":"system","content":[{"type":"text","text":"s"}]},{"role":"user","content":[{"type":"text","text":"the request"}]}],"sampling":{"temperature":0.7,"seed":9},"adapter":null,"scale":0.25"#,
        ),
    ];
    let (result, (opened, values)) = drive(&mut relay, &far, &mut seat, "the turn's text", |far| {
        let opened = far.frame().expect("the pass");
        let mut values = Vec::new();
        for (tag, (name, extra)) in script.iter().enumerate() {
            far.ask(1, tag as u64 + 10, name, extra);
            values.push(far.frame().expect("a return"));
        }
        far.end(1, 99, r#"{"decode":1}"#);
        (opened, values)
    });
    assert_eq!(
        opened,
        json!({"kind": "pass", "pass": 1, "text": "the turn's text"})
    );
    let recalled: Value = serde_json::from_str(RECALLED).unwrap();
    let generation = json!({"decode": 1, "text": "the answer", "finish": "completed",
        "resident": 7, "capacity": 100, "cut": null});
    let expected = [
        json!(true),
        json!(false),
        json!({"resident": 7, "capacity": 100, "prefix": 3}),
        json!({"resident_before": 50, "resident_after": 3}),
        recalled.clone(),
        recalled,
        json!({"runs": [{"run": "r-1", "kinds": [["turn.closed", 3], ["load", 1]]}]}),
        generation.clone(),
    ];
    for (tag, (value, want)) in values.iter().zip(expected.iter()).enumerate() {
        assert_eq!(
            value,
            &json!({"kind": "return", "pass": 1, "tag": tag as u64 + 10, "value": want})
        );
    }
    assert_eq!(
        seat.calls,
        vec![
            Call::Open("the turn's text".to_string()),
            Call::Flush(1),
            Call::Recall(None),
            Call::Recall(Some(4)),
            Call::Shape,
            Call::Decode(
                vec![
                    ("system".to_string(), vec!["s".to_string()]),
                    ("user".to_string(), vec!["the request".to_string()])
                ],
                Some(StepSampling {
                    temperature: Some(0.7),
                    seed: Some(9)
                }),
                None
            ),
            Call::Close(PassEnd::Decode(1)),
        ],
        "the seat's calls, with the arguments the asks carried, the pass opened with its \
         text and closed by the reply"
    );
    let arguments = [
        json!({}),
        json!({}),
        json!({"scale": 0.5}),
        json!({"keep": 1, "scale": null}),
        json!({"last_turns": null}),
        json!({"last_turns": 4}),
        json!({}),
        json!({"delta": [
            {"role": "system", "content": [{"type": "text", "text": "s"}]},
            {"role": "user", "content": [{"type": "text", "text": "the request"}]}],
            "sampling": {"temperature": 0.7, "seed": 9}, "adapter": null, "scale": 0.25}),
    ];
    let recorded: Vec<Asked> = script
        .iter()
        .zip(arguments.iter().zip(expected.iter()))
        .enumerate()
        .map(|(tag, ((name, _), (arguments, value)))| Asked {
            ask: name.to_string(),
            tag: tag as u64 + 10,
            arguments: arguments.clone(),
            value: value.clone(),
            rendered: (arguments.to_string(), value.to_string()),
            written: None,
            origin: None,
        })
        .collect();
    assert_eq!(
        seat.asked, recorded,
        "one loop.ask per answered ask, none for the end"
    );
    // **An existing row renders the bytes it rendered before** the record took
    // raw JSON: the relay builds the `fullness` value as a `serde_json` value
    // and renders it once, its members in that rendering's order.
    assert_eq!(
        seat.asked[2].rendered,
        (
            r#"{"scale":0.5}"#.to_string(),
            r#"{"capacity":100,"prefix":3,"resident":7}"#.to_string()
        )
    );
    // **Each scale reaches its seat call as the wire's `f32`**, `null` as
    // the declared scale (SCL-1).
    assert_eq!(
        *seat.scales.borrow(),
        vec![
            ("fullness", Some(0.5)),
            ("prefix", Some(0.5)),
            ("flush", None),
            ("decode", Some(0.25))
        ]
    );
    assert!(matches!(&result, Ok(outcome) if outcome.delivered == Delivered::Answer));
    assert_eq!(lines.text(), "");
}

/// **A scale is read as a double and carried as the `f32`, `-0` as `0`**,
/// and the `loop.ask` records the number as the relay parsed it (the
/// contract's section 2, SCL-1).
///
/// Perturbation: carry `-0` unnormalized, or drop the scale between the
/// relay and the seat, and this fails.
#[test]
fn a_scale_reaches_the_seat_as_the_wires_f32_and_negative_zero_as_zero() {
    let (mut relay, far, _lines) = made(wide());
    let mut seat = stand();
    let script = [
        ("fullness", r#","scale":-0"#),
        ("flush", r#","keep":0,"scale":1e0"#),
        ("fullness", r#","scale":0.7"#),
    ];
    let _ = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        for (tag, (name, extra)) in script.iter().enumerate() {
            far.ask(1, tag as u64, name, extra);
            far.frame().expect("a return");
        }
        far.refuse(1);
    });
    let scales = seat.scales.borrow();
    assert_eq!(
        *scales,
        vec![
            ("fullness", Some(0.0)),
            ("prefix", Some(0.0)),
            ("flush", Some(1.0)),
            ("fullness", Some(0.7_f32)),
            ("prefix", Some(0.7_f32))
        ]
    );
    assert!(scales[0].1.unwrap().is_sign_positive(), "-0 is 0");
    assert_eq!(seat.asked[1].arguments, json!({"keep": 0, "scale": 1.0}));
    assert_eq!(seat.asked[2].arguments, json!({"scale": 0.7}));
}

#[test]
fn a_seat_that_answers_nothing_returns_null() {
    let (mut relay, far, _lines) = made(wide());
    let mut seat = stand();
    seat.fullness = None;
    seat.flush = None;
    seat.recall = None;
    seat.shape = None;
    seat.seated = false;
    seat.first_turn = true;
    let (_, values) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        let mut values = Vec::new();
        for (tag, (name, extra)) in [
            ("seated", ""),
            ("first_turn", ""),
            ("fullness", r#","scale":null"#),
            ("flush", r#","keep":0,"scale":null"#),
            ("recall", r#","last_turns":4"#),
            ("shape", ""),
        ]
        .iter()
        .enumerate()
        {
            far.ask(1, tag as u64, name, extra);
            values.push(far.frame().expect("a return")["value"].clone());
        }
        far.refuse(1);
        values
    });
    assert_eq!(
        values,
        vec![
            json!(false),
            json!(true),
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null
        ]
    );
}

// ---- The state table, row by row (the contract's sections 3.2 and 3.3).

/// **A halted pass stays halted, asks the seat nothing past the halt, and
/// closes with its halt's close whatever the loop ends it with** (rows of
/// `Halted`, invariants 7 and 11): the decode returns the halt, a later
/// decode returns the same halt counted on, the flush asks the seat nothing
/// and returns `null`, each recorded, and the `end` carrying the loop's own
/// text is answered by the halt's close, the relay `Idle` after. A pass
/// halted refused, faulted or unlicensed answers that error; halted lost
/// answers `ChannelLost`; the directive and the unload answer the outcome.
/// Perturbations: let a halted flush reach the seat, or close a halted pass
/// as its reply names; each fails here.
#[test]
fn a_halted_pass_closes_with_its_halt_whatever_the_loop_ends_it_with() {
    for halted in [
        Halt::Directive,
        Halt::Unload,
        Halt::Refused,
        Halt::Faulted,
        Halt::Unlicensed,
        Halt::Lost,
    ] {
        let (mut relay, far, lines) = made(wide());
        let mut seat = stand();
        seat.answer = Answer::Halt(halted);
        let (result, values) = drive(&mut relay, &far, &mut seat, "x", |far| {
            far.frame().expect("the pass");
            let mut values = Vec::new();
            far.decode(1, 0, "one");
            values.push(far.frame().expect("the halt")["value"].clone());
            far.decode(1, 1, "two");
            values.push(far.frame().expect("the halt again")["value"].clone());
            far.ask(1, 2, "flush", r#","keep":0,"scale":null"#);
            values.push(far.frame().expect("the flush's return")["value"].clone());
            far.end(1, 3, r#"{"text":"not delivered"}"#);
            values
        });
        let name = halted.as_str();
        assert_eq!(
            values,
            vec![
                json!({"decode": 1, "halted": name}),
                json!({"decode": 2, "halted": name}),
                Value::Null
            ],
            "{name}"
        );
        assert!(
            !seat.calls.iter().any(|call| matches!(call, Call::Flush(_))),
            "{name}: a halted flush asks the seat nothing"
        );
        assert_eq!(
            seat.asked
                .iter()
                .map(|a| a.value.clone())
                .collect::<Vec<_>>(),
            values,
            "{name}: each answered ask recorded with its value"
        );
        assert_eq!(
            seat.calls.last(),
            Some(&Call::Close(PassEnd::Text("not delivered".to_string())))
        );
        let as_invariant_11 = match (halted, &result) {
            (Halt::Directive, Ok(outcome)) => outcome.aborted,
            (Halt::Unload, Ok(outcome)) => outcome.delivered == Delivered::Unloaded,
            (Halt::Refused, Err(TurnError::Refused { .. })) => true,
            (Halt::Faulted, Err(TurnError::Faulted { .. })) => true,
            (Halt::Unlicensed, Err(TurnError::Unlicensed { .. })) => true,
            (Halt::Lost, Err(TurnError::ChannelLost)) => true,
            _ => false,
        };
        assert!(as_invariant_11, "{name}: {result:?}");
        assert_eq!(lines.text(), "", "{name}: a halt is no break");
        // The relay is Idle after a halted pass.
        seat.answer = Answer::Done;
        let (again, opened) = drive(&mut relay, &far, &mut seat, "y", |far| {
            let opened = far.frame().expect("pass 2");
            far.turn(2, 0, "again");
            opened
        });
        assert_eq!(opened["pass"], json!(2));
        assert!(again.is_ok(), "{name}: {again:?}");
    }
}

/// **A decode whose tool round a held graceful leave cut answers its
/// generation with the cut named, in the loop's return and in its
/// `loop.ask`**, and the pass stays open: a second decode is answered and
/// the end naming the cut decode closes the pass by that reply
/// (`weaver-coordinator-loop-contract` sections 2.2 and 3.2, the planning
/// seat's point 1 of 2026-12-03). Perturbation: render the cut as `null`;
/// it fails here.
#[test]
fn a_cut_decode_names_its_cut_to_the_loop_and_in_the_record() {
    let (mut relay, far, _lines) = made(wide());
    let mut seat = stand();
    seat.cut = true;
    let (result, returned) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.decode(1, 0, "one");
        let first = far.frame().expect("a return");
        far.decode(1, 1, "two");
        let second = far.frame().expect("a return");
        far.end(1, 2, r#"{"decode":1}"#);
        (first, second)
    });
    assert!(result.is_ok(), "{result:?}");
    let generation = |decode: u64| {
        json!({"decode": decode, "text": "the answer", "finish": "completed",
            "resident": 7, "capacity": 100, "cut": "unload"})
    };
    assert_eq!(returned.0["value"], generation(1));
    assert_eq!(returned.1["value"], generation(2), "the pass stays open");
    let decodes: Vec<&Asked> = seat.asked.iter().filter(|a| a.ask == "decode").collect();
    assert_eq!(decodes.len(), 2);
    assert_eq!(
        decodes[0].value,
        generation(1),
        "the cut stands in the loop.ask"
    );
    assert_eq!(seat.calls.last(), Some(&Call::Close(PassEnd::Decode(1))));
}

/// **The harness's own time inside the relay's wait is not the loop's**
/// (the contract's section 5): a wake the harness takes for longer than the
/// whole pass bound leaves the loop its bound, and the pass ends as the loop
/// ends it. Perturbation: charge the harness's time to the bound; the pass
/// breaks on its bound and this fails.
#[test]
fn the_harness_time_inside_the_wait_is_not_the_loops() {
    let (mut relay, far, lines) = made(quick());
    let mut seat = stand();
    seat.heard_for = Duration::from_millis(600);
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.end(1, 0, "null");
    });
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(lines.text(), "", "no break");
    assert_eq!(seat.calls.last(), Some(&Call::Close(PassEnd::Ended)));
}

/// **An open pass closes as its `end` says** (rows of `Open` x `end`): the
/// reply naming a decode that gave a generation, the loop's own text, and
/// no reply each reach the seat's close as they were sent, and each leaves
/// the relay `Idle`. Perturbation: hand the seat another end; it fails here.
#[test]
fn an_open_pass_closes_as_its_end_says() {
    let (mut relay, far, lines) = made(wide());
    for (pass, reply, end) in [
        (1u64, r#"{"decode":2}"#, PassEnd::Decode(2)),
        (
            2,
            r#"{"text":"the loop's own"}"#,
            PassEnd::Text("the loop's own".to_string()),
        ),
        (3, "null", PassEnd::Ended),
    ] {
        let mut seat = stand();
        let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
            far.frame().expect("the pass");
            far.decode(pass, 0, "one");
            far.frame().expect("a generation");
            far.decode(pass, 1, "two");
            far.frame().expect("a generation");
            far.end(pass, 2, reply);
        });
        assert_eq!(seat.calls.last(), Some(&Call::Close(end.clone())));
        assert!(result.is_ok(), "{end:?}: {result:?}");
        assert_eq!(
            seat.asked.len(),
            2,
            "{end:?}: the decodes recorded, the end not"
        );
    }
    assert_eq!(lines.text(), "");
}

/// **A reply naming a halted decode, or no decode of the pass, is a break**
/// (the contract's sections 2.2 and 4): the relay names it, the turn closes
/// after the break's fault, and the relay is `Broken`. Perturbation: let a
/// reply name any decode; each case is then delivered.
#[test]
fn a_reply_naming_no_generation_of_the_pass_is_a_break() {
    for (halt_first, reply, n) in [
        (false, r#"{"decode":1}"#, 1u64),
        (false, r#"{"decode":0}"#, 0),
        (true, r#"{"decode":1}"#, 1),
    ] {
        let (mut relay, far, lines) = made(wide());
        let mut seat = stand();
        if halt_first {
            seat.answer = Answer::Halt(Halt::Directive);
        }
        let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
            far.frame().expect("the pass");
            if halt_first {
                far.decode(1, 0, "one");
                far.frame().expect("the halt");
            }
            far.end(1, 5, reply);
        });
        let reason = format!("a reply naming decode {n}, which is no generation of the pass");
        match halt_first {
            true => assert!(
                matches!(&result, Ok(outcome) if outcome.aborted),
                "{result:?}"
            ),
            false => assert!(broke(&result), "{reply}: {result:?}"),
        }
        assert_eq!(lines.text(), format!("{PREFIX}{reason}\n"));
        assert_eq!(
            seat.calls.last(),
            Some(&Call::Close(PassEnd::Broken(reason)))
        );
        assert!(broke(&relay.pass(&mut seat, "y")), "Broken");
    }
}

/// **A refusal closes the turn stopped by the loop and keeps service** (row
/// `Open` x `refuse`, the contract's section 4): no `loop.ask` for it, no
/// reason named, the outcome answered, and the next pass opens. A halted
/// pass's refusal closes with the halt's close. Perturbation: answer a
/// refusal `ChannelLost` as version 1 did; it fails here.
#[test]
fn a_refusal_closes_stopped_by_the_loop_and_leaves_the_relay_idle() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "seated", "");
        far.frame().expect("the return");
        far.refuse(1);
    });
    assert!(refused(&result), "{result:?}");
    assert_eq!(seat.calls.last(), Some(&Call::Close(PassEnd::Refused)));
    assert_eq!(seat.asked.len(), 1, "the seated ask alone is recorded");
    assert_eq!(lines.text(), "", "a refusal names no break");
    let (again, opened) = drive(&mut relay, &far, &mut seat, "y", |far| {
        let opened = far.frame().expect("pass 2 opens");
        far.turn(2, 0, "after the refusal");
        opened
    });
    assert_eq!(opened, json!({"kind": "pass", "pass": 2, "text": "y"}));
    assert!(again.is_ok(), "the relay is Idle after a refusal");

    let mut seat = stand();
    seat.answer = Answer::Halt(Halt::Unload);
    let (halted, _) = drive(&mut relay, &far, &mut seat, "z", |far| {
        far.frame().expect("pass 3");
        far.decode(3, 0, "one");
        far.frame().expect("the halt");
        far.refuse(3);
    });
    assert!(
        matches!(&halted, Ok(outcome) if outcome.delivered == Delivered::Unloaded),
        "a halted pass's refusal closes with the halt's close: {halted:?}"
    );
}

/// **The relay waits on the loop through the seat, and a halt heard there
/// governs what follows** (row `Open` x a stop or a forced unload heard
/// while the relay waits on the loop, the contract's section 5): nothing
/// reaches the loop until it asks, the flush then asks the seat nothing,
/// and the decode returns the halt. Perturbation: wait on the end alone;
/// the seat hears nothing and the flush reaches it.
#[test]
fn a_halt_heard_while_the_relay_waits_on_the_loop_halts_the_pass() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    seat.halt_on_wait = Some(Halt::Directive);
    let (result, values) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "flush", r#","keep":2,"scale":null"#);
        let flushed = far.frame().expect("the flush's return")["value"].clone();
        far.decode(1, 1, "one");
        let decoded = far.frame().expect("the halt")["value"].clone();
        far.end(1, 2, "null");
        (flushed, decoded)
    });
    assert!(seat.waits > 0, "the relay waited through the seat");
    assert_eq!(
        values,
        (Value::Null, json!({"decode": 1, "halted": "directive"}))
    );
    assert!(!seat.calls.iter().any(|call| matches!(call, Call::Flush(_))));
    assert!(
        matches!(&result, Ok(outcome) if outcome.aborted),
        "{result:?}"
    );
    assert_eq!(lines.text(), "");
}

/// **A value the record did not take never reaches the loop** (the
/// contract's section 3.2, the row for a `loop.ask` that cannot be
/// authored): the relay sends no `return`, closes the pass, answers
/// `ChannelLost` as a lost pass does (invariant 11), names why on its
/// reasons, and answers the next entry at once. Perturbation: send the
/// `return` whatever the record answered; the loop reads it and this fails.
#[test]
fn a_loop_ask_the_record_refuses_sends_the_loop_nothing() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    seat.refuse_record = true;
    let (result, after) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "seated", "");
        far.frame()
    });
    assert_eq!(after, None, "no return reached the loop");
    assert!(lost(&result), "{result:?}");
    assert_eq!(seat.asked.len(), 1, "the record was asked once");
    assert!(
        matches!(seat.calls.last(), Some(Call::Close(_))),
        "the pass closes: {:?}",
        seat.calls
    );
    assert_eq!(
        lines.text(),
        "weaver-coordinator: the loop relay stopped: the record did not take a loop.ask or a state.write\n"
    );
    let opened = seat.calls.len();
    let (again, _) = drive(&mut relay, &far, &mut seat, "y", |_| ());
    assert!(broke(&again), "{again:?}");
    assert_eq!(seat.calls.len(), opened, "the next entry opens no turn");
}

#[test]
fn a_broken_relay_answers_at_once_and_sends_nothing() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.send("not json");
    });
    assert!(broke(&result));
    let started = Instant::now();
    let again = relay.pass(&mut seat, "y");
    assert!(broke(&again));
    assert!(started.elapsed() < Duration::from_millis(100), "at once");
    assert!(far.raw(200).is_none(), "nothing is sent once broken");
    assert_eq!(
        lines.text(),
        format!("{PREFIX}a frame that does not parse as JSON\n"),
        "the break is named once"
    );
}

// ---- Passes and tags (the contract's section 3, invariants 1 and 3).

#[test]
fn passes_count_up_from_one_and_tags_may_repeat_across_passes() {
    let (mut relay, far, _lines) = made(wide());
    let mut seat = stand();
    for pass in 1..=3u64 {
        let (result, opened) = drive(&mut relay, &far, &mut seat, "x", |far| {
            let opened = far.frame().expect("the pass");
            far.ask(pass, 0, "seated", "");
            far.frame().expect("the return");
            far.turn(pass, 1, "go");
            opened
        });
        assert_eq!(opened["pass"], json!(pass));
        assert!(result.is_ok());
    }
}

#[test]
fn a_tag_used_twice_in_one_pass_is_a_break() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 5, "seated", "");
        far.frame().expect("the return");
        far.ask(1, 5, "seated", "");
    });
    assert!(broke(&result));
    assert_eq!(
        lines.text(),
        format!("{PREFIX}the tag 5 used twice in one pass\n")
    );
}

#[test]
fn sixty_four_asks_end_a_pass_and_a_sixty_fifth_is_a_break() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        for tag in 0..62 {
            far.ask(1, tag, "seated", "");
            far.frame().expect("a return");
        }
        far.turn(1, 62, "the sixty-third and sixty-fourth asks");
    });
    assert!(result.is_ok(), "sixty-four asks, the end among them");
    assert_eq!(lines.text(), "");
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        for tag in 0..64 {
            far.ask(2, tag, "seated", "");
            far.frame().expect("a return");
        }
        far.ask(2, 64, "seated", "");
    });
    assert!(broke(&result));
    assert_eq!(
        lines.text(),
        format!("{PREFIX}an ask past the 64 one pass may make\n")
    );
}

// ---- A further model asked by its name (row 19).

/// A consult of `name` with one user message of `text` under `tag`.
fn consult(far: &Far, tag: u64, name: &str, text: &str, sampling: &str) {
    let messages = json!([{"role": "user", "content": [{"type": "text", "text": text}]}]);
    far.ask(
        1,
        tag,
        "consult",
        &format!(r#","name":"{name}","messages":{messages},"sampling":{sampling}"#),
    );
}

/// **A consult reaches the seat with its arguments and returns each of its
/// three forms**, recorded with them: the answer with its finish, the halt,
/// and the refusal.
///
/// Perturbations: render a refusal as the answer and its return differs; drop
/// `sampling` from the recorded arguments and the record differs.
#[test]
fn a_consult_reaches_the_seat_and_returns_each_form() {
    let cases = [
        (
            Consulted::Answered {
                text: "another's answer".to_string(),
                finish: weaver_types::Finish::Length,
            },
            json!({"text": "another's answer", "finish": "length"}),
        ),
        (Consulted::Halted(Halt::Unload), json!({"halted": "unload"})),
        (
            Consulted::Refused("unknown_name".to_string()),
            json!({"refused": "unknown_name"}),
        ),
    ];
    for (comes_to, value) in cases {
        let (mut relay, far, lines) = made(wide());
        let mut seat = stand();
        seat.consult = comes_to;
        let (result, back) = drive(&mut relay, &far, &mut seat, "x", |far| {
            far.frame().expect("the pass");
            consult(far, 4, "second", "and you?", r#"{"seed":9}"#);
            let back = far.frame().expect("the return");
            far.end(1, 5, "null");
            back
        });
        assert!(result.is_ok() && lines.text().is_empty(), "{result:?}");
        assert_eq!(back["value"], value);
        let step = StepSampling {
            temperature: None,
            seed: Some(9),
        };
        assert_eq!(
            seat.calls[1],
            Call::Consult(
                "second".to_string(),
                vec![("user".to_string(), vec!["and you?".to_string()])],
                Some(step)
            )
        );
        assert_eq!(seat.asked[0].ask, "consult");
        assert_eq!(seat.asked[0].tag, 4);
        assert_eq!(
            seat.asked[0].arguments,
            json!({
                "name": "second",
                "messages": [{"role": "user", "content": [{"type": "text", "text": "and you?"}]}],
                "sampling": {"seed": 9},
            })
        );
        assert_eq!(seat.asked[0].value, value);
    }
}

/// **A consult past the pass's cap reaches no seat**, returns the cap, and
/// leaves the pass open with its close untouched. The next pass counts from
/// none. A halted pass's consult past the cap answers its halt.
///
/// Perturbations: drop the cap's check and the third reaches the seat; set
/// `capped` where a consult meets it and the pass closes capped.
#[test]
fn a_consult_past_the_cap_runs_nothing() {
    let mut bounds = wide();
    assert_eq!(bounds.consults, 8);
    bounds.consults = 2;
    let (mut relay, far, _lines) = made(bounds);
    let mut seat = stand();
    let (result, backs) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        let backs: Vec<Value> = (0..3)
            .map(|tag| {
                consult(far, tag, "second", "q", "null");
                far.frame().expect("a return")["value"].clone()
            })
            .collect();
        far.end(1, 3, "null");
        backs
    });
    assert_eq!(backs[2], json!({"capped": 2}));
    assert_eq!(
        seat.calls
            .iter()
            .filter(|call| matches!(call, Call::Consult(..)))
            .count(),
        2
    );
    assert_eq!(seat.asked.len(), 3, "the capped one is recorded as asked");
    assert_eq!(seat.calls.last(), Some(&Call::Close(PassEnd::Ended)));
    assert!(result.is_ok(), "{result:?}");

    let (_, again) = drive(&mut relay, &far, &mut seat, "y", |far| {
        far.frame().expect("pass 2");
        let messages = json!([{"role": "user", "content": [{"type": "text", "text": "q"}]}]);
        far.ask(
            2,
            0,
            "consult",
            &format!(r#","name":"second","messages":{messages},"sampling":null"#),
        );
        let back = far.frame().expect("a return")["value"].clone();
        far.end(2, 1, "null");
        back
    });
    assert_eq!(again["finish"], "length", "{again}");
}

/// **A further model's time is not the loop's own**, as a decode's is not: a
/// consult longer than the pass's bound leaves the loop its bound whole.
///
/// Perturbation: spend the consult's time on the pass's budget, and the pass
/// breaks.
#[test]
fn a_consults_time_is_not_the_loops() {
    let (mut relay, far, lines) = made(quick());
    let mut seat = stand();
    seat.consult_takes = Duration::from_millis(700);
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        consult(far, 0, "second", "q", "null");
        far.frame().expect("the return");
        far.end(1, 1, "null");
    });
    assert!(result.is_ok() && lines.text().is_empty(), "{result:?}");
}

// ---- The loop's decode cap (the contract's section 2.2).

/// **A decode past the loop's cap reaches no seat and answers the cap**, at
/// every cap an install may name: the cap's last decode is answered, the ask
/// past it returns `{"capped": n}`, is recorded with it and names no decode,
/// and asking again answers the same. The pass stays open, so an earlier
/// decode or the loop's own text is its reply, and no reply closes it at the
/// cap. The next pass has its cap whole.
///
/// Perturbations: refuse one decode sooner or later; run the ask past the cap;
/// leave out its record; count across passes; each fails here.
#[test]
fn a_decode_past_the_cap_answers_the_cap_and_the_pass_stays_open() {
    for cap in [1u8, 2, 8, 61] {
        let n = u64::from(cap);
        let (mut relay, far, lines) = made(Bounds {
            decodes: cap,
            ..wide()
        });
        for (pass, reply, end) in [
            (1u64, format!(r#"{{"decode":{n}}}"#), PassEnd::Decode(n)),
            (2, r#"{"text":"own"}"#.into(), PassEnd::Text("own".into())),
            (3, "null".to_string(), PassEnd::Capped(cap)),
        ] {
            let mut seat = stand();
            let (result, values) = drive(&mut relay, &far, &mut seat, "x", |far| {
                far.frame().expect("the pass");
                let values: Vec<Value> = (0..n + 2)
                    .map(|tag| {
                        far.decode(pass, tag, "more");
                        far.frame().expect("a return")["value"].clone()
                    })
                    .collect();
                far.end(pass, n + 2, &reply);
                values
            });
            assert!(result.is_ok(), "{cap}: {result:?}");
            assert_eq!(values[cap as usize - 1]["decode"], json!(n));
            assert_eq!(values[cap as usize - 1]["text"], "the answer");
            assert_eq!(
                values[cap as usize..],
                [json!({"capped": n}), json!({"capped": n})]
            );
            assert_eq!(seat.decodes, n, "{cap}: the seat runs the cap's decodes");
            let recorded: Vec<Value> = seat.asked.iter().map(|a| a.value.clone()).collect();
            assert_eq!(recorded, values);
            assert_eq!(seat.calls.last(), Some(&Call::Close(end)));
        }
        assert_eq!(lines.text(), "");
    }
}

/// **A refusal past the cap closes at the cap**, and the relay is `Idle`; one
/// that met no cap stays the loop's. Perturbation: close each refusal as the
/// loop's, and the first row fails.
#[test]
fn a_refusal_past_the_cap_closes_at_the_cap() {
    for (asked, end) in [(2u64, PassEnd::Capped(1)), (1, PassEnd::Refused)] {
        let (mut relay, far, _lines) = made(Bounds {
            decodes: 1,
            ..wide()
        });
        let mut seat = stand();
        let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
            far.frame().expect("the pass");
            for tag in 0..asked {
                far.decode(1, tag, "more");
                far.frame().expect("a return");
            }
            far.refuse(1);
        });
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(seat.calls.last(), Some(&Call::Close(end)));
        assert!(!relay.broken());
    }
}

/// **A reply naming a decode the cap refused is a break**, as any that names
/// no generation is.
#[test]
fn a_reply_naming_a_capped_decode_is_a_break() {
    let (mut relay, far, _lines) = made(Bounds {
        decodes: 1,
        ..wide()
    });
    let (result, _) = drive(&mut relay, &far, &mut stand(), "x", |far| {
        far.frame().expect("the pass");
        for tag in 0..2 {
            far.decode(1, tag, "more");
            far.frame().expect("a return");
        }
        far.end(1, 2, r#"{"decode":2}"#);
    });
    assert!(broke(&result));
}

/// **A loop that never stops asking ends at the bound of asks**, having run
/// the cap's decodes and no more.
#[test]
fn a_loop_that_never_stops_asking_is_ended_by_the_bound_of_asks() {
    let (mut relay, far, lines) = made(Bounds {
        decodes: 3,
        ..wide()
    });
    let mut seat = stand();
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        for tag in 0..64 {
            far.decode(1, tag, "more");
            far.frame().expect("a return");
        }
        far.decode(1, 64, "more");
    });
    assert!(broke(&result));
    assert_eq!(seat.decodes, 3);
    assert_eq!(
        lines.text(),
        format!("{PREFIX}an ask past the 64 one pass may make\n")
    );
}

/// **A stop ends the turn as the operator's at every point about the cap**:
/// heard in a decode before it, in the cap's last, or in the wait after the
/// refusal. A decode asked after it answers the halt and not the cap, and the
/// close is the stop's, whatever the loop ends with.
///
/// Perturbation: judge the cap before the halt, and the last two rows fail.
#[test]
fn a_stop_ends_a_turn_before_at_and_past_the_cap() {
    for stop_at in 1..=3u64 {
        let (mut relay, far, _lines) = made(Bounds {
            decodes: 2,
            ..wide()
        });
        let mut seat = stand();
        seat.stop_at_ask = Some(stop_at);
        let (result, values) = drive(&mut relay, &far, &mut seat, "x", |far| {
            far.frame().expect("the pass");
            let values: Vec<Value> = (0..4)
                .map(|tag| {
                    far.decode(1, tag, "more");
                    far.frame().expect("a return")["value"].clone()
                })
                .collect();
            far.end(1, 4, "null");
            values
        });
        assert!(
            matches!(&result, Ok(outcome) if outcome.aborted),
            "{stop_at}: {result:?}"
        );
        for (index, value) in values.iter().enumerate() {
            let asked = index as u64 + 1;
            if asked > stop_at {
                assert_eq!(value["halted"], "directive", "{stop_at}: {value}");
            } else if asked > 2 {
                assert_eq!(value, &json!({"capped": 2}), "{stop_at}");
            } else {
                assert_eq!(value["text"], "the answer", "{stop_at}: {value}");
            }
        }
    }
}

// ---- The look before a pass (the contract's section 3.2, ruling 4).

#[test]
fn a_frame_standing_when_a_pass_opens_is_a_break() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.turn(1, 0, "go");
        // Sent while the relay is Idle: it names pass 1, already ended.
        far.refuse(1);
    });
    assert!(result.is_ok());
    let calls = seat.calls.len();
    let again = relay.pass(&mut seat, "y");
    assert!(broke(&again));
    // The turn opens and closes as a break, so the record holds the fault.
    let held = &seat.calls[calls..];
    assert_eq!(held.len(), 2, "{held:?}");
    assert!(
        matches!(&held[1], Call::Close(PassEnd::Broken(_))),
        "{held:?}"
    );
    assert_eq!(
        lines.text(),
        format!("{PREFIX}a frame or an end of file standing when a pass opens\n")
    );
    // The refuse is still there, and no pass came after it.
    assert_eq!(far.raw(200), None, "no pass is sent over a standing frame");
}

#[test]
fn an_end_of_file_standing_when_a_pass_opens_is_a_break() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    // Shut before the drop: a child another test forks holds a copy of every descriptor
    // until its exec, and a close alone stands only when the last copy goes.
    let _ = shutdown(far.end.as_raw_fd(), Shutdown::Both);
    drop(far);
    assert!(broke(&relay.pass(&mut seat, "x")));
    assert_eq!(
        lines.text(),
        format!("{PREFIX}a frame or an end of file standing when a pass opens\n")
    );
}

// ---- The bound (the contract's section 5, ruling 2).

#[test]
fn silence_past_the_bound_is_a_break_in_a_read() {
    let (mut relay, far, lines) = made(quick());
    let mut seat = stand();
    // The time is read when the relay returns, before the loop's side is joined: that side
    // sleeps 1500 ms, and a reading after the join could not fail.
    let (result, waited) = thread::scope(|scope| {
        let loop_side = scope.spawn(|| {
            far.frame().expect("the pass");
            far.close_after(1500);
        });
        let started = Instant::now();
        let result = relay.pass(&mut seat, "x");
        let waited = started.elapsed();
        loop_side.join().expect("the loop's side");
        (result, waited)
    });
    assert!(broke(&result));
    assert_eq!(
        lines.text(),
        format!("{PREFIX}the bound expired in a read\n")
    );
    assert!(
        waited >= Duration::from_millis(400) && waited < Duration::from_millis(1500),
        "the relay gave up at the bound, not before it and not at the loop's close: {waited:?}"
    );
}

#[test]
fn the_bound_is_summed_across_the_waits_of_one_pass() {
    // Two waits, 150 ms and 350 ms, each under the 400 ms bound and summing past it: the
    // first ask is answered, and the bound expires inside the second wait, so its ask
    // is never answered.
    let (mut relay, far, lines) = made(quick());
    let mut seat = stand();
    let (result, answered) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        thread::sleep(Duration::from_millis(150));
        far.ask(1, 0, "seated", "");
        let first = far.frame();
        thread::sleep(Duration::from_millis(350));
        far.ask(1, 1, "seated", "");
        (first, far.frame())
    });
    assert!(broke(&result), "the waits sum past the bound: {result:?}");
    assert_eq!(
        answered.0.map(|frame| frame["tag"].clone()),
        Some(json!(0)),
        "the first wait, under the bound, is answered"
    );
    assert_eq!(
        answered.1, None,
        "the second wait passes the summed bound and is refused"
    );
    assert_eq!(
        lines.text(),
        format!("{PREFIX}the bound expired in a read\n")
    );
}

#[test]
fn the_seats_own_time_is_not_counted_against_the_bound() {
    let (mut relay, far, lines) = made(quick());
    let mut seat = stand();
    seat.slow = Duration::from_millis(600);
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "seated", "");
        far.frame().expect("the return");
        far.turn(1, 1, "go");
    });
    assert!(
        result.is_ok(),
        "600 ms in the seat against a 400 ms bound: {result:?}"
    );
    assert_eq!(lines.text(), "");
}

#[test]
fn a_loop_that_stops_reading_meets_the_bound_in_a_send() {
    let (mut relay, far, lines) = made(quick());
    let mut seat = stand();
    // A recall's answer of 2 MiB crosses as a series, past what the pair buffers.
    seat.recall = Some(vec![Recalled {
        kind: "message.user".to_string(),
        run: "r-1".to_string(),
        turn: None,
        sequence: "1".to_string(),
        pairs: vec![("content".to_string(), "x".repeat(2 * 1024 * 1024))],
    }]);
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "recall", r#","last_turns":4"#);
        far.close_after(1500);
    });
    assert!(broke(&result));
    assert_eq!(
        lines.text(),
        format!("{PREFIX}the bound expired in a send\n")
    );
}

/// **A stopped pass has the stop's bound left and not the pass's** (the
/// contract's section 5): the stop heard in the relay's wait, or inside a
/// decode, leaves a silent loop 100 ms of a pass's 5 s here, the break names
/// the stop, and the pass answers as stopped. A loop that ends its pass inside
/// that time breaks nothing. Perturbations: drop the cut at the wait, or the one
/// after an ask, and its row waits out the pass's bound; cut to nothing, and the
/// last row breaks.
#[test]
fn a_stopped_pass_breaks_past_the_stops_bound_and_not_before() {
    for (in_decode, ends) in [(false, false), (true, false), (false, true)] {
        let row = format!("in a decode {in_decode}, ends {ends}");
        let (mut relay, far, lines) = made(Bounds {
            pass: Duration::from_secs(5),
            ..quick()
        });
        let mut seat = stand();
        if in_decode {
            seat.answer = Answer::Halt(Halt::Directive);
        } else {
            seat.halt_on_wait = Some(Halt::Directive);
        }
        let started = Instant::now();
        let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
            far.frame().expect("the pass");
            if in_decode {
                far.decode(1, 0, "one");
                far.frame().expect("the halt");
            }
            if ends {
                thread::sleep(Duration::from_millis(20));
                far.end(1, 1, "null");
            }
        });
        assert!(
            matches!(&result, Ok(outcome) if outcome.aborted),
            "{row}: {result:?}"
        );
        assert!(started.elapsed() < Duration::from_secs(3), "{row}");
        assert_eq!(relay.broken(), !ends, "{row}");
        let named = format!("{PREFIX}the loop did not end its pass after the operator's stop\n");
        assert_eq!(
            lines.text(),
            if ends { String::new() } else { named },
            "{row}"
        );
    }
}

// ---- A loop that goes away (the contract's section 4).

#[test]
fn an_end_of_file_inside_a_pass_is_a_break() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        let _ = shutdown(far.end.as_raw_fd(), Shutdown::Write);
    });
    assert!(broke(&result));
    assert_eq!(
        lines.text(),
        format!("{PREFIX}the loop's end of the pair closed\n")
    );
}

#[test]
fn a_send_to_a_loop_that_has_gone_is_a_break() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        // The read side shuts first, so the relay's answer to the ask can only fail: the
        // scheduler decides nothing.
        let _ = shutdown(far.end.as_raw_fd(), Shutdown::Read);
        far.ask(1, 0, "seated", "");
    });
    assert!(broke(&result));
    assert_eq!(lines.text(), format!("{PREFIX}a send to the loop failed\n"));
}

#[test]
fn a_message_past_the_envelope_is_a_break() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.send(&"x".repeat(MAX_ENVELOPE_BYTES + 1));
    });
    assert!(broke(&result));
    assert_eq!(
        lines.text(),
        format!("{PREFIX}a message past the envelope's 64 KiB\n")
    );
}

// ---- The segment series, both ways (the contract's section 2.4).

#[test]
fn a_recall_past_the_envelope_crosses_to_the_loop_as_a_series() {
    let (mut relay, far, _lines) = made(wide());
    let mut seat = stand();
    let content = "y".repeat(200_000);
    seat.recall = Some(vec![Recalled {
        kind: "message.assistant".to_string(),
        run: "r-1".to_string(),
        turn: None,
        sequence: "1".to_string(),
        pairs: vec![("content".to_string(), content.clone())],
    }]);
    let (result, (value, messages)) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "recall", r#","last_turns":4"#);
        let seen = far.frame_counted().expect("the series");
        far.refuse(1);
        seen
    });
    assert!(refused(&result), "{result:?}");
    assert!(messages > 2, "a preamble and slices: {messages} messages");
    assert_eq!(value["value"][0]["pairs"][0][1], json!(content));
}

#[test]
fn a_decode_past_the_envelope_crosses_from_the_loop_as_a_series() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let text = "z".repeat(150_000);
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        let delta = json!([{"role": "user", "content": [{"type": "text", "text": text}]}]);
        let body = format!(
            r#"{{"kind":"ask","pass":1,"tag":0,"ask":"decode","delta":{delta},"sampling":null,"adapter":null,"scale":null}}"#
        )
        .into_bytes();
        send_segmented(&body, |slice| {
            far.send_bytes(slice);
            Ok(())
        })
        .expect("the series");
        far.frame().expect("the generation");
        far.end(1, 1, r#"{"decode":1}"#);
    });
    assert!(result.is_ok(), "{result:?} {}", lines.text());
    assert_eq!(
        seat.calls,
        vec![
            Call::Open("x".to_string()),
            Call::Decode(vec![("user".to_string(), vec![text.clone()])], None, None),
            Call::Close(PassEnd::Decode(1)),
        ]
    );
}

#[test]
fn a_series_that_breaks_its_rules_is_a_break() {
    let body = vec![b'x'; 100_000];
    let series =
        "a frame with no kind that is not a segment preamble, or a series that breaks its rules";
    for (name, preamble, slices, want) in [
        (
            "a count that is not the length's",
            r#"{"segments":3,"bytes":100000}"#,
            2,
            series,
        ),
        (
            "a length under the envelope",
            r#"{"segments":1,"bytes":100}"#,
            0,
            series,
        ),
        (
            "a slice that never comes",
            r#"{"segments":2,"bytes":100000}"#,
            1,
            "the bound expired in a read",
        ),
    ] {
        let (mut relay, far, lines) = made(quick());
        let mut seat = stand();
        let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
            far.frame().expect("the pass");
            far.send(preamble);
            for slice in body.chunks(MAX_ENVELOPE_BYTES).take(slices) {
                far.send_bytes(slice);
            }
            far.close_after(1500);
        });
        assert!(broke(&result), "{name}");
        assert_eq!(lines.text(), format!("{PREFIX}{want}\n"), "{name}");
    }
}

#[test]
fn a_series_whose_frame_has_no_kind_is_a_break() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        let body = format!(r#"{{"pass":1,"pad":"{}"}}"#, "p".repeat(70_000)).into_bytes();
        send_segmented(&body, |slice| {
            far.send_bytes(slice);
            Ok(())
        })
        .expect("the series");
    });
    assert!(broke(&result));
    assert_eq!(lines.text(), format!("{PREFIX}a frame with no kind\n"));
}

// The relay and the Python runner, across the two languages (item 10).
mod cross;

// ---- The fix round of 2026-11-25 (the Planner's list, points 8 to 11).

#[test]
fn each_pass_has_its_own_bound_and_none_is_shared_across_passes() {
    // Each pass waits 600 ms against a 1 s bound, and the two together pass it.
    let (mut relay, far, lines) = made(Bounds {
        pass: Duration::from_millis(1000),
        ..quick()
    });
    let mut seat = stand();
    for pass in 1..=2u64 {
        let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
            far.frame().expect("the pass");
            thread::sleep(Duration::from_millis(600));
            far.turn(pass, 0, "go");
        });
        assert!(result.is_ok(), "pass {pass}: {result:?} {}", lines.text());
    }
    assert_eq!(lines.text(), "");
}

#[test]
fn a_frame_of_the_relays_own_past_the_total_bound_is_a_break() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    seat.recall = Some(vec![Recalled {
        kind: "message.user".to_string(),
        run: "r-1".to_string(),
        turn: None,
        sequence: "1".to_string(),
        pairs: vec![("content".to_string(), "x".repeat(DECODE_MESSAGE_BOUND + 1))],
    }]);
    let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "recall", r#","last_turns":4"#);
    });
    assert!(broke(&result));
    assert_eq!(
        lines.text(),
        format!("{PREFIX}a frame of the relay's own past the total bound\n")
    );
    assert_eq!(far.raw(200), None, "nothing of the frame was sent");
}

#[test]
fn a_read_that_fails_is_a_break() {
    // A loop that closes its end with the pass frame unread leaves the relay's read an
    // error (ECONNRESET on a Unix pair), not an end of file.
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let closer = thread::spawn(move || {
        let mut fds = [PollFd::new(far.end.as_fd(), PollFlags::POLLIN)];
        poll(&mut fds, 3000u16).expect("the pass arrives");
        drop(far);
    });
    let result = relay.pass(&mut seat, "x");
    closer.join().unwrap();
    assert!(broke(&result));
    assert_eq!(
        lines.text(),
        format!("{PREFIX}a read from the loop failed\n")
    );
}

#[test]
fn a_series_whose_slices_do_not_sum_to_its_preamble_is_a_break() {
    let series =
        "a frame with no kind that is not a segment preamble, or a series that breaks its rules";
    for (name, preamble, slices) in [
        (
            "slices summing past the preamble",
            r#"{"segments":2,"bytes":100000}"#,
            vec![MAX_ENVELOPE_BYTES, MAX_ENVELOPE_BYTES],
        ),
        (
            "slices summing under the preamble, the count kept",
            r#"{"segments":2,"bytes":100000}"#,
            vec![MAX_ENVELOPE_BYTES, 1000],
        ),
        (
            "a preamble naming more than 8 MiB",
            r#"{"segments":129,"bytes":8388609}"#,
            vec![MAX_ENVELOPE_BYTES],
        ),
    ] {
        let (mut relay, far, lines) = made(wide());
        let mut seat = stand();
        let (result, _) = drive(&mut relay, &far, &mut seat, "x", |far| {
            far.frame().expect("the pass");
            far.send(preamble);
            for size in &slices {
                far.send_bytes(&vec![b'x'; *size]);
            }
            far.close_after(1500);
        });
        assert!(broke(&result), "{name}");
        assert_eq!(lines.text(), format!("{PREFIX}{series}\n"), "{name}");
    }
}

#[test]
fn a_member_named_twice_among_many_is_found_in_linear_time() {
    // 40,000 members and the first named again at the end: a check that compares each
    // member with every earlier one makes some 800 million comparisons.
    let mut frame = String::from(r#"{"kind":"ask""#);
    for n in 0..40_000 {
        frame.push_str(&format!(r#","m{n}":0"#));
    }
    frame.push_str(r#","m0":1}"#);
    let started = Instant::now();
    let parsed = parse(frame.as_bytes());
    let took = started.elapsed();
    assert!(matches!(parsed, Err(Break::Twice)), "{:?}", parsed.err());
    assert!(
        took < Duration::from_secs(1),
        "the check took {took:?} over 40,000 members"
    );
}

// ---- Rows 8 and 9: the write and the read (the contract's section 2.2).

/// **A write and a read reach their seat calls, and each value crosses as
/// spelled** (the contract's rows 8 and 9, sections 2.2 and 3.2): the write
/// hands the seat its key and the value's compact spelling, members in the
/// order sent and a negative integer exact, though the loop wrote it with
/// white space; the read returns `{"found":true,"value":v}` with `v` spliced
/// byte for byte, a key never written returns `{"found":false}`, and each
/// `loop.ask` carries the arguments and the value the `return` carries. An
/// existing row's `return` keeps its bytes. **A found read's `loop.ask` names
/// the write it answered and no other `loop.ask` does**, and the `return` the
/// loop reads carries no `written` (`weaver-trace-Spec` section 3, #751's
/// state half).
///
/// Perturbations: hold a negative integer as a double in `Strict`, render
/// the written value through `serde_json::Value`, or build the `return`
/// through `serde_json::Value`; drop `written` from the found read's
/// `loop.ask`, or copy it onto the `return`; each fails here.
#[test]
fn the_write_and_the_read_reach_their_seat_calls_and_splice_their_values() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    // The source stays ASCII: `{E}` stands for an e-acute, which crosses unescaped.
    let spelled: &str =
        &r#"{"b":1,"a":[-9223372036854775808,{"d":3,"c":"\u0001{E}"}],"n":[null,-1]}"#
            .replace("{E}", "\u{e9}");
    let (result, raws) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 9, "seated", "");
        let seated = far.raw(3000).expect("the seated return");
        far.ask(
            1,
            10,
            "write",
            &r#","key":"k","value": { "b" : 1, "a":[ -9223372036854775808 ,{"d":3,"c":"\u0001{E}"}],"n":[null,-1]}"#
                .replace("{E}", "\u{e9}"),
        );
        let wrote = far.raw(3000).expect("the write's return");
        far.ask(1, 11, "read", r#","key":"k""#);
        let read = far.raw(3000).expect("the read's return");
        far.ask(1, 12, "read", r#","key":"never""#);
        let absent = far.raw(3000).expect("the read's return");
        far.end(1, 13, "null");
        [seated, wrote, read, absent].map(|r| String::from_utf8(r).expect("UTF-8"))
    });
    assert!(result.is_ok(), "{result:?} {}", lines.text());
    assert_eq!(
        raws,
        [
            r#"{"kind":"return","pass":1,"tag":9,"value":true}"#.to_string(),
            r#"{"kind":"return","pass":1,"tag":10,"value":true}"#.to_string(),
            format!(
                r#"{{"kind":"return","pass":1,"tag":11,"value":{{"found":true,"value":{spelled}}}}}"#
            ),
            r#"{"kind":"return","pass":1,"tag":12,"value":{"found":false}}"#.to_string(),
        ]
    );
    assert_eq!(
        seat.calls[1..4],
        [
            Call::Write("k".to_string(), spelled.to_string()),
            Call::Read("k".to_string()),
            Call::Read("never".to_string()),
        ]
    );
    let rendered: Vec<(&str, &str, &str)> = seat
        .asked
        .iter()
        .map(|a| (a.ask.as_str(), a.rendered.0.as_str(), a.rendered.1.as_str()))
        .collect();
    let read_value = format!(r#"{{"found":true,"value":{spelled}}}"#);
    let write_arguments = format!(r#"{{"key":"k","value":{spelled}}}"#);
    assert_eq!(
        rendered,
        vec![
            ("seated", "{}", "true"),
            ("write", write_arguments.as_str(), "true"),
            ("read", r#"{"key":"k"}"#, read_value.as_str()),
            ("read", r#"{"key":"never"}"#, r#"{"found":false}"#),
        ]
    );
    let chosen = weaver_trace::Written {
        run: "r-1".into(),
        sequence: 7,
        landed: Some(3),
    };
    assert_eq!(
        seat.asked
            .iter()
            .map(|a| a.written.clone())
            .collect::<Vec<_>>(),
        vec![None, None, Some(chosen), None],
        "the found read alone names the write it answered"
    );
}

/// **A halted pass still writes and reads** (the contract's section 3.2): a
/// stop heard while the relay waits halts the pass, and the write and the
/// read that follow reach the seat and return as in an open pass.
///
/// Perturbation: answer a halted pass's write `null` without the seat, as the
/// flush does; this fails.
#[test]
fn a_halted_pass_still_writes_and_reads() {
    let (mut relay, far, _lines) = made(wide());
    let mut seat = stand();
    seat.halt_on_wait = Some(Halt::Directive);
    let (_, values) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "write", r#","key":"why","value":"stopped""#);
        let wrote = far.frame().expect("a return");
        far.ask(1, 1, "read", r#","key":"why""#);
        let read = far.frame().expect("a return");
        far.end(1, 2, "null");
        (wrote, read)
    });
    assert!(seat.halt.is_some(), "the pass halted");
    assert_eq!(values.0["value"], json!(true));
    assert_eq!(
        values.1["value"],
        json!({"found": true, "value": "stopped"})
    );
    assert!(
        seat.calls
            .contains(&Call::Write("why".to_string(), r#""stopped""#.to_string()))
    );
}

/// **A write whose `state.write` the record refuses sends the loop nothing
/// more** (the contract's section 3.2): no `return`, no `loop.ask`, the pass
/// closed with its halt, no `fault`, and the relay broken for the load.
///
/// Perturbation: answer the refused write `false`, as a lost tee; this fails.
#[test]
fn a_write_the_record_refuses_sends_the_loop_nothing() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    seat.refuse_write = true;
    let (result, after) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "write", r#","key":"k","value":1"#);
        far.frame()
    });
    assert_eq!(after, None, "no return reached the loop");
    assert!(lost(&result), "{result:?}");
    assert!(seat.asked.is_empty(), "no loop.ask");
    assert!(
        matches!(seat.calls.last(), Some(Call::Close(PassEnd::Ended))),
        "closed with the halt, no break: {:?}",
        seat.calls
    );
    assert_eq!(
        lines.text(),
        "weaver-coordinator: the loop relay stopped: the record did not take a loop.ask or a state.write\n"
    );
    let (again, _) = drive(&mut relay, &far, &mut seat, "y", |_| ());
    assert!(broke(&again), "{again:?}");
}

/// **A read the member does not answer returns `null`** (the contract's row
/// 9): the seat's `None` crosses as the value `null`, recorded so.
///
/// Perturbation: answer the silent read `{"found":false}`; this fails.
#[test]
fn a_read_the_member_does_not_answer_returns_null() {
    let (mut relay, far, _lines) = made(wide());
    let mut seat = stand();
    seat.silent_member = true;
    let (_, raw) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "read", r#","key":"k""#);
        let raw = far.raw(3000).expect("a return");
        far.end(1, 1, "null");
        raw
    });
    assert_eq!(raw, br#"{"kind":"return","pass":1,"tag":0,"value":null}"#);
    assert_eq!(seat.asked[0].rendered.1, "null");
}

/// **A query reaches its seat call and splices its value** (the contract's
/// row 10): the seat is called with the name and `params` spelled compactly,
/// members in the order sent; the member's value crosses spliced, never
/// parsed, into the `return` and the `loop.ask` alike; the mark rides on the
/// `loop.ask` alone; a refusal returns `{"refused":r}` with no mark; a silent
/// member returns `null`.
///
/// Perturbations: render the value through `serde_json::Value`, and its
/// members sort; drop the mark from the `loop.ask`; carry the mark onto a
/// refusal; each fails here.
#[test]
fn a_query_reaches_its_seat_call_and_splices_its_value() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    let (result, raws) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(
            1,
            3,
            "query",
            r#","name":"entry","params": { "key" : "k", "low":-9223372036854775808, "on":true }"#,
        );
        let raw = far.raw(3000).expect("the query's return");
        far.end(1, 4, "null");
        raw
    });
    assert!(result.is_ok(), "{result:?} {}", lines.text());
    assert_eq!(
        String::from_utf8(raws).expect("UTF-8"),
        r#"{"kind":"return","pass":1,"tag":3,"value":{"columns":["value"],"rows":[[{"b":1,"a":2}]],"more":false}}"#
    );
    let params = r#"{"key":"k","low":-9223372036854775808,"on":true}"#;
    assert_eq!(
        seat.calls[1],
        Call::Query("entry".to_string(), params.to_string())
    );
    let asked = &seat.asked[0];
    assert_eq!(asked.ask, "query");
    assert_eq!(
        asked.rendered,
        (
            format!(r#"{{"name":"entry","params":{params}}}"#),
            r#"{"columns":["value"],"rows":[[{"b":1,"a":2}]],"more":false}"#.to_string()
        )
    );
    assert_eq!(asked.origin, Some(weaver_trace::Origin::Model));
    assert_eq!(asked.written, None);

    let (mut relay, far, _lines) = made(wide());
    let mut seat = stand();
    seat.query = Some(QueryAnswer::Refused("unknown-query"));
    let (_, refused) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "query", r#","name":"nothing","params":{}"#);
        let refused = far.frame().expect("a return");
        far.end(1, 1, "null");
        refused
    });
    assert_eq!(refused["value"], json!({"refused": "unknown-query"}));
    assert_eq!(seat.asked[0].origin, None, "a refusal carries no mark");

    let (mut relay, far, _lines) = made(wide());
    let mut seat = stand();
    seat.query = None;
    let (_, silent) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "query", r#","name":"entry","params":{"key":"k"}"#);
        let silent = far.frame().expect("a return");
        far.end(1, 1, "null");
        silent
    });
    assert_eq!(silent["value"], Value::Null);
    assert_eq!(seat.asked[0].rendered.1, "null");
}

/// **An answer marked `filter` is recorded `external`** (`weaver-trace-Spec`
/// section 3, `state-management-spec-16` TF-ROW): no record carries `filter`,
/// and the loop reads the value whole, its rows' own `origin` still `filter`.
///
/// Perturbation: record `filter` as `operator`, or as no mark, and this fails.
#[test]
fn a_query_answer_marked_filter_is_recorded_external() {
    let rows = r#"{"columns":["origin"],"rows":[["filter"]],"more":false}"#;
    let (mut relay, far, _lines) = made(wide());
    let mut seat = stand();
    seat.query = Some(QueryAnswer::Answered {
        value: serde_json::value::RawValue::from_string(rows.to_string()).expect("a value"),
        origin: Some(AnswerOrigin::Filter),
    });
    let (_, returned) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "query", r#","name":"seen","params":{}"#);
        let returned = far.frame().expect("a return");
        far.end(1, 1, "null");
        returned
    });
    assert_eq!(
        returned["value"],
        serde_json::from_str::<Value>(rows).unwrap()
    );
    assert_eq!(seat.asked[0].rendered.1, rows);
    assert_eq!(seat.asked[0].origin, Some(weaver_trace::Origin::External));
}

/// **A halted pass answers a query `null` and asks the member nothing** (the
/// contract's section 3.2), so a stop waits on no query, while its
/// `loop.ask` is still written.
///
/// Perturbation: ask the seat in a halted pass, as a read does; this fails.
#[test]
fn a_halted_pass_answers_a_query_null_and_asks_nothing() {
    let (mut relay, far, _lines) = made(wide());
    let mut seat = stand();
    seat.halt_on_wait = Some(Halt::Directive);
    let (_, value) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(1, 0, "query", r#","name":"entry","params":{"key":"k"}"#);
        let value = far.frame().expect("a return");
        far.end(1, 1, "null");
        value
    });
    assert!(seat.halt.is_some(), "the pass halted");
    assert_eq!(value["value"], Value::Null);
    assert!(
        !seat
            .calls
            .iter()
            .any(|call| matches!(call, Call::Query(..))),
        "no query reached the seat: {:?}",
        seat.calls
    );
    assert_eq!(seat.asked[0].ask, "query");
}

/// **A change reaches its seat call and its value the loop** (the contract's
/// row 13): the name and the values as sent, no table and no origin among them,
/// each of its three values as the contract spells it, one `loop.ask` each,
/// which names the record the change made where one stands.
///
/// Perturbations: answer a refusal as `null`; sort the values; drop `written`
/// from the ask; each fails here.
#[test]
fn a_change_reaches_its_seat_call_and_answers_in_its_three_forms() {
    let made_record = weaver_trace::Written {
        run: "r-1".into(),
        sequence: 9,
        landed: None,
    };
    for (came_to, value, record) in [
        (
            StateChanged::Landed,
            json!({"landed": true}),
            Some(made_record.clone()),
        ),
        (
            StateChanged::Refused("no-row"),
            json!({"refused": "no-row"}),
            None,
        ),
        (StateChanged::Unanswered, Value::Null, Some(made_record)),
    ] {
        let (mut relay, far, _lines) = made(wide());
        let mut seat = stand();
        seat.change = Changed {
            came_to,
            written: record.clone(),
        };
        let (result, returned) = drive(&mut relay, &far, &mut seat, "x", |far| {
            far.frame().expect("the pass");
            far.ask(
                1,
                0,
                "change_state",
                r#","name":"change_working","values":{ "place":"bag", "amount" : 3,"value":null}"#,
            );
            let returned = far.frame().expect("a return");
            far.end(1, 1, "null");
            returned
        });
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(returned["value"], value);
        assert_eq!(
            seat.calls[1],
            Call::Change(
                "change_working".into(),
                vec![
                    ("place".into(), Strict::Str("bag".into())),
                    ("amount".into(), Strict::Int(3)),
                    ("value".into(), Strict::Null),
                ]
            )
        );
        let asked = &seat.asked[0];
        assert_eq!(asked.ask, "change_state");
        assert_eq!(
            asked.rendered,
            (
                r#"{"name":"change_working","values":{"place":"bag","amount":3,"value":null}}"#
                    .to_string(),
                value.to_string()
            )
        );
        assert_eq!(asked.origin, None);
        assert_eq!(asked.written, record, "the record it made, on its ask");
        assert!(returned.get("written").is_none(), "{returned}");
    }
}

/// **A halted pass makes no change** (the contract's section 3.2): `null` to
/// the loop, nothing asked of the seat, its `loop.ask` still written.
///
/// Perturbation: ask the seat in a halted pass, and this fails.
#[test]
fn a_halted_pass_makes_no_change() {
    let (mut relay, far, _lines) = made(wide());
    let mut seat = stand();
    seat.halt_on_wait = Some(Halt::Directive);
    let (_, returned) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(
            1,
            0,
            "change_state",
            r#","name":"remove_note","values":{"id":7}"#,
        );
        let returned = far.frame().expect("a return");
        far.end(1, 1, "null");
        returned
    });
    assert!(seat.halt.is_some(), "the pass halted");
    assert_eq!(returned["value"], Value::Null);
    let changed = |call: &Call| matches!(call, Call::Change(..));
    assert!(!seat.calls.iter().any(changed), "{:?}", seat.calls);
    assert_eq!(seat.asked[0].ask, "change_state");
}

/// **A change the record did not take sends the loop nothing more** (section
/// 3.2), as a write's record does: no return, no `loop.ask`, the pass lost.
///
/// Perturbation: answer the loop `null` instead, and a return reaches it.
#[test]
fn a_change_the_record_did_not_take_ends_the_relay() {
    let (mut relay, far, _lines) = made(wide());
    let mut seat = stand();
    seat.refuse_write = true;
    let (result, returned) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(
            1,
            0,
            "change_state",
            r#","name":"remove_note","values":{"id":7}"#,
        );
        far.raw(300)
    });
    assert!(matches!(result, Err(TurnError::ChannelLost)), "{result:?}");
    assert!(returned.is_none(), "{returned:?}");
    assert!(seat.asked.is_empty(), "no loop.ask of it");
}

/// **A change's time counts toward the pass's bound** as a query's does
/// (section 5). Perturbation: leave it out of the budget, and the return comes.
#[test]
fn a_changes_time_counts_toward_the_pass_bound() {
    let (mut relay, far, lines) = made(Bounds {
        pass: Duration::from_millis(300),
        ..wide()
    });
    let mut seat = stand();
    seat.query_takes = Duration::from_millis(400);
    let (result, returned) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        far.ask(
            1,
            0,
            "change_state",
            r#","name":"remove_note","values":{"id":7}"#,
        );
        far.frame().is_some()
    });
    assert!(broke(&result), "{result:?} {}", lines.text());
    assert!(!returned, "the bound had passed before the return");
}

/// **A wait for the state member that brought no answer counts toward the
/// pass's bound**, at a `recall`, a `shape` and a `read`, and one that did does
/// not (section 5, #1120). Perturbations: leave an ask's wait out, and its
/// return comes; count the answered one too, and the last rows break.
#[test]
fn a_state_wait_without_an_answer_counts_toward_the_pass_bound() {
    for (ask, more) in [
        ("recall", r#","last_turns":4"#),
        ("shape", ""),
        ("read", r#","key":"k""#),
    ] {
        for answered in [false, true] {
            let (mut relay, far, lines) = made(Bounds {
                pass: Duration::from_millis(300),
                ..wide()
            });
            let mut seat = stand();
            seat.state_takes = Duration::from_millis(400);
            seat.silent_member = !answered;
            seat.recall = answered.then(Vec::new);
            seat.shape = answered.then(|| SessionShape { runs: Vec::new() });
            let (result, returned) = drive(&mut relay, &far, &mut seat, "x", |far| {
                far.frame().expect("the pass");
                far.ask(1, 0, ask, more);
                let returned = far.frame().is_some();
                if returned {
                    far.turn(1, 1, "go");
                }
                returned
            });
            assert_eq!(returned, answered, "{ask}: {result:?}");
            assert_eq!(broke(&result), !answered, "{ask}: {}", lines.text());
        }
    }
}

/// **A query's time counts toward the pass's bound** (the contract's section
/// 5, `weaver-coordinator-Spec` section 6), as the seat's other time does not: a
/// seat holding each query 1.9 seconds, under the state seam's two-second
/// answer bound, answers five queries inside the contract's 10 seconds, and
/// the pass breaks on the sixth query's `return` send, the sum then past
/// them, so no sixth `return` reaches the loop.
///
/// Perturbation: leave the query's time out of the budget, as `seated`'s is;
/// the sixth return is then sent and this fails.
#[test]
fn a_querys_time_counts_toward_the_pass_bound() {
    let (mut relay, far, lines) = made(wide());
    let mut seat = stand();
    seat.query_takes = Duration::from_millis(1900);
    let (result, returned) = drive(&mut relay, &far, &mut seat, "x", |far| {
        far.frame().expect("the pass");
        let mut returned = 0;
        for tag in 0..6 {
            far.ask(1, tag, "query", r#","name":"entry","params":{}"#);
            if far.frame().is_none() {
                break;
            }
            returned += 1;
        }
        returned
    });
    assert!(broke(&result), "{result:?}");
    assert_eq!(returned, 5, "five returns, none for the sixth query");
    assert_eq!(
        lines.text(),
        format!("{PREFIX}the bound expired in a send\n")
    );
}

/// **A loop whose process was killed says so in the break's one reason**, in a
/// pass and at the look before one, and a break of a loop that stands does not
/// (`weaver-coordinator-Spec` section 2.2). Perturbation: ask with the loop's
/// end still open, and the last part waits for an end that does not come.
#[test]
fn a_break_says_how_the_loop_ended() {
    let killed = || crate::ending::tests::ended("kill -9 $$");
    let (relay, far, _lines) = made(quick());
    let mut relay = relay.of_process(killed());
    drop(far);
    // A child that another test forks holds the end until its exec.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let reason = loop {
        if let Some(reason) = relay.look() {
            break reason;
        }
        assert!(std::time::Instant::now() < until, "the end never closed");
        std::thread::sleep(std::time::Duration::from_millis(1));
    };
    assert!(
        reason.contains("; the loop was ended by signal 9 (SIGKILL)"),
        "{reason}"
    );

    let (relay, far, _lines) = made(quick());
    let mut relay = relay.of_process(killed());
    far.send("no frame");
    let reason = relay.look().expect("a break");
    assert!(!reason.contains("ended by"), "{reason}");
}
