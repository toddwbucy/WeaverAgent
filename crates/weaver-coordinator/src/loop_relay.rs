//! **The loop relay**, per `weaver-coordinator-loop-contract` version 8: the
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
//! answered `Err(TurnError::LoopBroken)`, or as the pass's halt is.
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
use serde_json::value::RawValue;
use serde_json::{Value, json};
use weaver_traits::{ContentBlock, Message, Role};
use weaver_types::laid_loop::CONSULTS_DEFAULT;
use weaver_types::write_grammar::{self, ParseBreak, Strict, WrittenBreak};
use weaver_types::{LOOP_PASS_ASKS, LOOP_PASS_BOUND_MS, LOOP_STOP_BOUND_MS, MAX_ENVELOPE_BYTES};

use crate::channel::{reassemble_if_series, send_segmented};
use crate::engine::{Consulted, Decoded, LoopWait, PassEnd, StepSampling, TurnError, TurnOutcome};
use crate::failure::ChannelFault;
use crate::seat::{Seat, wait_alone};
use crate::state::{AnswerOrigin, QueryAnswer, ReadAnswer, Recalled, SessionShape};
use crate::state_change::{Changed, StateChanged};

/// The `hello`'s `version`, the contract's section 2.1.
pub const LOOP_VERSION: &str = "weaver-loop/8";

/// **A query's `params` bound**, 4096 bytes of its spelling as a written
/// value's, `QUERY_PARAMS_BOUND` (the contract's section 2.2), so a `query`
/// ask never needs a series.
pub const QUERY_PARAMS_BOUND: usize = 4096;

/// The longest query name, in bytes (the contract's section 2.2).
const QUERY_NAME_BYTES: usize = 64;

/// The longest adapter name a decode may carry, in bytes (the contract's
/// section 2.2).
const ADAPTER_BYTES: usize = 255;

/// **The written value's bound is the recorder's** (`weaver-trace-Spec`
/// section 3): the floor writes the number for admin, which links no trace
/// crate, and this crate, which links both, pins the two equal.
const _: () =
    assert!(weaver_types::write_grammar::WRITTEN_BOUND == weaver_trace::STATE_WRITE_VALUE_BOUND);

/// **The tee and the state member measure a frame by one number, and the names
/// a rule can cost it by the election's bound** (`weaver-trace-Spec` section
/// 11): neither the floor nor the trace crate links the other, so this crate
/// pins both here.
const _: () = {
    assert!(
        weaver_types::write_grammar::CARRYING_ELECTED_BOUND == weaver_trace::CARRYING_ELECTED_BOUND
    );
    assert!(weaver_types::SCHEMA_ELECTION_BOUND == weaver_trace::CARRY_NAMES_BOUND);
};

/// The relay's bounds: the `hello`'s own wait, the pass's summed waits, and
/// the asks a pass may make (the contract's sections 3 and 5). Deployed, they
/// are the floor's constants. A test sets shorter waits so a bound expires in
/// milliseconds.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bounds {
    pub(crate) hello: Duration,
    pub(crate) pass: Duration,
    /// What a pass the operator stopped has left, at most.
    pub(crate) stop: Duration,
    pub(crate) asks: u64,
    /// The laid loop's own decode cap, `max_decodes` (section 2.2).
    pub(crate) decodes: u8,
    /// The consults a pass may make, over all the further models.
    pub(crate) consults: u8,
}

impl Bounds {
    /// The floor's constants, and the decode cap of the loop the relay
    /// serves.
    pub(crate) fn contract(decodes: u8) -> Self {
        Bounds {
            hello: Duration::from_millis(LOOP_PASS_BOUND_MS),
            pass: Duration::from_millis(LOOP_PASS_BOUND_MS),
            stop: Duration::from_millis(LOOP_STOP_BOUND_MS),
            asks: LOOP_PASS_ASKS,
            decodes,
            consults: CONSULTS_DEFAULT,
        }
    }
}

/// Why making the relay failed: the `hello` was not read, or not the one the
/// relay was given to expect. A failed `hello` refuses the load
/// (`weaver-coordinator-Spec` section 2.5).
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
    /// The loop's process, whose ending a break's reason says.
    process: Option<nix::unistd::Pid>,
}

/// The wait a frame's reads and sends take on the loop's end: the seat's,
/// with the harness's ear open, or the end's alone for the `hello`.
type Waiting<'w> = dyn for<'a> FnMut(BorrowedFd<'a>, PollFlags, Instant) -> LoopWait + 'w;

impl<W: Write> LoopRelay<W> {
    /// Make the relay: read the loop's `hello` under its own bound and compare
    /// its version and its digest with `wires_sha256`, the digest of the wire
    /// file the loop was handed (the contract's section 3.1). The relay is
    /// `Idle` when this returns, and the harness is never handed one that has
    /// not read its `hello`. `max_decodes` is the laid loop's decode cap, which
    /// every pass is held to.
    pub fn make(
        end: OwnedFd,
        wires_sha256: &str,
        max_decodes: u8,
        reasons: W,
    ) -> Result<Self, HelloRefused> {
        Self::make_bounded(end, wires_sha256, reasons, Bounds::contract(max_decodes))
    }

    pub(crate) fn make_bounded(
        end: OwnedFd,
        wires_sha256: &str,
        mut reasons: W,
        bounds: Bounds,
    ) -> Result<Self, HelloRefused> {
        let mut budget = Budget::of(bounds.hello, bounds.stop);
        let heard = recv_frame(end.as_fd(), &mut budget, &mut wait_alone)
            .and_then(|raw| hello(&raw, wires_sha256));
        if let Err(cause) = heard {
            let _ = writeln!(
                reasons,
                "weaver-coordinator: the loop relay refused the loop's hello: {cause}"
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
            process: None,
        })
    }

    /// The process whose end the relay holds.
    pub(crate) fn of_process(mut self, pid: nix::unistd::Pid) -> Self {
        self.process = Some(pid);
        self
    }

    /// A break's reason, and how the loop ended where it is its process that
    /// went (`weaver-coordinator-Spec` section 2.2).
    fn reason(&self, cause: &Break) -> String {
        match self
            .process
            .filter(|_| crate::lifecycle::hung_up(self.end.as_fd()))
            .and_then(crate::ending::phrase)
        {
            Some(ended) => format!("{cause}; the loop was {ended}"),
            None => cause.to_string(),
        }
    }

    /// **The stop, the relay's own act** (`weaver-coordinator-Spec` section 2.5,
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
    /// `LoopBroken`, or as its halt does where the pass had halted, and leaves
    /// the relay `Broken`, where every later call answers `LoopBroken` at once
    /// and sends nothing. A break found by the look before the pass sends
    /// nothing, and its turn holds the fault.
    pub fn pass(&mut self, seat: &mut impl Seat, text: &str) -> Result<TurnOutcome, TurnError> {
        if self.broken {
            return Err(TurnError::LoopBroken { turn: None });
        }
        let standing = self.look();
        // "Opens the turn" lands before the `pass` frame is sent.
        seat.open_pass(text)?;
        if let Some(cause) = standing {
            return seat.close_pass(PassEnd::Broken(cause));
        }
        self.pass += 1;
        match self.run(seat, text) {
            Ok(Some(end)) => seat.close_pass(end),
            // **The record did not take a `loop.ask`, or a `write`'s
            // `state.write`** (the contract's section 3.2): the loop was sent
            // nothing more, the pass closes
            // with the halt the failed record set, authoring nothing over a
            // latched record, and the relay answers as a lost pass does
            // (invariant 11). It is no break of the loop's, so no `fault`.
            Ok(None) => {
                self.broken = true;
                let _ = writeln!(
                    self.reasons,
                    "weaver-coordinator: the loop relay stopped: the record did not take a loop.ask or a state.write"
                );
                let _ = seat.close_pass(PassEnd::Ended);
                Err(TurnError::ChannelLost)
            }
            Err(cause) => {
                self.break_with(&cause);
                let reason = self.reason(&cause);
                seat.close_pass(PassEnd::Broken(reason))
            }
        }
    }

    /// **The look before a pass** (the contract's section 3.2): a frame or an
    /// end of file already standing is a break, whatever pass it names. The
    /// break's reason where one is found, and `None` over a relay that stands.
    pub fn look(&mut self) -> Option<String> {
        if !standing(self.end.as_fd()) {
            return None;
        }
        self.break_with(&Break::Standing);
        Some(self.reason(&Break::Standing))
    }

    /// Whether the relay is `Broken`, its loop to be replaced.
    pub fn broken(&self) -> bool {
        self.broken
    }

    fn break_with(&mut self, cause: &Break) {
        self.broken = true;
        let _ = writeln!(
            self.reasons,
            "weaver-coordinator: the loop relay broke: {cause}"
        );
    }

    /// One pass's frames: its end, or `None` where the record did not take
    /// an answered ask's `loop.ask` and the `return` was never sent.
    fn run(&mut self, seat: &mut impl Seat, text: &str) -> Result<Option<PassEnd>, Break> {
        let end = self.end.as_fd();
        let open = self.pass;
        let mut budget = Budget::of(self.bounds.pass, self.bounds.stop);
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
        // Whether a decode of this pass met the loop's cap.
        let mut capped = false;
        // The consults that reached the seat.
        let mut consulted: usize = 0;
        loop {
            let raw = recv_frame(end, &mut budget, &mut |e, f, u| seat.wait_loop(e, f, u))?;
            match loop_frame(&raw)? {
                LoopFrame::Refuse { pass } => {
                    if pass != open {
                        return Err(Break::OtherPass { named: pass, open });
                    }
                    // **A refusal past the cap is the cap's**: a loop that
                    // never stops asking is refused by its own board at the
                    // bound of asks, and one that cannot read `capped` fails
                    // on it, so the close names what each met.
                    return Ok(Some(match capped {
                        true => PassEnd::Capped(self.bounds.decodes),
                        false => PassEnd::Refused,
                    }));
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
                    // Each member is rendered once, as the record holds it and
                    // the `return` carries it: a written value and a read's
                    // value as the raw JSON spelled for them, every other
                    // value by `serde_json`.
                    let rendered = |member: &Value| {
                        serde_json::value::to_raw_value(member).expect("a JSON value renders")
                    };
                    // A found read's `written`, for its `loop.ask` alone.
                    let mut written: Option<weaver_trace::Written> = None;
                    // A query's mark as the record names it, for its
                    // `loop.ask` alone.
                    let mut origin: Option<weaver_trace::Origin> = None;
                    let (name, arguments, value): (&str, Box<RawValue>, Box<RawValue>) = match ask {
                        Ask::End(reply) => {
                            return match reply {
                                // Past its cap with no words of its own,
                                // the turn says why it ended.
                                Reply::Ended if capped => Ok(PassEnd::Capped(self.bounds.decodes)),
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
                        Ask::Seated => (
                            "seated",
                            rendered(&json!({})),
                            rendered(&json!(seat.seated())),
                        ),
                        Ask::FirstTurn => (
                            "first_turn",
                            rendered(&json!({})),
                            rendered(&json!(seat.first_turn())),
                        ),
                        Ask::Fullness(scale) => (
                            "fullness",
                            rendered(&json!({"scale": scale.parsed})),
                            rendered(&match seat.fullness(scale.carried) {
                                Some((resident, capacity)) => {
                                    json!({"resident": resident, "capacity": capacity,
                                           "prefix": seat.prefix(scale.carried)})
                                }
                                None => Value::Null,
                            }),
                        ),
                        // A halted pass's flush asks the seat nothing.
                        Ask::Flush(keep, scale) => (
                            "flush",
                            rendered(&json!({"keep": keep, "scale": scale.parsed})),
                            rendered(&match seat.halted() {
                                true => Value::Null,
                                false => match seat.flush(keep, scale.carried) {
                                    Some((before, after)) => {
                                        json!({"resident_before": before, "resident_after": after})
                                    }
                                    None => Value::Null,
                                },
                            }),
                        ),
                        Ask::Recall(last_turns) => (
                            "recall",
                            rendered(&json!({"last_turns": last_turns})),
                            rendered(
                                &budget
                                    .unless_answered(|| seat.recall(last_turns))
                                    .map_or(Value::Null, |events| recalled(&events)),
                            ),
                        ),
                        Ask::Shape => (
                            "shape",
                            rendered(&json!({})),
                            rendered(
                                &budget
                                    .unless_answered(|| seat.session_shape())
                                    .map_or(Value::Null, |shape| shaped(&shape)),
                            ),
                        ),
                        // **A write authors its `state.write` and answers the
                        // tee's taking** (the contract's row 8); a halted pass
                        // writes as an open one does (section 3.2). A write the
                        // record did not take sends the loop nothing more.
                        Ask::Write { key, value } => {
                            let arguments = spelled(format!(
                                r#"{{"key":{},"value":{}}}"#,
                                quoted(&key),
                                value.get()
                            ));
                            match seat.write(&key, &value) {
                                Some(took) => ("write", arguments, rendered(&json!(took))),
                                None => return Ok(None),
                            }
                        }
                        // **A read carries the member's value as it served it**
                        // (row 9), spliced, never parsed, into the `loop.ask` and
                        // the `return` alike. **A found read's `loop.ask` names
                        // the write it answered** (`weaver-trace-Spec` section
                        // 3, #751's state half), and the `return` the loop reads
                        // does not carry it (the contract's section 2.2).
                        Ask::Read { key } => {
                            let arguments = spelled(format!(r#"{{"key":{}}}"#, quoted(&key)));
                            let value = match budget.unless_answered(|| seat.read(&key)) {
                                None => spelled("null".to_string()),
                                Some(ReadAnswer::Absent) => {
                                    spelled(r#"{"found":false}"#.to_string())
                                }
                                Some(ReadAnswer::Found {
                                    value,
                                    written: chosen,
                                }) => {
                                    written = Some(chosen);
                                    spelled(format!(r#"{{"found":true,"value":{}}}"#, value.get()))
                                }
                            };
                            ("read", arguments, value)
                        }
                        // **A query carries the member's value as it served
                        // it** (row 10), spliced, never parsed, into the
                        // `loop.ask` and the `return` alike, its mark on the
                        // `loop.ask` alone. A halted pass's query asks the
                        // member nothing and returns `null` (section 3.2).
                        // **Its time counts toward the pass's bound**, from
                        // the call to its return, whatever it returned
                        // (section 5).
                        Ask::Query { name, params } => {
                            let arguments = spelled(format!(
                                r#"{{"name":{},"params":{}}}"#,
                                quoted(&name),
                                params.get()
                            ));
                            let value = if seat.halted() {
                                spelled("null".to_string())
                            } else {
                                let since = Instant::now();
                                let answer = seat.query(&name, &params);
                                budget.spend(since);
                                match answer {
                                    None => spelled("null".to_string()),
                                    Some(QueryAnswer::Refused(reason)) => {
                                        spelled(format!(r#"{{"refused":{}}}"#, quoted(reason)))
                                    }
                                    Some(QueryAnswer::Answered {
                                        value,
                                        origin: marked,
                                    }) => {
                                        origin = marked.map(AnswerOrigin::recorded);
                                        value
                                    }
                                }
                            };
                            ("query", arguments, value)
                        }
                        // **A changed row's record lands before its
                        // `loop.ask`** (row 13), and a change the record did
                        // not take sends the loop nothing more, as a write's
                        // is. A halted pass's asks the member nothing and
                        // returns `null` (section 3.2), and its time counts
                        // toward the pass's bound as a query's does.
                        Ask::ChangeState {
                            name,
                            values,
                            spelled: sent,
                        } => {
                            let arguments =
                                spelled(format!(r#"{{"name":{},"values":{sent}}}"#, quoted(&name)));
                            let changed = if seat.halted() {
                                Changed::from(StateChanged::Unanswered)
                            } else {
                                let since = Instant::now();
                                let changed = seat.change_state(&name, &values);
                                budget.spend(since);
                                match changed {
                                    Some(changed) => changed,
                                    None => return Ok(None),
                                }
                            };
                            // The record it made, on the `loop.ask` alone.
                            written = changed.written;
                            (
                                "change_state",
                                arguments,
                                rendered(&changed.came_to.value()),
                            )
                        }
                        Ask::Decode {
                            delta,
                            sampling,
                            parsed,
                            adapter,
                            scale,
                        } => {
                            let arguments = json!({
                                "delta": rendered_delta(&delta),
                                "sampling": parsed,
                                "adapter": adapter,
                                "scale": scale.parsed,
                            });
                            // **The loop's decode cap** (section 2.2): an ask
                            // past it reaches no seat, runs nothing and is
                            // numbered no decode, and the pass stays open. A
                            // halted pass's decode generates nothing and
                            // answers its halt.
                            let value = if !seat.halted()
                                && generated.len() >= usize::from(self.bounds.decodes)
                            {
                                capped = true;
                                json!({"capped": self.bounds.decodes})
                            } else {
                                let decoded =
                                    seat.decode(delta, sampling, adapter.as_deref(), scale.carried);
                                generated.push(matches!(decoded, Decoded::Generated(_)));
                                decoded_value(&decoded)
                            };
                            ("decode", rendered(&arguments), rendered(&value))
                        }
                        Ask::Consult {
                            name,
                            messages,
                            sampling,
                            parsed,
                        } => {
                            let arguments = json!({
                                "name": name,
                                "messages": rendered_delta(&messages),
                                "sampling": parsed,
                            });
                            // Past the cap nothing runs and the pass stays
                            // open, its close untouched: only the decode's
                            // cap names how a turn ended.
                            let value = if !seat.halted()
                                && consulted >= usize::from(self.bounds.consults)
                            {
                                json!({"capped": self.bounds.consults})
                            } else {
                                consulted += 1;
                                consulted_value(&seat.consult(&name, messages, sampling))
                            };
                            ("consult", rendered(&arguments), rendered(&value))
                        }
                    };
                    // One `loop.ask` per answered ask, after the port's own
                    // events and before the `return` (the contract's 2.2).
                    // A value the record did not take never reaches the loop.
                    // **A stop heard inside the ask** leaves the loop what a
                    // stop heard in a wait does.
                    if seat.stopped() {
                        budget.stop();
                    }
                    if !seat.record_ask(name, tag, &arguments, &value, written.as_ref(), origin) {
                        return Ok(None);
                    }
                    // The `return`'s members in the order `serde_json` writes
                    // an object, the value spliced as recorded.
                    send_bytes(
                        end,
                        &mut budget,
                        &mut |e, f, u| seat.wait_loop(e, f, u),
                        format!(
                            r#"{{"kind":"return","pass":{open},"tag":{tag},"value":{}}}"#,
                            value.get()
                        )
                        .as_bytes(),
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
            "finish": finish_word(generation.finish),
            "resident": generation.resident,
            "capacity": generation.capacity,
            "cut": if generation.cut { json!("unload") } else { Value::Null },
        }),
        Decoded::Halted { decode, halted } => json!({"decode": decode, "halted": halted.as_str()}),
    }
}

/// A consult's answer as the contract's section 2.2 carries it (row 19).
fn consulted_value(consulted: &Consulted) -> Value {
    match consulted {
        Consulted::Answered { text, finish } => {
            json!({"text": text, "finish": finish_word(*finish)})
        }
        Consulted::Halted(halted) => json!({"halted": halted.as_str()}),
        Consulted::Refused(reason) => json!({"refused": reason}),
    }
}

/// How a generation ended, as a `return` spells it.
fn finish_word(finish: weaver_types::Finish) -> &'static str {
    match finish {
        weaver_types::Finish::Completed => "completed",
        weaver_types::Finish::Stopped => "stopped",
        weaver_types::Finish::Length => "length",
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
    /// What a stop leaves of it, at most.
    stop: Duration,
    stopped: bool,
}

impl Budget {
    fn of(left: Duration, stop: Duration) -> Self {
        Budget {
            left,
            stop,
            stopped: false,
        }
    }
    /// **The operator stopped the pass** (section 5): once, what is left is
    /// cut to the stop's bound.
    fn stop(&mut self) {
        if !self.stopped {
            self.stopped = true;
            self.left = self.left.min(self.stop);
        }
    }
    fn spend(&mut self, since: Instant) {
        self.spend_less(since, Duration::ZERO);
    }
    /// **A wait for the state member that brought nothing is the loop's time**
    /// (section 5), and one that brought its answer is not. So a member that
    /// hangs costs a pass no more than its bound (#1120).
    fn unless_answered<T>(&mut self, ask: impl FnOnce() -> Option<T>) -> Option<T> {
        let since = Instant::now();
        let answer = ask();
        if answer.is_none() {
            self.spend(since);
        }
        answer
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
            return Err(if budget.stopped {
                Break::BoundAfterStop
            } else {
                expired
            });
        }
        let started = Instant::now();
        let waited = waiting(end, flags, started + budget.left);
        match waited {
            LoopWait::Heard(harness) => budget.spend_less(started, harness),
            LoopWait::Stopped(harness) => {
                budget.spend_less(started, harness);
                budget.stop();
            }
            _ => budget.spend(started),
        }
        match waited {
            LoopWait::Quiet | LoopWait::Heard(_) | LoopWait::Stopped(_) => continue,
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
    send_bytes(end, budget, waiting, &body)
}

/// One frame's bytes onto the end, as one message or as a segment series.
fn send_bytes(
    end: BorrowedFd<'_>,
    budget: &mut Budget,
    waiting: &mut Waiting<'_>,
    body: &[u8],
) -> Result<(), Break> {
    let mut inner: Option<Break> = None;
    send_segmented(body, |bytes| {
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

// The strict value, its reading, a key's rule and a written value's spelling
// are the floor's (`weaver-types-Spec` section 4, `write_grammar`), so admin
// judges a seed's entries by the same bytes this relay judges a `write` by.

/// One frame's members, in order.
struct Frame {
    kind: &'static str,
    members: Vec<(String, Strict)>,
}

/// Parse one frame to its object and its known kind, or the break.
fn parse(raw: &[u8]) -> Result<(String, Vec<(String, Strict)>), Break> {
    let parsed = write_grammar::parse_strict(raw).map_err(|cause| match cause {
        ParseBreak::Twice => Break::Twice,
        ParseBreak::Surrogate => Break::Surrogate,
        ParseBreak::NotJson => Break::NotJson,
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
            Strict::Neg(_) | Strict::Number(_) => Err(Break::NotDigits {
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
    /// The context's scale, and the argument as the relay parsed it, which
    /// the `loop.ask` records (SCL-1).
    Fullness(Scale),
    Flush(u64, Scale),
    Recall(Option<u64>),
    Shape,
    Decode {
        delta: Vec<Message>,
        sampling: Option<StepSampling>,
        /// The sampling as the relay parsed it, before the temperature is
        /// carried as an `f32`, which the `loop.ask` records.
        parsed: Value,
        adapter: Option<String>,
        scale: Scale,
    },
    /// A further model asked by its name (row 19): the messages in the form
    /// of a decode's delta, and the sampling as a decode's is held.
    Consult {
        name: String,
        messages: Vec<Message>,
        sampling: Option<StepSampling>,
        parsed: Value,
    },
    /// A key and the written value in its spelling (the contract's row 8).
    Write {
        key: String,
        value: Box<RawValue>,
    },
    Read {
        key: String,
    },
    /// A query's name, and its `params` spelled as a written value is (the
    /// contract's row 10).
    Query {
        name: String,
        params: Box<RawValue>,
    },
    /// The name of an append or a write of the laid schema, its `values` as
    /// read, and their spelling as a written value's (the contract's row 13).
    ChangeState {
        name: String,
        values: Vec<(String, Strict)>,
        spelled: String,
    },
    End(Reply),
}

/// **A step's scale** (the contract's section 2, SCL-1): `None` for the
/// declared scale or the number carried as the wire's `f32`, and the
/// argument as the relay parsed it, which the `loop.ask` records.
#[derive(Debug)]
struct Scale {
    carried: Option<f32>,
    parsed: Value,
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
                "seated" | "first_turn" | "shape" => &[],
                "fullness" => &["scale"],
                "flush" => &["keep", "scale"],
                "recall" => &["last_turns"],
                "decode" => &["delta", "sampling", "adapter", "scale"],
                "consult" => &["name", "messages", "sampling"],
                "write" => &["key", "value"],
                "read" => &["key"],
                "query" => &["name", "params"],
                "change_state" => &["name", "values"],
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
                "fullness" => Ask::Fullness(scale(frame.get("scale"))?),
                "shape" => Ask::Shape,
                "flush" => Ask::Flush(frame.int("keep")?, scale(frame.get("scale"))?),
                // Present either way (`exactly` above), null or an integer.
                "recall" => match frame.get("last_turns") {
                    Strict::Null => Ask::Recall(None),
                    _ => Ask::Recall(Some(frame.int("last_turns")?)),
                },
                "end" => Ask::End(reply(frame.get("reply"))?),
                "write" => Ask::Write {
                    key: key(frame.get("key"))?,
                    value: written(frame.get("value"))?,
                },
                "read" => Ask::Read {
                    key: key(frame.get("key"))?,
                },
                "query" => Ask::Query {
                    name: query_name(frame.get("name"))?,
                    params: query_params(frame.get("params"))?,
                },
                "change_state" => {
                    let (values, spelled) = change_values(frame.get("values"))?;
                    Ask::ChangeState {
                        name: change_name(frame.get("name"))?,
                        values,
                        spelled,
                    }
                }
                "consult" => Ask::Consult {
                    name: further_name(frame.get("name"))?,
                    messages: delta(frame.get("messages"))?,
                    sampling: sampling(frame.get("sampling"))?,
                    parsed: parsed(frame.get("sampling")),
                },
                _ => Ask::Decode {
                    delta: delta(frame.get("delta"))?,
                    sampling: sampling(frame.get("sampling"))?,
                    parsed: parsed(frame.get("sampling")),
                    adapter: adapter(frame.get("adapter"))?,
                    scale: scale(frame.get("scale"))?,
                },
            };
            Ok(LoopFrame::Ask { pass, tag, ask })
        }
        "hello" => Err(Break::SecondHello),
        "pass" | "return" => Err(Break::HarnessKind(kind)),
        _ => Err(Break::UnknownKind(kind)),
    }
}

/// A consult's `name`, any string: one the declaration does not hold is
/// answered, not broken on.
fn further_name(value: &Strict) -> Result<String, Break> {
    match value {
        Strict::Str(name) => Ok(name.clone()),
        _ => Err(Break::Type {
            kind: "ask",
            member: "name".to_string(),
            want: "a string",
        }),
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
                    Strict::Neg(_) | Strict::Number(_) => {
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
        Strict::Neg(n) => json!(n),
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

/// **A scale** (the contract's section 2, SCL-1): `null`, or a JSON number
/// read as a double and narrowed to `f32` rounded to nearest. Below 0 is a
/// break, and so is a number not finite once narrowed. `-0` is `0`.
fn scale(value: &Strict) -> Result<Scale, Break> {
    let double = match value {
        Strict::Null => {
            return Ok(Scale {
                carried: None,
                parsed: Value::Null,
            });
        }
        Strict::Int(n) => *n as f64,
        Strict::Number(v) if *v >= 0.0 => *v,
        _ => return Err(Break::ScaleForm),
    };
    let carried = double as f32;
    if !carried.is_finite() {
        return Err(Break::ScaleForm);
    }
    Ok(Scale {
        carried: Some(weaver_types::normalized_scale(carried)),
        parsed: parsed(value),
    })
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

/// A `write`'s or a `read`'s key: a string of 1 to 255 bytes.
fn key(value: &Strict) -> Result<String, Break> {
    write_grammar::key(value)
        .map(str::to_string)
        .ok_or(Break::KeyForm)
}

/// **A query's name**: a string of 1 to 64 bytes (the contract's section
/// 2.2). Whether the schema declares it is the member's to judge.
fn query_name(value: &Strict) -> Result<String, Break> {
    match value {
        Strict::Str(name) if (1..=QUERY_NAME_BYTES).contains(&name.len()) => Ok(name.clone()),
        _ => Err(Break::QueryName),
    }
}

/// **A query's `params`, checked and spelled** (the contract's section 2.2):
/// an object whose members are strings, integers from -2^63 to 2^63 - 1, or
/// `true` or `false`, spelled as a written value is, in at most
/// [`QUERY_PARAMS_BOUND`] bytes. Whether they are the query's declared ones
/// is the member's to judge.
fn query_params(value: &Strict) -> Result<Box<RawValue>, Break> {
    let Strict::Object(members) = value else {
        return Err(Break::QueryParams);
    };
    let shaped = members.iter().all(|(_, member)| match member {
        Strict::Str(_) | Strict::Bool(_) | Strict::Neg(_) => true,
        Strict::Int(number) => i64::try_from(*number).is_ok(),
        _ => false,
    });
    if !shaped {
        return Err(Break::QueryParams);
    }
    let spelling = write_grammar::written(value).map_err(|_| Break::QueryParams)?;
    if spelling.len() > QUERY_PARAMS_BOUND {
        return Err(Break::QueryParamsBound);
    }
    Ok(spelled(spelling))
}

/// **A change's name**: a string of 1 to 64 bytes (the contract's section
/// 2.2). Whether the schema lays it is the member's to judge.
fn change_name(value: &Strict) -> Result<String, Break> {
    query_name(value).map_err(|_| Break::ChangeName)
}

/// **A change's `values`, checked and spelled** (the contract's section 2.2):
/// an object whose members are strings, integers from -2^63 to 2^63 - 1,
/// `true`, `false` or `null`, spelled as a written value is and inside its
/// bound. Whether they are the change's own is the member's to judge.
fn change_values(value: &Strict) -> Result<(Vec<(String, Strict)>, String), Break> {
    let Strict::Object(members) = value else {
        return Err(Break::ChangeValues);
    };
    let shaped = members.iter().all(|(_, member)| match member {
        Strict::Str(_) | Strict::Bool(_) | Strict::Neg(_) | Strict::Null => true,
        Strict::Int(number) => i64::try_from(*number).is_ok(),
        _ => false,
    });
    if !shaped {
        return Err(Break::ChangeValues);
    }
    match write_grammar::written(value) {
        Ok(spelling) => Ok((members.clone(), spelling)),
        Err(_) => Err(Break::ChangeValuesBound),
    }
}

/// **A written value, checked and spelled** (the contract's section 2.2), by
/// the floor's grammar (`write_grammar::written`): objects, arrays, strings,
/// integers from -2^63 to 2^64 - 1, `true`, `false` and `null`, `null` never the
/// whole value, no number with a fraction or an exponent and no `-0`, nesting
/// at most 64 levels, spelled compactly with an object's members in the order
/// sent, and at most `STATE_WRITE_VALUE_BOUND` bytes so spelled. A member named
/// twice and a lone surrogate were refused by the frame's parse.
fn written(value: &Strict) -> Result<Box<RawValue>, Break> {
    // **The reason line names the bound in words**, as the frames file and the
    // board name it, so the bound is pinned to the words at compile time.
    const _: () = assert!(weaver_trace::STATE_WRITE_VALUE_BOUND == 61_440);
    write_grammar::written(value)
        .map(spelled)
        .map_err(|cause| match cause {
            WrittenBreak::Null => Break::WrittenNull,
            WrittenBreak::Number => Break::WrittenNumber,
            WrittenBreak::Depth => Break::WrittenDepth,
            WrittenBreak::Bound => Break::WrittenBound,
        })
}

/// A string as `serde_json` writes it, quotes and escapes included.
fn quoted(text: &str) -> String {
    write_grammar::quoted(text)
}

/// A spelling the relay built as raw JSON.
fn spelled(spelling: String) -> Box<RawValue> {
    RawValue::from_string(spelling).expect("the relay spells JSON")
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
        (name, Strict::Neg(_) | Strict::Number(_)) if name == "decode" => Err(Break::NotDigits {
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
    ScaleForm,
    ReplyForm,
    ReplyNamesNoGeneration(u64),
    KeyForm,
    QueryName,
    QueryParams,
    QueryParamsBound,
    ChangeName,
    ChangeValues,
    ChangeValuesBound,
    WrittenNull,
    WrittenNumber,
    WrittenDepth,
    WrittenBound,
    BoundInRead,
    BoundInSend,
    BoundAfterStop,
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
            Break::Twice => f.write_str("a member named twice in one object"),
            Break::Surrogate => f.write_str("a string holding a lone surrogate"),
            Break::NotObject => f.write_str("a frame that is not one JSON object"),
            Break::Series => f.write_str(
                "a frame with no kind that is not a segment preamble, or a series that breaks its rules",
            ),
            Break::NoKind => f.write_str("a frame with no kind"),
            Break::KindNotString => f.write_str("a frame whose kind is not a string"),
            Break::UnknownKind(kind) => write!(f, "an unknown kind {kind:?}"),
            Break::HarnessKind(kind) => write!(f, "the {kind} frame came from the loop, and only the coordinator sends it"),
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
            Break::ScaleForm => f.write_str(
                "a scale that is neither null nor a number of at least 0, finite as an f32",
            ),
            Break::ReplyForm => {
                f.write_str("a reply that is not null, exactly a text string, or exactly a decode")
            }
            Break::KeyForm => f.write_str("a key that is not a string of 1 to 255 bytes"),
            Break::QueryName => f.write_str("a query name that is not a string of 1 to 64 bytes"),
            Break::QueryParams => f.write_str(
                "query params that are not an object of strings, integers from -2^63 to 2^63 - 1, true or false",
            ),
            Break::QueryParamsBound => {
                f.write_str("query params whose spelling is past 4,096 bytes")
            }
            Break::ChangeName => {
                f.write_str("a change's name that is not a string of 1 to 64 bytes")
            }
            Break::ChangeValues => f.write_str(
                "a change's values that are not an object of strings, integers from -2^63 to 2^63 - 1, true, false or null",
            ),
            Break::ChangeValuesBound => {
                f.write_str("a change's values whose spelling is past 61,440 bytes")
            }
            Break::WrittenNull => f.write_str("a written value that is null as a whole"),
            Break::WrittenNumber => f.write_str(
                "a written value holding a number with a fraction or an exponent, -0, or an integer outside -2^63 to 2^64 - 1",
            ),
            Break::WrittenDepth => {
                f.write_str("a written value whose arrays and objects nest past 64 levels")
            }
            Break::WrittenBound => {
                f.write_str("a written value whose spelling is past 61,440 bytes")
            }
            Break::ReplyNamesNoGeneration(n) => {
                write!(f, "a reply naming decode {n}, which is no generation of the pass")
            }
            Break::BoundInRead => f.write_str("the bound expired in a read"),
            Break::BoundInSend => f.write_str("the bound expired in a send"),
            Break::BoundAfterStop => {
                f.write_str("the loop did not end its pass after the operator's stop")
            }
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
