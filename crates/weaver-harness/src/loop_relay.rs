//! **The loop relay**, per `weaver-harness-loop-contract` version 2: the
//! harness's function of the entry's type for a loop on the far end of one
//! `SOCK_SEQPACKET` pair. It opens the pass's turn, sends the pass, and calls,
//! for each ask the loop makes, the [`Seat`] method its row names, authoring
//! one `loop.ask` per answered ask through the seat; the loop's `end` or
//! `refuse` closes the turn. The harness authors every event: the relay
//! renders what the seat records, and the loop reaches nothing but its end of
//! the pair.
//!
//! **The relay names only what it can see** (the contract's section 0). It
//! answers asks one at a time in arrival order and counts nothing outstanding.
//! Every break of the contract's section 4 is one it observes on its own end,
//! named in one line on the writer it is given (the worker's standard error
//! when deployed) and in the `loop_broken` fault before the turn's close, and
//! answered `Err(TurnError::ChannelLost)`.
//!
//! The relay's states are the contract's section 3.1. `Unannounced` lasts only
//! while [`LoopRelay::make`] reads the `hello`. `Open(N, a, d)` and
//! `Halted(N, a, d, r)` last only inside one call of [`LoopRelay::pass`], the
//! halt held by the seat, so between calls the relay is `Idle` or `Broken`.

use std::collections::HashSet;
use std::fmt;
use std::io::{IoSlice, IoSliceMut, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::time::{Duration, Instant};

use nix::errno::Errno;
use nix::poll::{PollFd, PollFlags, poll};
use nix::sys::socket::{MsgFlags, recvmsg, sendmsg};
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Value, json};
use weaver_traits::{ContentBlock, Message, Role};
use weaver_types::{LOOP_PASS_ASKS, LOOP_PASS_BOUND_MS, MAX_ENVELOPE_BYTES};

use crate::channel::{reassemble_if_series, send_segmented};
use crate::engine::{Decoded, LoopWait, PassEnd, StepSampling, TurnError, TurnOutcome};
use crate::failure::ChannelFault;
use crate::seat::{Seat, wait_alone};
use crate::state::{Recalled, SessionShape};

/// The `hello`'s `version`, the contract's section 2.1.
pub const LOOP_VERSION: &str = "weaver-loop/2";

/// The longest adapter name a decode may carry, in bytes (the contract's
/// section 2.2).
const ADAPTER_BYTES: usize = 255;

/// The relay's bounds: the `hello`'s own wait, the pass's summed waits, and
/// the asks a pass may make (the contract's sections 3 and 5). Deployed, they
/// are the floor's constants. A test sets shorter waits so a bound expires in
/// milliseconds.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bounds {
    pub(crate) hello: Duration,
    pub(crate) pass: Duration,
    pub(crate) asks: u64,
}

impl Bounds {
    pub(crate) fn contract() -> Self {
        Bounds {
            hello: Duration::from_millis(LOOP_PASS_BOUND_MS),
            pass: Duration::from_millis(LOOP_PASS_BOUND_MS),
            asks: LOOP_PASS_ASKS,
        }
    }
}

/// Why making the relay failed: the `hello` was not read, or not the one the
/// relay was given to expect. A failed `hello` refuses the load
/// (`weaver-harness-Spec` section 2.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelloRefused {
    pub reason: String,
}

/// The relay over one end of the loop's pair, `Idle` or `Broken` between
/// passes.
pub struct LoopRelay<W: Write> {
    end: OwnedFd,
    bounds: Bounds,
    reasons: W,
    pass: u64,
    broken: bool,
}

/// The wait a frame's reads and sends take on the loop's end: the seat's,
/// with the harness's ear open, or the end's alone for the `hello`.
type Waiting<'w> = dyn for<'a> FnMut(BorrowedFd<'a>, PollFlags, Instant) -> LoopWait + 'w;

impl<W: Write> LoopRelay<W> {
    /// Make the relay: read the loop's `hello` under its own bound and compare
    /// its version and its digest with `wires_sha256`, the digest of the wire
    /// file the loop was handed (the contract's section 3.1). The relay is
    /// `Idle` when this returns, and the harness is never handed one that has
    /// not read its `hello`.
    pub fn make(end: OwnedFd, wires_sha256: &str, reasons: W) -> Result<Self, HelloRefused> {
        Self::make_bounded(end, wires_sha256, reasons, Bounds::contract())
    }

    pub(crate) fn make_bounded(
        end: OwnedFd,
        wires_sha256: &str,
        mut reasons: W,
        bounds: Bounds,
    ) -> Result<Self, HelloRefused> {
        let mut budget = Budget { left: bounds.hello };
        let heard = recv_frame(end.as_fd(), &mut budget, &mut wait_alone)
            .and_then(|raw| hello(&raw, wires_sha256));
        if let Err(cause) = heard {
            let _ = writeln!(
                reasons,
                "weaver-harness: the loop relay refused the loop's hello: {cause}"
            );
            return Err(HelloRefused {
                reason: cause.to_string(),
            });
        }
        Ok(LoopRelay {
            end,
            bounds,
            reasons,
            pass: 0,
            broken: false,
        })
    }

    /// **The stop, the relay's own act** (`weaver-harness-Spec` section 2.5,
    /// the stop): the end is shut down both ways and handed back for the
    /// caller to close. A shutdown stands at once on the far end even where a
    /// child forked since holds a copy of this end, where a close alone does
    /// not, so the loop reads its end of file and exits.
    pub fn shut_down(self) -> OwnedFd {
        let _ = nix::sys::socket::shutdown(self.end.as_raw_fd(), nix::sys::socket::Shutdown::Both);
        self.end
    }

    /// **The entry**: one pass, from the turn's open to the loop's `end` or
    /// `refuse` (the contract's section 3.2), answered by the seat's close of
    /// the turn as section 3.3's invariant 11 reads it. Every break names its
    /// reason once, closes the turn after the `loop_broken` fault, answers
    /// `ChannelLost` and leaves the relay `Broken`, where every later call
    /// answers `ChannelLost` at once and sends nothing. A break found by the
    /// look before the pass opens no turn.
    pub fn pass(&mut self, seat: &mut impl Seat, text: &str) -> Result<TurnOutcome, TurnError> {
        if self.broken {
            return Err(TurnError::ChannelLost);
        }
        // The look before a pass (the contract's section 3.2): a frame or an
        // end of file already standing is a break, whatever pass it names.
        if standing(self.end.as_fd()) {
            self.break_with(&Break::Standing);
            return Err(TurnError::ChannelLost);
        }
        // "Opens the turn" lands before the `pass` frame is sent.
        seat.open_pass(text)?;
        self.pass += 1;
        match self.run(seat, text) {
            Ok(Some(end)) => seat.close_pass(end),
            // **The record did not take a `loop.ask`** (the contract's
            // section 3.2): the loop was sent nothing more, the pass closes
            // with the halt the failed record set, authoring nothing over a
            // latched record, and the relay answers as a lost pass does
            // (invariant 11). It is no break of the loop's, so no `fault`.
            Ok(None) => {
                self.broken = true;
                let _ = writeln!(
                    self.reasons,
                    "weaver-harness: the loop relay stopped: the record did not take a loop.ask"
                );
                let _ = seat.close_pass(PassEnd::Ended);
                Err(TurnError::ChannelLost)
            }
            Err(cause) => {
                self.break_with(&cause);
                let _ = seat.close_pass(PassEnd::Broken(cause.to_string()));
                Err(TurnError::ChannelLost)
            }
        }
    }

    fn break_with(&mut self, cause: &Break) {
        self.broken = true;
        let _ = writeln!(
            self.reasons,
            "weaver-harness: the loop relay broke: {cause}"
        );
    }

    /// One pass's frames: its end, or `None` where the record did not take
    /// an answered ask's `loop.ask` and the `return` was never sent.
    fn run(&mut self, seat: &mut impl Seat, text: &str) -> Result<Option<PassEnd>, Break> {
        let end = self.end.as_fd();
        let open = self.pass;
        let mut budget = Budget {
            left: self.bounds.pass,
        };
        send_frame(
            end,
            &mut budget,
            &mut |e, f, u| seat.wait_loop(e, f, u),
            &json!({"kind": "pass", "pass": open, "text": text}),
        )?;
        let mut asked: u64 = 0;
        let mut tags: HashSet<u64> = HashSet::new();
        // Each decode of the pass, in order: true where it returned a
        // generation, the only decodes a reply may name.
        let mut generated: Vec<bool> = Vec::new();
        loop {
            let raw = recv_frame(end, &mut budget, &mut |e, f, u| seat.wait_loop(e, f, u))?;
            match loop_frame(&raw)? {
                LoopFrame::Refuse { pass } => {
                    if pass != open {
                        return Err(Break::OtherPass { named: pass, open });
                    }
                    return Ok(Some(PassEnd::Refused));
                }
                LoopFrame::Ask { pass, tag, ask } => {
                    if pass != open {
                        return Err(Break::OtherPass { named: pass, open });
                    }
                    if asked >= self.bounds.asks {
                        return Err(Break::TooManyAsks(self.bounds.asks));
                    }
                    if !tags.insert(tag) {
                        return Err(Break::TagTwice(tag));
                    }
                    asked += 1;
                    let (name, arguments, value) = match ask {
                        Ask::End(reply) => {
                            return match reply {
                                Reply::Ended => Ok(PassEnd::Ended),
                                Reply::Text(text) => Ok(PassEnd::Text(text)),
                                Reply::Decode(n) => {
                                    let named = n
                                        .checked_sub(1)
                                        .and_then(|i| generated.get(i as usize))
                                        .copied()
                                        .unwrap_or(false);
                                    if named {
                                        Ok(PassEnd::Decode(n))
                                    } else {
                                        Err(Break::ReplyNamesNoGeneration(n))
                                    }
                                }
                            }
                            .map(Some);
                        }
                        Ask::Seated => ("seated", json!({}), json!(seat.seated())),
                        Ask::FirstTurn => ("first_turn", json!({}), json!(seat.first_turn())),
                        Ask::Fullness => (
                            "fullness",
                            json!({}),
                            match seat.fullness() {
                                Some((resident, capacity)) => {
                                    json!({"resident": resident, "capacity": capacity})
                                }
                                None => Value::Null,
                            },
                        ),
                        // A halted pass's flush asks the seat nothing.
                        Ask::Flush(keep) => (
                            "flush",
                            json!({"keep": keep}),
                            match seat.halted() {
                                true => Value::Null,
                                false => match seat.flush(keep) {
                                    Some((before, after)) => {
                                        json!({"resident_before": before, "resident_after": after})
                                    }
                                    None => Value::Null,
                                },
                            },
                        ),
                        Ask::Recall(last_turns) => (
                            "recall",
                            json!({"last_turns": last_turns}),
                            seat.recall(last_turns)
                                .map_or(Value::Null, |events| recalled(&events)),
                        ),
                        Ask::Shape => (
                            "shape",
                            json!({}),
                            seat.session_shape()
                                .map_or(Value::Null, |shape| shaped(&shape)),
                        ),
                        Ask::Decode {
                            delta,
                            sampling,
                            parsed,
                            adapter,
                        } => {
                            let arguments = json!({
                                "delta": rendered_delta(&delta),
                                "sampling": parsed,
                                "adapter": adapter,
                            });
                            let decoded = seat.decode(delta, sampling, adapter.as_deref());
                            generated.push(matches!(decoded, Decoded::Generated(_)));
                            ("decode", arguments, decoded_value(&decoded))
                        }
                    };
                    // One `loop.ask` per answered ask, after the port's own
                    // events and before the `return` (the contract's 2.2).
                    // A value the record did not take never reaches the loop.
                    // Each member is rendered once here, as the record holds
                    // it.
                    let rendered = |member: &Value| {
                        serde_json::value::to_raw_value(member).expect("a JSON value renders")
                    };
                    if !seat.record_ask(name, tag, &rendered(&arguments), &rendered(&value)) {
                        return Ok(None);
                    }
                    send_frame(
                        end,
                        &mut budget,
                        &mut |e, f, u| seat.wait_loop(e, f, u),
                        &json!({"kind": "return", "pass": open, "tag": tag, "value": value}),
                    )?;
                }
            }
        }
    }
}

/// A decode's answer as the contract's section 2.2 carries it: a
/// generation, its cut named, or a halt.
fn decoded_value(decoded: &Decoded) -> Value {
    match decoded {
        Decoded::Generated(generation) => json!({
            "decode": generation.decode,
            "text": generation.text,
            "finish": match generation.finish {
                weaver_types::Finish::Completed => "completed",
                weaver_types::Finish::Stopped => "stopped",
                weaver_types::Finish::Length => "length",
            },
            "resident": generation.resident,
            "capacity": generation.capacity,
            "cut": if generation.cut { json!("unload") } else { Value::Null },
        }),
        Decoded::Halted { decode, halted } => json!({"decode": decode, "halted": halted.as_str()}),
    }
}

/// A delta as the relay parsed it, rendered back in the ask's form for the
/// `loop.ask`'s arguments.
fn rendered_delta(delta: &[Message]) -> Value {
    Value::Array(
        delta
            .iter()
            .map(|message| {
                json!({
                    "role": match message.role {
                        Role::System => "system",
                        _ => "user",
                    },
                    "content": message.content.iter().map(|block| match block {
                        ContentBlock::Text { text } => json!({"type": "text", "text": text}),
                        _ => Value::Null,
                    }).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

/// A recall's events as the contract's section 2.2 carries them.
fn recalled(events: &[Recalled]) -> Value {
    Value::Array(
        events
            .iter()
            .map(|event| {
                json!({
                    "kind": event.kind,
                    "run": event.run,
                    "turn": event.turn,
                    "sequence": event.sequence,
                    "pairs": event.pairs.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

/// A session's shape as the contract's section 2.2 carries it.
fn shaped(shape: &SessionShape) -> Value {
    json!({
        "runs": shape.runs.iter().map(|run| json!({
            "run": run.run,
            "kinds": run.kinds.iter().map(|(k, n)| json!([k, n])).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

// ---- The waits, summed on one budget per pass (the contract's section 5).

/// What is left of a pass's bound. Every wait on the socket, the poll and the
/// call after it, is taken from it, and nothing else is: the harness's time
/// inside a seat's call is not the loop's.
struct Budget {
    left: Duration,
}

impl Budget {
    fn spend(&mut self, since: Instant) {
        self.spend_less(since, Duration::ZERO);
    }
    /// What passed since `since`, less the harness's own time inside it.
    fn spend_less(&mut self, since: Instant, harness: Duration) {
        self.left = self
            .left
            .saturating_sub(since.elapsed().saturating_sub(harness));
    }
}

#[derive(Clone, Copy)]
enum Wait {
    Read,
    Send,
}

/// Wait for the end to be ready for `wait`, spending the wait from `budget`.
/// The seat's wait keeps the harness's ear open: a stop or an unload heard in
/// it halts the pass, and the wait goes on under what is left.
fn ready(
    end: BorrowedFd<'_>,
    budget: &mut Budget,
    waiting: &mut Waiting<'_>,
    wait: Wait,
) -> Result<(), Break> {
    let (flags, expired) = match wait {
        Wait::Read => (PollFlags::POLLIN, Break::BoundInRead),
        Wait::Send => (PollFlags::POLLOUT, Break::BoundInSend),
    };
    loop {
        if budget.left.is_zero() {
            return Err(expired);
        }
        let started = Instant::now();
        let waited = waiting(end, flags, started + budget.left);
        match waited {
            LoopWait::Heard(harness) => budget.spend_less(started, harness),
            _ => budget.spend(started),
        }
        match waited {
            LoopWait::Quiet | LoopWait::Heard(_) => continue,
            LoopWait::Ready => return Ok(()),
            LoopWait::Failed => {
                return Err(match wait {
                    Wait::Read => Break::ReadFailed,
                    Wait::Send => Break::SendFailed,
                });
            }
        }
    }
}

/// One message off the end, under the budget.
fn recv_one(
    end: BorrowedFd<'_>,
    budget: &mut Budget,
    waiting: &mut Waiting<'_>,
) -> Result<Vec<u8>, Break> {
    let mut buffer = vec![0u8; MAX_ENVELOPE_BYTES];
    loop {
        ready(end, budget, waiting, Wait::Read)?;
        let started = Instant::now();
        let mut slices = [IoSliceMut::new(&mut buffer)];
        let received = recvmsg::<()>(end.as_raw_fd(), &mut slices, None, MsgFlags::MSG_DONTWAIT)
            .map(|message| (message.bytes, message.flags));
        budget.spend(started);
        match received {
            Ok((_, flags)) if flags.contains(MsgFlags::MSG_TRUNC) => return Err(Break::Oversized),
            Ok((0, _)) => return Err(Break::EndOfFile),
            Ok((read, _)) => {
                buffer.truncate(read);
                return Ok(buffer);
            }
            Err(Errno::EAGAIN | Errno::EINTR) => continue,
            Err(_) => return Err(Break::ReadFailed),
        }
    }
}

/// One message onto the end, under the budget. A `SOCK_SEQPACKET` send is
/// whole or refused, so a send that reports fewer bytes is a break.
fn send_one(
    end: BorrowedFd<'_>,
    budget: &mut Budget,
    waiting: &mut Waiting<'_>,
    body: &[u8],
) -> Result<(), Break> {
    loop {
        ready(end, budget, waiting, Wait::Send)?;
        let started = Instant::now();
        let slices = [IoSlice::new(body)];
        let sent = sendmsg::<()>(
            end.as_raw_fd(),
            &slices,
            &[],
            MsgFlags::MSG_DONTWAIT | MsgFlags::MSG_NOSIGNAL,
            None,
        );
        budget.spend(started);
        match sent {
            Ok(n) if n == body.len() => return Ok(()),
            Ok(_) => return Err(Break::SendUnfinished),
            Err(Errno::EAGAIN | Errno::EINTR) => continue,
            Err(_) => return Err(Break::SendFailed),
        }
    }
}

/// One frame off the end, reassembled where it crosses as a segment series
/// (the contract's section 2.4), every slice under the same budget.
fn recv_frame(
    end: BorrowedFd<'_>,
    budget: &mut Budget,
    waiting: &mut Waiting<'_>,
) -> Result<Vec<u8>, Break> {
    let first = recv_one(end, budget, waiting)?;
    let mut inner: Option<Break> = None;
    let whole = reassemble_if_series(first, || {
        recv_one(end, budget, waiting).map_err(|cause| {
            inner = Some(cause);
            ChannelFault::Closed
        })
    });
    whole.map_err(|_| inner.take().unwrap_or(Break::Series))
}

/// One frame onto the end, as one message or as a segment series.
fn send_frame(
    end: BorrowedFd<'_>,
    budget: &mut Budget,
    waiting: &mut Waiting<'_>,
    frame: &Value,
) -> Result<(), Break> {
    let body = serde_json::to_vec(frame).map_err(|_| Break::OwnFrame)?;
    let mut inner: Option<Break> = None;
    send_segmented(&body, |bytes| {
        send_one(end, budget, waiting, bytes).map_err(|cause| {
            inner = Some(cause);
            ChannelFault::Closed
        })
    })
    .map_err(|_| inner.take().unwrap_or(Break::OwnFrame))
}

/// The look before a pass, without waiting: true where a frame, an end of
/// file or an error stands on the end.
fn standing(end: BorrowedFd<'_>) -> bool {
    loop {
        let mut fds = [PollFd::new(end, PollFlags::POLLIN)];
        match poll(&mut fds, 0u16) {
            Ok(0) => return false,
            Err(Errno::EINTR) => continue,
            Ok(_) | Err(_) => return true,
        }
    }
}

// ---- The frames, read strictly (the contract's section 2).

/// A JSON value as the contract reads it: an integer only where it was
/// written as digits within 0 to 2^64 - 1, every other number kept apart, and
/// every object's members in order, refused where one is named twice.
#[derive(Debug, Clone, PartialEq)]
enum Strict {
    Null,
    Bool(bool),
    Int(u64),
    /// Every other number, as a double: a negative integer, `-0`, a
    /// fraction, an exponent, or an integer past 2^64 - 1.
    Number(f64),
    Str(String),
    List(Vec<Strict>),
    Object(Vec<(String, Strict)>),
}

const TWICE: &str = "a member named twice in one object";

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(StrictVisitor)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Strict;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }
    fn visit_unit<E>(self) -> Result<Strict, E> {
        Ok(Strict::Null)
    }
    fn visit_none<E>(self) -> Result<Strict, E> {
        Ok(Strict::Null)
    }
    fn visit_bool<E>(self, v: bool) -> Result<Strict, E> {
        Ok(Strict::Bool(v))
    }
    // serde_json hands a literal of digits alone to `visit_u64`, a negative
    // integer to `visit_i64`, and `-0`, a fraction, an exponent or a number
    // past 2^64 - 1 to `visit_f64`.
    fn visit_u64<E>(self, v: u64) -> Result<Strict, E> {
        Ok(Strict::Int(v))
    }
    fn visit_i64<E>(self, v: i64) -> Result<Strict, E> {
        Ok(Strict::Number(v as f64))
    }
    fn visit_f64<E>(self, v: f64) -> Result<Strict, E> {
        Ok(Strict::Number(v))
    }
    fn visit_str<E>(self, v: &str) -> Result<Strict, E> {
        Ok(Strict::Str(v.to_string()))
    }
    fn visit_string<E>(self, v: String) -> Result<Strict, E> {
        Ok(Strict::Str(v))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element::<Strict>()? {
            items.push(item);
        }
        Ok(Strict::List(items))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Strict, A::Error> {
        // A set beside the list keeps the check linear: an 8 MiB frame of short members
        // must not hold the harness's thread, whose time no bound counts.
        let mut members: Vec<(String, Strict)> = Vec::new();
        let mut names: HashSet<String> = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !names.insert(key.clone()) {
                return Err(de::Error::custom(TWICE));
            }
            let value = map.next_value::<Strict>()?;
            members.push((key, value));
        }
        Ok(Strict::Object(members))
    }
}

/// One frame's members, in order.
struct Frame {
    kind: &'static str,
    members: Vec<(String, Strict)>,
}

/// Parse one frame to its object and its known kind, or the break.
fn parse(raw: &[u8]) -> Result<(String, Vec<(String, Strict)>), Break> {
    let parsed: Strict = serde_json::from_slice(raw).map_err(|e| {
        let said = e.to_string();
        if said.contains(TWICE) {
            Break::Twice
        } else if said.contains("surrogate") || said.contains("end of hex escape") {
            // serde_json says "unexpected end of hex escape" for a leading
            // surrogate with no escape after it, and names the surrogate
            // otherwise (`read.rs`:900-960 at 1.0.151).
            Break::Surrogate
        } else {
            Break::NotJson
        }
    })?;
    let Strict::Object(members) = parsed else {
        return Err(Break::NotObject);
    };
    match members.iter().find(|(k, _)| k == "kind") {
        None => Err(Break::NoKind),
        Some((_, Strict::Str(kind))) => {
            let kind = kind.clone();
            Ok((kind, members))
        }
        Some(_) => Err(Break::KindNotString),
    }
}

impl Frame {
    /// The frame holds exactly `names`, each once: a member outside them is
    /// named first, then a member missing.
    fn exactly(&self, names: &[&str]) -> Result<(), Break> {
        if let Some((extra, _)) = self
            .members
            .iter()
            .find(|(k, _)| !names.contains(&k.as_str()))
        {
            return Err(Break::Extra {
                kind: self.kind,
                member: extra.clone(),
            });
        }
        if let Some(missing) = names
            .iter()
            .find(|name| !self.members.iter().any(|(k, _)| k == *name))
        {
            return Err(Break::Missing {
                kind: self.kind,
                member: (*missing).to_string(),
            });
        }
        Ok(())
    }

    fn get(&self, name: &str) -> &Strict {
        self.members
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
            .unwrap_or(&Strict::Null)
    }

    fn int(&self, name: &str) -> Result<u64, Break> {
        match self.get(name) {
            Strict::Int(n) => Ok(*n),
            Strict::Number(_) => Err(Break::NotDigits {
                kind: self.kind,
                member: name.to_string(),
            }),
            _ => Err(Break::Type {
                kind: self.kind,
                member: name.to_string(),
                want: "an integer",
            }),
        }
    }

    fn string(&self, name: &str) -> Result<&str, Break> {
        match self.get(name) {
            Strict::Str(s) => Ok(s),
            _ => Err(Break::Type {
                kind: self.kind,
                member: name.to_string(),
                want: "a string",
            }),
        }
    }
}

/// The `hello`, read when the relay is made.
fn hello(raw: &[u8], wires_sha256: &str) -> Result<(), Break> {
    let (kind, members) = parse(raw)?;
    if kind != "hello" {
        return Err(Break::BeforeHello(kind));
    }
    let frame = Frame {
        kind: "hello",
        members,
    };
    frame.exactly(&["kind", "version", "wires_sha256"])?;
    if frame.string("version")? != LOOP_VERSION {
        return Err(Break::Version);
    }
    if frame.string("wires_sha256")? != wires_sha256 {
        return Err(Break::Digest);
    }
    Ok(())
}

/// The asks of the closed list (the contract's section 2.2), with their
/// arguments.
#[derive(Debug)]
enum Ask {
    Seated,
    FirstTurn,
    Fullness,
    Flush(u64),
    Recall(Option<u64>),
    Shape,
    Decode {
        delta: Vec<Message>,
        sampling: Option<StepSampling>,
        /// The sampling as the relay parsed it, before the temperature is
        /// carried as an `f32`, which the `loop.ask` records.
        parsed: Value,
        adapter: Option<String>,
    },
    End(Reply),
}

/// An `end`'s reply (the contract's section 2.2).
#[derive(Debug)]
enum Reply {
    Ended,
    Text(String),
    Decode(u64),
}

enum LoopFrame {
    Ask { pass: u64, tag: u64, ask: Ask },
    Refuse { pass: u64 },
}

/// One frame from the loop inside a pass.
fn loop_frame(raw: &[u8]) -> Result<LoopFrame, Break> {
    let (kind, members) = parse(raw)?;
    match kind.as_str() {
        "refuse" => {
            let frame = Frame {
                kind: "refuse",
                members,
            };
            frame.exactly(&["kind", "pass"])?;
            Ok(LoopFrame::Refuse {
                pass: frame.int("pass")?,
            })
        }
        "ask" => {
            let frame = Frame {
                kind: "ask",
                members,
            };
            let name = match frame.get("ask") {
                Strict::Str(name) => name.clone(),
                Strict::Null if !frame.members.iter().any(|(k, _)| k == "ask") => {
                    return Err(Break::Missing {
                        kind: "ask",
                        member: "ask".to_string(),
                    });
                }
                _ => {
                    return Err(Break::Type {
                        kind: "ask",
                        member: "ask".to_string(),
                        want: "a string",
                    });
                }
            };
            let arguments: &[&str] = match name.as_str() {
                "seated" | "first_turn" | "fullness" | "shape" => &[],
                "flush" => &["keep"],
                "recall" => &["last_turns"],
                "decode" => &["delta", "sampling", "adapter"],
                "end" => &["reply"],
                _ => return Err(Break::NotListed(name)),
            };
            let mut names = vec!["kind", "pass", "tag", "ask"];
            names.extend_from_slice(arguments);
            frame.exactly(&names)?;
            let pass = frame.int("pass")?;
            let tag = frame.int("tag")?;
            let ask = match name.as_str() {
                "seated" => Ask::Seated,
                "first_turn" => Ask::FirstTurn,
                "fullness" => Ask::Fullness,
                "shape" => Ask::Shape,
                "flush" => Ask::Flush(frame.int("keep")?),
                // Present either way (`exactly` above), null or an integer.
                "recall" => match frame.get("last_turns") {
                    Strict::Null => Ask::Recall(None),
                    _ => Ask::Recall(Some(frame.int("last_turns")?)),
                },
                "end" => Ask::End(reply(frame.get("reply"))?),
                _ => Ask::Decode {
                    delta: delta(frame.get("delta"))?,
                    sampling: sampling(frame.get("sampling"))?,
                    parsed: parsed(frame.get("sampling")),
                    adapter: adapter(frame.get("adapter"))?,
                },
            };
            Ok(LoopFrame::Ask { pass, tag, ask })
        }
        "hello" => Err(Break::SecondHello),
        "pass" | "return" => Err(Break::HarnessKind(kind)),
        _ => Err(Break::UnknownKind(kind)),
    }
}

/// A step's sampling, checked by hand (the contract's section 2.2): `null`,
/// or an object of one or both of `temperature` and `seed`.
fn sampling(value: &Strict) -> Result<Option<StepSampling>, Break> {
    let members = match value {
        Strict::Null => return Ok(None),
        Strict::Object(members) => members,
        _ => return Err(Break::SamplingForm),
    };
    if members.is_empty() {
        return Err(Break::SamplingForm);
    }
    let mut step = StepSampling::default();
    for (name, value) in members {
        match name.as_str() {
            "temperature" => step.temperature = Some(temperature(value)?),
            "seed" => {
                step.seed = Some(match value {
                    Strict::Int(n) => *n,
                    Strict::Number(_) => {
                        return Err(Break::NotDigits {
                            kind: "ask",
                            member: "seed".to_string(),
                        });
                    }
                    _ => {
                        return Err(Break::Type {
                            kind: "ask",
                            member: "seed".to_string(),
                            want: "an integer",
                        });
                    }
                })
            }
            _ => return Err(Break::SamplingForm),
        }
    }
    Ok(Some(step))
}

/// A temperature (the contract's section 2): a JSON number written with no
/// sign, read as a double and carried as the decode wire's `f32` rounded to
/// nearest, finite and at least 0 (`weaver-spu-Spec` section 8).
fn temperature(value: &Strict) -> Result<f32, Break> {
    let double = match value {
        Strict::Int(n) => *n as f64,
        Strict::Number(v) if !v.is_sign_negative() => *v,
        _ => return Err(Break::Temperature),
    };
    let carried = double as f32;
    if carried.is_finite() && carried >= 0.0 {
        Ok(carried)
    } else {
        Err(Break::Temperature)
    }
}

/// A value as the relay parsed it: an integer of the range as that integer,
/// every other number as the double it read.
fn parsed(value: &Strict) -> Value {
    match value {
        Strict::Null => Value::Null,
        Strict::Bool(b) => json!(b),
        Strict::Int(n) => json!(n),
        Strict::Number(v) => json!(v),
        Strict::Str(s) => json!(s),
        Strict::List(items) => Value::Array(items.iter().map(parsed).collect()),
        Strict::Object(members) => Value::Object(
            members
                .iter()
                .map(|(name, v)| (name.clone(), parsed(v)))
                .collect(),
        ),
    }
}

/// A step's adapter: `null`, or a string of 1 to 255 bytes.
fn adapter(value: &Strict) -> Result<Option<String>, Break> {
    match value {
        Strict::Null => Ok(None),
        Strict::Str(name) if !name.is_empty() && name.len() <= ADAPTER_BYTES => {
            Ok(Some(name.clone()))
        }
        _ => Err(Break::AdapterForm),
    }
}

/// An `end`'s reply: `null`, `{"text": s}` or `{"decode": n}`, exactly.
fn reply(value: &Strict) -> Result<Reply, Break> {
    let members = match value {
        Strict::Null => return Ok(Reply::Ended),
        Strict::Object(members) if members.len() == 1 => members,
        _ => return Err(Break::ReplyForm),
    };
    match &members[0] {
        (name, Strict::Str(text)) if name == "text" => Ok(Reply::Text(text.clone())),
        (name, Strict::Int(n)) if name == "decode" => Ok(Reply::Decode(*n)),
        (name, Strict::Number(_)) if name == "decode" => Err(Break::NotDigits {
            kind: "ask",
            member: "decode".to_string(),
        }),
        _ => Err(Break::ReplyForm),
    }
}

/// A delta, checked by hand (the contract's section 2.2): at least one
/// message of exactly `role` and `content`, the role `system` or `user`, and
/// at least one block of exactly `type` `text` and a string `text`.
fn delta(value: &Strict) -> Result<Vec<Message>, Break> {
    let Strict::List(items) = value else {
        return Err(Break::DeltaList);
    };
    if items.is_empty() {
        return Err(Break::DeltaList);
    }
    let mut messages = Vec::with_capacity(items.len());
    for item in items {
        let Strict::Object(members) = item else {
            return Err(Break::DeltaMessage);
        };
        let has = |name: &str| members.iter().any(|(k, _)| k == name);
        if members.len() != 2 || !has("role") || !has("content") {
            return Err(Break::DeltaMessage);
        }
        let field = |name: &str| &members.iter().find(|(k, _)| k == name).expect("present").1;
        let role = match field("role") {
            Strict::Str(role) if role == "system" => Role::System,
            Strict::Str(role) if role == "user" => Role::User,
            Strict::Str(role) => return Err(Break::DeltaRole(role.clone())),
            _ => return Err(Break::DeltaRole("(not a string)".to_string())),
        };
        let Strict::List(blocks) = field("content") else {
            return Err(Break::DeltaContent);
        };
        if blocks.is_empty() {
            return Err(Break::DeltaContent);
        }
        let mut content = Vec::with_capacity(blocks.len());
        for block in blocks {
            let Strict::Object(members) = block else {
                return Err(Break::DeltaBlock);
            };
            let typed = members.len() == 2
                && members
                    .iter()
                    .any(|(k, v)| k == "type" && *v == Strict::Str("text".to_string()));
            let text = members.iter().find_map(|(k, v)| match (k.as_str(), v) {
                ("text", Strict::Str(text)) => Some(text.clone()),
                _ => None,
            });
            match (typed, text) {
                (true, Some(text)) => content.push(ContentBlock::Text { text }),
                _ => return Err(Break::DeltaBlock),
            }
        }
        messages.push(Message { role, content });
    }
    Ok(messages)
}

// ---- The breaks (the contract's section 4), each with its one line.

#[derive(Debug, Clone, PartialEq)]
enum Break {
    NotJson,
    Twice,
    Surrogate,
    NotObject,
    Series,
    NoKind,
    KindNotString,
    UnknownKind(String),
    HarnessKind(String),
    Extra {
        kind: &'static str,
        member: String,
    },
    Missing {
        kind: &'static str,
        member: String,
    },
    Type {
        kind: &'static str,
        member: String,
        want: &'static str,
    },
    NotDigits {
        kind: &'static str,
        member: String,
    },
    BeforeHello(String),
    Version,
    Digest,
    SecondHello,
    Standing,
    OtherPass {
        named: u64,
        open: u64,
    },
    TagTwice(u64),
    TooManyAsks(u64),
    NotListed(String),
    DeltaList,
    DeltaMessage,
    DeltaRole(String),
    DeltaContent,
    DeltaBlock,
    SamplingForm,
    Temperature,
    AdapterForm,
    ReplyForm,
    ReplyNamesNoGeneration(u64),
    BoundInRead,
    BoundInSend,
    EndOfFile,
    ReadFailed,
    Oversized,
    SendFailed,
    SendUnfinished,
    OwnFrame,
}

impl fmt::Display for Break {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Break::NotJson => f.write_str("a frame that does not parse as JSON"),
            Break::Twice => f.write_str(TWICE),
            Break::Surrogate => f.write_str("a string holding a lone surrogate"),
            Break::NotObject => f.write_str("a frame that is not one JSON object"),
            Break::Series => f.write_str(
                "a frame with no kind that is not a segment preamble, or a series that breaks its rules",
            ),
            Break::NoKind => f.write_str("a frame with no kind"),
            Break::KindNotString => f.write_str("a frame whose kind is not a string"),
            Break::UnknownKind(kind) => write!(f, "an unknown kind {kind:?}"),
            Break::HarnessKind(kind) => write!(f, "the {kind} frame came from the loop, and only the harness sends it"),
            Break::Extra { kind, member } => write!(f, "a member outside the {kind} frame's: {member:?}"),
            Break::Missing { kind, member } => write!(f, "the {kind} frame lacks its member {member:?}"),
            Break::Type { kind, member, want } => write!(f, "the {kind} frame's {member:?} is not {want}"),
            Break::NotDigits { kind, member } => write!(
                f,
                "the {kind} frame's {member:?} is no integer of 0 to 2^64 - 1 written as digits"
            ),
            Break::BeforeHello(kind) => write!(f, "the {kind:?} frame came before the hello"),
            Break::Version => write!(f, "a hello whose version is not {LOOP_VERSION:?}"),
            Break::Digest => f.write_str("a hello whose digest is not the wire file's"),
            Break::SecondHello => f.write_str("a second hello"),
            Break::Standing => f.write_str("a frame or an end of file standing when a pass opens"),
            Break::OtherPass { named, open } => write!(f, "a frame naming pass {named}, not the open pass {open}"),
            Break::TagTwice(tag) => write!(f, "the tag {tag} used twice in one pass"),
            Break::TooManyAsks(bound) => write!(f, "an ask past the {bound} one pass may make"),
            Break::NotListed(name) => write!(f, "an ask outside the closed list: {name:?}"),
            Break::DeltaList => f.write_str("a delta that is not a list of at least one message"),
            Break::DeltaMessage => f.write_str("a delta message that is not exactly role and content"),
            Break::DeltaRole(role) => write!(f, "a delta role other than system or user: {role:?}"),
            Break::DeltaContent => {
                f.write_str("a delta message whose content is not a list of at least one block")
            }
            Break::DeltaBlock => {
                f.write_str("a delta block that is not exactly the type text and a string text")
            }
            Break::SamplingForm => f.write_str(
                "a sampling that is neither null nor an object of one or both of temperature and seed",
            ),
            Break::Temperature => f.write_str(
                "a temperature that is no unsigned number, or that is outside the range once carried",
            ),
            Break::AdapterForm => {
                f.write_str("an adapter that is neither null nor a string of 1 to 255 bytes")
            }
            Break::ReplyForm => {
                f.write_str("a reply that is not null, exactly a text string, or exactly a decode")
            }
            Break::ReplyNamesNoGeneration(n) => {
                write!(f, "a reply naming decode {n}, which is no generation of the pass")
            }
            Break::BoundInRead => f.write_str("the bound expired in a read"),
            Break::BoundInSend => f.write_str("the bound expired in a send"),
            Break::EndOfFile => f.write_str("the loop's end of the pair closed"),
            Break::ReadFailed => f.write_str("a read from the loop failed"),
            Break::Oversized => f.write_str("a message past the envelope's 64 KiB"),
            Break::SendFailed => f.write_str("a send to the loop failed"),
            Break::SendUnfinished => f.write_str("a send to the loop did not finish"),
            Break::OwnFrame => f.write_str("a frame of the relay's own past the total bound"),
        }
    }
}

#[cfg(test)]
mod tests;
