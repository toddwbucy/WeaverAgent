//! The seat a loop composes against, named once in the library: the loop
//! relay (`loop_relay`) is written against this trait, and one stand-in seat
//! tests it (`weaver-coordinator-loop-contract` section 2.2, the brief of
//! 2026-11-25 item 4).

use std::os::fd::BorrowedFd;
use std::time::Instant;

use nix::poll::{PollFd, PollFlags, poll};
use weaver_traits::Message;
use weaver_types::TurnKey;

use crate::engine::{
    Consulted, Decoded, LoopWait, PassEnd, Ports, StepSampling, TurnError, TurnOutcome,
};
use crate::state::{QueryAnswer, ReadAnswer, Recalled, SessionShape};
use crate::state_change::Changed;

/// **The seat as a loop composes it**: the reads and asks a loop makes, and
/// the pass that brackets them, named once so a loop's own suite can drive it
/// against a recording stand-in. [`Ports`] is the one production
/// implementation, each method its port of the same name, and the trait mints
/// nothing: a stand-in answers what a test sets and holds no port, so the
/// blade of `weaver-coordinator-Spec` section 8 is untouched.
pub trait Seat {
    /// Whether no turn has run against this decode session: the assembly's
    /// message history is empty.
    fn first_turn(&self) -> bool;
    fn seated(&self) -> bool;
    /// The fullness read of the context at `scale`, `None` naming the
    /// declared scale's (SCL-3).
    fn fullness(&self, scale: Option<f32>) -> Option<(u64, u64)>;
    /// The tokens of that context's identity prefix, answered beside the pair.
    fn prefix(&self, scale: Option<f32>) -> u64;
    /// The flush of the context at `scale`, `None` naming the declared
    /// scale's (SCL-3).
    fn flush(&mut self, keep: u64, scale: Option<f32>) -> Option<(u64, u64)>;
    fn recall(&mut self, last_turns: Option<u64>) -> Option<Vec<Recalled>>;
    fn session_shape(&mut self) -> Option<SessionShape>;
    /// The write port: authors the `state.write` inside the pass's turn and
    /// answers whether a tee stood after its feed, or `None` where the record
    /// did not take it (`weaver-coordinator-loop-contract` section 2.2, row 8).
    fn write(&mut self, key: &str, value: &serde_json::value::RawValue) -> Option<bool>;
    /// The read port: the newest value written under `key`, or `None` where
    /// the member did not answer (row 9).
    fn read(&mut self, key: &str) -> Option<ReadAnswer>;
    /// The query port: a named query of the laid schema, `params` the object
    /// the relay judged and spelled, or `None` where the member did not
    /// answer (row 10).
    fn query(&mut self, name: &str, params: &serde_json::value::RawValue) -> Option<QueryAnswer>;
    /// The change port: one row of a declared table added, changed or removed
    /// through an append or a write of the laid schema, or `None` where the
    /// record did not take it (row 13).
    fn change_state(
        &mut self,
        name: &str,
        values: &[(String, weaver_types::write_grammar::Strict)],
    ) -> Option<Changed>;
    /// Opens the pass's turn: `request` is the text the relay received, which
    /// opens the bracket as `turn.started`'s payload.
    fn open_pass(&mut self, request: &str) -> Result<TurnKey, TurnError>;
    fn decode(
        &mut self,
        delta: Vec<Message>,
        sampling: Option<StepSampling>,
        adapter: Option<&str>,
        scale: Option<f32>,
    ) -> Decoded;
    /// A further model asked by its name, from empty (row 19).
    fn consult(
        &mut self,
        name: &str,
        messages: Vec<Message>,
        sampling: Option<StepSampling>,
    ) -> Consulted;
    fn close_pass(&mut self, end: PassEnd) -> Result<TurnOutcome, TurnError>;
    /// Whether the open pass has halted.
    fn halted(&self) -> bool;
    /// Whether the open pass heard the operator's stop, which leaves the loop
    /// the stop's bound to end it (`weaver-coordinator-loop-contract` section 5).
    fn stopped(&self) -> bool;
    /// One answered ask's `loop.ask`, each member the raw JSON the relay
    /// rendered, spliced as it stands, `written` where it is a found read, and
    /// `origin` where it is a query the member marked (`weaver-trace-Spec`
    /// section 3). Answers whether the record took it:
    /// where it did not, the relay sends the loop nothing more
    /// (`weaver-coordinator-loop-contract` section 3.2).
    fn record_ask(
        &mut self,
        ask: &str,
        tag: u64,
        arguments: &serde_json::value::RawValue,
        value: &serde_json::value::RawValue,
        written: Option<&weaver_trace::Written>,
        origin: Option<weaver_trace::Origin>,
    ) -> bool;
    /// **The relay's wait on the loop's end**, until `until`. A stand-in
    /// waits on the end alone; [`Ports`] keeps the harness's ear open beside
    /// it.
    fn wait_loop(&mut self, end: BorrowedFd<'_>, events: PollFlags, until: Instant) -> LoopWait {
        wait_alone(end, events, until)
    }
}

/// A wait on the loop's end alone, until `until`: the `hello`'s, and a
/// stand-in seat's.
pub(crate) fn wait_alone(end: BorrowedFd<'_>, events: PollFlags, until: Instant) -> LoopWait {
    let now = Instant::now();
    if now >= until {
        return LoopWait::Quiet;
    }
    let slice = (until - now)
        .as_micros()
        .div_ceil(1000)
        .min(u128::from(u16::MAX)) as u16;
    let mut fds = [PollFd::new(end, events)];
    match poll(&mut fds, slice) {
        Ok(0) | Err(nix::errno::Errno::EINTR) => LoopWait::Quiet,
        Ok(_) => LoopWait::Ready,
        Err(_) => LoopWait::Failed,
    }
}

impl Seat for Ports<'_> {
    fn first_turn(&self) -> bool {
        self.assembled()
            .is_none_or(|prompt| prompt.messages.is_empty())
    }
    fn seated(&self) -> bool {
        Ports::seated(self)
    }
    fn fullness(&self, scale: Option<f32>) -> Option<(u64, u64)> {
        Ports::fullness(self, scale)
    }
    fn prefix(&self, scale: Option<f32>) -> u64 {
        Ports::prefix(self, scale)
    }
    fn flush(&mut self, keep: u64, scale: Option<f32>) -> Option<(u64, u64)> {
        Ports::flush(self, keep, scale)
    }
    fn recall(&mut self, last_turns: Option<u64>) -> Option<Vec<Recalled>> {
        Ports::recall(self, last_turns)
    }
    fn session_shape(&mut self) -> Option<SessionShape> {
        Ports::session_shape(self)
    }
    fn write(&mut self, key: &str, value: &serde_json::value::RawValue) -> Option<bool> {
        Ports::write(self, key, value)
    }
    fn read(&mut self, key: &str) -> Option<ReadAnswer> {
        Ports::read(self, key)
    }
    fn query(&mut self, name: &str, params: &serde_json::value::RawValue) -> Option<QueryAnswer> {
        Ports::query(self, name, params)
    }
    fn change_state(
        &mut self,
        name: &str,
        values: &[(String, weaver_types::write_grammar::Strict)],
    ) -> Option<Changed> {
        Ports::change_state(self, name, values)
    }
    fn open_pass(&mut self, request: &str) -> Result<TurnKey, TurnError> {
        Ports::open_pass(self, request)
    }
    fn decode(
        &mut self,
        delta: Vec<Message>,
        sampling: Option<StepSampling>,
        adapter: Option<&str>,
        scale: Option<f32>,
    ) -> Decoded {
        Ports::decode(self, delta, sampling, adapter, scale)
    }
    fn consult(
        &mut self,
        name: &str,
        messages: Vec<Message>,
        sampling: Option<StepSampling>,
    ) -> Consulted {
        self.consult(name, messages, sampling)
    }
    fn close_pass(&mut self, end: PassEnd) -> Result<TurnOutcome, TurnError> {
        Ports::close_pass(self, end)
    }
    fn halted(&self) -> bool {
        Ports::pass_halted(self)
    }
    fn stopped(&self) -> bool {
        Ports::pass_stopped(self)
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
        Ports::record_ask_marked(self, ask, tag, arguments, value, written, origin)
    }
    fn wait_loop(&mut self, end: BorrowedFd<'_>, events: PollFlags, until: Instant) -> LoopWait {
        Ports::wait_loop(self, end, events, until)
    }
}
