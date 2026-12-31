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
const CANCEL_BOUND_MS: u64 = if cfg!(test) {
    300
} else {
    weaver_types::DIAGNOSTIC_CANCEL_BOUND_MS
};

/// What a run that plays on holds: the stream until it is fed, where the
/// feeding stands, and what its doors need once it is certified.
pub(super) struct PlayOn {
    named: EnterReplay,
    /// Taken by the one feeding.
    events: Option<Vec<Recalled>>,
    standing: ReplayStanding,
    /// What the gate is raised by. A side run has none: the gate stands.
    binding: Option<weaver_types::EnterBinding>,
    wires: Option<weaver_types::WiresElection>,
}

impl PlayOn {
    pub(super) fn of(
        held: HeldReplay,
        binding: &weaver_types::EnterBinding,
        wires: Option<&weaver_types::WiresElection>,
    ) -> PlayOn {
        PlayOn {
            binding: Some(binding.clone()),
            ..PlayOn::beside(held, wires)
        }
    }

    /// A side run's (section 6.3), whose one door is its loop.
    pub(super) fn beside(held: HeldReplay, wires: Option<&weaver_types::WiresElection>) -> PlayOn {
        PlayOn {
            standing: ReplayStanding::begun(&held.named.source.session, &held.named),
            named: held.named,
            events: Some(held.events),
            binding: None,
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
            end_fork: None,
            beside: run.fork.as_deref_mut().map(|fork| Beside {
                fork,
                gate: run.gate.as_ref().map(|gate| &gate.channel),
                run: &run.run,
                refusals: &mut run.world_refusals,
                lost: None,
            }),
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
            end_fork,
            beside,
            tokens,
            overdue,
            ..
        } = seat;
        let lost = beside.and_then(|beside| beside.lost);
        let (mut end, spelled) = ended.unzip();
        if driven.is_err() {
            end = None;
            use std::os::fd::AsFd;
            let forked = run.fork.is_some();
            if hung_up(spu.decode.as_fd()) {
                self.organ_died(OrganDeath::Spu)?;
                if forked {
                    // The fork is cut, and the run here is the real one.
                    return self.after_a_fork(pending, stop, end_fork);
                }
            } else if run.recorder.failed()
                && let Some(fork) = run.fork.as_mut()
            {
                // The serve loop ends the fork, whose trace takes no more.
                fork.unsettled = true;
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
        match lost {
            Some(Lost::Service) => return Err(ChannelFault::Closed),
            Some(Lost::Gate) => {
                self.organ_died(OrganDeath::Gate)?;
                return self.after_a_fork(pending, stop, end_fork);
            }
            None => {}
        }
        if certified {
            self.open_doors();
            self.record_holds()?;
        } else if let ChannelState::Entered(run) = &mut self.state
            && run.fork.is_some()
        {
            run.enter_refused = true;
        }
        self.after_a_fork(pending, stop, end_fork)
    }

    /// The operator's asks that the feeding held, answered after it.
    fn after_a_fork(
        &mut self,
        pending: &mut Option<OrganChannel>,
        stop: Option<(OrganChannel, ExchangeId)>,
        end_fork: Option<(OrganChannel, ExchangeId)>,
    ) -> Result<(), ChannelFault> {
        if let Some((connection, exchange)) = end_fork {
            self.answer_end_fork(&connection, &exchange)?;
            pending.get_or_insert(connection);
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
        let stood = match &binding {
            Some(binding) => self.stand_doors(&mut run, binding, wires.as_ref()),
            None if fresh_loop(&mut run, self.organs.loop_launch.as_ref()) => Ok(()),
            // Its trace names the loop that did not start.
            None => {
                run.enter_refused = true;
                self.state = ChannelState::Entered(run);
                return;
            }
        };
        match stood {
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
    /// An `EndFork` that was heard, carried out once the feeding has ended.
    end_fork: Option<(OrganChannel, ExchangeId)>,
    /// What a side run's feeding watches beside the operator and the engine.
    beside: Option<Beside<'a>>,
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

/// **What stands through a fork and is met while a side run is fed**: the gate,
/// whose lines are refused at once, and the real run's sink.
struct Beside<'a> {
    fork: &'a mut fork::Fork,
    gate: Option<&'a OrganChannel>,
    /// The side run, by which a line that names a run is judged.
    run: &'a weaver_types::RunId,
    refusals: &'a mut u64,
    lost: Option<Lost>,
}

/// What ended service while a side run was fed.
#[derive(Clone, Copy)]
enum Lost {
    Gate,
    Service,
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
        self.stop.is_some()
            || self.leave.is_some()
            || self.end_fork.is_some()
            || self
                .beside
                .as_ref()
                .is_some_and(|beside| beside.lost.is_some())
    }

    /// **One message of the gate's while a side run is fed**
    /// (`weaver-gate-world-contract` section 5): a line is refused at once, by
    /// the same words as one that comes to a side run at rest.
    fn hear_the_gate(&mut self) {
        let Some(beside) = self.beside.as_mut() else {
            return;
        };
        let Some(gate) = beside.gate else {
            return;
        };
        let envelope = match gate.recv() {
            Ok(envelope) => envelope,
            Err(_) => {
                beside.lost = Some(Lost::Gate);
                return;
            }
        };
        let frame = match envelope.payload {
            weaver_types::Payload::Frame(frame) => frame,
            weaver_types::Payload::Fault(report) => {
                // Latched on a failure (#116), read at the walk's next step.
                let _ = self
                    .author
                    .author_fault(self.recorder, Subsystem::Gate, None, &report);
                return;
            }
            // Nothing else is owed an answer here.
            _ => return,
        };
        let (case, reason) = match parse_line(&frame) {
            Ok(Asked::Report(report)) if report.run != *beside.run => (
                weaver_types::WorldRefusal::ReportOtherRun,
                REPORT_OTHER_RUN.to_owned(),
            ),
            Ok(Asked::Report(_)) => (
                weaver_types::WorldRefusal::ReportUnknown,
                REPORT_UNKNOWN.to_owned(),
            ),
            Ok(Asked::Turn(request)) if meant_for_another(&request, beside.run) => {
                (weaver_types::WorldRefusal::OtherRun, OTHER_RUN.to_owned())
            }
            Ok(Asked::Turn(_)) => (
                weaver_types::WorldRefusal::InFork,
                fork::IN_A_FORK.to_owned(),
            ),
            Err(reason) => (weaver_types::WorldRefusal::Unreadable, reason),
        };
        let exchange = envelope.exchange;
        say_world_refusal(self.author, self.recorder, beside.refusals, &exchange, case);
        if self.recorder.failed() {
            return;
        }
        let close = render_close("refused", "reason", &reason, None);
        let (close, _) = close_of(&close, &exchange);
        // A gate that hung up is met at its next reading.
        let _ = gate.send(&OrganEnvelope {
            exchange,
            position: Position::Close,
            payload: weaver_types::Payload::Frame(weaver_types::TurnFrame::carry(close.as_bytes())),
        });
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
            // A place in the set that holds nothing keeps its number.
            let mut watched = [None; 3];
            if engine_owes {
                watched[0] = Some(fds.len());
                fds.push(PollFd::new(self.decode.as_fd(), PollFlags::POLLIN));
                bound = poll_timeout_until(self.cancelled);
            }
            if let Some(beside) = self.beside.as_ref()
                && beside.lost.is_none()
            {
                if let Some(gate) = beside.gate {
                    watched[1] = Some(fds.len());
                    fds.push(PollFd::new(gate.as_fd(), PollFlags::POLLIN));
                }
                if let Some(flow) = beside.fork.flow().and_then(crate::flow::Flow::wake_fd) {
                    watched[2] = Some(fds.len());
                    fds.push(PollFd::new(flow, PollFlags::POLLIN));
                }
            }
            match poll(&mut fds, bound) {
                Ok(_) | Err(nix::errno::Errno::EINTR) => {}
                Err(_) => return Err(TurnError::ChannelLost),
            }
            let ready = |at: Option<usize>| {
                at.and_then(|at| fds.get(at))
                    .and_then(PollFd::revents)
                    .is_some_and(|revents| !revents.is_empty())
            };
            let operator = ready(Some(0));
            let [engine, gate, service] = watched.map(ready);
            if operator {
                self.hear()?;
                return Ok(Heard::Operator);
            }
            if gate {
                self.hear_the_gate();
                return Ok(Heard::Operator);
            }
            if service && let Some(beside) = self.beside.as_mut() {
                if !beside.fork.service_stands() {
                    beside.lost = Some(Lost::Service);
                }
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
                Ok(connection) => *self.pending = Some(connection),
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
            LifecycleDirective::EndFork if self.beside.is_some() && self.end_fork.is_none() => {
                self.end_fork = Some((connection, exchange));
                return Ok(());
            }
            LifecycleDirective::Observe => {
                let fork = self
                    .beside
                    .as_ref()
                    .map(|beside| Box::new(fork::standing(beside.run, self.standing)));
                let load = self
                    .beside
                    .as_ref()
                    .map_or(self.load, |beside| beside.fork.load());
                weaver_types::Payload::Answer(LifecycleAnswer::State {
                    plan: None,
                    state: weaver_types::AgentState::Active,
                    load: Some(Box::new(load.clone())),
                    constituents: Vec::new(),
                    replay: fork.is_none().then(|| Box::new(self.standing.clone())),
                    changes: None,
                    fork,
                })
            }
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
                    .checked_add(std::time::Duration::from_millis(CANCEL_BOUND_MS));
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
