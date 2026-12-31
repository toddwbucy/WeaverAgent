//! **A fork beside the run** (`weaver-coordinator-Spec` section 6.3): the real
//! run's talk is set aside, a side run plays on from a cut on the same model,
//! and the real run then goes on.
//!
//! **The side run stands where every run does**, in [`Run`]'s own fields, so
//! the feeding, the gate, a turn, a stop and `show` meet it as they meet any
//! run. The real run's talk waits in [`Fork::aside`], and [`Talk::swap`] is
//! the one place that says which fields are a talk's and which are the
//! worker's.

use super::*;
use crate::state::fork::{ForkAnswer, ForkAsk};
use std::os::fd::AsFd;
use weaver_types::replay_stream::{EnterReplay, ForkCut, ForkStanding, ReplayEnd};
use weaver_types::{ForkInput, ReplayInput};

/// **How long a side run's last lines may take to be written**
/// (`weaver-admin-operator-contract` section 8.23).
const SIDE_DRAIN_BOUND: std::time::Duration = if cfg!(test) {
    std::time::Duration::from_millis(500)
} else {
    std::time::Duration::from_millis(weaver_types::SIDE_DRAIN_BOUND_MS)
};

/// What a line at the gate is told while no turn of the side run can open.
pub(super) const IN_A_FORK: &str = "the agent stands in a fork";

/// The outcome of a fork that failed before the real run lost anything.
const CONTEXT_KEPT: &str = "context_kept";

/// A fork that stands, and the talk that waits behind it.
pub(super) struct Fork {
    aside: Talk,
    /// The side run's `load` is on its trace, so its `unload` is owed.
    opened: bool,
    /// The side run's own cause, from the directive.
    cause: weaver_types::Cause,
    /// The real run's old context was dropped.
    context_dropped: bool,
    /// The side run's work was broken off while the engine may still answer it.
    pub(super) unsettled: bool,
}

/// What a fork's end says of the side run.
pub(super) struct Ended {
    run: String,
    outcome: ReplayEnd,
    lost: u64,
}

/// The descriptors of a `Fork`, in the order of
/// `weaver-admin-coordinator-contract` section 3.
pub(super) struct Descriptors {
    pub(super) sink: Option<OwnedFd>,
    pub(super) streams: Option<OwnedFd>,
    pub(super) save_point: Option<OwnedFd>,
}

/// What a `Fork` names.
pub(super) struct Asked {
    pub(super) cause: weaver_types::Cause,
    pub(super) run: weaver_types::RunId,
    pub(super) replay: EnterReplay,
    pub(super) lineage: weaver_types::Lineage,
}

/// **What belongs to one talk**, the real run's or the side run's.
struct Talk {
    recorder: crate::record::Record,
    author: Author,
    session: SessionId,
    run: weaver_types::RunId,
    elections: Box<weaver_trace::Elections>,
    seated: bool,
    held_prompt: Vec<String>,
    prompt: Vec<weaver_traits::Message>,
    files: Option<String>,
    seeded_entries: Option<weaver_types::SeedEntries>,
    loaded: Option<String>,
    filtered: crate::filtered::Filtered,
    state_lost_said: bool,
    grants_at_enter: Option<Vec<String>>,
    load: weaver_types::LoadFacts,
    contexts: crate::contexts::Contexts,
    pressure_reported: bool,
    turn_in_flight: Option<TurnKey>,
    line_exchange: Option<ExchangeId>,
    world_refusals: u64,
    replies: std::collections::VecDeque<Reply>,
    flow: Option<crate::flow::Flow>,
    service_held: bool,
    turn_ordinal: u64,
    loop_arm: Option<crate::loop_arm::LoopArm>,
    loop_wires: Option<weaver_types::WiresElection>,
    enter_refused: bool,
    play_on: Option<feed::PlayOn>,
    /// What the gate granted, which a side run has none of.
    granted: crate::tools::GrantedTools,
}

impl Talk {
    /// **This talk and the run's change places.** Every field of both is
    /// named, so a field that a run gains is a talk's or the worker's by a
    /// decision made here.
    fn swap(&mut self, run: &mut Run) {
        macro_rules! swap {
            ($($field:ident),* $(,)?) => {{
                let Run {
                    $($field,)*
                    gate,
                    // The worker's own, which stand through a fork.
                    turn_context: _,
                    operator: _,
                    spu: _,
                    // None in a fork: `make_fork` refuses a run that has one.
                    consults: _,
                    tools: _,
                    shell_con: _,
                    leave_anchor: _,
                    lower_anchor: _,
                    gate_contained: _,
                    state: _,
                    classify: _,
                    diagnostic: _,
                    spu_ordinal: _,
                    gate_ordinal: _,
                    held_frames: _,
                    gate_lowered: _,
                    files_granted: _,
                    files_dirty: _,
                    shell_con_lost: _,
                    lowered_gate: _,
                    lower_refusal: _,
                    drain_bound: _,
                    wind_down_bound: _,
                    leave: _,
                    carried: _,
                    loop_decodes: _,
                    seeding: _,
                    fork: _,
                    fork_cut: _,
                } = run;
                let mine = self;
                if let Some(gate) = gate {
                    std::mem::swap(&mut gate.granted, &mut mine.granted);
                }
                $(std::mem::swap($field, &mut mine.$field);)*
            }};
        }
        swap!(
            recorder,
            author,
            session,
            run,
            elections,
            seated,
            held_prompt,
            prompt,
            files,
            seeded_entries,
            loaded,
            filtered,
            state_lost_said,
            grants_at_enter,
            load,
            contexts,
            pressure_reported,
            turn_in_flight,
            line_exchange,
            world_refusals,
            replies,
            flow,
            service_held,
            turn_ordinal,
            loop_arm,
            loop_wires,
            enter_refused,
            play_on,
        );
    }
}

impl Fork {
    /// The real run's facts, for `show`.
    pub(super) fn load(&self) -> &weaver_types::LoadFacts {
        &self.aside.load
    }

    /// Whether the real run's record has failed, which ends service as in
    /// every run.
    pub(super) fn record_failed(&self) -> bool {
        self.aside.recorder.failed()
    }

    /// The real run's flow, which the waits watch through a fork.
    pub(super) fn flow(&self) -> Option<&crate::flow::Flow> {
        self.aside.flow.as_ref()
    }

    /// **The service's lines to the real run, taken while it waits**, and
    /// whether the service still stands behind its sink. A line that is none
    /// of the two is told on the worker's own log, since nothing but the
    /// fork's lines may stand on the real run's trace (FK3).
    pub(super) fn service_stands(&mut self) -> bool {
        let Some(flow) = self.aside.flow.as_mut() else {
            return true;
        };
        for line in flow.take() {
            match line {
                crate::flow::FlowLine::Hold => self.aside.service_held = true,
                crate::flow::FlowLine::Go => self.aside.service_held = false,
                crate::flow::FlowLine::Stray(text) => eprintln!(
                    "{}",
                    serde_json::json!({"organ": "coordinator", "flow_line": text})
                ),
            }
        }
        !flow.ended()
    }
}

/// `show`'s member `fork`, from the side run's own standing.
pub(super) fn standing(
    run: &weaver_types::RunId,
    feeding: &weaver_types::replay_stream::ReplayStanding,
) -> ForkStanding {
    ForkStanding {
        run: run.0.clone(),
        source: feeding.source.clone(),
        turns: feeding.turns,
        done: feeding.done,
        outcome: feeding.outcome.clone(),
    }
}

/// What a side run's turn is lent of the fork, for `show`.
pub(super) fn seen<'a>(
    fork: Option<&'a Fork>,
    run: &weaver_types::RunId,
    play_on: Option<&feed::PlayOn>,
) -> Option<crate::engine::InFork<'a>> {
    Some(crate::engine::InFork {
        load: fork?.load(),
        standing: Box::new(standing(run, &play_on?.standing())),
    })
}

impl Run {
    /// `show`'s member `fork`, while one stands.
    pub(super) fn fork_standing(&self) -> Option<Box<ForkStanding>> {
        seen(self.fork.as_deref(), &self.run, self.play_on.as_ref()).map(|fork| fork.standing)
    }

    /// The facts that `show` tells: the real run's, in a fork too.
    pub(super) fn shown_load(&self) -> weaver_types::LoadFacts {
        self.fork
            .as_ref()
            .map_or(&self.load, |fork| fork.load())
            .clone()
    }

    /// The side run's trace takes no more, which ends the fork and not the
    /// service.
    pub(super) fn side_failed(&self) -> bool {
        self.fork.is_some() && self.recorder.failed()
    }

    /// One turnless line of a fork, on the real run's trace. A failure is
    /// latched there (#116) and read at the next wake.
    fn say_of_fork(&mut self, kind: Kind, subsystem: Subsystem, payload: Payload) {
        let _ = self
            .author
            .author(&mut self.recorder, kind, subsystem, None, Some(payload));
    }

    /// `fork.closed`, the last line of a fork.
    fn close_fork(&mut self, ended: &Ended, context_dropped: bool) {
        let outcome = if context_dropped {
            serde_json::value::to_raw_value(&ended.outcome)
        } else {
            serde_json::value::to_raw_value(&serde_json::json!({ "kind": CONTEXT_KEPT }))
        }
        .expect("an outcome is JSON");
        self.say_of_fork(
            Kind::ForkClosed,
            Subsystem::Coordinator,
            Payload::ForkClosed(weaver_trace::ForkClosed {
                run: ended.run.clone(),
                outcome,
                lost: ended.lost,
            }),
        );
    }

    /// **The side run is taken down and the real one stands in its place**: the
    /// side run's loop is ended, its `unload` is written and its lines drained
    /// within the bound, the second set is dropped, and the tee goes back only
    /// once the member has said so (FK1). `None` where no fork stands.
    fn put_real_run_back(&mut self) -> Option<(Ended, bool)> {
        let mut fork = self.fork.take()?;
        stop_loop(self, None);
        if fork.opened {
            crate::engine::report_pressure(
                &mut self.recorder,
                &self.author,
                &mut self.pressure_reported,
            );
            let unload = weaver_trace::UnloadClose {
                grant_surface: None,
                cause: Some(crate::engine::trace_cause(fork.cause)),
                forced: false,
                forced_by: None,
                release: None,
            };
            let _ = self.author.author(
                &mut self.recorder,
                Kind::Unload,
                Subsystem::Coordinator,
                None,
                Some(Payload::Unload(unload)),
            );
        }
        let ended = Ended {
            run: self.run.0.clone(),
            outcome: self
                .play_on
                .as_ref()
                .and_then(|play_on| play_on.standing().outcome)
                .unwrap_or(ReplayEnd::Stopped),
            lost: self.recorder.end_by(SIDE_DRAIN_BOUND),
        };
        let tee = self.recorder.lend_tee();
        let dropped = self
            .state
            .as_mut()
            .is_some_and(|seam| seam.ask_end_fork(&self.run.0));
        fork.aside.swap(self);
        // A member that did not say it stands on tables nobody knows.
        self.recorder.take_tee_back(tee.filter(|_| dropped));
        Some((ended, fork.context_dropped))
    }

    /// **The cut** (section 6.3): a fork's end with no way back, before a
    /// leave or a death. No context is made, so no `flush` is written.
    ///
    /// What the leave after it says of the fork is kept.
    pub(super) fn cut_fork(&mut self) {
        if let Some((ended, context_dropped)) = self.put_real_run_back() {
            self.close_fork(&ended, context_dropped);
            self.fork_cut = Some(ForkCut {
                run: ended.run,
                lost: ended.lost,
            });
        }
    }

    /// A fork that failed before anything of the real run was lost.
    fn undo_fork(&mut self) {
        if let Some((ended, _)) = self.put_real_run_back() {
            self.close_fork(&ended, false);
        }
    }
}

/// The refusal of a fork by the part that failed.
fn refused(cause: ForkInput) -> LifecycleRefusal {
    LifecycleRefusal::ForkRefused {
        cause,
        recorded: None,
        declared: None,
        needed: None,
        free: None,
    }
}

/// The member's one word as the operator reads it. A save point that was lost
/// on its way is a descriptor that did not come whole.
fn refused_by_the_member(word: &str) -> LifecycleRefusal {
    match word {
        "cut" => refused(ForkInput::Cut),
        "changes" => refused(ForkInput::Changes),
        "landing" => refused(ForkInput::Replay(ReplayInput::Stream)),
        _ => LifecycleRefusal::DescriptorsUnusable,
    }
}

/// What a `Reopen` came to.
enum Reopened {
    Stands(crate::contexts::Contexts, u64),
    /// It was refused, and the old session stands.
    Refused,
    /// The engine is gone, or no session stands in it.
    Lost,
}

/// **The session opened again on the weights that stand**
/// (`weaver-coordinator-spu-decode-contract` section 2). Its answer is the
/// open's, and is judged as the open's is.
fn reopen(run: &Run, session: &SessionId, prompt: &[weaver_traits::Message]) -> Reopened {
    let Some(spu) = run.spu.as_ref() else {
        return Reopened::Lost;
    };
    let sent = spu.decode.send_directive(&TokenDirective::Reopen {
        session: session.clone(),
        messages: prompt.to_vec(),
        column_ask: false,
    });
    if sent.is_err() {
        return Reopened::Lost;
    }
    // What a cancel left behind is no answer to this.
    let answered = loop {
        match spu.decode.recv_reply() {
            Ok(crate::channel::DecodeReply::Answer(TokenAnswer::AtRest)) => {}
            answered => break answered,
        }
    };
    let (reply, resident) = match answered {
        Ok(crate::channel::DecodeReply::Refusal(_)) => return Reopened::Refused,
        Ok(crate::channel::DecodeReply::Answer(TokenAnswer::Opened(opened))) => {
            let resident = opened.prefix_tokens;
            let opened = crate::channel::DecodeReply::Answer(TokenAnswer::Opened(opened));
            (Ok(opened), resident)
        }
        reply => (reply, 0),
    };
    match judge_open_reply(reply, session, &mut std::io::stderr()) {
        Ok((_, contexts)) => Reopened::Stands(contexts, resident),
        Err(_) => Reopened::Lost,
    }
}

/// **The engine brought to rest** after a side run's turn was broken off: a
/// cancel is answered `AtRest` last, whatever it still had to say. One that
/// does not come to rest is met by the `Reopen` that follows.
fn settle(decode: &DecodeChannel) {
    use nix::poll::{PollFd, PollFlags, poll};
    let turn = TurnKey(String::new());
    if decode
        .send_directive(&TokenDirective::Cancel { turn })
        .is_err()
    {
        return;
    }
    let bound = std::time::Duration::from_millis(weaver_types::DIAGNOSTIC_CANCEL_BOUND_MS);
    let deadline = std::time::Instant::now().checked_add(bound);
    loop {
        let mut fds = [PollFd::new(decode.as_fd(), PollFlags::POLLIN)];
        match poll(&mut fds, poll_timeout_until(deadline)) {
            Ok(0) | Err(nix::errno::Errno::EINTR) => {
                if deadline.is_none_or(|at| std::time::Instant::now() >= at) {
                    return;
                }
                continue;
            }
            Ok(_) => {}
            Err(_) => return,
        }
        match decode.recv_reply() {
            Ok(crate::channel::DecodeReply::Answer(TokenAnswer::AtRest)) | Err(_) => return,
            Ok(_) => {}
        }
    }
}

impl Coordinator {
    /// **Whether a fault of the serve loop's is a side run's trace alone**,
    /// which ends the fork and not the service (section 6.3). The caller whose
    /// turn it broke off is answered here.
    pub(super) fn side_ends(&mut self, _: &ChannelFault) -> bool {
        let ChannelState::Entered(run) = &mut self.state else {
            return false;
        };
        let alone = run.side_failed()
            && run.fork.as_ref().is_some_and(|fork| !fork.record_failed())
            && !organ_hung_up(run);
        if !alone {
            return false;
        }
        run.turn_in_flight = None;
        if let Some(fork) = run.fork.as_mut() {
            fork.unsettled = true;
        }
        if let (Some(exchange), Some(gate)) = (run.line_exchange.take(), run.gate.as_ref()) {
            let close = render_close("stopped", "reason", "the fork's record failed", None);
            let (close, _) = close_of(&close, &exchange);
            let _ = gate.channel.send(&OrganEnvelope {
                exchange,
                position: Position::Close,
                payload: weaver_types::Payload::Frame(weaver_types::TurnFrame::carry(
                    close.as_bytes(),
                )),
            });
        }
        true
    }

    /// **`Fork`, from its judgment to the side run's new context** (section
    /// 6.3, the steps of F1). `Forking` is answered once that context stands,
    /// and the serve loop feeds after it.
    ///
    /// Every step before `Reopen` leaves the real run whole, so a failure
    /// there puts it back and is a refusal.
    pub(super) fn fork(
        &mut self,
        connection: &OrganChannel,
        exchange: &ExchangeId,
        asked: Asked,
        descriptors: Descriptors,
    ) -> Result<(), ChannelFault> {
        let source = asked.replay.source.clone();
        let turns = asked.replay.turns;
        let side = asked.run.0.clone();
        let answer = match self.make_fork(asked, descriptors) {
            Err(refusal) => return self.refuse(connection, exchange, refusal),
            Ok(beside) => LifecycleAnswer::Forking {
                run: side,
                beside,
                source,
                turns,
            },
        };
        self.answer(connection, exchange, answer)
    }

    fn make_fork(
        &mut self,
        asked: Asked,
        descriptors: Descriptors,
    ) -> Result<String, LifecycleRefusal> {
        let ChannelState::Entered(run) = &mut self.state else {
            return Err(LifecycleRefusal::OutOfOrder);
        };
        let run = &mut **run;
        let serves = run.diagnostic.is_none()
            && !run.seeding
            && !run.enter_refused
            && !run.lost_an_organ()
            && run.play_on.is_none()
            && run.fork.is_none()
            && run.gate.is_some()
            && !run.gate_lowered;
        if !serves || run.state.as_ref().is_none_or(|seam| seam.dead()) {
            return Err(LifecycleRefusal::OutOfOrder);
        }
        // A further model is not fed again, so a run that plays on takes none
        // (section 3), and a fork is a playing on.
        if !run.consults.is_empty() {
            return Err(consults::not_replayed());
        }
        if run.turn_in_flight.is_some() || run.held_frames.iter().any(is_frame) {
            return Err(LifecycleRefusal::ActivityNotAtRest);
        }
        let Asked {
            cause,
            run: side,
            replay,
            lineage,
        } = asked;
        let Descriptors {
            sink: Some(sink),
            streams: Some(streams),
            save_point: Some(save_point),
        } = descriptors
        else {
            return Err(LifecycleRefusal::DescriptorsUnusable);
        };
        if !connected_stream(sink.as_fd()) {
            return Err(LifecycleRefusal::DescriptorsUnusable);
        }
        // 1. The streams are judged, and what the side run writes with stands.
        let session = SessionId(replay.source.session.clone());
        let held =
            judge_replay_memfd(&streams, &replay, &session.0, HandedTo::Fork).map_err(|why| {
                eprintln!(
                    "{}",
                    serde_json::json!({"organ": "coordinator", "refusal": "fork-streams", "why": why})
                );
                refused(ForkInput::Replay(ReplayInput::Stream))
            })?;
        drop(streams);
        let unusable = |_| LifecycleRefusal::DescriptorsUnusable;
        let flow = crate::flow::Flow::start(sink.as_fd()).map_err(unusable)?;
        let recorder = Recorder::receive(
            sink,
            RunRef(side.0.clone()),
            SessionRef(session.0.clone()),
            weaver_trace::TurnlessWrites::Refused,
        )
        .map_err(|_| LifecycleRefusal::DescriptorsUnusable)?;

        // 2. The real run's line, before the switch of tables.
        let beside = run.run.0.clone();
        run.say_of_fork(
            Kind::ForkOpened,
            Subsystem::Coordinator,
            Payload::ForkOpened(weaver_trace::ForkOpened {
                run: side.0.clone(),
                source: weaver_trace::ForkSource {
                    session: replay.source.session.clone(),
                    run: replay.source.run.clone(),
                    through: replay.source.through,
                },
            }),
        );
        // 3. The second set.
        let made = run.state.as_mut().and_then(|seam| {
            seam.ask_fork(&ForkAsk {
                run: &side.0,
                session: &session.0,
                cut: (&replay.source.run, replay.source.through),
                save_point: Some((&lineage.save_point, save_point.as_fd())),
                lines: held.state.as_ref(),
            })
        });
        drop(save_point);
        let not_made = match made {
            Some(ForkAnswer::Forked(landed)) => Ok(landed),
            Some(ForkAnswer::Refused(word)) => Err(refused_by_the_member(&word)),
            None => Err(LifecycleRefusal::DescriptorsUnusable),
        };
        let landed = match not_made {
            Ok(landed) => landed,
            Err(refusal) => {
                if run.state.as_ref().is_some_and(|seam| seam.dead()) {
                    // Nobody knows on which tables the member stands.
                    let _ = run.recorder.lend_tee();
                    run.recorder.take_tee_back(None);
                }
                let ended = Ended {
                    run: side.0,
                    outcome: ReplayEnd::Stopped,
                    lost: 0,
                };
                run.close_fork(&ended, false);
                return Err(refusal);
            }
        };

        // The side run stands in the run's place from here on.
        let mut load = run.load.clone();
        load.run = side.clone();
        load.session = session.clone();
        let mut elections = run.elections.clone();
        elections.lineage = Some(Box::new(trace_lineage(&lineage)));
        elections.changes = Some(landed.clone());
        elections.beside = Some(beside.clone());
        elections.reset = None;
        elections.cause = crate::engine::trace_cause(cause);
        elections.shell_con = None;
        let turn_ordinal = replay.source.through;
        let of_lines = held
            .named
            .go_on
            .as_ref()
            .and_then(|go_on| go_on.state.clone());
        let mut talk = Talk {
            author: Author::new(&session, &side),
            recorder: recorder.into(),
            session,
            run: side,
            elections,
            seated: false,
            held_prompt: Vec::new(),
            prompt: Vec::new(),
            files: None,
            seeded_entries: None,
            loaded: None,
            filtered: crate::filtered::Filtered::default(),
            state_lost_said: false,
            grants_at_enter: None,
            load,
            contexts: crate::contexts::Contexts::default(),
            pressure_reported: false,
            turn_in_flight: None,
            line_exchange: None,
            world_refusals: 0,
            replies: std::collections::VecDeque::new(),
            flow: Some(flow),
            service_held: false,
            turn_ordinal,
            loop_arm: None,
            loop_wires: run.loop_wires.clone(),
            enter_refused: false,
            play_on: Some(feed::PlayOn::beside(held, run.loop_wires.as_ref())),
            granted: crate::tools::GrantedTools::default(),
        };
        if let Some(tee) = run.recorder.lend_tee() {
            talk.recorder.attach_tee(tee);
        }
        talk.swap(run);
        run.fork = Some(Box::new(Fork {
            aside: talk,
            opened: false,
            cause,
            context_dropped: false,
            unsettled: false,
        }));
        let opened = open_side_run(run, &lineage, landed, of_lines.as_ref());
        let refusal = match opened {
            Ok(()) => {
                // 6. The first step that cannot be undone.
                match reopen(run, &run.session, &run.prompt) {
                    Reopened::Stands(contexts, _) => {
                        run.contexts = contexts;
                        let _ = run.record_load_context();
                        let fork = run.fork.as_mut().expect("it was made above");
                        fork.context_dropped = true;
                        end_quietly(&mut fork.aside.loop_arm);
                        return Ok(beside);
                    }
                    Reopened::Refused => refused(ForkInput::Replay(ReplayInput::Context)),
                    Reopened::Lost => {
                        run.fork
                            .as_mut()
                            .expect("it was made above")
                            .context_dropped = true;
                        run.cut_fork();
                        self.organ_died(OrganDeath::Spu)
                            .map_err(|_| LifecycleRefusal::DescriptorsUnusable)?;
                        return Err(LifecycleRefusal::NoResidency);
                    }
                }
            }
            Err(refusal) => refusal,
        };
        run.undo_fork();
        Err(refusal)
    }

    /// **`EndFork`, and the end of a fork whose trace takes no more** (section
    /// 6.3, the steps of F6). `None` where no fork stands.
    pub(super) fn end_fork(&mut self) -> Result<Option<Ended>, ChannelFault> {
        let ChannelState::Entered(run) = &mut self.state else {
            return Ok(None);
        };
        let run = &mut **run;
        let unsettled = run.fork.as_ref().is_some_and(|fork| fork.unsettled);
        let Some((ended, _)) = run.put_real_run_back() else {
            return Ok(None);
        };
        if unsettled && let Some(spu) = run.spu.as_ref() {
            settle(&spu.decode);
        }
        // The member did not say that the second set is gone, so no line may
        // reach it, and service ends.
        if run.state.as_ref().is_none_or(|seam| seam.dead()) {
            run.close_fork(&ended, true);
            return Err(ChannelFault::Closed);
        }
        let (contexts, resident) = match reopen(run, &run.session, &run.prompt) {
            Reopened::Stands(contexts, resident) => (contexts, resident),
            Reopened::Refused | Reopened::Lost => {
                run.close_fork(&ended, true);
                self.organ_died(OrganDeath::Spu)?;
                return Ok(Some(ended));
            }
        };
        // **The old context was emptied, and the record says so** (FK9).
        let held = run.contexts.fullness(None);
        let scale = run.contexts.load_context().scale;
        run.contexts = contexts;
        if let Some((resident_before, capacity)) = held {
            run.say_of_fork(
                Kind::Flush,
                Subsystem::SpuDecoder,
                Payload::Flush(weaver_trace::FlushCounts {
                    keep: 0,
                    resident_before,
                    resident_after: resident,
                    scale,
                }),
            );
            run.contexts.generated(scale, (resident, capacity));
        }
        run.close_fork(&ended, true);
        loop_stands(run, self.organs.loop_launch.as_ref());
        Ok(Some(ended))
    }

    /// **What a fork may not be served past** (section 6.3): a side run whose
    /// trace takes no more ends the fork, and the real run goes on. A member
    /// that is dead ends service, since nobody can say which tables stand.
    pub(super) fn fork_holds(&mut self) -> Result<(), ChannelFault> {
        let ChannelState::Entered(run) = &self.state else {
            return Ok(());
        };
        if run.fork.is_none() {
            return Ok(());
        }
        if run.state.as_ref().is_none_or(|seam| seam.dead()) {
            return Err(ChannelFault::Closed);
        }
        if run.side_failed() {
            self.end_fork()?;
        }
        Ok(())
    }

    /// `EndFork` as admin sent it.
    pub(super) fn answer_end_fork(
        &mut self,
        connection: &OrganChannel,
        exchange: &ExchangeId,
    ) -> Result<(), ChannelFault> {
        match self.end_fork()? {
            None => self.refuse(connection, exchange, LifecycleRefusal::OutOfOrder),
            Some(Ended { run, outcome, lost }) => self.answer(
                connection,
                exchange,
                LifecycleAnswer::ForkEnded { run, outcome, lost },
            ),
        }
    }
}

/// **Steps 4 and 5**: what the second set holds is what the directive named,
/// its prompt is the stream's, and the side run's `load` stands.
fn open_side_run(
    run: &mut Run,
    lineage: &weaver_types::Lineage,
    landed: weaver_trace::LandedChanges,
    of_lines: Option<&weaver_types::replay_stream::EnterState>,
) -> Result<(), LifecycleRefusal> {
    let unusable = LifecycleRefusal::DescriptorsUnusable;
    let other = || refused(ForkInput::Replay(ReplayInput::Stream));
    let source = &run.play_on.as_ref().expect("the side run's").source().run;
    if landed.run != *source
        || of_lines
            .is_some_and(|state| landed.sequence != state.sequence || landed.count > state.lines)
    {
        return Err(other());
    }
    let seam = run.state.as_mut().ok_or(unusable.clone())?;
    let restored = seam.ask_restored();
    let queries = seam.row_queries.take();
    seam.landed = None;
    if let Err(why) = restored_agrees(restored.as_ref(), Some(lineage)) {
        eprintln!(
            "{}",
            serde_json::json!({"organ": "coordinator", "refusal": "fork-restored", "why": why})
        );
        return Err(unusable);
    }
    let answered = seam
        .ask_identity_within(crate::state::ANSWER_BOUND_MS)
        .ok_or(unusable.clone())?;
    let prompt = crate::state::identity_material(&answered).ok_or(unusable.clone())?;
    run.held_prompt = crate::state::seated_digests(&prompt);
    run.seated = !prompt.is_empty();
    if !run
        .play_on
        .as_ref()
        .is_some_and(|play_on| play_on.seats(&run.held_prompt))
    {
        return Err(other());
    }
    if let Some(crate::state::RestoredAnswer::Lineage(stamp)) = &restored {
        run.files = stamp.files.clone();
        run.elections.files = stamp.files.clone();
    }
    if let Some(schema) = run.elections.schema.as_mut() {
        schema.queries = match queries {
            Some(crate::state::RowQueries::Proved(held)) => Some(held),
            Some(crate::state::RowQueries::Refused(name)) => return Err(query_refused(&name)),
            None => None,
        };
    }
    run.author
        .author(
            &mut run.recorder,
            Kind::Load,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elections(run.elections.clone())),
        )
        .map_err(|_| unusable.clone())?;
    run.fork.as_mut().expect("the side run stands").opened = true;
    if !answered.is_empty() {
        record_enter_ask(&run.author, &mut run.recorder, &answered, Some(&prompt));
    }
    run.prompt = prompt;
    if run.recorder.failed() {
        return Err(unusable);
    }
    Ok(())
}

/// **The real run's loop is ended when its context is gone** (FK7), and says
/// nothing on its trace, where only a fork's own lines may stand (FK3).
fn end_quietly(arm: &mut Option<crate::loop_arm::LoopArm>) {
    let Some(arm) = arm.take() else {
        return;
    };
    let bound = std::time::Duration::from_millis(weaver_types::LOOP_EXIT_BOUND_MS);
    if arm
        .stop(std::time::Instant::now().checked_add(bound))
        .killed
    {
        eprintln!(
            "{}",
            serde_json::json!({
                "organ": "coordinator",
                "reason": "the loop did not exit when a fork began, and was killed",
                "bound_ms": weaver_types::LOOP_EXIT_BOUND_MS,
            })
        );
    }
}
