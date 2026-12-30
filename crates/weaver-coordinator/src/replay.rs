//! conforms: diagnostic-record-identifies-itself-at-the-open
//! conforms: diagnostic-identity-absent-not-invented
//! conforms: diagnostic-outcome-absent-not-manufactured
//! conforms: diagnostic-divergence-position-is-the-resident-length
//! conforms: diagnostic-identity-refuses-an-unaccounted-input
//!
//! The diagnostic replay, per `diagnostic-replay-loop` and
//! `weaver-coordinator-Spec` section 6.2's second criterion: the seat granted
//! once at the run's opening, on the run itself as the work, the operator's
//! sealed preload what arrived owed an answer and the certification the
//! answer it is owed. The loop composes what the seat grants - the replay
//! ask, the decode surface, the record - and it mints no port.
//!
//! **This act is the null replay**: no reader pass, the certification of
//! the charter's step 2 alone. The recorded path re-feeds, the recomputed
//! token identifiers match the recorded ones exactly, integers, or the
//! certification fails naming the first divergent position. Every outcome
//! lands in the diagnostic-trace and nothing is answered outward, there
//! being no one on this seam to answer.
//!
//! **The five claims cited above are `weaver-diagnostic-Spec`'s records and
//! this crate's to hold.** That crate is the mechanism and this one is the
//! author, per `weaver-diagnostic-PRD` section 1, so each of the five carries
//! an `asserts` edge from this crate beside the one from the crate whose
//! record it describes, and the instruments are the suite below.
//! `weaver-coordinator-Spec` section 8 carries the custody from this side and
//! `weaver-diagnostic-Spec` section 7 carries the five claims.

use weaver_diagnostic::{
    AbandonReason, Divergence, Kind, ModelId, Payload, ReplayClosed, ReplayFed, ReplayIdentity,
    ReplayOpened, ReplayOutcome, TemplateId, TokenId, WeightsHash,
};
use weaver_types::TurnKey;

use crate::engine::TurnError;
use crate::state::{Recalled, ReplayAnswer};

/// What the engine answered to a flush or an elision made again.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Cut {
    /// It was made: the resident before it and after.
    Made(u64, u64),
    /// It was refused, the refusal recorded, or a stop was heard before it.
    Ended,
    /// The engine faulted, the fault recorded.
    Faulted,
}

/// The replay walker has no transport policy. The entered owner keeps every
/// wait under management, and interruption never becomes a Generation.
pub(crate) trait ReplaySeat {
    fn checkpoint(&mut self) -> Result<bool, TurnError>;
    fn replay(&mut self, bound_ms: u64) -> Option<ReplayAnswer>;
    /// The stream this run was handed at its enter, where it was handed one.
    fn source(&self) -> Option<&weaver_types::replay_stream::EnterReplay> {
        None
    }
    /// A turn was fed whole and nothing in it differed.
    fn turn_fed(&mut self) {}
    fn session_name(&self) -> String;
    fn author_replay(&mut self, kind: Kind, payload: Payload) -> Result<(), TurnError>;
    fn replay_turn_started(&mut self, turn: &TurnKey) -> Result<bool, TurnError>;
    fn replay_turn_closed(&mut self, turn: &TurnKey) -> Result<(), TurnError>;
    fn replay_turn_stopped(
        &mut self,
        turn: &TurnKey,
        reason: weaver_trace::StopReason,
    ) -> Result<(), TurnError>;
    fn refeed(
        &mut self,
        turn: &TurnKey,
        rendered: String,
        input_tokens: Vec<u32>,
        path: Vec<u32>,
        sampling: weaver_types::Sampling,
    ) -> Result<Option<weaver_types::Generation>, TurnError>;
    fn flush(&mut self, keep: u64) -> Result<Cut, TurnError>;
    fn elide(&mut self, from: u64, to: u64) -> Result<Cut, TurnError>;
}

#[cfg(test)]
impl ReplaySeat for crate::engine::Ports<'_> {
    fn checkpoint(&mut self) -> Result<bool, TurnError> {
        Ok(true)
    }
    fn replay(&mut self, bound_ms: u64) -> Option<ReplayAnswer> {
        self.replay(bound_ms)
    }
    fn session_name(&self) -> String {
        self.session_name()
    }
    fn author_replay(&mut self, kind: Kind, payload: Payload) -> Result<(), TurnError> {
        self.author_replay(kind, payload)
    }
    fn replay_turn_started(&mut self, turn: &TurnKey) -> Result<bool, TurnError> {
        self.replay_turn_started(turn).map(|()| true)
    }
    fn replay_turn_closed(&mut self, turn: &TurnKey) -> Result<(), TurnError> {
        self.replay_turn_closed(turn)
    }
    fn replay_turn_stopped(
        &mut self,
        turn: &TurnKey,
        reason: weaver_trace::StopReason,
    ) -> Result<(), TurnError> {
        self.replay_turn_stopped(turn, reason)
    }
    fn refeed(
        &mut self,
        turn: &TurnKey,
        rendered: String,
        input_tokens: Vec<u32>,
        path: Vec<u32>,
        sampling: weaver_types::Sampling,
    ) -> Result<Option<weaver_types::Generation>, TurnError> {
        self.refeed(turn, rendered, input_tokens, path, sampling)
            .map(Some)
    }
    fn flush(&mut self, keep: u64) -> Result<Cut, TurnError> {
        // The interim replay re-feeds and cuts at the declared scale
        // (SCL-4's interim row): the election act sends the recorded one.
        Ok(made(self.flush(keep, None)))
    }
    fn elide(&mut self, from: u64, to: u64) -> Result<Cut, TurnError> {
        Ok(made(self.elide(from, to, None)))
    }
}

#[cfg(test)]
fn made(counts: Option<(u64, u64)>) -> Cut {
    counts.map_or(Cut::Ended, |(before, after)| Cut::Made(before, after))
}

/// How long the replay ask waits on the seal, milliseconds. The operator
/// sequences the driver after the load, per the walk's three acts, so this
/// bound spans a human running a program rather than a socket answering,
/// and an expiry is the abandoned outcome rather than a fault.
const REPLAY_ASK_BOUND_MS: u64 = 600_000;

/// One recorded generation, paired from the holdings: the request's members
/// beside the measurement's, in the landing order the pairing rule fixes.
struct SourceGeneration {
    rendered: String,
    template: String,
    sampling: serde_json::Value,
    /// The six members of `sampling` the re-feed carries.
    carried: weaver_types::Sampling,
    input_tokens: Vec<u32>,
    output_tokens: Vec<u32>,
    model: String,
    weights_hash: String,
    engine: SourceEngine,
}

/// **The engine a recorded generation ran on**, each member by its path in the
/// `model.measurement` and its raw JSON: its name, its version and its commit
/// (`diagnostic-replay-loop` section 3, step 1). A member the record does not
/// hold is not here, and a record that names no engine has none to judge. The
/// files' digests are left out: an engine built again from one commit is the
/// same engine, and both records carry the digests for a reader.
struct SourceEngine(Vec<(&'static str, serde_json::Value)>);

/// The members of the `engine` block a re-feed is held to.
const ENGINE_MEMBERS: [&str; 3] = [
    "engine.backend",
    "engine.build.ggml_version",
    "engine.build.ggml_commit",
];

/// A resident edit the source made between generations, with the counts the
/// record carried for it. The replay reproduces each where it fell, so the
/// resident a later generation re-feeds onto is the one the source's drew on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edit {
    Flush {
        before: u64,
        after: u64,
    },
    Elision {
        from: u64,
        to: u64,
        before: u64,
        after: u64,
    },
}

/// Where an edit fell: before the bracket of the turn at index `at` (or
/// after every turn, `at` being their count) where `inside` is `None`, and
/// inside that turn's bracket before its generation `inside` where it is
/// `Some`, the generation count meaning after its last and before its close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Placed {
    at: usize,
    inside: Option<usize>,
    edit: Edit,
}

/// The holdings grouped: the recorded turns in landing order, and each edit
/// placed where it fell among them.
struct Grouped {
    turns: Vec<(String, Vec<SourceGeneration>)>,
    edits: Vec<Placed>,
}

/// What one reproduced edit came to.
enum Reproduced {
    /// The counts agree and the walk goes on.
    Held,
    /// The checkpoint ended the pass: a stop or a leave was heard.
    Stopped,
    /// The port refused or answered nothing, its refusal already authored.
    Refused,
    /// The engine faulted, its fault already authored.
    Faulted,
    /// The counts disagree with the record's, named.
    Diverged(String),
}

/// Reproduces one recorded edit outside any bracket and holds it to the
/// record's counts. `Ok(true)` continues the walk. `Ok(false)` means the
/// pass ended here with its account already recorded: a refused or dead
/// port authors its own refusal and no close follows, as a refused re-feed
/// ends the pass, and counts that disagree close it abandoned at identity,
/// since the replay would go on feeding a context the source never held.
fn reproduce(seat: &mut impl ReplaySeat, edit: Edit) -> Result<bool, TurnError> {
    match reproduce_edit(seat, edit)? {
        Reproduced::Held => Ok(true),
        Reproduced::Stopped | Reproduced::Refused | Reproduced::Faulted => Ok(false),
        Reproduced::Diverged(detail) => {
            refuse_identity(seat, detail)?;
            Ok(false)
        }
    }
}

/// Reproduces one recorded edit inside `turn`'s bracket, where a pass's
/// flush fell between two of its generations (`diagnostic-replay-loop`
/// section 2). **Every exit closes the bracket first**, the re-feed's own
/// rule: a stop closes it stopped by the directive, a refusal stopped
/// refused and a fault stopped by it, each with no
/// `replay.closed`, disagreeing counts close it clean and
/// then the pass abandoned at identity, and a lost channel closes it
/// stopped by a fault, best-effort.
fn reproduce_inside(
    seat: &mut impl ReplaySeat,
    turn: &TurnKey,
    edit: Edit,
) -> Result<bool, TurnError> {
    match reproduce_edit(seat, edit) {
        Ok(Reproduced::Held) => Ok(true),
        Ok(Reproduced::Stopped) => {
            seat.replay_turn_stopped(turn, weaver_trace::StopReason::Directive)?;
            Ok(false)
        }
        Ok(Reproduced::Refused) => {
            seat.replay_turn_stopped(turn, weaver_trace::StopReason::Refused)
                .map_err(|_| TurnError::ChannelLost)?;
            Ok(false)
        }
        Ok(Reproduced::Faulted) => {
            seat.replay_turn_stopped(turn, weaver_trace::StopReason::Fault)
                .map_err(|_| TurnError::ChannelLost)?;
            Ok(false)
        }
        Ok(Reproduced::Diverged(detail)) => {
            seat.replay_turn_closed(turn)?;
            refuse_identity(seat, detail)?;
            Ok(false)
        }
        Err(error) => {
            let _ = seat.replay_turn_stopped(turn, weaver_trace::StopReason::Fault);
            Err(error)
        }
    }
}

fn reproduce_edit(seat: &mut impl ReplaySeat, edit: Edit) -> Result<Reproduced, TurnError> {
    if !seat.checkpoint()? {
        return Ok(Reproduced::Stopped);
    }
    let (answered, recorded, what) = match edit {
        Edit::Flush { before, after } => (seat.flush(after), (before, after), "flush"),
        Edit::Elision {
            from,
            to,
            before,
            after,
        } => (seat.elide(from, to), (before, after), "elision"),
    };
    let answered = match answered? {
        Cut::Made(before, after) => (before, after),
        // A stop heard before the ask was sent ends here too. The seat's close
        // of the turn names the stop it heard, whatever this one says.
        Cut::Ended => return Ok(Reproduced::Refused),
        Cut::Faulted => return Ok(Reproduced::Faulted),
    };
    if answered != recorded {
        return Ok(Reproduced::Diverged(format!(
            "the replay's {what} took the resident from {} to {} where the record's went from {} to {}",
            answered.0, answered.1, recorded.0, recorded.1
        )));
    }
    Ok(Reproduced::Held)
}

/// The walk, whole: ask, group, establish identity, re-feed, compare,
/// close. Returns only on a channel-level failure the service cannot
/// survive: every outcome of the replay itself is the record's.
///
/// `field_depth` is the load's elected field depth, where the field stands,
/// judged against every recorded `top_k` at input identity.
pub(crate) fn drive(
    seat: &mut impl ReplaySeat,
    reader_elected: bool,
    declared_artifact: &str,
    field_depth: Option<u32>,
) -> Result<(), TurnError> {
    // **The bracket opens first**, per `weaver-diagnostic-Spec` section 4:
    // a diagnostic-trace opens every bracket with `replay.opened`, which is
    // how a reader tells the two records apart, so it precedes even the
    // ask whose absence would abandon the pass.
    seat.author_replay(
        Kind::ReplayOpened,
        Payload::ReplayOpened(ReplayOpened { reader_elected }),
    )?;

    if !seat.checkpoint()? {
        return Ok(());
    }
    let Some(events) = seat.replay(REPLAY_ASK_BOUND_MS) else {
        if !seat.checkpoint()? {
            return Ok(());
        }
        // A leg that is down, an answer that is malformed, and a bound that
        // expired on a seal that never came are one outcome, per the loop
        // document's failure terms: no answer is no answer, and the account
        // is the record's.
        return close(
            seat,
            ReplayOutcome::Abandoned {
                reason: AbandonReason::ReplayAskUnanswered,
            },
        );
    };

    if !seat.checkpoint()? {
        return Ok(());
    }
    // **Events past the bound of one answer end the pass at once**, per
    // `diagnostic-replay-loop` section 4, the close naming the size and the
    // bound: no part of them crossed, so there is nothing to refuse and no
    // identity to author.
    let events = match events {
        ReplayAnswer::Events(events) => events,
        ReplayAnswer::PastBound { bytes, bound } => {
            return close(
                seat,
                ReplayOutcome::Abandoned {
                    reason: AbandonReason::ReplayAnswerPastBound { bytes, bound },
                },
            );
        }
    };
    let Grouped { turns, edits } = match group(&events) {
        Ok(grouped) => grouped,
        Err(detail) => return refuse_identity(seat, detail),
    };

    // **Input identity, from the answered holdings and the declared
    // binding**, per the charter's step 1: what is about to feed is what
    // the record says was fed, established before any forward pass. The
    // items the null replay's claim requires are each required here, and a
    // record missing one fails now, which is completeness being
    // claim-relative. The state claim's own item, the tee's election, is
    // not required: the null replay rests on the recorded identifiers
    // alone, per the charter's step 1, and this pass claims nothing about
    // the state.
    let first = turns
        .first()
        .and_then(|(_, generations)| generations.first());
    let Some(first) = first else {
        return refuse_identity(seat, "the holdings pair no generation".to_string());
    };
    if first.model != declared_artifact {
        return refuse_identity(
            seat,
            format!(
                "the record replays {} and the load declared {}",
                first.model, declared_artifact
            ),
        );
    }
    // **Every recorded `top_k` is judged against the elected depth here**,
    // per `diagnostic-replay-loop` section 3, step 1: a generation whose
    // re-feed the SPU would refuse as `FieldBelowCutoff` fails input identity
    // before any forward pass, naming both numbers.
    if let Some(depth) = field_depth {
        for (turn_key, generations) in &turns {
            for source in generations {
                let top_k = source.carried.top_k;
                if weaver_types::field_below_cutoff(depth, top_k) {
                    return refuse_identity(
                        seat,
                        format!(
                            "turn {turn_key} records top_k {top_k}, and the elected field \
                             depth {depth} cannot report past it"
                        ),
                    );
                }
            }
        }
    }
    let identity = ReplayIdentity {
        replayed_session: seat
            .source()
            .map_or_else(|| seat.session_name(), |named| named.source.session.clone()),
        model: ModelId(first.model.clone()),
        weights_hash: WeightsHash(first.weights_hash.clone()),
        template: TemplateId(first.template.clone()),
        fed: seat.source().map(|named| ReplayFed {
            replayed_run: named.source.run.clone(),
            through: named.source.through,
            fed_sha256: named.sha256.clone(),
        }),
    };
    seat.author_replay(Kind::ReplayIdentity, Payload::ReplayIdentity(identity))?;

    // **The walk, by turn, by generation, in landing order.** Each re-feed
    // computes the draws the source would have computed, and the recorded
    // token appends whatever the draw said, so every later position stays
    // comparable behind a divergence, but the certification itself fails at
    // the first divergent position, per the charter's step 2, and the pass
    // closes naming it.
    // **The source's resident edits are reproduced where they fell**, per
    // `diagnostic-replay-loop` section 2 as of 2026-09-26: a flush or an
    // elision between two turns is driven through the seat with the
    // record's counts before the later turn re-feeds, so that turn draws on
    // the resident the source's did. The M1 run `m1-002` flushed at 255 and
    // re-entered at 259, and a walk that passed the flush by re-fed turn 37
    // onto every earlier turn and diverged there (#673 item 1). **A pass's
    // own flush falls inside its bracket** (version 2 of the loop seam), so
    // it is reproduced there, before the generation that followed it.
    let outside = |index: usize| {
        edits
            .iter()
            .filter(move |placed| placed.at == index && placed.inside.is_none())
            .map(|placed| placed.edit)
    };
    let inside = |index: usize, generation: usize| {
        edits
            .iter()
            .filter(move |placed| placed.at == index && placed.inside == Some(generation))
            .map(|placed| placed.edit)
    };
    for (index, (turn_key, generations)) in turns.iter().enumerate() {
        for edit in outside(index) {
            if !reproduce(seat, edit)? {
                return Ok(());
            }
        }
        let turn = TurnKey(turn_key.clone());
        if !seat.replay_turn_started(&turn)? {
            return Ok(());
        }
        for (position, source) in generations.iter().enumerate() {
            for edit in inside(index, position) {
                if !reproduce_inside(seat, &turn, edit)? {
                    return Ok(());
                }
            }
            // **The re-feed carries what its recorded generation ran under**,
            // per `diagnostic-replay-loop` section 2, never the declaration's
            // defaults, and the input identifiers the record holds, by which
            // the SPU learns which spelled markers were plain text.
            let refed = match seat.refeed(
                &turn,
                source.rendered.clone(),
                source.input_tokens.clone(),
                source.output_tokens.clone(),
                source.carried,
            ) {
                Ok(Some(generation)) => generation,
                Ok(None) => {
                    seat.replay_turn_stopped(&turn, weaver_trace::StopReason::Directive)?;
                    return Ok(());
                }
                // Every exit past the open closes the bracket, the serving
                // close's own rule: the record channel is the sink and may
                // still hold what the decode channel lost.
                Err(TurnError::ChannelLost) => {
                    // Best-effort: service is ending on the loss below,
                    // and a close that does not land changes nothing.
                    let _ = seat.replay_turn_stopped(&turn, weaver_trace::StopReason::Fault);
                    return Err(TurnError::ChannelLost);
                }
                // A seam refusal or fault mid-replay ends the pass where it
                // stopped: the refusal is already authored inside the
                // bracket, the bracket closes stopped, and no
                // `replay.closed` follows - the not-ended outcome is the
                // absence of one, per `weaver-diagnostic-Spec` section 3.
                Err(error) => {
                    let reason = match error {
                        TurnError::Refused { .. } => weaver_trace::StopReason::Refused,
                        _ => weaver_trace::StopReason::Fault,
                    };
                    // **The close holds or service ends** (#116): the
                    // run stands for the operator's leave only over a
                    // record that took the close.
                    seat.replay_turn_stopped(&turn, reason)
                        .map_err(|_| TurnError::ChannelLost)?;
                    return Ok(());
                }
            };
            match compare(source, &refed) {
                Comparison::Matches => {}
                Comparison::Diverged(divergence) => {
                    seat.replay_turn_closed(&turn)?;
                    return close(seat, ReplayOutcome::Diverged { divergence });
                }
                Comparison::IdentityBroken(detail) => {
                    seat.replay_turn_closed(&turn)?;
                    return refuse_identity(seat, detail);
                }
            }
        }
        for edit in inside(index, generations.len()) {
            if !reproduce_inside(seat, &turn, edit)? {
                return Ok(());
            }
        }
        seat.replay_turn_closed(&turn)?;
        seat.turn_fed();
    }
    for edit in outside(turns.len()) {
        if !reproduce(seat, edit)? {
            return Ok(());
        }
    }

    close(seat, ReplayOutcome::Certified)
}

fn close(seat: &mut impl ReplaySeat, outcome: ReplayOutcome) -> Result<(), TurnError> {
    seat.author_replay(
        Kind::ReplayClosed,
        Payload::ReplayClosed(ReplayClosed { outcome }),
    )
}

fn refuse_identity(seat: &mut impl ReplaySeat, detail: String) -> Result<(), TurnError> {
    close(
        seat,
        ReplayOutcome::Abandoned {
            reason: AbandonReason::IdentityRefused { detail },
        },
    )
}

/// The grouping rule of the loop document's section 2: events group by run
/// and turn from their envelopes, in landing order, requests pairing to the
/// first unpaired measurement after them within one turn, and a grouping
/// the record does not determine rejects the replay before any forward
/// pass, naming what failed.
///
/// **One run is this pass's bound, named rather than silent**: the decode
/// session opened once at this run's enter, and a second recorded run
/// opened a second session the replay has no fresh context for, so
/// holdings spanning runs refuse at identity instead of replaying a
/// conversation across a boundary the source never crossed.
///
/// **The prompt is the one event of another run that passes**: a chat's own run
/// holds no text of its prompt, which the `Seeding` run entered, so the
/// holdings carry that run's turnless `message.system` beside the chat. The
/// enter has seated it already, from the member's identity answer, and
/// [`seats_the_recorded_prompt`] judges that it is the one the source seated.
fn group(events: &[Recalled]) -> Result<Grouped, String> {
    let mut edits: Vec<Placed> = Vec::new();
    // A pass's edit that landed before the pass's first request, by its
    // index in `edits` and the turn it named: it falls inside that turn's
    // bracket where the next turn to open is that one, and before the next
    // bracket otherwise, a pass that ran no generation having no bracket to
    // replay.
    let mut awaiting: Vec<(usize, String)> = Vec::new();
    // **A post-flush request is accounted for by a recall**, per
    // `diagnostic-replay-loop` section 2 as of 2026-09-26 (#690 item C2.10):
    // the seat's recall falls between a flush and the re-entry the next
    // request carries. `flushed` holds the sequence of a flush no recall has
    // followed yet, and `unaccounted` the first flush a request met instead.
    // Whether it refuses waits on `carries_recall`, read over the whole
    // holdings, since the record carries no format marker and the kind's
    // presence is what says its recorder and seat record recalls.
    // **A run whose `load` names `turn_context` independent owes none** (#423):
    // its loop composes no re-entry, so no recalled provenance stands to be
    // accounted for, and the rule stands where the load or its member is absent.
    let mut carries_recall = false;
    let mut independent = false;
    let mut flushed: Option<&str> = None;
    let mut unaccounted: Option<(String, String)> = None;
    // **Where the record holds the loop's asks, they say what a flush owes**
    // (#933): `loop.ask` names every ask the loop was answered, so a loop that
    // asked for no recall after its flush put nothing back, and only one that
    // asked and has no `recall` before its ask lacks its provenance.
    let mut carries_asks = false;
    let mut asked: Option<(String, String)> = None;
    let mut asked_since_flush = false;
    // Whether the source said its state was lost, after which no recall answers.
    let mut state_lost = false;
    let mut run: Option<&str> = None;
    let mut order: Vec<String> = Vec::new();
    // The turn the record named last, one that asked the model nothing included.
    let mut named: Option<&str> = None;
    let mut pending: std::collections::BTreeMap<String, PendingRequest> = Default::default();
    let mut paired: std::collections::BTreeMap<String, Vec<SourceGeneration>> = Default::default();
    // The digests the source's own open seated, off its identity recall.
    let mut seated: Option<Vec<String>> = None;
    for event in events {
        if is_prefix(event) {
            continue;
        }
        match run {
            None => run = Some(&event.run),
            Some(held) if held == event.run => {}
            Some(held) => {
                return Err(format!(
                    "the holdings span runs {held} and {}, and this pass replays one",
                    event.run
                ));
            }
        }
        named = event.turn.as_deref().or(named);
        match event.kind.as_str() {
            "model.request" => {
                let Some(turn) = &event.turn else {
                    return Err("a model.request carries no turn".to_string());
                };
                if !order.contains(turn) {
                    for (at, named) in awaiting.drain(..) {
                        if named != *turn {
                            edits[at].inside = None;
                        }
                    }
                    order.push(turn.clone());
                } else if order.last() != Some(turn) {
                    return Err(format!("turn {turn} resumes after another turn intervened"));
                }
                if pending.contains_key(turn) {
                    return Err(format!(
                        "two model.request events stand unpaired in turn {turn}"
                    ));
                }
                if let Some(flush) = flushed.take() {
                    let owed = (flush.to_string(), turn.clone());
                    if std::mem::take(&mut asked_since_flush) {
                        asked.get_or_insert(owed.clone());
                    }
                    unaccounted.get_or_insert(owed);
                }
                pending.insert(turn.clone(), request_members(event, turn)?);
            }
            "model.measurement" => {
                let Some(turn) = &event.turn else {
                    return Err("a model.measurement carries no turn".to_string());
                };
                let Some(request) = pending.remove(turn) else {
                    return Err(format!(
                        "a model.measurement in turn {turn} has no preceding unpaired request"
                    ));
                };
                paired
                    .entry(turn.clone())
                    .or_default()
                    .push(measurement_members(event, turn, request)?);
            }
            // **A resident edit is a step of the walk**, placed after the
            // generations that preceded it: it lands between generations, so
            // one arriving while a request stands unpaired is refused. A
            // turnless edit falls between turns, and a pass's own flush,
            // carrying its turn, inside that turn's bracket.
            "flush" | "elision" => {
                if let Some(turn) = pending.keys().next() {
                    return Err(format!(
                        "a {} lands inside turn {turn}'s generation",
                        event.kind
                    ));
                }
                let count = |key: &str| -> Result<u64, String> {
                    pair(event, key)
                        .and_then(|raw| raw.parse().ok())
                        .ok_or_else(|| {
                            format!(
                                "the {} at sequence {} holds no {key}",
                                event.kind, event.sequence
                            )
                        })
                };
                let edit = if event.kind == "flush" {
                    Edit::Flush {
                        before: count("resident_before")?,
                        after: count("resident_after")?,
                    }
                } else {
                    Edit::Elision {
                        from: count("from")?,
                        to: count("to")?,
                        before: count("resident_before")?,
                        after: count("resident_after")?,
                    }
                };
                if event.kind == "flush" && !state_lost {
                    flushed = Some(&event.sequence);
                }
                let placed = match &event.turn {
                    None => Placed {
                        at: order.len(),
                        inside: None,
                        edit,
                    },
                    Some(turn) if order.last() == Some(turn) => Placed {
                        at: order.len() - 1,
                        inside: Some(paired.get(turn).map_or(0, Vec::len)),
                        edit,
                    },
                    Some(turn) if order.contains(turn) => {
                        return Err(format!(
                            "a {} names turn {turn} after another turn intervened",
                            event.kind
                        ));
                    }
                    Some(turn) => {
                        awaiting.push((edits.len(), turn.clone()));
                        Placed {
                            at: order.len(),
                            inside: Some(0),
                            edit,
                        }
                    }
                };
                edits.push(placed);
            }
            // The record's own statement of its turn-context election, read
            // from the `load` the holdings carry and never inferred from the
            // events that followed it.
            "load" => {
                independent = pair(event, "turn_context") == Some("\"independent\"");
            }
            "loop.ask" => {
                let ask = pair(event, "ask").ok_or_else(|| {
                    format!("the loop.ask at sequence {} holds no ask", event.sequence)
                })?;
                carries_asks = true;
                asked_since_flush |= flushed.is_some() && ask == "\"recall\"";
            }
            // Only the seat's own recall accounts for a re-entry: the
            // enter's identity ask and the replay port's answer are recalls
            // of other asks, and an ask this walk cannot read accounts for
            // nothing.
            "recall" => {
                carries_recall = true;
                let verb = pair(event, "ask")
                    .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
                    .and_then(|ask| ask.get("verb").and_then(|v| v.as_str()).map(str::to_string));
                match verb.as_deref() {
                    Some("recall") => {
                        flushed = None;
                        asked_since_flush = false;
                    }
                    Some("identity") => {
                        seated =
                            pair(event, "seated").and_then(|raw| serde_json::from_str(raw).ok());
                    }
                    _ => {}
                }
            }
            // **An open whose prefix went unrecorded does not certify**, per
            // `weaver-trace-Spec` section 3's recall clause: the harness names
            // a recall or a seated prefix the recorder would not take in an
            // `identity_prefix_unrecorded` fault, and a record missing the
            // provenance of the input its run opened under is not one a
            // certification can stand on.
            "fault" if pair(event, "case") == Some("\"identity_prefix_unrecorded\"") => {
                return Err(format!(
                    "the source's open recorded an identity_prefix_unrecorded fault at sequence {}, so its opening input is not in the record",
                    event.sequence
                ));
            }
            // **A state that was lost answers no recall** (`weaver-coordinator-Spec`
            // section 4), so a flush owes none in the turn that met the loss,
            // which the fault follows, nor after it. One before it still does.
            "fault" if pair(event, "case") == Some("\"state_lost\"") => {
                state_lost = true;
                flushed = None;
                for owed in [&mut unaccounted, &mut asked] {
                    if owed.as_ref().map(|(_, turn)| turn.as_str()) == named {
                        *owed = None;
                    }
                }
            }
            // **A further model's two are refused by name**: an agent with
            // one is not replayed yet, and passing its asks by would certify
            // a record this walk does not hold whole.
            "consult.request" | "consult.output" => {
                return Err(format!(
                    "the holdings carry a {} at sequence {}, and an agent with a further model is not replayed yet",
                    event.kind, event.sequence
                ));
            }
            // Turnless events - the run brackets - inform identity and feed
            // nothing positionally, and kinds this walk does not read pass by, per
            // the versionless-schema rule.
            _ => {}
        }
    }
    seats_the_recorded_prompt(events, run, seated.as_deref())?;
    if let Some((turn, _)) = pending.iter().next() {
        return Err(format!("a model.request in turn {turn} pairs with nothing"));
    }
    for (at, _) in awaiting {
        edits[at].inside = None;
    }
    if carries_recall
        && !independent
        && let Some((flush, turn)) = if carries_asks { asked } else { unaccounted }
    {
        return Err(format!(
            "the flush at sequence {flush} is followed by turn {turn}'s request with no recall between them, on a record that carries the recall kind, so the post-flush input's provenance is not in the record"
        ));
    }
    let mut grouped = Vec::new();
    for turn in order {
        let generations = paired.remove(&turn).unwrap_or_default();
        if generations.is_empty() {
            return Err(format!("turn {turn} pairs no generation"));
        }
        grouped.push((turn, generations));
    }
    Ok(Grouped {
        turns: grouped,
        edits,
    })
}

/// A turnless `message.system`: the seated prefix, which feeds no position.
fn is_prefix(event: &Recalled) -> bool {
    event.kind == "message.system" && event.turn.is_none()
}

/// The prompt a run over these events opens with, by the member's own rule
/// (`weaver-coordinator-state-contract` section 2): the turnless
/// `message.system` events of the newest run holding any, in landing order.
pub(crate) fn seated_prefix(events: &[Recalled]) -> Vec<Recalled> {
    let newest = events.iter().rfind(|event| is_prefix(event));
    events
        .iter()
        .filter(|event| is_prefix(event) && newest.is_some_and(|last| last.run == event.run))
        .cloned()
        .collect()
}

/// **What this load's open seated is what the source's seated**, per
/// `diagnostic-replay-loop` section 2. The open took the member's identity
/// answer: the turnless `message.system` events of the newest run holding any,
/// in landing order (`weaver-coordinator-state-contract` section 2), and these are
/// the same holdings, read by the same rule. The source's identity recall names
/// each message it seated by digest, and the two lists must be equal.
///
/// A source whose recall names no digest, one written before the member stood or
/// one with no prompt, certifies as before on a prefix of its own run or none.
/// A prefix of another run it does not vouch for refuses.
fn seats_the_recorded_prompt(
    events: &[Recalled],
    run: Option<&str>,
    seated: Option<&[String]>,
) -> Result<(), String> {
    let newest = events.iter().rfind(|event| is_prefix(event));
    let prefix = seated_prefix(events);
    let Some(seated) = seated else {
        return match newest {
            Some(last) if run.is_some_and(|run| run != last.run) => Err(format!(
                "the holdings carry a prompt of run {}, and the source's recall names no prompt seated",
                last.run
            )),
            _ => Ok(()),
        };
    };
    let held = crate::state::identity_material(&prefix)
        .ok_or_else(|| "a message.system of the holdings does not parse".to_string())?;
    let held = crate::state::seated_digests(&held);
    if held != seated {
        return Err(format!(
            "the source seated the prompt {seated:?} and the holdings carry {held:?}"
        ));
    }
    Ok(())
}

/// The request's elected members, half a [`SourceGeneration`] until its
/// measurement lands.
struct PendingRequest {
    rendered: String,
    template: String,
    sampling: serde_json::Value,
    carried: weaver_types::Sampling,
}

fn pair<'a>(event: &'a Recalled, key: &str) -> Option<&'a str> {
    event
        .pairs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn request_members(event: &Recalled, turn: &str) -> Result<PendingRequest, String> {
    let missing = |key: &str| format!("the model.request of turn {turn} holds no {key}");
    let rendered = pair(event, "rendered").ok_or_else(|| missing("rendered"))?;
    let rendered: String = serde_json::from_str(rendered)
        .map_err(|_| format!("the rendered form of turn {turn} does not parse"))?;
    let template = pair(event, "template").ok_or_else(|| missing("template"))?;
    let template: String = serde_json::from_str(template)
        .map_err(|_| format!("the template of turn {turn} does not parse"))?;
    let sampling = pair(event, "sampling").ok_or_else(|| missing("sampling"))?;
    let sampling: serde_json::Value = serde_json::from_str(sampling)
        .map_err(|_| format!("the sampling of turn {turn} does not parse"))?;
    let carried =
        carried_members(&sampling).map_err(|why| format!("the sampling of turn {turn} {why}"))?;
    Ok(PendingRequest {
        rendered,
        template,
        sampling,
        carried,
    })
}

/// The six members of a recorded `sampling` block that a re-feed carries,
/// per `diagnostic-replay-loop` section 2: the block is required whole, and
/// the members it holds beyond the six, `generation_seed` among them, are the
/// SPU's own record of the draw and are left to the comparison.
///
/// **A member missing or outside its type refuses at input identity**,
/// before any forward pass, where a default in its place would re-feed under
/// values the source never ran with.
fn carried_members(sampling: &serde_json::Value) -> Result<weaver_types::Sampling, String> {
    const MEMBERS: [&str; 6] = [
        "temperature",
        "top_k",
        "top_p",
        "repetition_penalty",
        "repetition_window",
        "seed",
    ];
    let block = sampling
        .as_object()
        .ok_or_else(|| "is not an object".to_string())?;
    let mut six = serde_json::Map::new();
    for member in MEMBERS {
        let value = block
            .get(member)
            .ok_or_else(|| format!("holds no {member}"))?;
        six.insert(member.to_string(), value.clone());
    }
    serde_json::from_value(serde_json::Value::Object(six))
        .map_err(|error| format!("does not read as the six members: {error}"))
}

fn measurement_members(
    event: &Recalled,
    turn: &str,
    request: PendingRequest,
) -> Result<SourceGeneration, String> {
    let missing = |key: &str| format!("the model.measurement of turn {turn} holds no {key}");
    let parse_tokens = |raw: &str, key: &str| -> Result<Vec<u32>, String> {
        serde_json::from_str(raw).map_err(|_| format!("the {key} of turn {turn} do not parse"))
    };
    let input = pair(event, "input_tokens").ok_or_else(|| missing("input_tokens"))?;
    let output = pair(event, "output_tokens").ok_or_else(|| missing("output_tokens"))?;
    let model = pair(event, "model").ok_or_else(|| missing("model"))?;
    let model: String = serde_json::from_str(model)
        .map_err(|_| format!("the model of turn {turn} does not parse"))?;
    let weights_hash = pair(event, "weights_hash").ok_or_else(|| missing("weights_hash"))?;
    let weights_hash: String = serde_json::from_str(weights_hash)
        .map_err(|_| format!("the weights hash of turn {turn} does not parse"))?;
    // A generation that drew nothing records an empty path, which is re-fed as
    // any other (`diagnostic-replay-loop` section 2).
    let output_tokens = parse_tokens(output, "output_tokens")?;
    Ok(SourceGeneration {
        rendered: request.rendered,
        template: request.template,
        sampling: request.sampling,
        carried: request.carried,
        input_tokens: parse_tokens(input, "input_tokens")?,
        output_tokens,
        model,
        weights_hash,
        engine: source_engine(event, turn)?,
    })
}

fn source_engine(event: &Recalled, turn: &str) -> Result<SourceEngine, String> {
    let mut members = Vec::new();
    for path in ENGINE_MEMBERS {
        if let Some(raw) = pair(event, path) {
            let value = serde_json::from_str(raw)
                .map_err(|_| format!("the {path} of turn {turn} does not parse"))?;
            members.push((path, value));
        }
    }
    Ok(SourceEngine(members))
}

enum Comparison {
    Matches,
    Diverged(Divergence),
    IdentityBroken(String),
}

/// One generation's certification: the re-fed answer against the recorded
/// members. The token comparison is exact, integers, and the first
/// divergent position names both identifiers. **A position is the resident
/// length at the draw**, the coordinate `model.field` keys on, per
/// `weaver-diagnostic-Spec` section 3.3 on the ruling of 2026-09-09: the
/// re-fed answer's closing count less the drawn tokens less the terminator
/// is the first draw's position, and the appended input sits below it by
/// its own length, so a tokenization divergence and a draw divergence land
/// on the one scale the field row shares, and a reader holding only the
/// close event converts nothing.
fn compare(source: &SourceGeneration, refed: &weaver_types::Generation) -> Comparison {
    let measurement: serde_json::Value = match serde_json::from_str(refed.measurement.get()) {
        Ok(value) => value,
        Err(_) => {
            return Comparison::IdentityBroken("the re-fed measurement does not parse".into());
        }
    };
    let request: serde_json::Value = match serde_json::from_str(refed.request.get()) {
        Ok(value) => value,
        Err(_) => return Comparison::IdentityBroken("the re-fed request does not parse".into()),
    };
    let tokens = |value: &serde_json::Value, key: &str| -> Option<Vec<u32>> {
        serde_json::from_value(value.get(key)?.clone()).ok()
    };
    let Some(refed_input) = tokens(&measurement, "input_tokens") else {
        return Comparison::IdentityBroken("the re-fed measurement holds no input_tokens".into());
    };
    let Some(refed_output) = tokens(&measurement, "output_tokens") else {
        return Comparison::IdentityBroken("the re-fed measurement holds no output_tokens".into());
    };
    // The identity items whose live values only a pass can produce: the
    // weights hash and the template ride the re-fed answer, and the
    // sampling block must be the values the record says the source drew
    // under, the derived seed among them.
    if measurement.get("weights_hash")
        != Some(&serde_json::Value::String(source.weights_hash.clone()))
    {
        return Comparison::IdentityBroken(format!(
            "the loaded weights hash {:?} is not the recorded {}",
            measurement.get("weights_hash"),
            source.weights_hash
        ));
    }
    // **The engine too**: one seed draws one path under one engine
    // (`weaver-spu-Spec` section 8.5), so a difference is named here and never
    // met as a divergence, which would blame the run.
    for (path, recorded) in &source.engine.0 {
        let loaded = path
            .split('.')
            .try_fold(&measurement, |at, member| at.get(member));
        if loaded != Some(recorded) {
            let loaded = loaded.map_or("absent".to_string(), |value| value.to_string());
            return Comparison::IdentityBroken(format!(
                "the loaded {path} is {loaded} and the recorded one is {recorded}"
            ));
        }
    }
    if request.get("template") != Some(&serde_json::Value::String(source.template.clone())) {
        return Comparison::IdentityBroken(format!(
            "the loaded template {:?} is not the recorded {}",
            request.get("template"),
            source.template
        ));
    }
    if request.get("sampling") != Some(&source.sampling) {
        return Comparison::IdentityBroken(format!(
            "the effective sampling {:?} is not the recorded {}",
            request.get("sampling"),
            source.sampling
        ));
    }
    // The floor of the tape this generation drew on, from the answer's
    // own closing count: the terminator landed after the last draw, so the
    // first draw sits the draws and one below the count, and the appended
    // input sits its own length below that.
    let Some(first_draw) = refed.resident.checked_sub(refed_output.len() as u64 + 1) else {
        return Comparison::IdentityBroken(format!(
            "the re-fed closing count {} cannot hold its {} draws and the terminator",
            refed.resident,
            refed_output.len()
        ));
    };
    let Some(input_floor) = first_draw.checked_sub(refed_input.len() as u64) else {
        return Comparison::IdentityBroken(format!(
            "the re-fed closing count {} cannot hold its {} appended input tokens",
            refed.resident,
            refed_input.len()
        ));
    };
    // Tokenization identity: the rendered form re-tokenized must be the
    // recorded appended input, per the loop document's re-feed clause,
    // exercised rather than assumed. The directive carried the recorded
    // identifiers, and the SPU appends its own tokenizer's all the same
    // (`weaver-spu-Spec` section 4.6), so a string the tokenizer no longer
    // cuts into them diverges here.
    // **Then the null comparison itself**: the recomputed draws in the output
    // slots against the recorded path, exactly, integers.
    if let Some(first) = weaver_types::replay_stream::first_difference(
        (&source.input_tokens, &refed_input),
        (&source.output_tokens, &refed_output),
    ) {
        let floor = if first.in_input {
            input_floor
        } else {
            first_draw
        };
        let text = refed.difference.clone().unwrap_or_default();
        return Comparison::Diverged(Divergence::TokenPath {
            position: floor + first.index as u64,
            recorded: TokenId(first.recorded.unwrap_or(0)),
            recomputed: TokenId(first.recomputed.unwrap_or(0)),
            recorded_text: text.recorded,
            recomputed_text: text.recomputed,
        });
    }
    Comparison::Matches
}

#[cfg(test)]
pub(crate) mod tests;
