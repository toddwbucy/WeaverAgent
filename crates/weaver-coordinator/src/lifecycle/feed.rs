//! **The feeding of a run that plays on** (`weaver-coordinator-Spec` section
//! 6.1, `weaver-admin-operator-contract` section 8.21.1): after `Ready` and
//! before a gate stands, the source's turns up to the cut are fed to the model
//! by the walk that a replay alone makes, and only a feeding that is certified
//! opens the doors.
//!
//! **Nothing of the turns is written.** They are another run's and the model
//! did no new work in them, so the seat here records none of what the walk
//! tells it, and one line, `replay.fed`, says what was fed. The operator is
//! heard throughout: an unload or a stop ends the feeding at the next token.

use super::*;
use crate::channel::DecodeReply;
use crate::engine::TurnError;
use crate::replay::{Cut, ReplaySeat};
use crate::state::{Recalled, ReplayAnswer};
use serde_json::value::RawValue;
use weaver_types::replay_stream::{
    EnterReplay, ReplayChange, ReplayEnd, ReplayStanding, TOOLS_OFF,
};
use weaver_types::{LifecycleAnswer, TokenAnswer, TokenDirective, TokenRefusal};

/// How long the engine has to answer a cancel: what a replay alone gives it
/// (`weaver-coordinator-Spec` section 6.2).
#[cfg(not(test))]
fn cancel_bound_ms() -> u64 {
    weaver_types::DIAGNOSTIC_CANCEL_BOUND_MS
}

/// The same bound in a test, but for one whose engine stays silent: that one
/// sets a shorter bound for its own thread (`feed_tests::silent_engine_bound`).
#[cfg(test)]
fn cancel_bound_ms() -> u64 {
    TEST_CANCEL_BOUND_MS.get()
}

#[cfg(test)]
thread_local! {
    pub(super) static TEST_CANCEL_BOUND_MS: std::cell::Cell<u64> =
        const { std::cell::Cell::new(weaver_types::DIAGNOSTIC_CANCEL_BOUND_MS) };
}

/// What a run that plays on holds: the stream until it is fed, where the
/// feeding stands, and what its doors need once it is certified.
pub(super) struct PlayOn {
    named: EnterReplay,
    /// Taken by the one feeding.
    events: Option<Vec<Recalled>>,
    standing: ReplayStanding,
    binding: weaver_types::EnterBinding,
    wires: Option<weaver_types::WiresElection>,
}

impl PlayOn {
    pub(super) fn of(
        held: HeldReplay,
        binding: &weaver_types::EnterBinding,
        wires: Option<&weaver_types::WiresElection>,
    ) -> PlayOn {
        PlayOn {
            standing: ReplayStanding::begun(&held.named.source.session, &held.named),
            named: held.named,
            events: Some(held.events),
            binding: binding.clone(),
            wires: wires.cloned(),
        }
    }

    /// Whether the prompt that the open seats is the one the stream carries.
    pub(super) fn seats(&self, held_prompt: &[String]) -> bool {
        let events = self.events.as_deref().unwrap_or_default();
        crate::state::identity_material(&crate::replay::seated_prefix(events))
            .is_some_and(|prompt| crate::state::seated_digests(&prompt) == held_prompt)
    }

    /// Whether the feeding was certified and the doors stood after it.
    pub(super) fn serves(&self) -> bool {
        self.standing.outcome == Some(ReplayEnd::Certified)
    }

    /// The feeding certified and the doors stood, where a test stands them.
    #[cfg(test)]
    pub(super) fn certified(&mut self) {
        self.standing.outcome = Some(ReplayEnd::Certified);
    }

    /// `show`'s member `replay`.
    pub(super) fn standing(&self) -> Box<ReplayStanding> {
        Box::new(self.standing.clone())
    }

    /// The conversation that this run goes on with.
    pub(super) fn source(&self) -> crate::engine::Source<'_> {
        crate::engine::Source {
            run: &self.named.source.run,
            fed: self.standing.done > 0,
        }
    }

    /// What the ask said would differ from the source, and at which turn.
    pub(super) fn change(&self) -> Option<&ReplayChange> {
        self.named.go_on.as_ref().map(|go_on| &go_on.change)
    }
}

impl Coordinator {
    /// **Feeds a run that plays on, once, and then opens its doors.** A run of
    /// any other kind, and one whose enter was refused, passes through.
    ///
    /// Where the feeding ends as anything but `certified`, or the doors do not
    /// stand, the run stays without serving, for the operator to read and to
    /// unload. A loss that no death of the engine explains ends service.
    pub(super) fn feed(&mut self, pending: &mut Option<OrganChannel>) -> Result<(), ChannelFault> {
        let ChannelState::Entered(run) = &mut self.state else {
            return Ok(());
        };
        if run.enter_refused {
            return Ok(());
        }
        let run = &mut **run;
        let (Some(play_on), Some(spu)) = (run.play_on.as_mut(), run.spu.as_ref()) else {
            return Ok(());
        };
        let Some(events) = play_on.events.take() else {
            return Ok(());
        };
        let mut seat = Feeding {
            decode: &spu.decode,
            coordination: &self.coordination,
            pending,
            leave: &mut run.leave,
            stop: None,
            drain_bound: run.drain_bound,
            load: &run.load,
            author: &run.author,
            recorder: &mut run.recorder,
            contexts: &mut run.contexts,
            named: &play_on.named,
            standing: &mut play_on.standing,
            events: Some(events),
            tokens: 0,
            ended: None,
            cancelled: None,
            overdue: false,
        };
        let driven = crate::replay::drive(&mut seat, false, &run.load.artifact.0, run.load.field);
        let Feeding {
            ended,
            stop,
            tokens,
            overdue,
            ..
        } = seat;
        let (mut end, spelled) = ended.unzip();
        if driven.is_err() {
            end = None;
            use std::os::fd::AsFd;
            if hung_up(spu.decode.as_fd()) {
                self.organ_died(OrganDeath::Spu)?;
            } else if let (true, Some(leave)) = (overdue, run.leave.as_mut()) {
                // An engine that does not answer a cancel is met by the
                // leave's own bounds, which end in its kill.
                leave.progress.leave = crate::lifecycle_table::Leave::Forced;
            } else {
                return Err(ChannelFault::Closed);
            }
        }
        let ChannelState::Entered(run) = &mut self.state else {
            return Ok(());
        };
        let play_on = run.play_on.as_mut().expect("it was fed above");
        if let (Some(_), Some(outcome)) = (&end, spelled) {
            let fed = weaver_trace::ReplayFed {
                run: play_on.named.source.run.clone(),
                through: play_on.named.source.through,
                turns: play_on.standing.done,
                tokens,
                sha256: play_on.named.sha256.clone(),
                outcome,
                tools: TOOLS_OFF.to_string(),
            };
            // Latched on a failure (#116), read just below.
            let _ = run.author.author(
                &mut run.recorder,
                Kind::ReplayFed,
                Subsystem::Coordinator,
                None,
                Some(Payload::ReplayFed(fed)),
            );
        }
        let certified = end == Some(ReplayEnd::Certified);
        // What `show` answers until the doors stand, and after they did not.
        play_on.standing.outcome = match end {
            Some(ReplayEnd::Certified) | None => Some(ReplayEnd::Stopped),
            other => other,
        };
        self.record_holds()?;
        if certified {
            self.open_doors();
            self.record_holds()?;
        }
        if let Some((connection, exchange)) = stop {
            self.answer(&connection, &exchange, LifecycleAnswer::AtRest)?;
            pending.get_or_insert(connection);
        }
        self.carry_out_held_leave().map(|_| ())
    }

    /// **The doors of a run whose feeding is certified.** Where one does not
    /// stand, the refusal is recorded as an enter's is, and what stood is the
    /// operator's unload to take down: no line is served.
    fn open_doors(&mut self) {
        let ChannelState::Entered(mut run) = std::mem::replace(&mut self.state, ChannelState::Left)
        else {
            unreachable!("the run was fed in this state");
        };
        let play_on = run.play_on.as_ref().expect("it was fed");
        let (binding, wires) = (play_on.binding.clone(), play_on.wires.clone());
        match self.stand_doors(&mut run, &binding, wires.as_ref()) {
            Ok(()) => {
                let play_on = run.play_on.as_mut().expect("it was fed");
                play_on.standing.outcome = Some(ReplayEnd::Certified);
            }
            Err(refusal) => {
                author_lifecycle_refusal(&mut run, &refusal);
                run.enter_refused = true;
            }
        }
        self.state = ChannelState::Entered(run);
    }
}

/// The walk's seat while a run that plays on is fed.
struct Feeding<'a> {
    decode: &'a DecodeChannel,
    coordination: &'a CoordinationListener,
    pending: &'a mut Option<OrganChannel>,
    leave: &'a mut Option<PendingLeave>,
    /// A stop that was heard, answered once the feeding has ended.
    stop: Option<(OrganChannel, ExchangeId)>,
    drain_bound: Option<u64>,
    load: &'a weaver_types::LoadFacts,
    author: &'a Author,
    recorder: &'a mut crate::record::Record,
    contexts: &'a mut crate::contexts::Contexts,
    named: &'a EnterReplay,
    standing: &'a mut ReplayStanding,
    events: Option<Vec<Recalled>>,
    /// The tokens that went through the model, read and drawn alike.
    tokens: u64,
    /// How the walk closed, and that as `replay.closed` spells it.
    ended: Option<(ReplayEnd, Box<RawValue>)>,
    /// The deadline of the engine's answer, once an unload or a stop was heard
    /// while it was owed.
    cancelled: Option<std::time::Instant>,
    /// That deadline passed.
    overdue: bool,
}

/// What a wait of the feeding met.
#[derive(PartialEq)]
enum Heard {
    Engine,
    Operator,
    Nothing,
}

impl Feeding<'_> {
    /// Whether an unload or a stop has ended the feeding.
    fn interrupted(&self) -> bool {
        self.stop.is_some() || self.leave.is_some()
    }

    /// **One wait on the operator, and on the engine where it owes an answer.**
    /// The operator is taken first, so an engine that never falls quiet does
    /// not keep an unload waiting. With no answer owed it looks and returns.
    fn wait(&mut self, engine_owes: bool) -> Result<Heard, TurnError> {
        use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
        use std::os::fd::AsFd;
        loop {
            if self
                .cancelled
                .is_some_and(|deadline| std::time::Instant::now() >= deadline)
            {
                self.overdue = true;
                return Err(TurnError::ChannelLost);
            }
            let operator = match self.pending.as_ref() {
                Some(connection) => connection.as_fd(),
                None => self.coordination.as_fd(),
            };
            let mut fds = vec![PollFd::new(operator, PollFlags::POLLIN)];
            let mut bound = PollTimeout::ZERO;
            if engine_owes {
                fds.push(PollFd::new(self.decode.as_fd(), PollFlags::POLLIN));
                bound = poll_timeout_until(self.cancelled);
            }
            match poll(&mut fds, bound) {
                Ok(_) | Err(nix::errno::Errno::EINTR) => {}
                Err(_) => return Err(TurnError::ChannelLost),
            }
            let ready = |at: usize| {
                fds.get(at)
                    .and_then(PollFd::revents)
                    .is_some_and(|revents| !revents.is_empty())
            };
            let (operator, engine) = (ready(0), ready(1));
            if operator {
                self.hear()?;
                return Ok(Heard::Operator);
            }
            if engine {
                return Ok(Heard::Engine);
            }
            if !engine_owes {
                return Ok(Heard::Nothing);
            }
        }
    }

    /// **One dial or one directive.** The state is `Active` while the feeding
    /// runs, and `show` reads how far it is. A leave is held for the serve
    /// loop, as one heard in a turn is.
    fn hear(&mut self) -> Result<(), TurnError> {
        use crate::lifecycle_table::{Leave, LeaveProgress, LeaveStep, leave_on_arrival};
        let Some(connection) = self.pending.take() else {
            match self.coordination.accept_root() {
                Ok(connection) => *self.pending = connection,
                Err(ChannelFault::WrongPeer { .. }) => {}
                Err(_) => return Err(TurnError::ChannelLost),
            }
            return Ok(());
        };
        let latched = self.recorder.failed();
        if let Some(leave) = self.leave.as_mut() {
            hear_dial(connection, leave, false, latched);
            return Ok(());
        }
        // One that closed, or that holds nothing this seam reads, is dropped.
        let Ok(envelope) = receive_entered(&connection, latched) else {
            return Ok(());
        };
        let exchange = envelope.exchange;
        let weaver_types::Payload::Directive(directive) = envelope.payload else {
            return Ok(());
        };
        let payload = match directive {
            LifecycleDirective::Leave {
                cause,
                forced,
                rollback,
            } => {
                let directed = if forced {
                    Leave::Forced
                } else {
                    Leave::Graceful
                };
                *self.leave = Some(PendingLeave {
                    connection,
                    exchange,
                    cause,
                    rollback,
                    forced_by: None,
                    progress: LeaveProgress {
                        directed,
                        leave: leave_on_arrival(directed, false),
                        step: LeaveStep::Draining,
                    },
                    drain_deadline: deadline_after(self.drain_bound),
                    joins: Vec::new(),
                });
                return Ok(());
            }
            LifecycleDirective::Stop { .. } if self.stop.is_none() => {
                self.stop = Some((connection, exchange));
                return Ok(());
            }
            LifecycleDirective::Observe => weaver_types::Payload::Answer(LifecycleAnswer::State {
                state: weaver_types::AgentState::Active,
                load: Some(Box::new(self.load.clone())),
                constituents: Vec::new(),
                replay: Some(Box::new(self.standing.clone())),
                changes: None,
            }),
            LifecycleDirective::HeldTurn { run, turn, .. } => {
                weaver_types::Payload::Refusal(LifecycleRefusal::NotHeld { run, turn })
            }
            _ => weaver_types::Payload::Refusal(LifecycleRefusal::OutOfOrder),
        };
        // A dialer that asks and never reads must not hold up the feeding, nor
        // a stop or an unload behind it. It is let go, and reads the close.
        let answered = connection.send_at_once(&OrganEnvelope {
            exchange,
            position: Position::Close,
            payload,
        });
        if matches!(answered, Ok(true)) {
            *self.pending = Some(connection);
        }
        Ok(())
    }

    fn send(&self, directive: &TokenDirective) -> Result<(), TurnError> {
        self.decode
            .send_directive(directive)
            .map_err(|_| TurnError::ChannelLost)
    }

    /// **The engine's next answer**, the operator heard while it is awaited. An
    /// unload or a stop heard then cancels the re-feed of `turn`, once, and
    /// bounds the wait. A cut has nothing to cancel, and is bounded alike.
    fn answer(&mut self, turn: Option<&TurnKey>) -> Result<DecodeReply, TurnError> {
        loop {
            if self.interrupted() && self.cancelled.is_none() {
                if let Some(turn) = turn {
                    self.send(&TokenDirective::Cancel { turn: turn.clone() })?;
                }
                self.cancelled = std::time::Instant::now()
                    .checked_add(std::time::Duration::from_millis(cancel_bound_ms()));
            }
            if self.wait(true)? == Heard::Engine {
                return self.decode.recv_reply().map_err(|_| TurnError::ChannelLost);
            }
        }
    }

    /// The answer to a cut, whose own deadline ends with it.
    fn cut(&mut self, directive: &TokenDirective) -> Result<DecodeReply, TurnError> {
        self.send(directive)?;
        let reply = self.answer(None)?;
        self.cancelled = None;
        Ok(reply)
    }

    /// A fault of the engine's, recorded as a refusal is.
    fn faulted(&mut self, report: &weaver_types::FaultReport) -> Result<(), TurnError> {
        self.author
            .author_fault(self.recorder, Subsystem::SpuDecoder, None, report)
            .map(|_| ())
            .map_err(|_| TurnError::ChannelLost)
    }

    /// A refusal of the engine's, recorded with no turn, since the turn that it
    /// met is another run's.
    fn refused(
        &mut self,
        asked: weaver_types::TokenAsk,
        refusal: TokenRefusal,
    ) -> Result<(), TurnError> {
        let record = weaver_types::RefusalRecord::Decode { asked, refusal };
        self.author
            .author_refusal(self.recorder, None, &record)
            .map(|_| ())
            .map_err(|_| TurnError::ChannelLost)
    }
}

impl ReplaySeat for Feeding<'_> {
    fn checkpoint(&mut self) -> Result<bool, TurnError> {
        if self.recorder.failed() {
            return Err(TurnError::ChannelLost);
        }
        while self.wait(false)? != Heard::Nothing {}
        Ok(!self.interrupted())
    }

    fn replay(&mut self, _: u64) -> Option<ReplayAnswer> {
        self.events.take().map(ReplayAnswer::Events)
    }

    fn source(&self) -> Option<&EnterReplay> {
        Some(self.named)
    }

    fn turn_fed(&mut self) {
        self.standing.done += 1;
    }

    fn session_name(&self) -> String {
        self.author.session().to_string()
    }

    /// The walk's own lines are a diagnostic record's. Its close is kept, for
    /// `show` and for `replay.fed`. **One that an unload or a stop met is not a
    /// close**, even where the last edit had just been answered: such a run
    /// opens no door and says no `replay.fed`.
    fn author_replay(
        &mut self,
        _: weaver_diagnostic::Kind,
        payload: weaver_diagnostic::Payload,
    ) -> Result<(), TurnError> {
        if let weaver_diagnostic::Payload::ReplayClosed(closed) = &payload
            && !self.interrupted()
        {
            let spelled = serde_json::value::to_raw_value(&closed.outcome)
                .map_err(|_| TurnError::ChannelLost)?;
            let end = serde_json::from_str(spelled.get()).map_err(|_| TurnError::ChannelLost)?;
            self.ended = Some((end, spelled));
        }
        Ok(())
    }

    fn replay_turn_started(&mut self, _: &TurnKey) -> Result<bool, TurnError> {
        self.checkpoint()
    }

    fn replay_turn_closed(&mut self, _: &TurnKey) -> Result<(), TurnError> {
        Ok(())
    }

    fn replay_turn_stopped(
        &mut self,
        _: &TurnKey,
        _: weaver_trace::StopReason,
    ) -> Result<(), TurnError> {
        Ok(())
    }

    fn refeed(
        &mut self,
        turn: &TurnKey,
        rendered: String,
        input_tokens: Vec<u32>,
        path: Vec<u32>,
        sampling: weaver_types::Sampling,
    ) -> Result<Option<weaver_types::Generation>, TurnError> {
        if !self.checkpoint()? {
            return Ok(None);
        }
        let tokens = (input_tokens.len() + path.len()) as u64;
        self.send(&TokenDirective::ReFeed {
            turn: turn.clone(),
            rendered,
            input_tokens,
            path,
            sampling,
            scale: None,
        })?;
        let refed = loop {
            match self.answer(Some(turn))? {
                // The first run's trace holds what these say.
                DecodeReply::Answer(TokenAnswer::Field { .. } | TokenAnswer::Column { .. }) => {}
                DecodeReply::Answer(TokenAnswer::ReFed(generation)) => break Ok(Some(generation)),
                DecodeReply::Answer(TokenAnswer::RefeedInterrupted { .. })
                    if self.cancelled.is_some() =>
                {
                    break Ok(None);
                }
                DecodeReply::Refusal(refusal) => {
                    self.refused(
                        weaver_types::TokenAsk::ReFeed { scale: None },
                        refusal.clone(),
                    )?;
                    break Err(TurnError::Refused {
                        turn: turn.clone(),
                        refusal,
                    });
                }
                // It answers a cancel too, whose `AtRest` the serve loop's wait
                // takes, as after any turn.
                DecodeReply::Answer(TokenAnswer::Fault(report)) => {
                    self.cancelled = None;
                    self.faulted(&report)?;
                    return Err(TurnError::Faulted {
                        turn: turn.clone(),
                        report,
                    });
                }
                DecodeReply::Answer(_) => return Err(TurnError::ChannelLost),
            }
        };
        if self.cancelled.is_some() {
            // The cancel is an exchange of its own and closes second.
            if !matches!(self.answer(None)?, DecodeReply::Answer(TokenAnswer::AtRest)) {
                return Err(TurnError::ChannelLost);
            }
            self.cancelled = None;
        }
        let Some(generation) = refed? else {
            return Ok(None);
        };
        self.tokens += tokens;
        // **The loop's first question about its room is answered from the
        // source's own fullness**, which these counts are.
        self.contexts
            .generated(generation.scale, (generation.resident, generation.capacity));
        Ok((!self.interrupted()).then_some(generation))
    }

    fn flush(&mut self, keep: u64) -> Result<Cut, TurnError> {
        match self.cut(&TokenDirective::Flush { keep, scale: None })? {
            DecodeReply::Answer(TokenAnswer::Flushed {
                resident_before,
                resident_after,
                scale,
            }) => {
                self.contexts.cut(scale, resident_after);
                Ok(Cut::Made(resident_before, resident_after))
            }
            DecodeReply::Refusal(refusal) => {
                let asked = weaver_types::TokenAsk::Flush { keep, scale: None };
                self.refused(asked, refusal).map(|()| Cut::Ended)
            }
            // The walk ends as it does at a refusal, with no close.
            DecodeReply::Answer(TokenAnswer::Fault(report)) => {
                self.faulted(&report).map(|()| Cut::Faulted)
            }
            _ => Err(TurnError::ChannelLost),
        }
    }

    fn elide(&mut self, from: u64, to: u64) -> Result<Cut, TurnError> {
        match self.cut(&TokenDirective::Elide {
            from,
            to,
            scale: None,
        })? {
            DecodeReply::Answer(TokenAnswer::Elided {
                resident_before,
                resident_after,
                scale,
            }) => {
                self.contexts.cut(scale, resident_after);
                Ok(Cut::Made(resident_before, resident_after))
            }
            DecodeReply::Refusal(refusal) => {
                let asked = weaver_types::TokenAsk::Elide {
                    from,
                    to,
                    scale: None,
                };
                self.refused(asked, refusal).map(|()| Cut::Ended)
            }
            // The walk ends as it does at a refusal, with no close.
            DecodeReply::Answer(TokenAnswer::Fault(report)) => {
                self.faulted(&report).map(|()| Cut::Faulted)
            }
            _ => Err(TurnError::ChannelLost),
        }
    }
}
