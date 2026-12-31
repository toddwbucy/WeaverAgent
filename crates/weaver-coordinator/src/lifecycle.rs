//! conforms: harness-idle-report-authors-without-a-turn
//! conforms: harness-one-constructor
//! conforms: harness-failed-set-refuses-construction
//! conforms: harness-channel-state-three-positions
//! conforms: harness-out-of-order-refused
//! conforms: harness-run-state-options-checked-unwind
//! conforms: harness-spu-channels-one-field
//! conforms: harness-decode-end-own-type
//! conforms: harness-one-sink-descriptor
//! conforms: harness-decode-pair-created-before-the-fork
//! conforms: harness-gate-pair-waits-on-residency
//! conforms: harness-diagnostic-enter-forks-no-gate
//! conforms: harness-scoped-refusal-account
//! conforms: harness-restoring-open-seats-the-record
//! conforms: harness-left-follows-drain
//! conforms: harness-announce-after-record
//! conforms: harness-dumpable-flag-cleared
//! conforms: harness-binds-coordination-socket-first
//! conforms: harness-loop-zero-takes-no-abstraction
//! conforms: harness-spawns-no-thread
//! conforms: harness-organ-forks-on-worker-lifetime-thread
//! conforms: harness-internal-dependency-set
//! conforms: harness-session-opens-at-enter
//! conforms: harness-frame-grants-the-seat
//! conforms: harness-parse-refuses-not-faults
//!
//! The lifecycle interior, per `weaver-coordinator-Spec` section 3: the harness
//! type, the run state, and the fan-out of loop 0.
//!
//! **Loop 0 takes neither a type nor a trait**, and the cell closes here: the
//! loop is the interval between two directives, its state is the [`Run`]
//! struct, and its control flow is the serial service below, so an
//! abstraction would have no second implementor and no caller that varies.
//! The threads this crate starts read and nothing more, the flow's from the
//! sink and one from each organ's standard error, and none of them forks. So
//! the organ forks run on a thread whose lifetime is the worker's, which is
//! the timing guarantee the gate's parent-death backing relies on.

use std::os::fd::OwnedFd;
use std::path::PathBuf;

use weaver_trace::{Kind, Payload, Recorder, RunRef, SessionRef, Subsystem, TurnClose};

use crate::engine::PendingLeave;
use weaver_types::{
    ExchangeId, LifecycleAnswer, LifecycleDirective, LifecycleRefusal, Opener, OrganEnvelope,
    Position, SessionId, TokenAnswer, TokenDirective, TurnKey,
};

use crate::authorship::Author;
use crate::channel::{CoordinationListener, DecodeChannel, OrganChannel};
use crate::failure::{AdoptionFault, ChannelFault, Outcome};

/// An organ whose channel the run met closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OrganDeath {
    Gate,
    Spu,
}

/// What the entered-state wait woke on, one of the four descriptors section
/// 6.2 spans. The tag is carried beside its `PollFd` so the wake names its
/// origin without re-deriving it from a position.
#[derive(Clone, Copy)]
enum Wake {
    Listener,
    Connection,
    Gate,
    Decode,
    /// A flow line the service sent on the record's sink
    /// (`weaver-coordinator-Spec` section 4).
    Flow,
}

/// Whether a held envelope is a frame, a turn's request, rather than a
/// report the shelf authors.
fn is_frame(envelope: &weaver_types::OrganEnvelope) -> bool {
    matches!(envelope.payload, weaver_types::Payload::Frame(_))
}

/// **A connected stream socket**, the one sink handle the enter takes
/// (`weaver-admin-coordinator-contract` section 6): of stream type, with a peer.
fn connected_stream(sink: std::os::fd::BorrowedFd<'_>) -> bool {
    use nix::sys::socket::{SockType, SockaddrStorage, getpeername, getsockopt, sockopt};
    use std::os::fd::AsRawFd;
    matches!(getsockopt(&sink, sockopt::SockType), Ok(SockType::Stream))
        && getpeername::<SockaddrStorage>(sink.as_raw_fd()).is_ok()
}

/// What a line is told that names a run which is not the one that serves
/// (`weaver-gate-world-contract` section 2). It says no name of the run's.
const OTHER_RUN: &str = "the line is meant for another run";

/// What a report is told that names a run which is not the one that serves.
const REPORT_OTHER_RUN: &str = "the report names another run of this agent";
/// What every other refused report is told.
const REPORT_UNKNOWN: &str = "no reply of this caller's awaits a report under that exchange";

/// Whether a request names a run, and not this one.
fn meant_for_another(request: &weaver_types::TurnRequest, serves: &weaver_types::RunId) -> bool {
    request.run.as_ref().is_some_and(|named| named != serves)
}

/// What a line of the world's asks of the coordinator loop.
enum Asked {
    /// A turn, over this request's text, under the names it carries.
    Turn(weaver_types::TurnRequest),
    /// That a reply be recorded as held.
    Report(weaver_types::DeliveryReport),
}

/// The line's parse, per `weaver-gate-Spec` section 4. A report is a line of
/// its own form (`weaver-gate-world-contract` section 2). A request is one JSON object,
/// one `text` member, a string, and at most `conversation`, `person` and `run`
/// beside it. **Every `system` line
/// is refused** (`weaver-coordinator-Spec` section 6.1, the operator's ruling of
/// 2026-12-02): a line carrying `role`, of any value, from any dialer, is a
/// refused turn naming the role, the system prompt entering state through
/// admin's `seed` verb alone. An unknown member and a repeated member refuse
/// too. **The line decodes typed**, as the floor's `TurnRequest`, because a
/// value's map collapses a repeated member to its last spelling. Every
/// failure is the refused turn's reason, content the harness authors, never a
/// channel fault, which is the layer split the frame election bought.
fn parse_line(frame: &weaver_types::TurnFrame) -> Result<Asked, String> {
    let Some(octets) = frame.octets() else {
        return Err("the frame's carriage is not the canonical encoding".into());
    };
    let request = match weaver_types::WorldLine::parse(&octets)? {
        weaver_types::WorldLine::Request(request) => request,
        weaver_types::WorldLine::Report(report) => return Ok(Asked::Report(report)),
    };
    if let Some(role) = &request.role {
        // The role's JSON rendering, quoted within the echo bound (#504): a
        // reason that quoted it whole could render the close past the organ
        // envelope on the way back to the gate.
        return Err(format!(
            "a request carries no role, the system prompt entering state through admin's seed alone, and this one carries {}",
            weaver_types::echoed(&role.to_string())
        ));
    }
    Ok(Asked::Turn(request))
}

/// One response line, the kind-named close of `weaver-gate-Spec` section 4:
/// `answered` with `text`, `stopped` or `refused` with `reason`. The map
/// orders keys, so the kind leads whatever the member.
/// The close a client receives, per `weaver-gate-world-contract` section 3.
///
/// **`named` is the turn this close answers and the run it belongs to, and it
/// is absent where no turn opened.** A frame that does not parse is refused
/// before the seat is granted, and a prompt with a hole closes before it, so
/// there is no turn for those to identify and the close says only what it is.
/// A turn that opened carries its key whatever became of it. The members take
/// the trace envelope's own names so a consumer holding both joins on what it
/// already reads.
pub(crate) fn render_close(
    kind: &str,
    member: &str,
    value: &str,
    named: Option<(&TurnKey, &weaver_types::RunId)>,
) -> String {
    render_close_with_finish(kind, member, value, named, None)
}

/// The world contract's one optional member: an answered close whose
/// generation was cut short carries `finish`, and carries it only then,
/// `"length"` at the turn's token limit and `"capacity"` where the context
/// filled (the operator's ruling of 2026-12-02), so a client renders a cut
/// answer as cut and pays nothing on the whole ones.
pub(crate) fn render_close_with_finish(
    kind: &str,
    member: &str,
    value: &str,
    named: Option<(&TurnKey, &weaver_types::RunId)>,
    finish: Option<&str>,
) -> String {
    let mut map = serde_json::Map::new();
    map.insert(
        "kind".to_string(),
        serde_json::Value::String(kind.to_string()),
    );
    map.insert(
        member.to_string(),
        serde_json::Value::String(value.to_string()),
    );
    if let Some(finish) = finish {
        map.insert(
            "finish".to_string(),
            serde_json::Value::String(finish.to_string()),
        );
    }
    if let Some((turn, run)) = named {
        map.insert(
            "turn".to_string(),
            serde_json::Value::String(turn.0.clone()),
        );
        map.insert("run".to_string(), serde_json::Value::String(run.0.clone()));
    }
    serde_json::Value::Object(map).to_string()
}

/// **The `ended` close**, per `weaver-gate-world-contract` section 3: the
/// turn closed clean and the agent's loop chose to answer nothing, so the
/// close carries no member beyond its kind, its turn and its run.
pub(crate) fn render_ended(turn: &TurnKey, run: &weaver_types::RunId) -> String {
    serde_json::json!({"kind": "ended", "run": run.0, "turn": turn.0}).to_string()
}

/// **What the dialer receives for a pass that closed with an outcome**:
/// what the pass's close delivered (`weaver-gate-world-contract` section 3,
/// `weaver-coordinator-loop-contract` section 2.2). A turn the operator's stop
/// aborted answers the stopped close, the partial standing in the record. A
/// generation is answered with what stands, its cut marked: a model-side
/// stop is a completed turn whose truncation the record holds. The loop's
/// own text is received as it stands, with no cut marked. A pass the unload
/// halted delivers no reply text (invariant 6): the dialer receives the
/// stopped close naming the unload, and no partial.
pub(crate) fn render_outcome(
    outcome: &crate::engine::TurnOutcome,
    run: &weaver_types::RunId,
) -> String {
    let named = Some((&outcome.turn, run));
    if outcome.aborted {
        return render_close("stopped", "reason", "the operator stopped the turn", named);
    }
    match outcome.delivered {
        crate::engine::Delivered::Answer => render_close_with_finish(
            "answered",
            "text",
            &outcome.emission,
            named,
            answered_finish(outcome),
        ),
        crate::engine::Delivered::LoopText => {
            render_close("answered", "text", &outcome.emission, named)
        }
        crate::engine::Delivered::Nothing => render_ended(&outcome.turn, run),
        crate::engine::Delivered::LoopRefused => {
            render_close("stopped", "reason", LOOP_REFUSED, named)
        }
        crate::engine::Delivered::Capped(cap) => {
            render_close("stopped", "reason", &loop_capped(cap), named)
        }
        crate::engine::Delivered::Unloaded => render_close("stopped", "reason", UNLOADED, named),
    }
}

/// **The answered close's `finish`**, per `weaver-gate-world-contract`
/// section 3: `"length"` for an answer cut at the turn's token limit,
/// `"capacity"` for one cut because the context filled, and none for an
/// answer the model ended itself. The two cuts never meet: a `Length`
/// finish is not `Stopped`.
fn answered_finish(outcome: &crate::engine::TurnOutcome) -> Option<&'static str> {
    if outcome.truncated {
        Some("length")
    } else if outcome.cut_at_capacity {
        Some("capacity")
    } else {
        None
    }
}

/// Author the record's `refusal` for a lifecycle refusal that reached a
/// standing run, per `weaver-coordinator-Spec` section 6.
///
/// **The run stays entered and this is not a close.** A refused enter leaves
/// a run in place holding what the fan-out forked, and what ends the bracket
/// is the operator's `leave` arriving later, so this authors an event inside
/// a standing run rather than a last word before teardown.
///
/// **The ask is named and not reproduced.** `LifecycleAsk::Enter` says which
/// directive was refused, and the declaration it carried is not copied in:
/// the load event already holds the run's posture, and reproducing a
/// declaration here would be one fact in two places, per
/// `weaver-types-Spec` section 4's rule for the record.
///
/// A serving refusal that could not be recorded latches the record (#116),
/// preventing its announcement. Diagnostic setup has no replay bracket and
/// owes no refusal event. Its answer to admin retains the usual record check.
fn author_lifecycle_refusal(run: &mut Run, refusal: &LifecycleRefusal) {
    // Diagnostic setup has no replay bracket yet. Its Enter refusal reaches
    // admin, but cannot precede replay.opened on the diagnostic record (Spec 3).
    // Serving has already authored load and owes this refusal inside that run.
    if run.diagnostic.is_none() {
        author_refusal_on(run, weaver_types::LifecycleAsk::Enter, refusal, None);
    }
}

/// A lifecycle refusal on the record, naming the ask it answered, and the
/// line of the world's where it answered one.
fn author_refusal_on(
    run: &mut Run,
    asked: weaver_types::LifecycleAsk,
    refusal: &LifecycleRefusal,
    exchange: Option<ExchangeId>,
) {
    let record = weaver_types::RefusalRecord::Lifecycle {
        asked,
        refusal: refusal.clone(),
        exchange,
    };
    // Latched on a failure, a render's included (#116): an answer to admin
    // reads the latch first, and the leave's seal refuses on it.
    let _ = run.author.author_refusal(&mut run.recorder, None, &record);
}

/// **How many lines that opened no turn a run records** (`weaver-coordinator-Spec`
/// section 6.2): a refused line costs its sender nothing and the record one
/// event, so one client could otherwise fill the record and the memory that
/// holds it.
pub(crate) const WORLD_REFUSALS_KEPT: u64 = 1024;

/// **A line of the world's that opened no turn, on the record**, per
/// `weaver-coordinator-Spec` section 6.2: the exchange it crossed under and
/// the case. Written before the dialer is answered, and latched on a failure
/// (#116), which the answer reads. Past [`WORLD_REFUSALS_KEPT`] one event says
/// that there are more, and the rest are answered alone.
fn author_world_refusal(run: &mut Run, exchange: &ExchangeId, case: weaver_types::WorldRefusal) {
    let said = &mut run.world_refusals;
    say_world_refusal(&run.author, &mut run.recorder, said, exchange, case);
}

/// [`author_world_refusal`], over the parts of a run that is lent out.
fn say_world_refusal(
    author: &Author,
    recorder: &mut crate::record::Record,
    said: &mut u64,
    exchange: &ExchangeId,
    case: weaver_types::WorldRefusal,
) {
    if *said > WORLD_REFUSALS_KEPT {
        return;
    }
    let case = if *said == WORLD_REFUSALS_KEPT {
        weaver_types::WorldRefusal::More
    } else {
        case
    };
    *said += 1;
    let record = weaver_types::RefusalRecord::World {
        case,
        exchange: exchange.clone(),
    };
    let _ = author.author_refusal(recorder, None, &record);
}

/// **How many replies a run keeps for their reports**
/// (`weaver-coordinator-Spec` section 6.2, REPLY-ENDED). A report of an older
/// one is of a reply unknown.
pub(crate) const REPLIES_KEPT: usize = 1024;

/// One reply that was handed to the gate, kept in memory for the run alone.
struct Reply {
    /// The exchange its request crossed under, opened by the gate.
    ordinal: u64,
    turn: String,
    /// The account that dialed, by which a report is judged.
    dialer: Option<u32>,
    delivered: bool,
}

/// **A turn's second close, for an answer that was too long**, or `None` where
/// the gate is gone. The latch is read once more, since the reply's end was
/// written after the first reading (#116): a turn whose record misses an event
/// is not announced.
fn announced_again(
    run: &Run,
    close: &OrganEnvelope,
) -> Result<Option<Result<(), ChannelFault>>, ChannelFault> {
    if run.recorder.failed() {
        return Err(ChannelFault::Closed);
    }
    Ok(run.gate.as_ref().map(|gate| gate.channel.send(close)))
}

/// Keeps a turn's reply that was handed to the gate, for its report, and says
/// whether it was. The oldest goes past [`REPLIES_KEPT`].
fn kept_as_sent(run: &mut Run, sent: bool, ordinal: u64, turn: &str, dialer: Option<u32>) -> bool {
    if sent {
        if run.replies.len() >= REPLIES_KEPT {
            run.replies.pop_front();
        }
        run.replies.push_back(Reply {
            ordinal,
            turn: turn.to_owned(),
            dialer,
            delivered: false,
        });
    }
    sent
}

/// **A report that the world holds a reply**, judged and recorded, and the
/// close it is answered with (`weaver-coordinator-Spec` section 6.2,
/// REPLY-ENDED). It opens no turn. `reply.ended` is written before `noted` is
/// answered, and latched on a failure (#116), which the answer reads. **Every
/// refusal but another run's gives one reason**, so the answer tells an
/// account nothing of another's replies.
fn close_report(
    run: &mut Run,
    exchange: &ExchangeId,
    dialer: Option<u32>,
    report: &weaver_types::DeliveryReport,
) -> String {
    if report.run != run.run {
        author_world_refusal(run, exchange, weaver_types::WorldRefusal::ReportOtherRun);
        return render_close("refused", "reason", REPORT_OTHER_RUN, None);
    }
    let known = run.replies.iter().position(|reply| {
        report.exchange.opener == Opener::Gate
            && reply.ordinal == report.exchange.ordinal
            && reply.dialer == dialer
            && !reply.delivered
    });
    let (Some(at), Some(reply)) = (known, crate::authorship::crossing(&report.exchange)) else {
        author_world_refusal(run, exchange, weaver_types::WorldRefusal::ReportUnknown);
        return render_close("refused", "reason", REPORT_UNKNOWN, None);
    };
    let turn = run.replies[at].turn.clone();
    if run
        .author
        .author(
            &mut run.recorder,
            Kind::ReplyEnded,
            Subsystem::Coordinator,
            None,
            Some(Payload::ReplyEnded(weaver_trace::ReplyEnded {
                exchange: reply,
                turn: weaver_trace::TurnRef(turn),
                end: weaver_trace::ReplyEnd::Delivered,
                report: crate::authorship::crossing(exchange),
            })),
        )
        .is_ok()
    {
        run.replies[at].delivered = true;
    }
    serde_json::json!({"kind": "noted"}).to_string()
}

/// **A close with the exchange of the line it answers**
/// (`weaver-gate-world-contract` section 3), and the turn it names, if it
/// answers one.
fn close_of(close: &str, exchange: &ExchangeId) -> (String, Option<String>) {
    let mut members: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(close).expect("a close is one JSON object");
    let turn = members
        .get("turn")
        .and_then(|turn| turn.as_str())
        .map(str::to_owned);
    members.insert("exchange".to_string(), serde_json::json!(exchange));
    (serde_json::Value::Object(members).to_string(), turn)
}

/// **Service ends with a closed turn unanswered**, so its reply has its end
/// here (`weaver-coordinator-Spec` section 6.2, REPLY-ENDED). A line that
/// opened no turn has no reply, and a turn that is not closed has none yet. A
/// record that has failed takes nothing more, and service ends either way.
fn reply_never_sent(run: &mut Run, exchange: &ExchangeId, turns_before: u64) {
    if run.turn_ordinal == turns_before || run.turn_in_flight.is_some() {
        return;
    }
    let Some(exchange) = crate::authorship::crossing(exchange) else {
        return;
    };
    let _ = run.author.author(
        &mut run.recorder,
        Kind::ReplyEnded,
        Subsystem::Coordinator,
        None,
        Some(Payload::ReplyEnded(weaver_trace::ReplyEnded {
            exchange,
            turn: weaver_trace::TurnRef(format!("t-{}", run.turn_ordinal)),
            end: weaver_trace::ReplyEnd::Failed,
            report: None,
        })),
    );
}

/// **A reset's reason as the record writes it: the wire's own spelling**
/// (#99 area 3, C5), `no-clean-unload` or `forced-unload`, taken from the
/// enum's serde so the record and the enter cannot drift apart. A unit
/// variant always renders as a string; the debug name stands only where it
/// would not.
fn reset_reason(reason: weaver_types::ResetReason) -> String {
    match serde_json::to_value(reason) {
        Ok(serde_json::Value::String(spelled)) => spelled,
        _ => format!("{reason:?}"),
    }
}

/// A decode refusal rendered as the stopped close's reason, content for the
/// client rather than the wire case itself.
///
/// **Derived from the recorded refusal rather than matched in parallel**,
/// per `weaver-types-Spec` section 4's conversion rule: a conversion may
/// narrow a refusal for a reader and may not be the only record of it. The
/// same value that reaches the record reaches this function, so the client's
/// sentence cannot say something the record does not. It stays lossy, a
/// client being owed a sentence rather than four integers, and what it stops
/// being is independent.
/// The stopped close's reason where a decode named an adapter the load does
/// not declare, per `weaver-coordinator-loop-contract` section 2.2: until the
/// SPU holds a declared set, every name.
pub(crate) const ADAPTER_REFUSED: &str = "the loop named an adapter this agent does not declare";

/// The stopped close of a turn whose loop broke with nobody stopping it
/// (`weaver-gate-world-contract` section 3).
const LOOP_FAILED: &str = "the agent's loop failed";

/// The stopped close of a turn whose answer no message to the gate carries
/// (`weaver-gate-world-contract` section 3).
const ANSWER_TOO_LONG: &str = "the answer is too long to send in one message";

/// The refusal of a message that found no loop and whose fresh copy did not
/// start (`weaver-gate-world-contract` section 3).
const LOOP_NOT_STARTED: &str = "the agent's loop did not start";

/// The stopped close of a pass the agent's loop refused, on the planning
/// seat's decision 5 of 2026-12-03.
pub(crate) const LOOP_REFUSED: &str = "the agent's loop refused the turn";

/// The stopped close of a pass whose loop asked past its decode cap and gave
/// it no reply (`weaver-gate-world-contract` section 3).
pub(crate) fn loop_capped(cap: u8) -> String {
    format!(
        "the agent's loop reached its limit of {cap} {} in one turn",
        if cap == 1 { "decode" } else { "decodes" }
    )
}

/// The stopped close of a pass the unload halted, which sends no reply
/// (`weaver-coordinator-loop-contract` section 3.3, invariant 6).
pub(crate) const UNLOADED: &str = "the agent is unloading";

fn refusal_reason(refusal: &weaver_types::TokenRefusal) -> &'static str {
    match refusal {
        weaver_types::TokenRefusal::NotOpen => "the session is not open",
        weaver_types::TokenRefusal::OutOfOrder => "the ask was out of order for the seam",
        // **The line a person meets on every turn once the context is full**
        // (the operator's ruling of 2026-12-02, Loop Page v0.3 amendment 2,
        // ruling 6): said plainly, the record keeping the four integers.
        weaver_types::TokenRefusal::Overflow { .. } => {
            "the context is full: this agent keeps no more of the conversation"
        }
        weaver_types::TokenRefusal::MalformedDelta => "the delta was malformed for the family",
        // The span's own numbers are the loop's to read off the refusal, so
        // this rendering says the kind and leaves the arithmetic where a
        // reader can act on it rather than flattening it into prose.
        weaver_types::TokenRefusal::UnremovableSpan { .. } => "the elision named no removable span",
        weaver_types::TokenRefusal::RefeedPermissionAbsent => {
            "the re-feed permission was not granted"
        }
        weaver_types::TokenRefusal::ColumnPermissionAbsent => {
            "the column permission was not granted"
        }
        weaver_types::TokenRefusal::ColumnReadoutUnelected => {
            "the column ask stood without the readout election"
        }
        weaver_types::TokenRefusal::ColumnUndeclared => "the family's declaration holds no column",
        weaver_types::TokenRefusal::SamplingOutOfRange { .. } => {
            "the generation carried a sampling value outside its range"
        }
        weaver_types::TokenRefusal::FieldBelowCutoff { .. } => {
            "the elected field cannot report past the generation's top-k"
        }
        weaver_types::TokenRefusal::ScaleWithoutAdapter => {
            "the generation named a scale where the load declares no adapter"
        }
        weaver_types::TokenRefusal::ScaleCacheBound { .. } => {
            "the scale needs a third context, and a session holds two"
        }
        weaver_types::TokenRefusal::ScaleCacheFailed { .. } => {
            "the engine could not make or re-fill the context at that scale"
        }
        weaver_types::TokenRefusal::NoScaleContext { .. } => "no context stands at that scale",
    }
}

/// Where the organ binaries live: a deployment fact supplied by the
/// composition root as a construction parameter, the way `weaver-trace-Spec`
/// section 6 takes its queue depth. This is the one exception to the
/// no-path-taken rule of section 2.3, and it is not an operator election and
/// not a discovery.
#[derive(Debug, Clone)]
pub struct OrganBinaries {
    pub spu: PathBuf,
    pub gate: PathBuf,
    /// The classify process's binary, `weaver-spu-classify`, per
    /// `weaver-spu-Spec` section 11: optional because the arm is, and a
    /// declaration carrying the binding with no binary provisioned refuses
    /// the load rather than standing half an arm.
    pub classify: Option<PathBuf>,
    /// **The loop's launcher and its grant file**, per `weaver-coordinator-Spec`
    /// section 2.5: handed where admin will carry a loop on the enter, and an
    /// enter that carries one to a worker handed none refuses before the load.
    pub loop_launch: Option<crate::loop_arm::LoopLaunch>,
}

/// The construction parameters this worker hands its organs, per
/// `weaver-coordinator-Spec` section 2.2.
///
/// **A host's facts and not an agent's.** What belongs here is a number two
/// agents sharing this host cannot sensibly disagree about. A number that is a
/// property of the agent reaches its organ in the declaration instead, which is
/// why the context capacity and the per-turn ceiling are not here.
///
/// Carried as the string a deployment wrote rather than parsed on the way
/// through: this crate hands it on and the organ's composition root is what
/// judges it, so a bad value is refused by the crate that knows what the
/// parameter means rather than twice.
#[derive(Debug, Clone, Default)]
pub struct OrganParameters {
    /// The admission headroom, in bytes, if this deployment supplies one. An
    /// organ given none keeps its own compiled default.
    pub headroom_bytes: Option<String>,
}

impl OrganParameters {
    /// The SPU's vector. Named flags rather than positions, because a
    /// deployment supplying one parameter and not another must not have to
    /// know the order, and an organ meeting an unknown flag says which.
    pub fn spu_arguments(&self) -> Vec<String> {
        let mut arguments = Vec::new();
        if let Some(headroom) = &self.headroom_bytes {
            arguments.push("--headroom-bytes".to_string());
            arguments.push(headroom.clone());
        }
        arguments
    }

    /// The classifier's vector: its model and its device, then the longest
    /// text the declaration lets it take, then the parameters the SPU gets,
    /// so both are judged by one headroom.
    pub fn classify_arguments(
        &self,
        instruction: &weaver_types::ClassifyInstruction,
        device: &weaver_types::DeviceOrdinal,
    ) -> Vec<String> {
        let mut arguments = vec![
            instruction.model_binding.artifact.0.clone(),
            device.0.to_string(),
        ];
        if let Some(limit) = instruction.max_tokens {
            arguments.push("--max-tokens".to_string());
            arguments.push(limit.to_string());
        }
        arguments.extend(self.spu_arguments());
        arguments
    }
}

#[cfg(test)]
mod parameter_tests;

/// The coordination channel's state: three positions, the last terminal, and
/// the middle one carrying the run. A directive out of order for the state
/// reaches a match arm rather than a flag check, which is what the type buys.
enum ChannelState {
    BeforeEnter,
    Entered(Box<Run>),
    Left,
}

/// The fan-out's progress held as data, which is what makes the unwind total.
/// Each `Option` is an arm of the enter fan-out that has or has not stood up,
/// so a leave arriving after a refused enter unwinds exactly what stands, and
/// the compiler's match on the options is what makes a forgotten arm
/// unrepresentable rather than unlikely.
struct Run {
    recorder: crate::record::Record,
    author: Author,
    session: SessionId,
    /// **Whether the open seated a prefix**, per `weaver-coordinator-Spec`
    /// section 6's seated read (ADP-4 of
    /// `weaver-spu-adapter-binding-Spec-amendment` section 4): set once at
    /// admission from whether the state member's `identity` answer carried
    /// any identity message, and lent to every seat. Not the assembled
    /// prompt's identity, which nothing fills, and not the open's token
    /// count, which a BOS-prefixing family makes non-zero with nothing
    /// seated.
    seated: bool,
    /// **The prefix the next load would seat from this run's save point**, by
    /// the digest of each message (`crate::state::seated_digests`), for the
    /// save point's `prompt` (`weaver-admin-coordinator-contract` section 3): the
    /// prefix the open seated, or a `Seeding` run's the prompt it entered, or
    /// a tables-form run's the prompt its `identity` ask read of the restored
    /// state, the identity answer carrying the newest run's turnless
    /// `message.system` events alone.
    held_prompt: Vec<String>,
    /// **That prefix's messages**, which a new context of the run is opened
    /// with after a fork (section 6.3), so nothing is asked of the member then.
    prompt: Vec<weaver_traits::Message>,
    /// **What the run's `load` elected**, which a side run beside it elects
    /// too (section 6.3).
    elections: Box<weaver_trace::Elections>,
    /// **A fork beside this run** (section 6.3): while one stands, the fields
    /// here are the side run's and the real run's wait in it.
    fork: Option<Box<fork::Fork>>,
    /// What a leave says of a fork that it, or a death before it, cut.
    fork_cut: Option<weaver_types::replay_stream::ForkCut>,
    /// **The list of the agent's files that go with the run's state**
    /// (`weaver-shell-con-Spec` section 12.2): the one the load's
    /// `restored` answer named, none where the member stood empty. Every
    /// save point of the run names it, in a run without a gate too.
    files: Option<String>,
    /// **The entries a state-form seed wrote and read back**, their digest
    /// and count as the enter named them, set only once the last read
    /// answered (`weaver-coordinator-Spec` section 6.1), for the report's
    /// `entries` (`weaver-admin-coordinator-contract` section 3). `None` on every
    /// other run.
    seeded_entries: Option<weaver_types::SeedEntries>,
    /// **The save point the run was loaded from**, by its sha256, for the
    /// report's `idle_since` (`weaver-admin-coordinator-contract` section 3).
    /// `None` where it loaded none, where a crash's changes landed over it,
    /// and in a run that is no serving one of the agent's own.
    loaded: Option<String>,
    /// **The run's turn-context election**, from the enter alone (#423,
    /// `weaver-coordinator-Spec` section 6's turn-context read): resolved by
    /// admin, lent to every seat and named on the load event.
    turn_context: weaver_types::TurnContext,
    /// The operator's uid, from the enter: a turn whose frame names it as its
    /// dialer has the operator's line.
    operator: u32,
    /// The run's own reference, retained so a close can name the run a turn
    /// belongs to, per `weaver-gate-world-contract` section 3. The author
    /// holds its own converted copy for the record, and this is the floor's,
    /// carried rather than rebuilt.
    run: weaver_types::RunId,
    spu: Option<SpuChannels>,
    /// The further models' SPUs, in the order of their names
    /// ([`consults`]).
    consults: Vec<consults::ConsultArm>,
    gate: Option<GateChannel>,
    /// The handle on the agent's `tools/` cgroup, opened once at the enter
    /// before the gate's fork and handed it at descriptor 4
    /// (`weaver-coordinator-Spec` section 2.2; `weaver-admin-Spec` section 6.1,
    /// #111). Held by the run, not the gate's arm, so it outlives the gate
    /// for the kill at its death and at the unwind.
    tools: Option<crate::tools_cgroup::ToolsCgroup>,
    /// **The worker's handle on shell-con's cgroup `shell-con/`**, where the
    /// enter carries shell-con's grant: opened and judged beside `tools/`
    /// and handed the gate at descriptor 5 (`weaver-coordinator-Spec` section
    /// 2.2; `weaver-admin-Spec` section 6.1). Held by the run for the kill
    /// at the gate's death; the unwind's sweep of a gate that lowered never
    /// reaches it.
    shell_con: Option<crate::tools_cgroup::ShellConCgroup>,
    /// **The leave's one anchor** (`weaver-admin-Spec` 6.1; section 3, the
    /// leave's bounds): the instant a held leave's turn interrupted its call
    /// out, from which the lower's window and the shared deadline are both
    /// measured, so a forced leave never spends the lower's bound twice.
    /// Taken once by the leave it anchors; absent, the lower's start anchors.
    leave_anchor: Option<std::time::Instant>,
    /// The anchor the leave hands its lower, taken by the lower.
    lower_anchor: Option<std::time::Instant>,
    /// The engine's kill of `tools/` when the gate died with a call open,
    /// taken by the close that names the gate's death.
    gate_contained: Option<crate::tools_cgroup::Contained>,
    /// The state seam's ask end, per `weaver-coordinator-Spec` section 6: a
    /// clone of the standing state channel, granted to the seat as the
    /// state port. `None` where the leg is not standing, which the port
    /// serves as the same absence a missing answer does.
    state: Option<crate::state::StateSeam>,
    /// What the operator's rules landed, as far as the record names it
    /// (`weaver-coordinator-Spec` section 4).
    filtered: crate::filtered::Filtered,
    /// The run's one `state_lost` fault is authored (`weaver-coordinator-Spec`
    /// section 4).
    state_lost_said: bool,
    /// The store's grant surface as the member stated it at the enter, per
    /// `weaver-trace-PRD` section 3.1 as of 2026-09-04, held for the leave
    /// to compare against. `None` where no member stood under a serving
    /// record, or where the enter's ask missed.
    grants_at_enter: Option<Vec<String>>,
    /// What this run was built from, held for the observation exchange of
    /// `weaver-admin-coordinator-contract` section 3 as of 2026-09-04: the same
    /// facts the load event was authored from, answered from the run and
    /// never read from the record.
    load: weaver_types::LoadFacts,
    /// The classify arm, per `weaver-coordinator-Spec` section 6: `None` where
    /// the declaration carried no binding, which the port serves as the
    /// missing leg's absence.
    classify: Option<ClassifyArm>,
    /// The session's contexts, each with its fullness pair as its last
    /// answer carried it, granted to the seat as the fullness read, per the
    /// context ports of the Spec's section 6 (SCL-3).
    contexts: crate::contexts::Contexts,
    /// Whether the recorder's pressure has been reported since it last
    /// crossed the high-water mark, per `weaver-coordinator-Spec` section 4.
    ///
    /// **Held by the run because the condition is the run's.** A seat is
    /// granted per turn and a full queue outlives any one turn, so a flag
    /// scoped to the seat would report again on every turn while the depth
    /// stayed high, which is the repetition the once-per-crossing rule
    /// refuses.
    pressure_reported: bool,
    turn_in_flight: Option<TurnKey>,
    /// The exchange of the line being served, from its frame to its answer,
    /// so a turn that ends outside the engine's close names it too.
    line_exchange: Option<ExchangeId>,
    /// How many lines that opened no turn this run has recorded
    /// ([`WORLD_REFUSALS_KEPT`]).
    world_refusals: u64,
    /// The replies handed to the gate, the last [`REPLIES_KEPT`], oldest first.
    replies: std::collections::VecDeque<Reply>,
    /// The diagnostic run's own facts, present exactly where the binding
    /// is: what the load declared for the replay's opening event, the
    /// artifact the identity step checks the record against, and whether
    /// the seat has been granted, it being granted once at the run's
    /// opening per `weaver-coordinator-Spec` section 6.2's second criterion.
    diagnostic: Option<DiagnosticSeat>,
    /// Each initiator numbers exchanges on its own channel, so the SPU's and
    /// the gate's counters are separate and neither is hardcoded.
    spu_ordinal: u64,
    gate_ordinal: u64,
    /// Envelopes that arrived on the gate channel while a tool execution was
    /// awaited: a client's frame crossing mid-execution is held here by the
    /// turn and served after it, per the one-turn discipline.
    held_frames: std::collections::VecDeque<weaver_types::OrganEnvelope>,
    /// **The service's two flow lines' reader**, every entered run's
    /// (`weaver-coordinator-Spec` section 4); none only in a test's run built
    /// without an enter.
    flow: Option<crate::flow::Flow>,
    /// **The service holds the agent**: set by `hold`, cleared by `go`, and
    /// read at a turn's start. A run starts unheld.
    service_held: bool,
    /// The turn counter loop 0 mints turn keys from, per the gate contract's
    /// rule that the turn does not exist until the harness opens it.
    turn_ordinal: u64,
    /// The gate was lowered by a leave that then stopped at its save point
    /// (S9): the run stands entered at rest with no gate, which a gate that
    /// died leaves too, so the lowering is held as its own fact.
    gate_lowered: bool,
    /// The enter granted shell-con, so the agent's files are saved and laid.
    files_granted: bool,
    /// A call of one of shell-con's tools was sent since the files were laid
    /// or last saved.
    files_dirty: bool,
    /// The gate said it lost shell-con: the files in hand are gone, no save
    /// point is taken and service ends.
    shell_con_lost: bool,
    /// A lowered gate kept standing until the agent's files are saved, so a
    /// leave stopped at its save point can try again.
    lowered_gate: Option<GateChannel>,
    /// **A refusal the lower answered before the leave stopped in S9** (#140,
    /// S15): the unwind's first refusal, carried to the retry or the force
    /// that completes the unwind and named at its seal, since the stop
    /// authors nothing more (`weaver-coordinator-Spec` section 6).
    lower_refusal: Option<LifecycleRefusal>,
    /// The declared drain and wind-down bounds, in seconds, from the enter
    /// (`weaver-coordinator-Spec` section 6, the bounds); absent is unbounded.
    drain_bound: Option<u64>,
    wind_down_bound: Option<u64>,
    /// A leave heard mid-turn and held for this loop to carry out after the
    /// turn (3.0, S3 x unload), lent to the frame's seat.
    leave: Option<crate::engine::PendingLeave>,
    /// What every generation of this run carries, set where the serving
    /// session opened, per `weaver-coordinator-Spec` section 6.1. `None` under a
    /// diagnostic binding, whose re-feeds carry their recorded values.
    carried: Option<crate::engine::Carried>,
    /// **The loop arm**, per `weaver-coordinator-Spec` section 2.5: the runner,
    /// its relay and its last word, where the enter carried a loop admin found
    /// standing, and `None` under a diagnostic binding, which starts no
    /// runner, a serving enter naming none being refused. Taken by the stop
    /// after the gate is lowered, so a leave tried again finds none.
    loop_arm: Option<crate::loop_arm::LoopArm>,
    /// **The loop the enter named**, kept so a loop that broke is replaced by a
    /// fresh copy of the same text (`weaver-coordinator-loop-contract` section
    /// 3.1): the same path and the same digest expected.
    loop_wires: Option<weaver_types::WiresElection>,
    /// The decode cap of that loop, as the enter's `loops` names it, which a
    /// fresh copy is held to as the first was.
    loop_decodes: u8,
    /// **A run whose enter was refused after the load serves no dialer.** It
    /// is retained for admin's rollback alone, its gate standing where the
    /// refusal came after the raise (a loop that did not start, section
    /// 2.5), and a frame that reaches it before the rollback's leave is
    /// refused, never turned by the compiled loop in the elected one's place.
    enter_refused: bool,
    /// **A `Seeding` run**, per `weaver-coordinator-Spec` section 6.1: it stands
    /// no gate, no SPU and no loop by its binding, so their absence is no
    /// death and its graceful leave stays graceful; it runs no wind-down, as a
    /// diagnostic run does not.
    seeding: bool,
    /// The feeding of a run that plays on, and what became of it.
    play_on: Option<feed::PlayOn>,
}

impl Run {
    /// **Whether a leave finds this run without an organ it had**
    /// (`weaver-admin-Spec` 3.0, ruling (A)): its SPU, or a serving run's gate
    /// that no leave lowered. A `Seeding` run stands neither by its binding,
    /// and one that plays on has no gate until its feeding is certified.
    fn lost_an_organ(&self) -> bool {
        let gate_owed = self.diagnostic.is_none()
            && !self.gate_lowered
            && self.play_on.as_ref().is_none_or(feed::PlayOn::serves);
        !self.seeding && (self.spu.is_none() || (gate_owed && self.gate.is_none()))
    }

    /// **The run's position among 3.0's states, derived and never stored**
    /// (`weaver-admin-Spec` 3.0), so the lifecycle table's input cannot drift
    /// from the run: from the turn, the pending leave's progress, whether a
    /// model is resident, the binding, and whether a stopped leave lowered
    /// the gate.
    fn position(
        &self,
        leave: Option<&crate::lifecycle_table::LeaveProgress>,
    ) -> crate::lifecycle_table::Position {
        use crate::lifecycle_table::{Binding, Leave, LeaveStep, Position, Spu};
        // A `Seeding` run is the table's diagnostic column for the gate and
        // the wind-down (`weaver-admin-Spec` 3.0, the `Seeding` paragraph):
        // no gate and no S5.
        let binding = if self.diagnostic.is_some() || self.seeding {
            Binding::Diagnostic
        } else {
            Binding::Serving
        };
        match leave {
            None if self.turn_in_flight.is_some() => Position::S3,
            None if self.gate_lowered => Position::S9,
            None => Position::S2(if self.spu.is_some() {
                Spu::Resident
            } else {
                Spu::Dead
            }),
            // A sole force (or a rollback) stands in S10 until its release.
            Some(progress) => match (progress.directed, progress.step) {
                (_, LeaveStep::Releasing) => Position::S7,
                (Leave::Forced, LeaveStep::Draining | LeaveStep::Lowering | LeaveStep::Saving) => {
                    Position::S10
                }
                (Leave::Forced, LeaveStep::WindingDown)
                | (Leave::Graceful, LeaveStep::WindingDown) => Position::S5,
                (Leave::Graceful, LeaveStep::Draining) => Position::S4(progress.leave, binding),
                (Leave::Graceful, LeaveStep::Lowering | LeaveStep::Saving) => {
                    Position::S6(progress.leave)
                }
            },
        }
    }
}

/// The Gateless seat's standing, per `weaver-coordinator-Spec` section 6.2: the
/// run itself is the work. Partial Enter custody does not grant replay: the
/// aggregate must succeed, and the resulting seat can run only once.
struct DiagnosticSeat {
    /// The stream the enter carried, taken whole by the one replay.
    held: Option<HeldReplay>,
    reader_elected: bool,
    artifact: String,
    admitted: bool,
    replayed: bool,
}

/// A replay's stream as the enter named and carried it.
struct HeldReplay {
    named: weaver_types::replay_stream::EnterReplay,
    events: Vec<crate::state::Recalled>,
    /// The state at the cut, where the run plays on.
    state: Option<crate::state::HandedLines>,
}

/// The SPU's arm is a pair of channels rather than one, and they are one field
/// because they stand up and fall together: the two are created in one act and
/// cross one fork, so an option over the pair keeps the arm's all-or-nothing
/// shape where two options would admit a half-stood arm the unwind would have
/// to reason about.
#[derive(Debug)]
struct SpuChannels {
    lifecycle: OrganChannel,
    decode: DecodeChannel,
    /// Retained so the leave can reap the organ rather than leaving a zombie
    /// entry for the life of the worker.
    pid: nix::unistd::Pid,
    /// The organ's last typed stderr line, held so a death's account can
    /// carry the reason, per `weaver-coordinator-Spec` section 2.2.
    last_word: crate::spawn::LastWord,
}

/// **Forks one SPU, the decoder's or a further model's.** The residency and
/// decode pairs are created in one act before the fork: a socket with no
/// address cannot be reached later by resolving one, so the only moment it can
/// reach a child is before that child exists.
///
/// # Safety
///
/// The calling thread's lifetime is the worker's: the child dies with the
/// thread that forked it.
unsafe fn fork_spu(
    binary: &std::path::Path,
    arguments: &[String],
    devices: &[weaver_types::DeviceOrdinal],
) -> Result<SpuChannels, LifecycleRefusal> {
    let (lifecycle, lifecycle_child) =
        OrganChannel::pair().map_err(|_| LifecycleRefusal::DescriptorsUnusable)?;
    let (decode, decode_child) =
        DecodeChannel::pair().map_err(|_| LifecycleRefusal::DescriptorsUnusable)?;
    let (last_word, stderr) =
        crate::spawn::LastWord::stand().map_err(|_| LifecycleRefusal::DescriptorsUnusable)?;
    // SAFETY: the caller's thread outlives the child, and the child performs
    // only the async-signal-safe calls of `place_child_ends` before its exec.
    let pid = unsafe {
        crate::spawn::fork_organ(
            weaver_types::domain::Domain::Spu,
            binary,
            &[lifecycle_child.as_fd(), decode_child.as_fd()],
            arguments,
            &crate::spawn::device_environment(devices),
            Some(std::os::fd::AsRawFd::as_raw_fd(&stderr)),
        )
    }
    .map_err(|_| LifecycleRefusal::BindFailed)?;
    drop(lifecycle_child);
    drop(decode_child);
    // The parent's write-end copy closes here, or the reader never sees EOF
    // and the last word never settles.
    drop(stderr);
    Ok(SpuChannels {
        lifecycle,
        decode,
        pid,
        last_word,
    })
}

/// The classify readiness bound: generous against an admission that loads a
/// sub-gigabyte artifact in seconds, because the expiry refuses the whole
/// load and a slow disk should not read as a dead child.
const CLASSIFY_READY_BOUND_MS: u64 = 60_000;

/// The classify arm, per `weaver-coordinator-Spec` section 6: the label seam's
/// near end and the process behind it, standing only where the declaration
/// carried the binding, falling whole under the unwind like every arm.
struct ClassifyArm {
    channel: crate::channel::ClassifyChannel,
    pid: nix::unistd::Pid,
    /// Per `weaver-coordinator-Spec` section 2.2, as the SPU's.
    last_word: crate::spawn::LastWord,
}

/// How an enter refused, and whether the bracket stands. **A refusal before
/// the load event leaves the stream clean and the state at before-enter; a
/// refusal after it leaves the authored bracket standing and the run in place
/// for the leave that unwinds it**, which is the scoped account the Spec's
/// section 3 states.
enum EnterFailure {
    BeforeLoad(LifecycleRefusal),
    AfterLoad(Box<Run>, LifecycleRefusal),
}

/// The gate's arm: its channel and the pid the leave reaps.
struct GateChannel {
    channel: OrganChannel,
    pid: nix::unistd::Pid,
    /// The tools the enter granted and the raise forwarded (#29,
    /// `weaver-coordinator-Spec` sections 5 and 6): each one's schema is
    /// assembled and its calls cross to the gate on its clock. Where it holds
    /// none, no schema is assembled and every call closes `Refused` in this
    /// crate.
    granted: crate::tools::GrantedTools,
    /// Per `weaver-coordinator-Spec` section 2.2, as the SPU's.
    last_word: crate::spawn::LastWord,
}

/// **The gate's raise for a binding, and the tools it grants** (#29,
/// `weaver-coordinator-Spec` sections 1 and 5): a serving binding raises with
/// its instruction, this crate's socket, and the shell's and shell-con's
/// grants carried unaltered from the enter, and what the run keeps is the
/// tools the two elect, each with its clock and its bounds: the shell by its
/// grant's presence, with its `answer_bytes`, and shell-con's by its grant's
/// `tools`, `clock_max_seconds` and
/// `answer_bytes`, the members this crate reads. The binding's
/// `turn_tool_seconds` is kept beside them and does not ride the raise. A
/// diagnostic binding raises no gate, and neither does a `Seeding` one. The
/// one place the enter builds either, so a test of it is a test of the carry.
fn gate_raise(
    binding: &weaver_types::EnterBinding,
    socket: PathBuf,
    files: Option<&str>,
) -> Option<(LifecycleDirective, crate::tools::GrantedTools)> {
    match binding {
        weaver_types::EnterBinding::Serving {
            gate_instruction,
            shell,
            shell_con,
            // Kept for the turn, and on no raise.
            turn_tool_seconds: _,
        } => Some((
            LifecycleDirective::Raise {
                instruction: gate_instruction.clone(),
                // The socket is this crate's rather than the declaration's,
                // per `weaver-gate-PRD` section 2: the path in the gate's
                // door that the composition root handed the listener
                // (`weaver-coordinator-Spec` section 3).
                socket,
                // The shell's grant, carried uninterpreted from the enter
                // (#29, `weaver-coordinator-Spec` section 5): this crate reads
                // neither path but its `answer_bytes`, and a worker that widened it would reach
                // nothing its uid did not already (`weaver-gate-Spec` 8.1).
                shell: shell.clone(),
                // shell-con's grant, carried unaltered the same way
                // (`weaver-types-Spec` section 2): this crate reads its
                // `tools`, its clock maximum and its code, file and answer
                // bounds below, and nothing else.
                shell_con: shell_con.clone(),
                // The list to lay, which only a granted shell-con can.
                files: shell_con.as_ref().and_then(|_| files.map(str::to_string)),
            },
            crate::tools::GrantedTools::of_binding(binding),
        )),
        weaver_types::EnterBinding::Diagnostic | weaver_types::EnterBinding::Seeding { .. } => None,
    }
}

/// **A `Seeding` run's prompt bound**, on the form the enter carries it in
/// (`weaver-types-Spec` section 4.2, #743): at most 32768 bytes escaped.
const SEEDING_PROMPT_BOUND: usize = weaver_types::PROMPT_ESCAPED_BOUND;

/// **A state-form seed's memfd, judged before `load`** (`weaver-coordinator-Spec`
/// section 6.1, E0 of its state table): its four seals stand, it holds at
/// most the state form's frame bound, its bytes digest to the enter's
/// `sha256`, and they read back as the canonical form, every entry within the
/// write's grammar and bounds, with the enter's count. Answers the entries in
/// the canonical form's order, or why the memfd is refused.
fn judge_entries_memfd(
    memfd: &OwnedFd,
    named: &weaver_types::SeedEntries,
) -> Result<Vec<weaver_types::write_grammar::SeedEntry>, String> {
    use sha2::{Digest, Sha256};
    let bytes = read_sealed_memfd(
        memfd,
        weaver_types::write_grammar::SEED_FRAME_BOUND,
        "entries'",
    )?;
    if format!("{:x}", Sha256::digest(&bytes)) != named.sha256 {
        return Err("the entries' bytes do not digest to the enter's sha256".into());
    }
    let entries = weaver_types::write_grammar::read_canonical_form(&bytes)
        .ok_or("the entries' bytes are not their canonical form")?;
    if entries.len() as u64 != named.count {
        return Err(format!(
            "the entries' memfd holds {} entries, the enter names {}",
            entries.len(),
            named.count
        ));
    }
    Ok(entries)
}

/// Whom a replay's memfd was handed to.
#[derive(Clone, Copy, PartialEq)]
enum HandedTo {
    Enter,
    Fork,
}

/// **A replay's memfd, judged before anything is authored**
/// (`weaver-coordinator-Spec` section 6.1): its four seals stand, it holds the
/// bytes the enter names and digests to its `sha256`, and the stream in it
/// judges as admin judged it, under the enter's session, with the enter's
/// count of turns. **Where the run plays on, the state's stream follows it**
/// and is judged as admin judged it too, against what the enter says of it,
/// and the first stream stands under a session of its own, the enter's being
/// the source's.
///
/// **A fork's are judged by the same rules but for one**: the state's stream
/// is absent where the member makes the tables from its own file.
fn judge_replay_memfd(
    memfd: &OwnedFd,
    named: &weaver_types::replay_stream::EnterReplay,
    session: &str,
    to: HandedTo,
) -> Result<HeldReplay, String> {
    use sha2::{Digest, Sha256};
    use weaver_types::replay_stream::{
        REPLAY_STREAM_BOUND, StreamFault, read_replay_stream, read_state_stream, stream_session,
    };
    let judged = |fault: StreamFault| match fault {
        StreamFault::Encoding => "the replay's bytes are not UTF-8".to_string(),
        StreamFault::Stream(why) => why,
    };
    if !named.source.in_range() {
        return Err("the replay's source is out of its range".into());
    }
    let bytes = read_sealed_memfd(memfd, REPLAY_STREAM_BOUND as usize, "replay's")?;
    if bytes.len() as u64 != named.handed_bytes() {
        return Err("the replay's memfd is not of the size the enter names".into());
    }
    let (bytes, of_state) = bytes.split_at(named.bytes as usize);
    if format!("{:x}", Sha256::digest(bytes)) != named.sha256 {
        return Err("the replay's bytes do not digest to the enter's sha256".into());
    }
    let (session, state) = match &named.go_on {
        None if to == HandedTo::Fork => return Err("a fork names no change".into()),
        None => (session.to_owned(), None),
        Some(go_on) => {
            if session != named.source.session {
                return Err("a run that plays on enters under another session".into());
            }
            let state = match &go_on.state {
                Some(named_state) => {
                    if read_state_stream(of_state, &named.source).map_err(judged)? != *named_state {
                        return Err("the state's stream is not the one the enter names".into());
                    }
                    Some(crate::state::HandedLines::of(of_state, named_state.lines))
                }
                None if to == HandedTo::Fork => None,
                None => return Err("a run that plays on names no state's stream".into()),
            };
            let fed = stream_session(bytes).map_err(judged)?;
            if fed == named.source.session {
                return Err("the replay's stream stands under the source's own session".into());
            }
            (fed, state)
        }
    };
    let read = read_replay_stream(bytes, &session, &named.source).map_err(judged)?;
    if read.turns != named.turns {
        return Err(format!(
            "the replay's stream holds {} turns, the enter names {}",
            read.turns, named.turns
        ));
    }
    let events = read
        .events
        .into_iter()
        .map(|event| crate::state::Recalled {
            kind: event.kind,
            run: event.run,
            turn: event.turn,
            sequence: event.sequence,
            pairs: event.pairs,
        })
        .collect();
    Ok(HeldReplay {
        named: named.clone(),
        events,
        state,
    })
}

/// **A sealed memfd's bytes, read whole** after its four seals and its size
/// are judged: `what` names it in the refusal, in its possessive (`acts'`,
/// `laid schema's`), and `bound` is the most bytes it may hold, judged by
/// `fstat` before anything is read.
fn read_sealed_memfd(memfd: &OwnedFd, bound: usize, what: &str) -> Result<Vec<u8>, String> {
    use nix::fcntl::{FcntlArg, SealFlag, fcntl};
    let sealed = SealFlag::F_SEAL_WRITE
        | SealFlag::F_SEAL_GROW
        | SealFlag::F_SEAL_SHRINK
        | SealFlag::F_SEAL_SEAL;
    let seals = fcntl(memfd, FcntlArg::F_GET_SEALS)
        .map_err(|e| format!("the {what} descriptor holds no seals: {e}"))?;
    if !SealFlag::from_bits_truncate(seals).contains(sealed) {
        return Err(format!("the {what} memfd lacks one of its four seals"));
    }
    let size = nix::sys::stat::fstat(memfd)
        .map_err(|e| format!("the {what} memfd does not stat: {e}"))?
        .st_size;
    let size = usize::try_from(size).map_err(|_| format!("the {what} memfd has no size"))?;
    if size > bound {
        return Err(format!(
            "the {what} memfd holds {size} bytes, past its bound of {bound}"
        ));
    }
    let mut bytes = vec![0u8; size];
    let mut read = 0;
    while read < size {
        match nix::sys::uio::pread(memfd, &mut bytes[read..], read as i64) {
            Ok(0) => return Err(format!("the {what} memfd ended early")),
            Ok(n) => read += n,
            Err(nix::errno::Errno::EINTR) => {}
            Err(e) => return Err(format!("the {what} memfd does not read: {e}")),
        }
    }
    Ok(bytes)
}

/// **The laid schema's memfd, judged before `load`**
/// (`weaver-admin-coordinator-contract` section 3, `weaver-coordinator-Spec` section
/// 6.1): a named byte count of 1 to 65536 and a memfd within 65536 bytes by
/// `fstat`, both before it is read; then its four seals, its count and its
/// digest against the enter's. Its bytes ride the opener as one JSON string,
/// so bytes that are not UTF-8 refuse too, which the schema grammar admin
/// judged them by never passes. Nothing else in them is parsed. Answers the
/// bytes, or why the enter is refused.
fn judge_schema_memfd(
    memfd: &OwnedFd,
    named: &weaver_types::EnterSchema,
) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let bound = weaver_types::SCHEMA_FILE_BOUND;
    if named.bytes == 0 || named.bytes > bound as u64 {
        return Err(format!(
            "the enter names a schema of {} bytes, outside 1 to {bound}",
            named.bytes
        ));
    }
    let bytes = read_sealed_memfd(memfd, bound, "laid schema's")?;
    if bytes.len() as u64 != named.bytes {
        return Err(format!(
            "the laid schema's memfd holds {} bytes, the enter names {}",
            bytes.len(),
            named.bytes
        ));
    }
    if format!("{:x}", Sha256::digest(&bytes)) != named.sha256 {
        return Err("the laid schema's bytes do not digest to the enter's sha256".into());
    }
    String::from_utf8(bytes).map_err(|_| "the laid schema's bytes are not UTF-8".into())
}

/// **The act records' bounds agree on both sides of the crate line**: the
/// trace links no floor crate, so each holds the 4096 bytes of
/// `weaver-trace-Spec` section 3, and a drift fails the build here.
const _: () = assert!(weaver_types::admin_act::ADMIN_ACT_BOUND == weaver_trace::ADMIN_ACT_BOUND);

/// **The act records' drain bound** (`weaver-coordinator-Spec` section 6.1): the
/// sink must take them within 10 seconds of the last one's submit.
pub(crate) const ACTS_DRAIN_BOUND: std::time::Duration = std::time::Duration::from_secs(10);

#[cfg(test)]
thread_local! {
    /// A test's shorter drain bound, so the stalled sink's case does not
    /// wait out the Spec's 10 seconds. Read on the enter's own thread.
    pub(crate) static ACTS_DRAIN_BOUND_IN_TEST: std::cell::Cell<Option<std::time::Duration>> =
        const { std::cell::Cell::new(None) };
}

fn acts_drain_bound() -> std::time::Duration {
    #[cfg(test)]
    if let Some(bound) = ACTS_DRAIN_BOUND_IN_TEST.with(std::cell::Cell::get) {
        return bound;
    }
    ACTS_DRAIN_BOUND
}

/// **The descriptors an enter was handed past the sink**, each told apart
/// by what the enter names (`weaver-admin-coordinator-contract` section 3).
#[derive(Default)]
pub(crate) struct Handed {
    pub(crate) state_end: Option<OwnedFd>,
    pub(crate) entries: Option<OwnedFd>,
    pub(crate) schema: Option<OwnedFd>,
    pub(crate) acts: Option<OwnedFd>,
    /// A replay's stream (`weaver-admin-operator-contract` section 8.21).
    pub(crate) replay: Option<OwnedFd>,
}

/// **Which received descriptor is which** (`weaver-admin-coordinator-contract`
/// section 3): the supply order is the sink, the state channel's end, a
/// state-form install's entries, the laid schema's and the act records', each
/// closing up where an earlier one was not sent. So where the enter names
/// `acts` the last one present after the sink is theirs, where it names
/// `schema` the last one left is the schema's. **A run that plays on names its
/// streams' memfd, which stands after every other.** The state channel's end
/// and the entries take what stands before them in that order. A descriptor
/// no enter names stays in its slot and is closed unread where nothing reads
/// it.
fn take_named_memfds(
    names_schema: bool,
    names_acts: bool,
    names_replay: bool,
    state_end: Option<OwnedFd>,
    entries: Option<OwnedFd>,
    later: [Option<OwnedFd>; 2],
) -> Handed {
    let mut present: Vec<OwnedFd> = [state_end, entries]
        .into_iter()
        .chain(later)
        .flatten()
        .collect();
    let replay = if names_replay { present.pop() } else { None };
    let acts = if names_acts { present.pop() } else { None };
    let schema = if names_schema { present.pop() } else { None };
    let mut rest = present.into_iter();
    Handed {
        state_end: rest.next(),
        entries: rest.next(),
        schema,
        acts,
        replay,
    }
}

/// **Which received descriptor is which under a diagnostic enter**
/// (`weaver-admin-coordinator-contract` section 3): a stream it names is the
/// last one present past the sink, and the run stands no state member, so
/// whatever came before it is closed unread. An enter naming none takes the
/// state channel's end alone.
fn take_diagnostic_descriptors(
    names_replay: bool,
    state_end: Option<OwnedFd>,
    entries: Option<OwnedFd>,
    later: [Option<OwnedFd>; 2],
) -> Handed {
    if !names_replay {
        return Handed {
            state_end,
            ..Handed::default()
        };
    }
    Handed {
        replay: [state_end, entries]
            .into_iter()
            .chain(later)
            .flatten()
            .last(),
        ..Handed::default()
    }
}

/// **Admin's handed act records, judged before `load`**
/// (`weaver-coordinator-Spec` section 6.1): a count of 1 to 256 and a memfd within
/// 1,048,832 bytes by `fstat`, both before it is read; then its four seals,
/// its digest against the enter's `sha256`, and its bytes as the canonical
/// form, every line one record the floor's judgment passes spelled as the
/// floor renders it and ended by a line feed, with the enter's count.
/// Answers the records in the memfd's order, or why it is refused.
fn judge_acts_memfd(
    memfd: &OwnedFd,
    named: &weaver_types::HandedActs,
) -> Result<Vec<weaver_types::admin_act::AdminActRecord>, String> {
    use sha2::{Digest, Sha256};
    use weaver_types::admin_act::{HANDED_ACTS_BYTES, HANDED_ACTS_MAX, judge};
    if named.count == 0 || named.count > HANDED_ACTS_MAX {
        return Err(format!(
            "the enter names {} acts, outside 1 to {HANDED_ACTS_MAX}",
            named.count
        ));
    }
    let bytes = read_sealed_memfd(memfd, HANDED_ACTS_BYTES as usize, "acts'")?;
    if format!("{:x}", Sha256::digest(&bytes)) != named.sha256 {
        return Err("the acts' bytes do not digest to the enter's sha256".into());
    }
    let Some(body) = bytes.strip_suffix(b"\n") else {
        return Err("the acts' bytes do not end with a line feed".into());
    };
    let mut records = Vec::new();
    for line in body.split(|byte| *byte == b'\n') {
        let record =
            judge(line).map_err(|why| format!("an act record fails its judgment: {why:?}"))?;
        if record.render().as_bytes() != line {
            return Err("an act record is not spelled in its canonical form".into());
        }
        records.push(record);
    }
    if records.len() as u64 != named.count {
        return Err(format!(
            "the acts' memfd holds {} records, the enter names {}",
            records.len(),
            named.count
        ));
    }
    Ok(records)
}

impl Run {
    /// **The load's `model.context`** (`weaver-trace-Spec` section 3,
    /// SCL-4): the declared scale and the adapter's identity alone, written
    /// turnless once the open stands. A diagnostic run writes none until
    /// `weaver-diagnostic-Spec` section 3.2 names the kind. A write the
    /// record did not take refuses the enter after `load`.
    fn record_load_context(&mut self) -> Result<(), ()> {
        if self.diagnostic.is_some() {
            return Ok(());
        }
        let context = self.contexts.load_context();
        let written = self.author.author(
            &mut self.recorder,
            Kind::ModelContext,
            Subsystem::SpuDecoder,
            None,
            Some(Payload::ModelContext(context)),
        );
        if written.is_err() || self.recorder.failed() {
            return Err(());
        }
        Ok(())
    }
}

/// **One `admin.act` per handed record, directly after `load`**
/// (`weaver-coordinator-Spec` section 6.1): turnless, `subsystem` `admin`,
/// `causal_parent` the `load`'s sequence, each payload the floor type's own
/// rendering, then the writer's drain bounded at 10 seconds after the last
/// submit, so `Ready` follows only once the sink took every record. A
/// recorder's refusal, which the judgment makes a defect, and an expired
/// drain both refuse the enter after `load` with `DescriptorsUnusable`.
fn record_admin_acts(
    author: &Author,
    recorder: &mut crate::record::Record,
    load: weaver_trace::Sequence,
    records: &[weaver_types::admin_act::AdminActRecord],
) -> Result<(), LifecycleRefusal> {
    let mut last_submit = None;
    for record in records {
        let rendered = serde_json::value::RawValue::from_string(record.render())
            .expect("a rendered record is JSON");
        let mut event = author.event(
            Kind::AdminAct,
            Subsystem::Admin,
            None,
            Some(Payload::AdminAct(rendered)),
        );
        event.envelope.causal_parent = Some(load);
        recorder
            .submit(event)
            .map_err(|_| LifecycleRefusal::DescriptorsUnusable)?;
        last_submit = Some(std::time::Instant::now());
    }
    let Some(at) = last_submit else {
        return Ok(());
    };
    match recorder.drain_by(at + acts_drain_bound()) {
        Ok(weaver_trace::Drained::Emptied) => Ok(()),
        Ok(weaver_trace::Drained::Expired { queued }) => {
            eprintln!(
                "{}",
                serde_json::json!({
                    "organ": "coordinator",
                    "refusal": "admin-acts-undrained",
                    "queued": queued,
                })
            );
            Err(LifecycleRefusal::DescriptorsUnusable)
        }
        Err(_) => Err(LifecycleRefusal::DescriptorsUnusable),
    }
}

/// The one `system` message a `Seeding` run enters, the prompt's text
/// verbatim in one text block.
fn seeding_message(prompt: &str) -> weaver_traits::Message {
    weaver_traits::Message {
        role: weaver_traits::Role::System,
        content: vec![weaver_traits::ContentBlock::Text {
            text: prompt.to_string(),
        }],
    }
}

/// **The tool schemas a run offers are the elected ones** (#29,
/// `weaver-coordinator-Spec` section 5): one per tool whose grant was carried to
/// a gate that answered ready, and none otherwise, a diagnostic run's
/// included. No binary supplies a schema of its own.
fn offered_schemas(run: &Run) -> Vec<String> {
    run.gate
        .as_ref()
        .map(|gate| gate.granted.schemas())
        .unwrap_or_default()
}

/// The hub. Adopts the coordination end the unit's declared open delivered,
/// performs the worker's hygiene as sets and not checks, and serves loop 0.
pub struct Coordinator {
    coordination: CoordinationListener,
    organs: OrganBinaries,
    parameters: OrganParameters,
    state: ChannelState,
    /// The loop that composes this worker's prompts, handed to `serve` by
    /// the binary that runs it and named on every load, per
    /// `weaver-coordinator-Spec` section 6.1. None until `serve` is entered.
    composer: Option<weaver_trace::LoopIdentity>,
}

impl Coordinator {
    /// The crate's one constructor. There is no second path: the fields are
    /// private and no other function returns a `Coordinator`.
    ///
    /// The hygiene is two sets, not two checks: a check that finds the flag
    /// wrong and reports leaves the descriptor inheritable and the process
    /// attachable. Clearing the dumpable flag reparents the proc entries to
    /// root and refuses a same-uid attach, which is what closes the one route
    /// apex 5.1's possession-as-authentication argument assumes shut.
    pub fn listen(
        coordination: CoordinationListener,
        organs: OrganBinaries,
        parameters: OrganParameters,
    ) -> Result<Self, AdoptionFault> {
        clear_dumpable()?;
        crate::ending::begin();
        Ok(Coordinator {
            coordination,
            organs,
            parameters,
            state: ChannelState::BeforeEnter,
            composer: None,
        })
    }

    /// Serves loop 0 until leave is answered or a fault below the exchange
    /// layer ends service, waiting where a landing can arrive, per
    /// `weaver-coordinator-Spec` section 6.2: the coordination listener, the
    /// connection a dialed verb is being served on, the gate channel, and
    /// the decode channel, one `poll` across all of them and one wake
    /// handled at a time.
    ///
    /// Dispatch is by payload kind, and only the frame grants the seat. A
    /// directive is the lifecycle interior's, judged against the channel's
    /// state, answered or refused, out-of-order refused and not queued. A
    /// report is clerked, no turn opening and no seat granted. A frame is
    /// the one arrival owed an answer: the run's loop, the process its enter
    /// named (Spec section 2.5), composes through the granted surface over
    /// the parsed request, and its return is the response the frame's
    /// exchange is answered with. `composer` names the binary in the record's
    /// loop composition, beside the wire file and digest each serving enter
    /// carries. The composition root supplies no identity:
    /// the prefix is the state member's `identity` answer, seated at the
    /// open per Spec section 6.1, and the loop reads only whether one was
    /// seated ([`crate::Ports::seated`]). The tool schemas are the ones the
    /// enter elects (`offered_schemas`, #29).
    pub fn serve(mut self, composer: weaver_trace::LoopIdentity) -> Result<Outcome, ChannelFault> {
        // **The composer is the binary's fact and it names it once**, before
        // any enter can author a load.
        self.composer = Some(composer);
        // **One connection at a time**, held in the wait rather than blocked
        // on: the listener leaves the read set while a verb's connection is
        // being served, which is what holds the contract's
        // one-exchange-in-flight rule now that no fleet map does.
        self.serve_loop(None)
    }

    fn serve_loop(mut self, mut pending: Option<OrganChannel>) -> Result<Outcome, ChannelFault> {
        loop {
            // **No wait over a record that failed** (#116): a wake that
            // authored and announced nothing is still not served past.
            if let Err(fault) = self.record_holds() {
                self.unwind_if_entered(weaver_types::FaultCase::StreamWriteFailed, &fault);
                return Err(fault);
            }
            if let Err(fault) = self.fork_holds() {
                self.unwind_if_entered(weaver_types::FaultCase::OrganDeathObserved, &fault);
                return Err(fault);
            }
            // **A run that plays on is fed before anything is waited on**, its
            // `Ready` answered. A leave that it heard is carried out here.
            if let Err(fault) = self.feed(&mut pending) {
                if self.side_ends(&fault) {
                    continue;
                }
                self.unwind_if_entered(weaver_types::FaultCase::OrganDeathObserved, &fault);
                return Err(fault);
            }
            if matches!(self.state, ChannelState::Left) {
                return Ok(Outcome::Left);
            }
            match self.wait(pending.as_ref()) {
                Ok(Wake::Listener) => match self.coordination.accept_root() {
                    Ok(Some(connection)) => pending = Some(connection),
                    // No caller now, and the listener stands.
                    Ok(None) => continue,
                    // A peer that is not root never reaches an exchange. The
                    // listener stands and the next dial is accepted, because
                    // refusing one caller is not a reason to stop serving
                    // the one party that may call.
                    Err(ChannelFault::WrongPeer { .. }) => continue,
                    // The listener itself failed, which ends service.
                    Err(fault) => {
                        self.unwind_if_entered(weaver_types::FaultCase::ListenerLost, &fault);
                        return Err(fault);
                    }
                },
                Ok(Wake::Connection) => {
                    let connection = pending.take().expect("the wake proved a connection");
                    let received = connection.recv_with_descriptor();
                    let (envelope, sink, state_end, entries, fourth, fifth) = match received {
                        Ok(received) => received,
                        // The verb answered and admin closed. Ordinary, and
                        // not an ending: the run is held across connections,
                        // per `weaver-admin-coordinator-contract` section 4.
                        Err(ChannelFault::Closed) => continue,
                        Err(fault) => {
                            self.unwind_if_entered(
                                weaver_types::FaultCase::OrganDeathObserved,
                                &fault,
                            );
                            return Err(fault);
                        }
                    };
                    let exchange = envelope.exchange.clone();
                    let directive = match envelope.payload {
                        weaver_types::Payload::Directive(directive) => directive,
                        // Anything else on this channel is not a directive
                        // this crate can attribute to an exchange for a
                        // refusal to answer.
                        _ => {
                            self.unwind_if_entered(
                                weaver_types::FaultCase::OrganDeathObserved,
                                &ChannelFault::Undecodable,
                            );
                            return Err(ChannelFault::Undecodable);
                        }
                    };
                    // What the gate sent meanwhile waits on the shelf.
                    let shelved = matches!(
                        directive,
                        LifecycleDirective::SavePoint { .. } | LifecycleDirective::EndFork
                    );
                    match self.dispatch_handed(
                        &connection,
                        exchange,
                        directive,
                        sink,
                        state_end,
                        entries,
                        [fourth, fifth],
                    ) {
                        Ok(Some(outcome)) => return Ok(outcome),
                        // The verb answered and the run stands: the same
                        // connection may carry another directive, so it
                        // returns to the wait.
                        Ok(None) => {
                            pending = Some(connection);
                            // What the gate sent while the files were saved, or
                            // while a side run was held, waits on the shelf,
                            // and no wake would serve it.
                            if shelved && let Err(fault) = self.serve_saved_shelf(&mut pending) {
                                self.unwind_if_entered(
                                    weaver_types::FaultCase::OrganDeathObserved,
                                    &fault,
                                );
                                return Err(fault);
                            }
                            if matches!(self.state, ChannelState::Left) {
                                return Ok(Outcome::Left);
                            }
                        }
                        Err(fault) => {
                            self.unwind_if_entered(
                                weaver_types::FaultCase::OrganDeathObserved,
                                &fault,
                            );
                            return Err(fault);
                        }
                    }
                }
                Ok(Wake::Gate) => {
                    if let Err(fault) = self.serve_gate_wake(&mut pending) {
                        if self.side_ends(&fault) {
                            continue;
                        }
                        self.unwind_if_entered(weaver_types::FaultCase::OrganDeathObserved, &fault);
                        return Err(fault);
                    }
                    // A held leave carried out after the turn ends service
                    // as a leave directed at rest does.
                    if matches!(self.state, ChannelState::Left) {
                        return Ok(Outcome::Left);
                    }
                }
                Ok(Wake::Flow) => {
                    if let Err(fault) = self.serve_flow_wake(&mut pending) {
                        if self.side_ends(&fault) {
                            continue;
                        }
                        self.unwind_if_entered(weaver_types::FaultCase::OrganDeathObserved, &fault);
                        return Err(fault);
                    }
                    if matches!(self.state, ChannelState::Left) {
                        return Ok(Outcome::Left);
                    }
                }
                Ok(Wake::Decode) => {
                    // One at-rest arrival is legitimate: the cancel race's
                    // residue. A stop whose cancel lost to a natural
                    // completion reaches the SPU at rest and answers
                    // `AtRest`, which surfaces here and drains. Everything
                    // else is octets the seam's state cannot read, the
                    // report's wire case being issue 106's open election: a
                    // fault below the exchange layer, ending service the
                    // way section 3 ends it.
                    let verdict = match &self.state {
                        ChannelState::Entered(run) => {
                            run.spu.as_ref().map(|spu| spu.decode.recv_reply())
                        }
                        _ => None,
                    };
                    match verdict {
                        Some(Ok(crate::channel::DecodeReply::Answer(TokenAnswer::AtRest))) => {}
                        // A reply that decoded and is not the residue is the
                        // one place the synthetic fault is honest: the octets
                        // read, the seam's state cannot.
                        Some(Ok(_)) | None => {
                            self.unwind_if_entered(
                                weaver_types::FaultCase::OrganDeathObserved,
                                &ChannelFault::Undecodable,
                            );
                            return Err(ChannelFault::Undecodable);
                        }
                        // The channel's own fault is retained, so the fault
                        // event's account carries what the seam met rather
                        // than a synthetic stand-in.
                        // **The SPU's death at rest is decided by the table**
                        // (S2 x the SPU dies, ruling (B)): the run stands with
                        // no model, a later request refused `NoResidency`.
                        Some(Err(ChannelFault::Closed)) => {
                            if let Err(fault) = self.organ_died(OrganDeath::Spu) {
                                self.unwind_if_entered(
                                    weaver_types::FaultCase::OrganDeathObserved,
                                    &fault,
                                );
                                return Err(fault);
                            }
                        }
                        Some(Err(fault)) => {
                            self.unwind_if_entered(
                                weaver_types::FaultCase::OrganDeathObserved,
                                &fault,
                            );
                            return Err(fault);
                        }
                    }
                }
                Err(fault) => {
                    self.unwind_if_entered(weaver_types::FaultCase::ListenerLost, &fault);
                    return Err(fault);
                }
            }
        }
    }

    /// One wake from the entered-state wait, per `weaver-coordinator-Spec`
    /// section 6.2. The read set is what can originate now: the listener
    /// when no verb is mid-service, the verb's connection while one is, and
    /// the gate and decode channels while a run stands. `poll` sleeps
    /// against all of them and wakes on the first ready, serial as ever,
    /// and no executor enters.
    fn wait(&self, pending: Option<&OrganChannel>) -> Result<Wake, ChannelFault> {
        use std::os::fd::AsFd;

        use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
        loop {
            let mut fds: Vec<PollFd<'_>> = Vec::with_capacity(4);
            let mut wakes: Vec<Wake> = Vec::with_capacity(4);
            match pending {
                Some(connection) => {
                    fds.push(PollFd::new(connection.as_fd(), PollFlags::POLLIN));
                    wakes.push(Wake::Connection);
                }
                None => {
                    fds.push(PollFd::new(self.coordination.as_fd(), PollFlags::POLLIN));
                    wakes.push(Wake::Listener);
                }
            }
            if let ChannelState::Entered(run) = &self.state {
                if let Some(gate) = &run.gate {
                    fds.push(PollFd::new(gate.channel.as_fd(), PollFlags::POLLIN));
                    wakes.push(Wake::Gate);
                }
                if let Some(spu) = &run.spu {
                    fds.push(PollFd::new(spu.decode.as_fd(), PollFlags::POLLIN));
                    wakes.push(Wake::Decode);
                }
                let aside = run.fork.as_ref().and_then(|fork| fork.flow());
                for flow in [run.flow.as_ref(), aside].into_iter().flatten() {
                    if let Some(wake) = flow.wake_fd() {
                        fds.push(PollFd::new(wake, PollFlags::POLLIN));
                        wakes.push(Wake::Flow);
                    }
                }
            }
            match poll(&mut fds, PollTimeout::NONE) {
                Ok(_) => {}
                Err(nix::errno::Errno::EINTR) => continue,
                Err(_) => return Err(ChannelFault::Closed),
            }
            let woken = PollFlags::POLLIN | PollFlags::POLLHUP | PollFlags::POLLERR;
            for (fd, wake) in fds.iter().zip(&wakes) {
                let revents = fd.revents().unwrap_or(PollFlags::empty());
                // An invalid descriptor never becomes readable, so treating
                // POLLNVAL as anything but an ending would spin this loop
                // forever against a wake that cannot arrive.
                if revents.contains(PollFlags::POLLNVAL) {
                    return Err(ChannelFault::Closed);
                }
                if revents.intersects(woken) {
                    return Ok(*wake);
                }
            }
        }
    }

    /// A gate-channel wake, dispatched by payload kind per section 6.2: a
    /// frame grants the seat, a report is clerked, and the gate gone is the
    /// survivor's fault to report, the run standing so admin can still
    /// leave.
    fn serve_gate_wake(&mut self, pending: &mut Option<OrganChannel>) -> Result<(), ChannelFault> {
        let envelope = {
            let ChannelState::Entered(run) = &mut self.state else {
                return Ok(());
            };
            let Some(gate) = run.gate.as_ref() else {
                return Ok(());
            };
            match gate.channel.recv() {
                Ok(envelope) => envelope,
                // The gate died with the hook raised: the boundary is gone
                // and the interior is healthy, which is the survivor's fault
                // to report, per the fault-carrier ruling, decided by the
                // lifecycle table (S2 x the gate dies): the run stands so the
                // operator can still leave, the agent unreachable until then.
                Err(ChannelFault::Closed) => {
                    return self.organ_died(OrganDeath::Gate);
                }
                Err(fault) => return Err(fault),
            }
        };
        // **A frame the gate admits while the service holds the agent waits
        // as a held frame does** (`weaver-coordinator-Spec` section 4), served
        // after `go` in arrival order: so does one admitted while frames the
        // hold kept still wait, a `go` read just now included, and the shelf
        // is served from its head.
        if matches!(envelope.payload, weaver_types::Payload::Frame(_)) {
            let held = self.service_holds()?;
            if let ChannelState::Entered(run) = &mut self.state
                && (held || run.held_frames.iter().any(is_frame))
            {
                run.held_frames.push_back(envelope);
                if held {
                    return Ok(());
                }
                self.serve_shelf(pending)?;
                return self.carry_out_held_leave().map(|_| ());
            }
        }
        match envelope.payload {
            weaver_types::Payload::Frame(frame) => {
                self.serve_frame(envelope.exchange, frame, pending)?;
                // A leave the turn held is carried out now, the turn closed
                // and its dialer answered.
                self.carry_out_held_leave().map(|_| ())
            }
            // The gate's fault report is clerked to the record per the
            // fault-carrier ruling: the report arrives whole, the gate having
            // named its own case per `weaver-types-Spec` section 4.2, and the
            // harness authors what it is handed. No sender exists in the gate
            // today, which the working list registers against the relay act,
            // but the receive side no longer fabricates an account when one
            // arrives.
            weaver_types::Payload::Fault(report) => {
                if let ChannelState::Entered(run) = &mut self.state {
                    // Latched on a failure (#116), and read just below.
                    let _ =
                        run.author
                            .author_fault(&mut run.recorder, Subsystem::Gate, None, &report);
                }
                self.record_holds()
            }
            // A save's answer past its wait: the verb was refused. A call's
            // list past its call is read past too.
            weaver_types::Payload::FilesSaved(_) | weaver_types::Payload::ToolFiles(_) => Ok(()),
            // Nothing else is the gate's to open on this seam.
            _ => Err(ChannelFault::Undecodable),
        }
    }

    /// A frame grants the seat, per section 6.2: the parse at the threshold,
    /// the run's loop composing through the granted surface, and the
    /// response frame answered on the exchange. The parse refuses rather
    /// than faults, per the ruling: a line that is not the request answers
    /// `refused` as content and the channel stands.
    fn serve_one_frame(
        &mut self,
        exchange: ExchangeId,
        frame: weaver_types::TurnFrame,
        pending: &mut Option<OrganChannel>,
    ) -> Result<(), ChannelFault> {
        let ChannelState::Entered(run) = &mut self.state else {
            return Ok(());
        };
        // Taken before the borrow the seat needs, so a close can name the run
        // without holding the run across the grant.
        let run_ref = run.run.clone();
        run.line_exchange = Some(exchange.clone());
        // **The request is admitted by the lifecycle table** (`weaver-admin-Spec`
        // 3.0): at `S2(Dead)` no model is resident and the request is refused
        // through the gate's refused close (ruling (B),
        // `weaver-gate-world-contract` section 5), the run standing.
        let no_model = crate::lifecycle_table::respond(
            run.position(None),
            crate::lifecycle_table::Event::DialerRequest,
        ) == crate::lifecycle_table::Response::RefuseNoResidency;
        let response = match parse_line(&frame) {
            // **A report asks for no turn**, so no state of the model, the
            // loop or the load refuses it.
            Ok(Asked::Report(report)) => close_report(run, &exchange, frame.dialer, &report),
            // **A line meant for another run opens no turn here**
            // (`weaver-gate-world-contract` section 2), judged now that its
            // turn would open.
            Ok(Asked::Turn(request)) if meant_for_another(&request, &run.run) => {
                author_world_refusal(run, &exchange, weaver_types::WorldRefusal::OtherRun);
                render_close("refused", "reason", OTHER_RUN, None)
            }
            _ if run.enter_refused && run.fork.is_some() => {
                author_world_refusal(run, &exchange, weaver_types::WorldRefusal::InFork);
                render_close("refused", "reason", fork::IN_A_FORK, None)
            }
            _ if run.enter_refused => {
                author_world_refusal(run, &exchange, weaver_types::WorldRefusal::LoadRefused);
                render_close(
                    "refused",
                    "reason",
                    "the load was refused and is being rolled back",
                    None,
                )
            }
            _ if no_model => {
                author_world_refusal(run, &exchange, weaver_types::WorldRefusal::NoModel);
                render_close("refused", "reason", "no model is resident", None)
            }
            Err(reason) => {
                author_world_refusal(run, &exchange, weaver_types::WorldRefusal::Unreadable);
                render_close("refused", "reason", &reason, None)
            }
            Ok(Asked::Turn(request)) => 'turn: {
                // **A loop that is gone is replaced before the pass**, once
                // for this message (`weaver-coordinator-loop-contract` section
                // 3.3, invariant 10). **In a fork none is**, and the side run
                // is shut (section 6.3).
                if run.fork.is_some() && loop_ended(run) {
                    run.enter_refused = true;
                    author_world_refusal(run, &exchange, weaver_types::WorldRefusal::InFork);
                    break 'turn render_close("refused", "reason", fork::IN_A_FORK, None);
                }
                if !loop_stands(run, self.organs.loop_launch.as_ref()) {
                    author_world_refusal(run, &exchange, weaver_types::WorldRefusal::NoLoop);
                    break 'turn render_close("refused", "reason", LOOP_NOT_STARTED, None);
                }
                // The seat, granted at loaded-and-idle: the assembly read,
                // the grant to the composer, and the take-back at its
                // return.
                let structure = run
                    .recorder
                    .structure()
                    .expect("the frame path runs under the serving record");
                // **The assembled identity is empty**: the prefix is seated
                // at the open from the member's answer (Spec section 6.1)
                // and is not re-assembled here (ADP-4).
                let prompt = crate::assembly::assemble(structure, "", &offered_schemas(run));
                if prompt.undecodable > 0 {
                    // An incomplete prompt does not cross the seam: the hole
                    // becomes the fault event and the turn does not run.
                    let account = format!(
                        "{{\"organ\":\"coordinator\",\"undecodable-message-records\":{}}}",
                        prompt.undecodable
                    );
                    // Latched on a failure (#116), read before the dialer is answered.
                    let _ = run.author.author_fault(
                        &mut run.recorder,
                        Subsystem::Coordinator,
                        None,
                        &crate::authorship::harness_report(
                            weaver_types::FaultCase::MessageRecordUndecodable,
                            &account,
                        ),
                    );
                    author_world_refusal(run, &exchange, weaver_types::WorldRefusal::PromptHole);
                    break 'turn render_close(
                        "stopped",
                        "reason",
                        "the working structure holds a hole",
                        None,
                    );
                }
                if run.loop_arm.is_none() {
                    author_world_refusal(run, &exchange, weaver_types::WorldRefusal::NoLoop);
                }
                let turns_before = run.turn_ordinal;
                let Some(spu) = run.spu.as_ref() else {
                    // A run with no SPU is not loaded, and nothing can
                    // turn against it.
                    return Err(ChannelFault::Undecodable);
                };
                // **Every line is the run's loop's**, per Spec section 2.5,
                // by its relay's pass through the seat. The loop is the run's
                // own, from its enter, so two loads of one binary may run
                // different loops. A serving enter naming none is refused
                // before the load, so no serving run holds none, and a
                // diagnostic or `Seeding` run raises no gate to carry a line;
                // a run that held none would be refused here, before the seat
                // is granted, and never answered by code of its own.
                let Some(arm) = run.loop_arm.as_mut() else {
                    break 'turn render_close(
                        "refused",
                        "reason",
                        "no loop stands for this run",
                        None,
                    );
                };
                let gate_port = run.gate.as_ref().map(|gate| crate::engine::GatePort {
                    channel: &gate.channel,
                    ordinal: &mut run.gate_ordinal,
                    held: &mut run.held_frames,
                    tools: run.tools.as_ref(),
                    shell_con: run.shell_con.as_ref(),
                    contained: Some(&mut run.gate_contained),
                    granted: gate.granted,
                    called: Some(&mut run.files_dirty),
                    now: &std::time::Instant::now,
                });
                let mut ports = crate::engine::Ports::grant(
                    &spu.decode,
                    &run.author,
                    &mut run.recorder,
                    &mut run.turn_ordinal,
                    &mut run.turn_in_flight,
                    &run.load,
                    Some(prompt),
                    &self.coordination,
                    Some(pending),
                    gate_port,
                    run.state.as_mut(),
                    run.classify.as_ref().map(|arm| &arm.channel),
                    &mut run.contexts,
                    &mut run.pressure_reported,
                    run.seated,
                    run.turn_context,
                    run.carried,
                );
                ports.hold_leave(&mut run.leave, run.drain_bound);
                ports.lend_consults(&mut run.consults);
                ports.line_came_by(crate::authorship::crossing(&exchange));
                ports.line_names(request.conversation, request.person);
                ports.line_changes(run.play_on.as_ref().and_then(feed::PlayOn::change));
                ports.goes_on(run.play_on.as_ref().map(feed::PlayOn::source));
                ports.stands_in(fork::seen(
                    run.fork.as_deref(),
                    &run.run,
                    run.play_on.as_ref(),
                ));
                // **The line's mark**: the operator's own where the gate read
                // the operator's uid at the dialer, the world's for any other
                // (`state-management-spec-15` VB-ORIGIN).
                if frame.dialer == Some(run.operator) {
                    ports.line_is_the_operators();
                }
                let ran = arm.pass(&mut ports, &request.text);
                let broken = arm.broken();
                // The interrupt's instant anchors the leave this turn held.
                let interrupted = ports.interrupted_at();
                if interrupted.is_some() {
                    run.leave_anchor = interrupted;
                }
                // **A loop that broke is ended before its turn is answered**;
                // the fresh copy waits until after the answer.
                if broken && let Some(arm) = run.loop_arm.take() {
                    arm.kill();
                }
                match ran {
                    Ok(outcome) => render_outcome(&outcome, &run_ref),
                    // The engine authored the `loop_broken` before the close.
                    Err(crate::engine::TurnError::LoopBroken { turn }) => {
                        if turn.is_none() {
                            author_world_refusal(
                                run,
                                &exchange,
                                weaver_types::WorldRefusal::NoLoop,
                            );
                        }
                        render_close(
                            "stopped",
                            "reason",
                            LOOP_FAILED,
                            turn.as_ref().map(|turn| (turn, &run_ref)),
                        )
                    }
                    Err(crate::engine::TurnError::Refused { turn, refusal }) => render_close(
                        "stopped",
                        "reason",
                        refusal_reason(&refusal),
                        Some((&turn, &run_ref)),
                    ),
                    // **An adapter the load does not declare** halts the pass
                    // `refused` without reaching the SPU
                    // (`weaver-coordinator-loop-contract` section 2.2), and the
                    // dialer meets the stopped close naming it. Service goes
                    // on, as for any refused turn.
                    Err(crate::engine::TurnError::AdapterRefused { turn }) => render_close(
                        "stopped",
                        "reason",
                        ADAPTER_REFUSED,
                        Some((&turn, &run_ref)),
                    ),
                    // The emission arrived mid-stream. **The engine
                    // already authored the report inside the turn's
                    // bracket**, before the close its error path lands,
                    // so this arm renders the client's close and authors
                    // nothing: a second authoring here would file one
                    // fact twice, and filing it here at all would put it
                    // after `turn.closed`. Service continues, the fault
                    // being one the worker survives by definition of the
                    // case set.
                    Err(crate::engine::TurnError::Faulted { turn, report: _ }) => render_close(
                        "stopped",
                        "reason",
                        "the model organ reported a fault",
                        Some((&turn, &run_ref)),
                    ),
                    Err(crate::engine::TurnError::Unlicensed { turn }) => render_close(
                        "stopped",
                        "reason",
                        "a message was not licensed for its role",
                        Some((&turn, &run_ref)),
                    ),
                    // **Nothing hung up: no organ's death explains the
                    // loss** (the record, or octets that do not decode), so
                    // the run is untrustworthy and service ends, a leave
                    // held or not, with no organ taken for dead and no
                    // `Left` claiming a clean close (the security review of
                    // 1b50cae).
                    Err(crate::engine::TurnError::ChannelLost) if !organ_hung_up(run) => {
                        reply_never_sent(run, &exchange, turns_before);
                        return Err(ChannelFault::Closed);
                    }
                    // **An organ that died mid-turn is met by the table**
                    // (3.0, S3 and S4 x the SPU or the gate dies, ruling
                    // (B)): the turn closes failed, its dialer answered where
                    // the gate stands, the dead organ's fault authored and
                    // its channel dropped, and the run stands, a later
                    // request refused `NoResidency` where the SPU died. **A
                    // leave held is not unwound** (the Planner's ruling of
                    // 2026-10-09): it carries on, turned forced by (A). Only
                    // a worker that dies leaves admin no `Left`.
                    Err(crate::engine::TurnError::ChannelLost) => {
                        // The engine may have closed the turn itself, so the
                        // run's count says whether the line opened one.
                        let opened = (run.turn_ordinal != turns_before)
                            .then(|| TurnKey(format!("t-{}", run.turn_ordinal)));
                        let turn = match close_turn_on_death(run, death_context(run)) {
                            Ok(turn) => turn.or(opened),
                            Err(fault) => {
                                reply_never_sent(run, &exchange, turns_before);
                                return Err(fault);
                            }
                        };
                        if let Some(held) = run.leave.as_mut() {
                            held.progress.leave =
                                crate::lifecycle_table::leave_on_arrival(held.progress.leave, true);
                        }
                        if turn.is_none() {
                            author_world_refusal(
                                run,
                                &exchange,
                                weaver_types::WorldRefusal::NoModel,
                            );
                        }
                        render_close(
                            "stopped",
                            "reason",
                            "the model organ failed",
                            turn.as_ref().map(|turn| (turn, &run_ref)),
                        )
                    }
                }
            }
        };
        // **The latch is read before the dialer is answered** (#116): a turn
        // whose record is missing an event, its close landed or not, is not
        // announced, and service ends instead.
        if run.recorder.failed() {
            return Err(ChannelFault::Closed);
        }
        run.line_exchange = None;
        let (response, answered) = close_of(&response, &exchange);
        let reply = crate::authorship::crossing(&exchange);
        // None where the gate died in the turn and its death is met already.
        let carried = |close: &str| OrganEnvelope {
            exchange: exchange.clone(),
            position: Position::Close,
            payload: weaver_types::Payload::Frame(weaver_types::TurnFrame::carry(close.as_bytes())),
        };
        let mut sent = run
            .gate
            .as_ref()
            .map(|gate| gate.channel.send(&carried(&response)));
        // **A reply that could not be handed to the gate has its end**
        // (`weaver-coordinator-Spec` section 6.2, REPLY-ENDED), written before
        // the gate's death is met here. Latched on a failure (#116), read at
        // the next wake.
        let sent_whole = matches!(sent, Some(Ok(())));
        if let (Some(turn), Some(exchange)) = (answered.clone(), reply)
            && !kept_as_sent(run, sent_whole, exchange.ordinal, &turn, frame.dialer)
        {
            let _ = run.author.author(
                &mut run.recorder,
                Kind::ReplyEnded,
                Subsystem::Coordinator,
                None,
                Some(Payload::ReplyEnded(weaver_trace::ReplyEnded {
                    exchange,
                    turn: weaver_trace::TurnRef(turn),
                    end: weaver_trace::ReplyEnd::Failed,
                    report: None,
                })),
            );
        }
        // **An answer too long for one message is told in words**
        // (`weaver-gate-world-contract` section 3): the turn closed and the
        // record holds the answer, so the run serves on.
        if matches!(sent, Some(Err(ChannelFault::Truncated { .. })))
            && let Some(turn) = answered
        {
            let named = Some((&TurnKey(turn), &run_ref));
            let close = render_close("stopped", "reason", ANSWER_TOO_LONG, named);
            sent = announced_again(run, &carried(&close_of(&close, &exchange).0))?;
        }
        let (Some(sent), Some(gate)) = (sent, run.gate.as_ref()) else {
            return Ok(());
        };
        match sent {
            Ok(()) => Ok(()),
            // **The gate died while the turn ran** (3.0, S3 and S4 x the gate
            // dies; the Planner's grade of #119): the answer is lost with it,
            // as a delivery the gate cannot make is, and its death is decided
            // by the table at rest: a `fault`, the run serving on; a leave
            // the turn held is carried out forced by (A).
            Err(_)
                if {
                    use std::os::fd::AsFd;
                    hung_up(gate.channel.as_fd())
                } =>
            {
                self.organ_died(OrganDeath::Gate)
            }
            Err(fault) => Err(fault),
        }
    }

    /// **One frame served, then what the operator's rules landed on its
    /// turn** (`weaver-coordinator-Spec` section 4): the turn's close is authored
    /// and sent, and the ask runs before the next frame is taken. A frame
    /// refused before a turn opened asks nothing, and a turn that holds a
    /// leave leaves the ask to it: the leave comes next, asks for the same
    /// lines, and passes the queue's room, where this call would block on a
    /// stalled sink ahead of the leave's own deadline.
    fn serve_turn(
        &mut self,
        exchange: ExchangeId,
        frame: weaver_types::TurnFrame,
        pending: &mut Option<OrganChannel>,
    ) -> Result<(), ChannelFault> {
        let turns = |state: &ChannelState| match state {
            ChannelState::Entered(run) => run.turn_ordinal,
            _ => 0,
        };
        let before = turns(&self.state);
        self.serve_one_frame(exchange, frame, pending)?;
        if turns(&self.state) != before
            && let ChannelState::Entered(run) = &mut self.state
        {
            // Said after the turn that met the loss, never after the leave's
            // wind-down turn: a replay reads which turn it follows.
            if run.leave.is_some() {
                report_state_lost(run, has_room);
                return Ok(());
            }
            record_filtered(run, |_| true);
            report_state_lost(run, |_| true);
            // **A turn whose loop broke is followed by the fresh copy**, the
            // dialer already answered. One that does not start leaves the
            // agent loaded, and the next message tries once more. **A side
            // run's is not replaced**: it is shut (section 6.3).
            if run.fork.is_some() {
                run.enter_refused |= loop_ended(run);
            } else {
                loop_stands(run, self.organs.loop_launch.as_ref());
            }
        }
        Ok(())
    }

    /// One frame's turn, then the shelf, per [`Run::held_frames`]: the
    /// frames the turn held are served after its close, in arrival order. A
    /// client that spoke while an execution was awaited was neither dropped
    /// nor answered out of order: its envelope waited on the run's shelf
    /// and is served here as if just received, the one-turn discipline
    /// preserved across the executions inside a turn.
    ///
    /// **The drain is a flat loop, never a recursive serve per held
    /// frame.** A held frame's own turn can hold more frames, and a serve
    /// that recursed would let a client that speaks through every execution
    /// grow the stack with the shelf; the loop re-reads the queue after
    /// each turn instead, the depth constant however long the shelf runs.
    fn serve_frame(
        &mut self,
        exchange: ExchangeId,
        frame: weaver_types::TurnFrame,
        pending: &mut Option<OrganChannel>,
    ) -> Result<(), ChannelFault> {
        self.serve_turn(exchange, frame, pending)?;
        self.serve_shelf(pending)
    }

    /// The shelf's flat loop, after a frame's turn ([`Self::serve_frame`]).
    /// **A leave held by the turn leaves the shelf to its drain** (3.0, S4
    /// x dialer request): a frame queued behind the turn is refused
    /// `Unloading` there, never served as a turn under the leave.
    fn serve_shelf(&mut self, pending: &mut Option<OrganChannel>) -> Result<(), ChannelFault> {
        loop {
            // **No held frame is served over a latched record** (#116): a
            // turn, and the tools it runs in the world, never start past a
            // record already missing an event.
            self.record_holds()?;
            let held = {
                let ChannelState::Entered(run) = &mut self.state else {
                    return Ok(());
                };
                if run.leave.is_some() {
                    return Ok(());
                }
                let Some(held) = run.held_frames.pop_front() else {
                    return Ok(());
                };
                held
            };
            // **No turn begins while the service holds the agent**
            // (`weaver-coordinator-Spec` section 4): the frame goes back to the
            // shelf's head and waits for `go`.
            if is_frame(&held) && self.service_holds()? {
                if let ChannelState::Entered(run) = &mut self.state {
                    run.held_frames.push_front(held);
                }
                return Ok(());
            }
            match held.payload {
                weaver_types::Payload::Frame(frame) => {
                    self.serve_turn(held.exchange, frame, pending)?;
                }
                weaver_types::Payload::Fault(report) => {
                    let ChannelState::Entered(run) = &mut self.state else {
                        return Ok(());
                    };
                    let turn = run.turn_in_flight.clone();
                    // Latched on a failure (#116), read at the top of the loop
                    // before the next held frame is served.
                    let _ = run.author.author_fault(
                        &mut run.recorder,
                        Subsystem::Gate,
                        turn.as_ref(),
                        &report,
                    );
                }
                // Nothing else is the gate's to open, and an answer with no
                // exchange awaiting it correlates to nothing: dropped as the
                // protocol noise it is rather than faulting the run.
                _ => {}
            }
        }
    }

    /// The shelf after a save point, as a flow wake serves it; nothing where
    /// the files are lost, service ending at the gate's hang-up.
    fn serve_saved_shelf(
        &mut self,
        pending: &mut Option<OrganChannel>,
    ) -> Result<(), ChannelFault> {
        let ChannelState::Entered(run) = &self.state else {
            return Ok(());
        };
        if run.held_frames.is_empty() || run.shell_con_lost {
            return Ok(());
        }
        self.serve_flow_wake(pending)
    }

    /// A flow wake: **the lines are applied at once**, which also drains
    /// the wake, and **`go` serves the frames the hold kept**
    /// (`weaver-coordinator-Spec` section 4), in arrival order, then a leave a
    /// turn held.
    fn serve_flow_wake(&mut self, pending: &mut Option<OrganChannel>) -> Result<(), ChannelFault> {
        self.service_holds()?;
        self.serve_shelf(pending)?;
        self.carry_out_held_leave().map(|_| ())
    }

    /// **Whether the service holds the agent**, read at a turn's start
    /// (`weaver-coordinator-Spec` section 4): every flow line read since the
    /// last look applied in order, `hold` setting the flag and `go`
    /// clearing it, and a line that is neither authored as a `fault` that
    /// changes nothing, the record's latch then read as before a turn.
    fn service_holds(&mut self) -> Result<bool, ChannelFault> {
        let ChannelState::Entered(run) = &mut self.state else {
            return Ok(false);
        };
        let Some(flow) = run.flow.as_mut() else {
            return Ok(false);
        };
        for line in flow.take() {
            match line {
                crate::flow::FlowLine::Hold => run.service_held = true,
                crate::flow::FlowLine::Go => run.service_held = false,
                crate::flow::FlowLine::Stray(text) => {
                    let account = serde_json::json!({"organ": "coordinator", "flow_line": text});
                    // Latched on a failure (#116), read just below.
                    let _ = run.author.author_fault(
                        &mut run.recorder,
                        Subsystem::Coordinator,
                        run.turn_in_flight.as_ref(),
                        &crate::authorship::harness_report(
                            weaver_types::FaultCase::MessageRecordUndecodable,
                            &account.to_string(),
                        ),
                    );
                }
            }
        }
        let held = run.service_held;
        // **A held run whose sink has ended ends service** (section 4,
        // CodeRabbit on #844): every line the service sent was applied above,
        // its last `go` included, so a flag still set waits on a service that
        // is gone. No record of the run's would meet the latch, so nothing
        // else would end it.
        let lost =
            held && flow.ended() || run.fork.as_mut().is_some_and(|fork| !fork.service_stands());
        self.record_holds()?;
        if lost {
            return Err(ChannelFault::Closed);
        }
        Ok(held)
    }

    /// **An organ's death, decided by the lifecycle table** (`weaver-admin-Spec`
    /// 3.0, the organ-death table): at rest the run serves on, a `fault`
    /// authored for the death, the dead organ's channel dropped and the organ
    /// reaped; a gate dying with the gate already lowered (S9) is no cell.
    /// **The position is read at rest** (`position(None)`), a leave the turn
    /// held not entering it: a gate found dead at a turn's answer send, a
    /// leave held, is served as S2's death here, and the held leave is then
    /// carried out forced by (A) where it is carried out. A death mid-leave is
    /// met by the leave's own handling; the cell that would end the run below
    /// is reached by no caller.
    fn organ_died(&mut self, organ: OrganDeath) -> Result<(), ChannelFault> {
        use crate::lifecycle_table::{Event, Response, respond};
        let ChannelState::Entered(run) = &mut self.state else {
            return Ok(());
        };
        // **A fork ends by the cut** (section 6.3), and what follows is the
        // real run's.
        run.cut_fork();
        let event = match organ {
            OrganDeath::Gate => Event::GateDies,
            OrganDeath::Spu => Event::SpuDies,
        };
        let author_death = |run: &mut Run,
                            name: &str,
                            pid: Option<nix::unistd::Pid>,
                            last_word: Option<String>,
                            contained: Option<Contained>| {
            let mut account =
                serde_json::json!({"organ": name, "death": "channel closed, the run standing"});
            if let Some(pid) = pid {
                crate::ending::tell(&mut account, pid);
            }
            if let Some(line) = last_word {
                account["last_word"] =
                    serde_json::from_str(&line).unwrap_or(serde_json::Value::String(line));
            }
            if let Some(words) = containment_words(contained) {
                account["containment"] = serde_json::Value::String(words);
            }
            let account = account.to_string();
            run.author
                .author_fault(
                    &mut run.recorder,
                    Subsystem::Coordinator,
                    run.turn_in_flight.clone().as_ref(),
                    &crate::authorship::harness_report(
                        weaver_types::FaultCase::OrganDeathObserved,
                        &account,
                    ),
                )
                .is_ok()
        };
        match respond(run.position(None), event) {
            Response::NoCell => {}
            // **The record holds or service ends** (the Planner's ruling of
            // 2026-10-09): a death's fault that cannot be authored ends
            // service before the organ is torn down, so the run never serves
            // on with the record of it missing.
            // **The worker kills `tools/` and waits a full bound from its
            // own kill** (`weaver-admin-Spec` 6.1, the gate dies while
            // serving), the account naming what that came to, and a `tools/`
            // that will not empty, or a kill not delivered, ends service.
            Response::GateFaultServeOn => {
                let last_word = run.gate.as_ref().and_then(|gate| gate.last_word.take());
                run.shell_con_lost |= says_shell_con_lost(last_word.as_deref());
                let contained = contain_at_gate_death(run, death_context(run));
                let pid = run.gate.as_ref().map(|gate| gate.pid);
                if !author_death(run, "gate", pid, last_word, contained) {
                    return Err(ChannelFault::Closed);
                }
                if let Some(gate) = run.gate.take() {
                    drop(gate.channel);
                    reap_by(gate.pid, lower_window());
                }
                if ends_service(contained) || lost_while_serving(run, death_context(run)) {
                    return Err(ChannelFault::Closed);
                }
            }
            Response::SpuFaultServeOnRefuseLater | Response::SpuFaultRetriedReleaseUnconfirmed => {
                let last_word = run.spu.as_ref().and_then(|spu| spu.last_word.take());
                let pid = run.spu.as_ref().map(|spu| spu.pid);
                if !author_death(run, "spu", pid, last_word, None) {
                    return Err(ChannelFault::Closed);
                }
                if let Some(spu) = run.spu.take() {
                    let pid = spu.pid;
                    drop(spu);
                    reap_by(pid, lower_window());
                }
            }
            // A cell of a turn or a leave in flight: not reachable from the
            // serve loop's wake, the turn and the leave meeting their organs'
            // deaths themselves.
            _ => self.unwind_if_entered(
                weaver_types::FaultCase::OrganDeathObserved,
                &ChannelFault::Closed,
            ),
        }
        Ok(())
    }

    /// **The graceful leave's wind-down turn** (`weaver-admin-Spec` 3.0,
    /// graceful step 3), run after the drain and before the lower: one turn
    /// asking the model for where the work stands, on a serving run with a
    /// model resident. A diagnostic binding has no turn to run and takes
    /// none, and a leave retried from S9 took its own before its lower. The seat is granted as a frame's is, without the gate (drained,
    /// so a call is never sent) and without the ear. Returns whether the SPU
    /// died in it (A) or its declared bound passed (S5 x a bound passes),
    /// either of which turns the leave forced; a loss no organ's hang-up
    /// explains ends service, as a frame's turn's does.
    fn wind_down(&mut self, held: &mut Option<PendingLeave>) -> Result<(), ChannelFault> {
        let ChannelState::Entered(run) = &mut self.state else {
            return Ok(());
        };
        // **Once, before the lower**: a leave retried from S9, its gate
        // lowered by the leave that stopped, wound down then.
        // **A run that plays on winds nothing down**: the turn writes where the
        // work stands into state, and this run leaves none.
        if run.diagnostic.is_some() || run.gate_lowered || run.play_on.is_some() {
            return Ok(());
        }
        let Some(spu) = run.spu.as_ref() else {
            return Ok(());
        };
        let wind_down_bound = run.wind_down_bound;
        let Some(leave) = held.as_mut() else {
            return Ok(());
        };
        let cause = leave.cause;
        // S5, only where the wind-down runs: a diagnostic binding, a leave
        // retried from S9 and a run with no SPU never stand there.
        leave.progress.step = crate::lifecycle_table::LeaveStep::WindingDown;
        // The drain is done: its deadline bounds nothing here.
        leave.drain_deadline = None;
        // **The wind-down hears the listener** beside its generation: a dial
        // lands in this slot, and a join turns the lent leave forced and
        // cancels the generation (S5 x force-unload).
        let mut dialed: Option<OrganChannel> = None;
        // **The gate is lent to be watched**: a call the wind-down asks is
        // never sent, and a gate dying in it turns the leave forced at that
        // moment (S5 x the gate dies).
        let gate_port = run.gate.as_ref().map(|gate| crate::engine::GatePort {
            channel: &gate.channel,
            ordinal: &mut run.gate_ordinal,
            held: &mut run.held_frames,
            tools: run.tools.as_ref(),
            shell_con: run.shell_con.as_ref(),
            contained: Some(&mut run.gate_contained),
            granted: gate.granted,
            called: Some(&mut run.files_dirty),
            now: &std::time::Instant::now,
        });
        let mut ports = crate::engine::Ports::grant(
            &spu.decode,
            &run.author,
            &mut run.recorder,
            &mut run.turn_ordinal,
            &mut run.turn_in_flight,
            &run.load,
            None,
            &self.coordination,
            Some(&mut dialed),
            gate_port,
            run.state.as_mut(),
            run.classify.as_ref().map(|arm| &arm.channel),
            &mut run.contexts,
            &mut run.pressure_reported,
            run.seated,
            run.turn_context,
            run.carried,
        );
        ports.hold_leave(held, None);
        let (ran, _) = ports.wind_down(deadline_after(wind_down_bound), cause);
        drop(ports);
        let leave = held.as_mut().expect("the leave lent back");
        // A dial the turn accepted and did not take is heard now.
        if let Some(connection) = dialed {
            hear_dial(connection, leave, false, run.recorder.failed());
        }
        match ran {
            Err(crate::engine::TurnError::ChannelLost) if !organ_hung_up(run) => {
                Err(ChannelFault::Closed)
            }
            Err(crate::engine::TurnError::ChannelLost) => {
                // The wind-down is the leave's: nothing waits on `tools/`.
                close_turn_on_death(run, crate::tools_cgroup::Context::Leave)?;
                if wind_down_cannot_run(run) {
                    leave.progress.leave = crate::lifecycle_table::Leave::Forced;
                }
                Ok(())
            }
            // The turn closed, completed or stopped, its close authored by
            // the engine; a bound or a join that cut it turned the lent leave
            // forced there.
            _ => Ok(()),
        }
    }

    /// **Carries out a leave**, directed at rest or held from a turn (3.0,
    /// S2 and S3 x unload and x force-unload), answering it on the connection
    /// and exchange it came on, and every join it held the same.
    ///
    /// **Every wait of the leave hears the coordination listener**
    /// (`weaver-coordinator-Spec` section 6): the drain's wait polls it beside
    /// the gate and the wind-down's beside its generation, so a force joins
    /// at once where the wait is unbounded; the lower and the save point's
    /// legs, each bounded, are followed by a sweep of the backlog before
    /// their outcome is read, so a join heard while they ran turns a missed
    /// leg forced rather than stopping in S9. **S7 runs the seal's steps**
    /// (`weaver-admin-Spec` section 3, the seal): the pathname unlinked, the
    /// backlog swept into held joins, the release, `unload`, the writer's
    /// drain, and only then the same answer to the leave's dialer and every
    /// held join.
    fn carry_out_leave(&mut self, leave: PendingLeave) -> Result<Option<Outcome>, ChannelFault> {
        use crate::lifecycle_table::{Leave, LeaveStep};
        let cause = leave.cause;
        let rollback = leave.rollback;
        let mut leave = leave;
        // **A rollback is forced** (3.0, S1 x `Leave`), whatever its wire
        // `forced` says: no wind-down, `unload` and `Left` forced.
        if rollback {
            leave.progress.leave = Leave::Forced;
        }
        let mut held = Some(leave);
        // **Ruling (A) where the leave is carried out**: a leave held from a
        // turn meets the run as the turn left it, its gate or SPU perhaps
        // gone since the leave arrived; a serving run with no gate a leave
        // lowered, or no SPU, carries it out forced.
        if let ChannelState::Entered(run) = &self.state
            && run.lost_an_organ()
            && let Some(leave) = held.as_mut()
        {
            leave.progress.leave = Leave::Forced;
        }
        let forced_now = |held: &Option<PendingLeave>| {
            held.as_ref()
                .is_some_and(|l| l.progress.leave == Leave::Forced)
        };
        // **The graceful leave drains, then winds down** (`weaver-admin-Spec`
        // 3.0, graceful steps 2 and 3): the gate is quiesced and every
        // request it had admitted, or this loop held behind the turn, is
        // refused `Unloading` on its own exchange, its connection standing;
        // then the wind-down turn runs. A forced leave and a rollback lower
        // at once. **A declared bound passing, or a join, turns the leave
        // forced from where it stands** (S4 and S5 x a bound passes and x
        // force-unload): past the drain, the wind-down is skipped.
        if let ChannelState::Entered(run) = &mut self.state {
            run.recorder.leaving();
        }
        if !forced_now(&held)
            && !rollback
            && let ChannelState::Entered(run) = &mut self.state
        {
            drain_gate(run, &self.coordination, held.as_mut().expect("the leave"));
            // **No wind-down follows a fork** (section 6.3): no context of the
            // real run's stands to run it in.
            let forked = run.fork.is_some();
            // **No wind-down over a latched record** (#116): its turn would
            // run a generation past a record already missing an event; the
            // leave goes on to its seal, which refuses.
            if !forced_now(&held) && !forked && !run.recorder.failed() {
                self.wind_down(&mut held)?;
            }
        }
        let ChannelState::Entered(run) = &mut self.state else {
            answer_all(
                held.as_ref().expect("the leave"),
                Err(LifecycleRefusal::OutOfOrder),
                false,
            );
            return Ok(None);
        };
        // **A fork is cut first** (section 6.3), so all that follows is the
        // real run's.
        run.cut_fork();
        run.recorder.leaving();
        // **The gate is lowered before the leave's save point is
        // taken** (Codex on #94, round 12), per Spec section 6: a
        // turn the gate admitted while the snapshot ran would be
        // dropped at the lower with no record and no answer, so no
        // new work crosses the at-rest boundary once the leave has
        // begun; a lower that refuses is remembered and the leave
        // names it as its first refusal, the unwind running whole.
        // A leave refused at its save point leaves the run entered
        // at rest with the gate lowered, the retry or the force
        // finding it so. **The shared deadline runs from the lower's
        // start** (`weaver-coordinator-Spec` section 6).
        // **One anchor per leave**: the interrupt's instant where the turn
        // that held this leave interrupted its call, else the lower's start.
        let anchor = run
            .leave_anchor
            .take()
            .unwrap_or_else(std::time::Instant::now);
        run.lower_anchor = Some(anchor);
        let shared = shared_deadline(anchor, run.files_granted);
        held.as_mut().expect("the leave").progress.step = LeaveStep::Lowering;
        // A gate that died in the wind-down, or before the lower, is met here.
        {
            use std::os::fd::AsFd;
            if run
                .gate
                .as_ref()
                .is_some_and(|gate| hung_up(gate.channel.as_fd()))
            {
                gate_died_in_leave(run, held.as_mut().expect("the leave"));
            }
        }
        let (lowered, died) = lower_gate(run, shared);
        stop_loop(run, shared);
        if died {
            held.as_mut().expect("the leave").progress.leave = Leave::Forced;
        }
        // **What the rules landed, before the leave's save point**
        // (`weaver-coordinator-Spec` section 4): the turnless lines since the
        // last turn, and a missed answer's, a rollback's leave included.
        record_filtered(run, has_room);
        let latched = run.recorder.failed();
        hear_dials(
            &self.coordination,
            held.as_mut().expect("the leave"),
            false,
            latched,
        );
        // **The leave's save point first, and the leave does not
        // complete without it**, per Spec section 6 on the operator's
        // ruling of 2026-10-06 on #1 (A3.0 item 6). **Every leave takes its
        // save point but a load's rollback** (3.0: `forced` no longer means
        // lost, and a rollback is a run that never served). A missed leg is
        // decided by the lifecycle table (S6 x a missed leg), after the
        // sweep, so a join heard while the legs ran has turned the leave
        // forced: a leave that stayed graceful stops in S9, refused naming
        // the leg; a forced one records the miss as a refusal of the leave
        // and comes down with no save point.
        // **A run that plays on takes none either** (`weaver-admin-operator-contract`
        // section 8.21.1): the agent's line of save points goes on from where
        // it was.
        let save_point = if rollback || run.play_on.is_some() {
            None
        } else {
            held.as_mut().expect("the leave").progress.step = LeaveStep::Saving;
            let taken = take_save_point(run, Some(cause));
            // A lost state always refuses the save point, so a leave says the
            // loss here, before the refusal. A rollback asks for none.
            if taken.is_err() {
                report_state_lost(run, has_room);
            }
            let latched = run.recorder.failed();
            hear_dials(
                &self.coordination,
                held.as_mut().expect("the leave"),
                false,
                latched,
            );
            match taken {
                Ok(report) => report,
                Err(missed) => {
                    use crate::lifecycle_table::{Event, Position, Response, respond};
                    // **A lost shell-con turns the leave forced**: the files
                    // are gone, so no retry could save them.
                    if run.shell_con_lost {
                        held.as_mut().expect("the leave").progress.leave = Leave::Forced;
                    }
                    let leave = held.as_ref().expect("the leave").progress.leave;
                    let refusal = LifecycleRefusal::SavePointNotTaken { missed };
                    match respond(Position::S6(leave), Event::LegMissed) {
                        Response::ForcedMissToS7 => {
                            author_refusal_on(
                                run,
                                weaver_types::LifecycleAsk::Leave,
                                &refusal,
                                None,
                            );
                            None
                        }
                        // `StopInS9`, the one other answer to a missed leg.
                        // The lower's refusal is carried to the leave that
                        // completes the unwind (#140, S15).
                        _ => {
                            run.lower_refusal = lowered;
                            let latched = run.recorder.failed();
                            answer_all(held.as_ref().expect("the leave"), Err(refusal), latched);
                            return Ok(None);
                        }
                    }
                }
            }
        };
        // **S7, the seal** (`weaver-admin-Spec` section 3): the outcome
        // fixed, the pathname unlinked so no new dial reaches this worker,
        // and the backlog swept into held joins, each answered the `Left` as
        // it stands and naming nothing.
        self.coordination.unlink();
        let mut leave = held.take().expect("the leave");
        leave.progress.step = LeaveStep::Releasing;
        let latched = run.recorder.failed();
        hear_dials(&self.coordination, &mut leave, true, latched);
        let forced = leave.progress.leave == Leave::Forced;
        // **No state to keep**: a diagnostic binding, or a serving run
        // with no member seam (`weaver-types-Spec` section 4.2,
        // `Left.no_state`).
        let no_state =
            run.recorder.serving().is_none() || run.state.is_none() || run.play_on.is_some();
        let mut run = match std::mem::replace(&mut self.state, ChannelState::Left) {
            ChannelState::Entered(run) => *run,
            // Unreachable: the match arm above proved the position.
            other => {
                self.state = other;
                return Err(ChannelFault::Undecodable);
            }
        };
        let fork_cut = run.fork_cut.take();
        let left = leave_after(
            &mut run,
            Some(cause),
            forced,
            leave.forced_by,
            lowered,
            shared,
        )
        // `forced` is the leave's state at its end (I2).
        .map(|()| LifecycleAnswer::Left {
            save_point,
            forced,
            no_state,
            fork_cut,
        });
        // Everything admitted did not reach the stream where the release
        // refused, so the answer says so rather than claiming a clean close.
        answer_all(&leave, left, run.recorder.failed());
        Ok(Some(Outcome::Left))
    }

    /// **The leave a turn held, carried out after the turn** (3.0, S3 x
    /// unload): the turn closed and its dialer was answered, so the leave
    /// proceeds on admin's connection, which the turn kept open.
    fn carry_out_held_leave(&mut self) -> Result<Option<Outcome>, ChannelFault> {
        let ChannelState::Entered(run) = &mut self.state else {
            return Ok(None);
        };
        let Some(held) = run.leave.take() else {
            return Ok(None);
        };
        self.carry_out_leave(held)
    }

    /// Unwinds a standing run, for a path that ends service without a
    /// leave, and records why before it does. A worker that dies seconds
    /// after a fault with no fault event in the stream is the record gap
    /// issue #221 filed: the stream is the program's one fault carrier,
    /// and a silent death lies by omission. The case is the caller's,
    /// because the site that met the fault knows which party it lost, and
    /// the account carries the fault's own spelling.
    fn unwind_if_entered(&mut self, case: weaver_types::FaultCase, fault: &ChannelFault) {
        if let ChannelState::Entered(run) = std::mem::replace(&mut self.state, ChannelState::Left) {
            let mut run = *run;
            // A fork ends by the cut, so that the real run says why it ends.
            run.cut_fork();
            // **A latched record names itself** (#116): service ending on a
            // record missing an event is `StreamWriteFailed`, whichever
            // reader met it, the account carrying the fault the reader
            // returned.
            let case = if run.recorder.failed() {
                weaver_types::FaultCase::StreamWriteFailed
            } else {
                case
            };
            let turn = run.turn_in_flight.clone();
            let mut account = serde_json::json!({
                "organ": "coordinator",
                "service-ended": format!("{fault:?}"),
            });
            // **The dead organ's last word rides the account**, per
            // `weaver-coordinator-Spec` section 2.2: present where an organ
            // spoke a line that parses, absent otherwise - garble is the
            // journal's to keep, carried there by the tee.
            let mut words = serde_json::Map::new();
            for (name, spoken) in [
                ("spu", run.spu.as_ref().map(|a| a.last_word.take())),
                ("gate", run.gate.as_ref().map(|a| a.last_word.take())),
                (
                    "classify",
                    run.classify.as_ref().map(|a| a.last_word.take()),
                ),
            ] {
                if let Some(Some(line)) = spoken {
                    let value =
                        serde_json::from_str(&line).unwrap_or(serde_json::Value::String(line));
                    words.insert(name.to_string(), value);
                }
            }
            if let Some(spoken) = consults::last_words(&run) {
                words.insert("consults".to_string(), spoken);
            }
            if !words.is_empty() {
                account["last_word"] = serde_json::Value::Object(words);
            }
            // How each organ found gone ended, under its name.
            let mut ended = serde_json::Map::new();
            for (name, pid) in gone(&run) {
                let mut how = serde_json::json!({});
                crate::ending::tell(&mut how, pid);
                if how.as_object().is_some_and(|how| !how.is_empty()) {
                    ended.insert(name.to_string(), how);
                }
            }
            if !ended.is_empty() {
                account["ended"] = serde_json::Value::Object(ended);
            }
            let account = account.to_string();
            // Best-effort: service is already ending here, so a failure has nothing left
            // to end.
            let _ = run.author.author_fault(
                &mut run.recorder,
                Subsystem::Coordinator,
                turn.as_ref(),
                &crate::authorship::harness_report(case, &account),
            );
            // The worker unwinds itself, so no leave asked and the unload
            // carries no cause.
            // No admin waits on an unwind, so its refusal has no one to reach.
            let _ = leave(&mut run, None, false);
        }
    }

    /// The serial service's one step. Returns `Some(outcome)` when service
    /// ends. The exchange the directive opened is carried through, because an
    /// answer closes the exchange the directive named rather than one this
    /// crate invents.
    #[cfg(test)]
    fn dispatch_on(
        &mut self,
        connection: &OrganChannel,
        exchange: ExchangeId,
        directive: LifecycleDirective,
        sink: Option<OwnedFd>,
        state_end: Option<OwnedFd>,
    ) -> Result<Option<Outcome>, ChannelFault> {
        self.dispatch_handed(
            connection,
            exchange,
            directive,
            sink,
            state_end,
            None,
            [None, None],
        )
    }

    /// [`Self::dispatch_on`] with the third to fifth descriptors the message
    /// carried (`weaver-admin-coordinator-contract` section 3): a state-form
    /// seed's entries memfd, which only a `Seeding` enter reads, the laid
    /// schema's memfd where the enter names `schema`, and the act records'
    /// memfd, the last descriptor present where the enter names `acts`. Under
    /// every other directive and binding they are closed unread, as a surplus
    /// descriptor always was.
    #[allow(clippy::too_many_arguments)]
    fn dispatch_handed(
        &mut self,
        connection: &OrganChannel,
        exchange: ExchangeId,
        directive: LifecycleDirective,
        sink: Option<OwnedFd>,
        state_end: Option<OwnedFd>,
        entries: Option<OwnedFd>,
        later: [Option<OwnedFd>; 2],
    ) -> Result<Option<Outcome>, ChannelFault> {
        match (&mut self.state, directive) {
            (ChannelState::BeforeEnter, LifecycleDirective::Enter { payload }) => {
                // **A diagnostic enter naming `acts` is refused before
                // anything** (`weaver-coordinator-Spec` section 6.1), inside the
                // enter, and its descriptors past the sink are closed unread.
                if matches!(payload.binding, weaver_types::EnterBinding::Diagnostic) {
                    let handed = take_diagnostic_descriptors(
                        payload.replay.is_some(),
                        state_end,
                        entries,
                        later,
                    );
                    return self
                        .enter_diagnostic_managed(connection, exchange, *payload, sink, handed);
                }
                let handed = take_named_memfds(
                    payload.schema.is_some(),
                    payload.acts.is_some(),
                    payload.replay.is_some(),
                    state_end,
                    entries,
                    later,
                );
                match self.enter_handed(*payload, sink, handed) {
                    Ok(mut run) => {
                        if let Some(seat) = run.diagnostic.as_mut() {
                            seat.admitted = true;
                        }
                        self.state = ChannelState::Entered(Box::new(run));
                        self.answer(connection, &exchange, LifecycleAnswer::Ready)?;
                    }
                    Err(EnterFailure::BeforeLoad(refusal)) => {
                        // Nothing was authored and nothing stood up, so the
                        // stream is clean and the position holds.
                        self.refuse(connection, &exchange, refusal)?;
                    }
                    Err(EnterFailure::AfterLoad(mut run, refusal)) => {
                        // Serving records the refusal before answering.
                        // Diagnostic Enter records nothing (Diagnostic Spec
                        // 3.2); its retained children are rollback custody,
                        // with no admitted replay seat or open bracket.
                        author_lifecycle_refusal(&mut run, &refusal);
                        // Retain what stood for Leave to unwind. Dropping the
                        // partial run here would orphan its children.
                        self.state = ChannelState::Entered(run);
                        self.refuse(connection, &exchange, refusal)?;
                    }
                }
                Ok(None)
            }
            // A rollback is told by the directive's `rollback`, never by the
            // position (`weaver-coordinator-Spec` section 6, the rollback's row).
            (
                ChannelState::Entered(run),
                LifecycleDirective::Leave {
                    cause,
                    forced,
                    rollback,
                },
            ) => {
                // **A leave is never refused for activity**: mid-turn the
                // engine holds it. A turn still standing here is one whose
                // close could not be authored, the record having failed, so
                // service ends and no `Left` is answered over it (I2).
                if run.turn_in_flight.is_some() {
                    return Err(ChannelFault::Closed);
                }
                // Traffic the gate sent and this loop has not taken is met by
                // the graceful leave's drain, refused `Unloading` (3.0,
                // graceful step 2), and by the forced lower, recorded refused.
                // **Ruling (A) at the leave's arrival**: a graceful leave
                // directed with the SPU dead, or a serving run's gate gone
                // without a leave having lowered it, starts forced from where
                // it stands, the graceful caller's cause kept.
                use crate::lifecycle_table::{Leave, LeaveProgress, LeaveStep, leave_on_arrival};
                let dead = run.lost_an_organ();
                let directed = if forced {
                    Leave::Forced
                } else {
                    Leave::Graceful
                };
                // The drain's bound runs from the leave's arrival, and the
                // leave holds its dialer's connection as a held leave does.
                let leave = PendingLeave {
                    connection: connection.try_clone()?,
                    exchange,
                    cause,
                    rollback,
                    forced_by: None,
                    progress: LeaveProgress {
                        directed,
                        leave: leave_on_arrival(directed, dead),
                        step: LeaveStep::Draining,
                    },
                    drain_deadline: deadline_after(run.drain_bound),
                    joins: Vec::new(),
                };
                self.carry_out_leave(leave)
            }
            // **Observe answers from any position and authors nothing**, per
            // `weaver-admin-coordinator-contract` section 3 as of 2026-09-04: the
            // state is a read of whether a turn key stands, the facts are
            // held on the run, and the left position answers rather than
            // refuses because an observation is not an act.
            (ChannelState::BeforeEnter, LifecycleDirective::Observe)
            | (ChannelState::Left, LifecycleDirective::Observe) => {
                self.answer(
                    connection,
                    &exchange,
                    LifecycleAnswer::State {
                        plan: None,
                        state: weaver_types::AgentState::Unloaded,
                        load: None,
                        constituents: Vec::new(),
                        replay: None,
                        changes: None,
                        fork: None,
                    },
                )?;
                Ok(None)
            }
            (ChannelState::Entered(run), LifecycleDirective::Observe) => {
                let state = if run.turn_in_flight.is_some() {
                    weaver_types::AgentState::Active
                } else {
                    weaver_types::AgentState::Idle
                };
                let load = run.shown_load();
                let fork = run.fork_standing();
                let replay = run
                    .play_on
                    .as_ref()
                    .filter(|_| fork.is_none())
                    .map(feed::PlayOn::standing);
                // **No turn waits for this figure**: it is asked between
                // turns alone, and a member that does not answer leaves it out.
                let changes = match state {
                    // The figure is the real run's, which writes nothing now.
                    weaver_types::AgentState::Idle if fork.is_none() => run
                        .state
                        .as_mut()
                        .and_then(crate::state::StateSeam::ask_behind)
                        .map(Box::new),
                    _ => None,
                };
                self.answer(
                    connection,
                    &exchange,
                    LifecycleAnswer::State {
                        plan: None,
                        state,
                        load: Some(Box::new(load)),
                        constituents: Vec::new(),
                        replay,
                        changes,
                        fork,
                    },
                )?;
                Ok(None)
            }
            // **A save point on demand**, admin's `save-point` verb, per Spec
            // section 6: at rest only, the same four legs and the same event
            // as the leave's, answered with the report admin's manifest
            // records, or refused naming the leg that missed.
            (ChannelState::Entered(run), LifecycleDirective::SavePoint { cause }) => {
                if run.turn_in_flight.is_some() {
                    self.refuse(connection, &exchange, LifecycleRefusal::ActivityNotAtRest)?;
                    return Ok(None);
                }
                if run.play_on.is_some() {
                    self.refuse(connection, &exchange, LifecycleRefusal::OutOfOrder)?;
                    return Ok(None);
                }
                match take_save_point(run, Some(cause)) {
                    Ok(Some(report)) => {
                        self.answer(
                            connection,
                            &exchange,
                            LifecycleAnswer::SavePointTaken { report },
                        )?;
                    }
                    // **A run that takes no save point refuses the demand
                    // as out of order**, per Spec section 6: a diagnostic
                    // binding, or a serving run with no member seam, has no
                    // member to ask, and calling a healthy member dead would
                    // misreport it.
                    Ok(None) => {
                        self.refuse(connection, &exchange, LifecycleRefusal::OutOfOrder)?;
                    }
                    Err(missed) => {
                        // **A lowered gate is watched by nothing**, so a
                        // shell-con lost at its save ends service here; a
                        // raised one ends it at its hang-up's wake.
                        let ends = run.shell_con_lost && run.gate.is_none();
                        self.refuse(
                            connection,
                            &exchange,
                            LifecycleRefusal::SavePointNotTaken { missed },
                        )?;
                        if ends {
                            return Err(ChannelFault::Closed);
                        }
                    }
                }
                Ok(None)
            }
            (ChannelState::Entered(run), LifecycleDirective::Stop { cause }) => {
                // Announce after record: the turn's close event is placed with
                // the stop reason, and only then does the answer carry
                // TurnAborted.
                let answer = match run.turn_in_flight.take() {
                    Some(turn) => {
                        // Latched on a failure (#116): the answer below reads the latch
                        // before `TurnAborted` is announced.
                        let _ = run.author.author(
                            &mut run.recorder,
                            Kind::TurnClosed,
                            Subsystem::Coordinator,
                            Some(&turn),
                            Some(Payload::TurnClosed(weaver_trace::TurnClosed {
                                close: TurnClose::Stopped {
                                    reason: weaver_trace::StopReason::Directive,
                                    cause: Some(crate::engine::trace_cause(cause)),
                                },
                                exchange: run
                                    .line_exchange
                                    .as_ref()
                                    .and_then(crate::authorship::crossing),
                            })),
                        );
                        LifecycleAnswer::TurnAborted {
                            turn: TurnKey(turn.0.clone()),
                        }
                    }
                    // A stop at rest is a clean close and not a refusal.
                    None => LifecycleAnswer::AtRest,
                };
                self.answer(connection, &exchange, answer)?;
                Ok(None)
            }
            // **A held turn's answer finds no hold** (`weaver-admin-coordinator-contract`
            // section 3, the seventh exchange, its "Not held" row): no loop
            // holds a turn until the loop children of
            // `state-management-spec-15` (D4b), so an entered run answers
            // `NotHeld` naming the answer's run and turn, authoring nothing.
            // A channel's conversation (the eighth exchange) falls to the
            // arm below until then, `OutOfOrder`, which admin keeps as
            // `next_load`: a serving run's turns name no conversation yet.
            (ChannelState::Entered(_), LifecycleDirective::HeldTurn { run, turn, .. }) => {
                self.refuse(
                    connection,
                    &exchange,
                    LifecycleRefusal::NotHeld { run, turn },
                )?;
                Ok(None)
            }
            // **A fork beside the run, and its end** (section 6.3).
            (
                ChannelState::Entered(_),
                LifecycleDirective::Fork {
                    cause,
                    run,
                    replay,
                    lineage,
                },
            ) => {
                let asked = fork::Asked {
                    cause,
                    run,
                    replay: *replay,
                    lineage,
                };
                let descriptors = fork::Descriptors {
                    sink,
                    streams: state_end,
                    save_point: entries,
                };
                self.fork(connection, &exchange, asked, descriptors)?;
                Ok(None)
            }
            (ChannelState::Entered(run), LifecycleDirective::EndFork) => {
                if run.turn_in_flight.is_some() {
                    self.refuse(connection, &exchange, LifecycleRefusal::ActivityNotAtRest)?;
                } else {
                    self.answer_end_fork(connection, &exchange)?;
                }
                Ok(None)
            }
            // Every other pairing is out of order for the position. The left
            // position is terminal, so a directive of any kind arriving after
            // a leave answers the same refusal.
            _ => {
                self.refuse(connection, &exchange, LifecycleRefusal::OutOfOrder)?;
                Ok(None)
            }
        }
    }

    /// Enter runs the charter's steps in order, and the answer is the
    /// aggregate. The fan-out's extent follows the match on the payload's
    /// binding, per `weaver-coordinator-Spec` section 3: the serving case runs
    /// the whole walk and the diagnostic case ends it at the SPU's
    /// confirmation, forking no gate.
    #[cfg(test)]
    fn enter(
        &mut self,
        payload: weaver_types::EnterPayload,
        sink: Option<OwnedFd>,
        state_end: Option<OwnedFd>,
    ) -> Result<Run, EnterFailure> {
        let handed = Handed {
            state_end,
            ..Handed::default()
        };
        self.enter_with_setup(payload, sink, handed, None)
    }

    /// [`Self::enter`] with every descriptor past the sink, a state-form
    /// seed's entries memfd, the laid schema's and the act records' among
    /// them (`weaver-admin-coordinator-contract` section 3).
    fn enter_handed(
        &mut self,
        payload: weaver_types::EnterPayload,
        sink: Option<OwnedFd>,
        handed: Handed,
    ) -> Result<Run, EnterFailure> {
        self.enter_with_setup(payload, sink, handed, None)
    }

    fn enter_with_setup(
        &self,
        payload: weaver_types::EnterPayload,
        sink: Option<OwnedFd>,
        handed: Handed,
        mut setup: Option<&mut diagnostic_setup::Setup<'_>>,
    ) -> Result<Run, EnterFailure> {
        let Handed {
            state_end,
            entries: entries_memfd,
            schema: schema_memfd,
            acts: acts_memfd,
            replay: replay_memfd,
        } = handed;
        let state_member = state_end.is_some();
        // **The SPU instruction agrees with the binding**, per
        // `weaver-types-Spec` section 4.2: absent under `Seeding` alone, and
        // an enter where it does not is refused before anything is taken.
        if !payload.well_formed() {
            return Err(EnterFailure::BeforeLoad(LifecycleRefusal::Malformed));
        }
        // **A replay's stream is judged before anything is authored**
        // (`weaver-coordinator-Spec` section 6.1), by admin's own judgment of
        // it again over the bytes that arrived. One that fails refuses the
        // enter, and a memfd no enter names is closed unread.
        let held_replay = match &payload.replay {
            None => None,
            Some(named) => {
                let judged = replay_memfd
                    .as_ref()
                    .ok_or_else(|| "the enter names a replay and carries no memfd".to_string())
                    .and_then(|memfd| {
                        judge_replay_memfd(memfd, named, &payload.session.0, HandedTo::Enter)
                    });
                match judged {
                    Ok(held) => Some(held),
                    Err(why) => {
                        eprintln!(
                            "{}",
                            serde_json::json!({"organ": "coordinator", "refusal": "replay-stream", "why": why})
                        );
                        return Err(EnterFailure::BeforeLoad(LifecycleRefusal::Malformed));
                    }
                }
            }
        };
        drop(replay_memfd);
        // **A run that plays on is a serving run** whose stream is fed after
        // `Ready` and before its gate stands (`weaver-coordinator-Spec` section
        // 6.1); a replay alone is the diagnostic seat's.
        let (held_replay, played) = match held_replay {
            Some(held) if held.named.go_on.is_some() => (None, Some(held)),
            other => (other, None),
        };
        if let Some(refusal) = consults::refused(&payload, played.is_some()) {
            return Err(EnterFailure::BeforeLoad(refusal));
        }
        // **Admin's queued act records are judged before anything is
        // authored** (`weaver-coordinator-Spec` section 6.1): a diagnostic enter
        // naming `acts` is refused, and where a serving or `Seeding` enter
        // names them, the memfd stands, its count and size are within their
        // bounds before it is read, and its seals, digest, count and every
        // record hold. Any that fails refuses the enter before `load`. A memfd
        // no enter names is closed unread.
        let handed_acts = match &payload.acts {
            None => None,
            Some(named) => {
                let judged = match acts_memfd.as_ref() {
                    _ if matches!(payload.binding, weaver_types::EnterBinding::Diagnostic) => {
                        Err("a diagnostic enter names acts".to_string())
                    }
                    None => Err("the enter names acts and carries no memfd".to_string()),
                    Some(memfd) => judge_acts_memfd(memfd, named),
                };
                match judged {
                    Ok(records) => Some(records),
                    Err(why) => {
                        eprintln!(
                            "{}",
                            serde_json::json!({"organ": "coordinator", "refusal": "admin-acts", "why": why})
                        );
                        return Err(EnterFailure::BeforeLoad(LifecycleRefusal::Malformed));
                    }
                }
            }
        };
        drop(acts_memfd);
        // **The laid schema is judged before anything is authored**
        // (`weaver-coordinator-Spec` section 6.1): a diagnostic enter naming
        // `schema` is refused, and where a serving or `Seeding` enter names
        // it, the memfd stands, its named count and size are within 65536
        // bytes before it is read, and its seals, count and digest hold. Any
        // that fails refuses the enter before `load`. A memfd no enter names
        // is closed unread.
        let laid_schema = match &payload.schema {
            None => None,
            Some(named) => {
                let judged = match schema_memfd.as_ref() {
                    _ if matches!(payload.binding, weaver_types::EnterBinding::Diagnostic) => {
                        Err("a diagnostic enter names a schema".to_string())
                    }
                    None => Err("the enter names a schema and carries no memfd".to_string()),
                    Some(memfd) => judge_schema_memfd(memfd, named),
                };
                match judged {
                    Ok(bytes) => Some(weaver_trace::LaidSchema {
                        sha256: named.sha256.clone(),
                        bytes,
                    }),
                    Err(why) => {
                        eprintln!(
                            "{}",
                            serde_json::json!({"organ": "coordinator", "refusal": "laid-schema", "why": why})
                        );
                        return Err(EnterFailure::BeforeLoad(LifecycleRefusal::Malformed));
                    }
                }
            }
        };
        drop(schema_memfd);
        // **Each rule's kind, judged as the enter carries it**
        // (`weaver-coordinator-Spec` section 6.1): the election's `carried` holds
        // an entry for each kind a rule names, and one naming no kind of the
        // trace's vocabulary would stand a rule that silently matches
        // nothing. The parse judged it against the floor's `TRACE_KINDS`, and
        // this is the backstop where the two lists could part.
        if let Some(unknown) = payload
            .state_election
            .carried
            .iter()
            .find(|carried| Kind::named(&carried.kind).is_none())
        {
            let why = format!(
                "the election carries `{}` for a rule, which is no kind of the trace",
                unknown.kind
            );
            eprintln!(
                "{}",
                serde_json::json!({"organ": "coordinator", "refusal": "rule-kind", "why": why})
            );
            return Err(EnterFailure::BeforeLoad(LifecycleRefusal::Malformed));
        }
        // **A `Seeding` run's prompt is judged before anything is
        // authored**, per `weaver-coordinator-Spec` section 6.1: the text not
        // empty, holding no control character but tab, line feed and
        // carriage return (a NUL included), within 32768 bytes escaped
        // (#743), and its `identity` answer within the state seam's bound,
        // so a prompt the next load cannot seat never enters state. Admin
        // judged it first; this is the harness's own judgment of what it
        // authors. Within the escaped bound the identity bound cannot be
        // reached, and it stays as the seam's own. It names no lineage, since
        // the run restores no save point. **A tables-form enter carries no
        // prompt** (`weaver-admin-coordinator-contract` section 3): it names the
        // lineage it restores and the nine tables' rows as its entries.
        let seeding_run = matches!(payload.binding, weaver_types::EnterBinding::Seeding { .. });
        let seeding = match &payload.binding {
            weaver_types::EnterBinding::Seeding {
                prompt: Some(prompt),
                ..
            } => Some(prompt.clone()),
            _ => None,
        };
        let tables_form = seeding_run && seeding.is_none();
        if tables_form {
            let why = match &payload.binding {
                _ if payload.restore.is_none() => Some("a tables-form run names no lineage"),
                weaver_types::EnterBinding::Seeding { entries: None, .. } => {
                    Some("a tables-form run names no entries")
                }
                _ => None,
            };
            if let Some(why) = why {
                eprintln!(
                    "{}",
                    serde_json::json!({"organ": "coordinator", "refusal": "seeding-tables", "why": why})
                );
                return Err(EnterFailure::BeforeLoad(LifecycleRefusal::Malformed));
            }
        }
        if let Some(prompt) = seeding.as_ref() {
            let message = seeding_message(prompt);
            let rendered = serde_json::to_string(&message).map_or(usize::MAX, |json| json.len());
            let cost =
                crate::state::identity_entry_cost(rendered, &payload.session.0, &payload.run.0);
            let why = if prompt.is_empty() {
                Some("the prompt is empty".to_string())
            } else if let Some(c) = prompt.chars().find(|c| !weaver_types::prompt_admits(*c)) {
                Some(format!(
                    "the prompt holds the control character U+{:04X}",
                    c as u32
                ))
            } else if weaver_types::prompt_escaped_length(prompt) > SEEDING_PROMPT_BOUND {
                Some(format!(
                    "the prompt is {} bytes escaped, past {SEEDING_PROMPT_BOUND}",
                    weaver_types::prompt_escaped_length(prompt)
                ))
            } else if cost.saturating_add(crate::state::ANSWER_FRAME_BYTES)
                > crate::state::ANSWER_BOUND_BYTES
            {
                Some(format!(
                    "the prompt's identity answer would pass the state seam's bound of {} octets",
                    crate::state::ANSWER_BOUND_BYTES
                ))
            } else if payload.restore.is_some() {
                Some("a seeding run names a lineage".to_string())
            } else {
                None
            };
            if let Some(why) = why {
                eprintln!(
                    "{}",
                    serde_json::json!({"organ": "coordinator", "refusal": "seeding-prompt", "why": why})
                );
                return Err(EnterFailure::BeforeLoad(LifecycleRefusal::Malformed));
            }
        }
        // **A state-form seed's memfd judges before anything is authored**
        // (`weaver-coordinator-Spec` section 6.1, E0): where the enter names
        // entries, the memfd stands, a member stands to read each entry back,
        // and the memfd's seals, digest, count and grammar hold. Any that
        // fails refuses the enter before `load`, as a prompt out of its
        // bounds does. A memfd no enter names is closed unread.
        let seed_entries = match &payload.binding {
            weaver_types::EnterBinding::Seeding {
                entries: Some(named),
                ..
            } => {
                let judged = match entries_memfd.as_ref() {
                    None => Err("the enter names entries and carries no memfd".to_string()),
                    Some(_) if !state_member => Err(
                        "the enter names entries and stands no member to read them back"
                            .to_string(),
                    ),
                    Some(memfd) => judge_entries_memfd(memfd, named),
                };
                // **A tables-form run clears the tables its entries name**
                // (`weaver-coordinator-Spec` section 6.1): the nine, or `routes`
                // alone, as admin judged them against the laid schema, a
                // table's parts (`tools`, `tools.2`) naming their table, and
                // `queries` last where they name it. Any other set refuses
                // before `load`, since the recorder admits no other clear.
                let judged = judged.and_then(|entries| {
                    if !tables_form {
                        return Ok((entries, Vec::new()));
                    }
                    let mut tables = Vec::with_capacity(entries.len());
                    for entry in &entries {
                        match weaver_types::table_part(&entry.key, |name| {
                            weaver_trace::CLEARED_TABLES.contains(&name)
                                || name == weaver_trace::CLEARED_QUERIES
                        }) {
                            weaver_types::TablePart::Part { table, .. } => tables.push(table),
                            _ => {
                                return Err(format!(
                                    "a tables-form run's entry {:?} is no part of the nine",
                                    entry.key
                                ));
                            }
                        }
                    }
                    tables.sort_unstable();
                    tables.dedup();
                    let queries = tables.contains(&weaver_trace::CLEARED_QUERIES);
                    tables.retain(|table| *table != weaver_trace::CLEARED_QUERIES);
                    let mut nine = weaver_trace::CLEARED_TABLES.to_vec();
                    nine.sort_unstable();
                    let cleared: &[&str] = if tables == nine {
                        &weaver_trace::CLEARED_TABLES
                    } else if tables == ["routes"] {
                        &["routes"]
                    } else {
                        return Err(format!(
                            "a tables-form run's entries name {tables:?}, not the nine or routes alone"
                        ));
                    };
                    let queries = queries.then_some(weaver_trace::CLEARED_QUERIES);
                    let cleared = cleared.iter().copied().chain(queries);
                    Ok((entries, cleared.map(str::to_string).collect()))
                });
                match judged {
                    Ok((entries, cleared)) => Some((named.clone(), entries, cleared)),
                    Err(why) => {
                        eprintln!(
                            "{}",
                            serde_json::json!({"organ": "coordinator", "refusal": "seeding-entries", "why": why})
                        );
                        return Err(EnterFailure::BeforeLoad(LifecycleRefusal::Malformed));
                    }
                }
            }
            _ => None,
        };
        drop(entries_memfd);
        // **A loop this worker cannot start, and a serving run with none,
        // are refused before the load**, per `weaver-coordinator-Spec` section
        // 2.5: an enter that names a wire file to a worker handed no
        // launcher, or under a diagnostic binding, which starts no runner,
        // and a serving enter naming none, since every serving run composes
        // with a laid loop and no loop is compiled in to serve in its place.
        // Refused before the sink is taken, so the stream stays clean.
        let serving = matches!(payload.binding, weaver_types::EnterBinding::Serving { .. });
        let unstartable = match &payload.wires {
            Some(_) => self.organs.loop_launch.is_none() || !serving,
            None => serving,
        };
        if unstartable {
            return Err(EnterFailure::BeforeLoad(LifecycleRefusal::ConfigInvalid {
                field: Some(weaver_types::FieldName("loop".into())),
            }));
        }
        // The sink descriptor arrives on the directive's own message, the
        // state channel's end beside it where the member stands, per the
        // ruling of 2026-08-26. The sink's absence refuses and the end's
        // absence is the leg not standing, never a refusal. Nothing is
        // authored yet, so a refusal here leaves the stream clean.
        let sink = sink.ok_or(EnterFailure::BeforeLoad(
            LifecycleRefusal::DescriptorsUnusable,
        ))?;
        // **The sink is the service's intake, a connected stream socket**
        // (`weaver-admin-coordinator-contract` section 6): any other handle
        // refuses before anything is authored.
        if !connected_stream(std::os::fd::AsFd::as_fd(&sink)) {
            return Err(EnterFailure::BeforeLoad(
                LifecycleRefusal::DescriptorsUnusable,
            ));
        }
        let session = payload.session.clone();
        // **The kind selects the record's mechanism**, per apex section 6 as
        // ruled 2026-08-24 and `weaver-coordinator-Spec` section 9's settled
        // election: a serving run authors the trace and a diagnostic run
        // authors a diagnostic-trace, one shape over both arms, this crate
        // the sole writer under either. The diagnostic record opens with
        // `replay.opened`, the loop's to author, so the load bracket and
        // the seated prefix below are the serving arm's alone.
        let diagnostic = matches!(payload.binding, weaver_types::EnterBinding::Diagnostic);
        // **The flow lines' reader stands with every binding's record**
        // (section 4): every load's sink is the intake, so `hold` and `go`
        // may reach any run. It reads its own duplicate of the sink, started
        // before the sink moves into the recorder.
        let flow = Some(
            crate::flow::Flow::start(std::os::fd::AsFd::as_fd(&sink))
                .map_err(|_| EnterFailure::BeforeLoad(LifecycleRefusal::DescriptorsUnusable))?,
        );
        let mut recorder = if diagnostic {
            crate::record::Record::from(
                weaver_diagnostic::Recorder::receive(
                    sink,
                    weaver_diagnostic::RunRef(payload.run.0.clone()),
                    weaver_diagnostic::SessionRef(session.0.clone()),
                )
                .map_err(|_| EnterFailure::BeforeLoad(LifecycleRefusal::DescriptorsUnusable))?,
            )
        } else {
            crate::record::Record::from(
                // **A turnless `state.write` is admitted in a `Seeding` run
                // alone** (`weaver-trace-Spec` section 5): its seeded entries
                // are written with no turn, and every other binding's turn
                // rule stays whole.
                Recorder::receive(
                    sink,
                    RunRef(payload.run.0.clone()),
                    SessionRef(session.0.clone()),
                    if tables_form {
                        weaver_trace::TurnlessWrites::Tables
                    } else if seeding.is_some() {
                        weaver_trace::TurnlessWrites::Admitted
                    } else {
                        weaver_trace::TurnlessWrites::Refused
                    },
                )
                .map_err(|_| EnterFailure::BeforeLoad(LifecycleRefusal::DescriptorsUnusable))?,
            )
        };

        // **The reader judges the sampling defaults before anything is
        // authored**, per `weaver-coordinator-Spec` section 6.1: under a serving
        // binding a declaration that every generation would refuse refuses
        // the enter here, the stream still clean and no device work spent.
        // Under a diagnostic binding the reader requires none of the six.
        // A `Seeding` run makes no generation and judges none.
        let serving_defaults = match payload.spu_instruction.as_ref() {
            Some(instruction) if !diagnostic => {
                match judge_sampling_defaults(&instruction.decoder, &mut std::io::stderr()) {
                    Ok(sampling) => Some(sampling),
                    Err(refusal) => return Err(EnterFailure::BeforeLoad(refusal)),
                }
            }
            _ => None,
        };

        // The state seam, per `weaver-coordinator-state-contract` as ruled
        // 2026-08-26: a nameless pair whose harness end arrived on this
        // enter when admin stood the member, and its absence is the leg not
        // standing, never a refused load. Attached before the load event is authored
        // so the run's opening distills like everything after it. The
        // election is the declaration's, resolved by admin and carried in
        // the enter per the contract's sections 3 and 5, converted here at
        // the one site the way the session reference is: the floor's
        // spelling in, the tee's own out. The ask end is a clone of the
        // same channel, per Spec section 6, taken before the tee owns the
        // original, and it stands only where the tee does: one seam, both
        // directions or neither.
        let election = tee_election_of(&payload.state_election);
        // The record carries the same rule the tee applies, cloned before
        // the seam consumes it and written whether or not the seam stands,
        // per `weaver-trace-Spec` section 3: the rule is the load's fact
        // and not the channel's, and absence on a record is reserved for
        // one that predates the member.
        let tee_election = election.clone();
        let mut state_seam = None;
        // The channel arrived in the enter directive as the harness half of
        // the pair admin created at the member's spawn, per the ruling of
        // 2026-08-26: dialed nowhere, derived from nothing, possession the
        // authentication. No end means no member stood, the leg down and
        // the load unrefused.
        if let Some(end) = state_end {
            let channel = std::os::unix::net::UnixStream::from(end);
            match recorder.serving() {
                Some(_) => {
                    let ask_end = channel.try_clone();
                    // The session rides the opener beside the election, both
                    // being facts this enter declared, per the contract's
                    // amended term: the custodian bounds its answers to it,
                    // so a store holding an earlier session answers within
                    // the running one.
                    // **The laid schema rides the opener** where the enter
                    // carried one (`weaver-coordinator-state-contract` section
                    // 2), sent blocking under its timeout. An opener that
                    // does not cross whole shuts the channel down and stands
                    // no state seam, so no `restored` ask goes out: a member
                    // with no seam refuses the enter `DescriptorsUnusable`
                    // before `load` below, a `Seeding` enter included.
                    // **What to do with the changes file rides it too**
                    // (`weaver-state-Spec` section 3.1): admin says whether
                    // to land one, and a serving run alone keeps one, since
                    // a `Seeding` run ends in a save point of its own. **A
                    // run that plays on leaves no state behind**, so it asks
                    // for neither. **A run that has files keeps none**: no
                    // load may land it, since the files go back to the save
                    // point, and one left behind would land once the tools
                    // were taken away.
                    if let Ok(tee) = weaver_trace::Tee::open_over(
                        channel,
                        session.0.clone(),
                        election,
                        laid_schema.clone(),
                        played.is_none().then_some(weaver_trace::Changes {
                            land: payload.land_changes,
                            keep: keeps_changes(&payload.binding),
                        }),
                    ) {
                        recorder.attach_tee(tee);
                        state_seam = ask_end.ok().map(crate::state::StateSeam::new);
                    }
                }
                // **No tee under the diagnostic record**: the tee distills a
                // serving trace into the store, and a replay reads the store
                // through this same channel, which is the ask end whole -
                // the third refusal, nothing writes back to what is under
                // examination, per `weaver-diagnostic-PRD` section 2. **The
                // opener still crosses**, because the contract makes it the
                // channel's first traffic on every standing, tee or no tee:
                // the custodian reads its session bound from it, and a
                // channel whose first line is an ask would have that ask
                // eaten as an opener naming no session. The harness sends
                // it here, the same rendering the tee would have sent.
                None => {
                    let frame = weaver_trace::opener(&session.0, &election, None);
                    state_seam =
                        crate::state::StateSeam::open_diagnostic(channel, frame.as_bytes());
                }
            }
        }

        // The load event is the run's opening and the origin of its monotonic
        // clock, so the author is constructed at this moment.
        let author = Author::new(&session, &payload.run);
        // **The load declares the posture it was written in**, per
        // `weaver-trace-PRD` section 3.1: each diagnostic election of this
        // enter, named individually and none bundled. This crate is the
        // party that holds them already, and they arrive by two routes per
        // `weaver-coordinator-Spec` section 6.1: the readout, the field, and
        // the surprisal ride the SPU instruction, and the tee's rule is a
        // sibling of the instruction on the enter payload, converted above
        // for the seam and cloned for the record. The declaration still
        // costs one read of what is in hand. Without it a record holding
        // no field and a record whose election stood and produced nothing
        // are one absence on disk.
        // **The composer names the loop this run composes with**, per
        // `weaver-trace-Spec` section 3 and `weaver-coordinator-Spec` section 2.5:
        // the binary's own for a diagnostic run, which composes no loop,
        // unchanged by a byte, and for a serving run, whose enter always
        // carries one, the binary with the wire file's path
        // and the digest admin read. The load is authored before the loop
        // starts, so the digest is the election's, and the relay refuses any
        // `hello` naming another and the load rolls back: a run that serves
        // past its enter carries the digest its `hello` named.
        let compiled = self
            .composer
            .clone()
            .expect("serve names the composer before any enter");
        let composer = match &payload.wires {
            Some(wires) => weaver_trace::LoopIdentity::file(
                &compiled.binary,
                std::path::Path::new(&wires.file),
                Some(wires.sha256.clone()),
            ),
            None => compiled,
        };
        let mut elections = Box::new(weaver_trace::Elections {
            // **Every laid loop the enter carried**, in its order, which is
            // name order (`weaver-trace-Spec` section 3); none under a
            // diagnostic binding.
            loops: payload
                .loops
                .iter()
                .map(|laid| weaver_trace::LaidLoopIdentity {
                    name: laid.name.clone(),
                    file: laid.file.clone(),
                    sha256: laid.sha256.clone(),
                    max_decodes: laid.max_decodes,
                })
                .collect(),
            // **Two members are not elections and arrive by a third route**,
            // per Spec section 6.1: the member stands where its end arrived
            // on this enter, and the composer is what the binary handed
            // `serve`. Neither is read from the deployment.
            state_member,
            declaration: payload.declaration.clone(),
            // **The load names its lineage, its reset and its stack**, per
            // `weaver-trace-Spec` section 3 on the rulings of 2026-10-02 on
            // #58: admin's facts, copied from the enter and read from no
            // deployment, the lineage present only where the load restored a
            // save point and the reset only where the last run stopped
            // unclean, the member having confirmed the lineage above.
            lineage: payload.restore.as_ref().map(trace_lineage).map(Box::new),
            // The member's answer below names it.
            files: None,
            // The member's answer below says what landed.
            changes: None,
            beside: None,
            reset: payload.reset.as_ref().map(|reset| weaver_trace::Reset {
                prior_run: reset.prior_run.0.clone(),
                reason: reset_reason(reset.reason),
            }),
            stack: payload.stack.clone(),
            // **Cause and libraries are admin's facts**, per
            // `weaver-trace-Spec` section 3 as of 2026-10-03, copied from the
            // enter and read from no deployment. `boundary` is no longer
            // written, the boundary file having retired with the trace door.
            boundary: None,
            cause: crate::engine::trace_cause(payload.cause),
            library_path: payload.library_path.clone(),
            state_store: weaver_trace::StoreIdentity {
                engine: match payload.state_store.engine {
                    weaver_types::StoreEngine::Sqlite => "sqlite",
                }
                .to_string(),
            },
            composer: composer.clone(),
            // A `Seeding` run stands no SPU and elects none of the three.
            residual_readout: payload
                .spu_instruction
                .as_ref()
                .is_some_and(|instruction| instruction.decoder.residual_readout_election),
            field: payload.spu_instruction.as_ref().and_then(|instruction| {
                instruction
                    .decoder
                    .field_election
                    .as_ref()
                    .map(|election| election.depth)
            }),
            surprisal: payload
                .spu_instruction
                .as_ref()
                .is_some_and(|instruction| instruction.decoder.surprisal_election),
            tee: Some(tee_election),
            // **The turn-context election is the enter's**, per
            // `weaver-trace-Spec` section 3 (#423): posture, copied from what
            // admin resolved and read from no deployment.
            turn_context: match payload.turn_context {
                weaver_types::TurnContext::Continuous => weaver_trace::TurnContext::Continuous,
                weaver_types::TurnContext::Independent => weaver_trace::TurnContext::Independent,
            },
            // **The agent's schema is the enter's** (`weaver-trace-Spec`
            // section 3): the laid file's sha256 and the declaration's
            // version and origin, copied from what admin judged and read
            // from no deployment.
            schema: payload
                .schema
                .as_ref()
                .map(|named| weaver_trace::SchemaIdentity {
                    sha256: named.sha256.clone(),
                    version: named.version,
                    origin: named.origin.clone(),
                    // The member's answer below names them.
                    queries: None,
                }),
            // **shell-con's interpreter and tree are the grant's**
            // (`weaver-trace-Spec` section 3, on the operator's approval of
            // 2026-12-21): present only where the enter carries the grant,
            // copied from what admin authored and read from no deployment.
            runner: None,
            shell_con: shell_con_identity(&payload.binding),
        });
        // **Every serving enter where the member stands asks `restored`
        // before it authors `load`**, per `weaver-coordinator-Spec` section 6.1
        // and `weaver-coordinator-state-contract` section 2 on the ruling of
        // 2026-10-02 on #58's fourth review round: the answered stamp must
        // equal the enter's lineage in its four members, or be absent where
        // the enter names none, and a refusal, a miss or a disagreement
        // refuses the enter before the load, the stream still clean, so no
        // `load` event names state the member did not restore. The dead-peer
        // clause does not convert this ask, and a member whose end arrived
        // but whose seam did not stand cannot be asked, which is the miss.
        //
        // **An enter naming a lineage with no member to ask refuses too**
        // (#99, K8; survey S19): no member stands to have restored it, so
        // the `load` would name state nothing restored, and the arm that
        // skips the ask is the one where nothing is named.
        // **A `Seeding` run asks it too**, per `weaver-coordinator-Spec` section
        // 6.1 on the rulings of 2026-12-11, so a laid schema that does not
        // stand, a named query it cannot prove among it, refuses an install
        // as it refuses a load. A prompt-form or state-form run names no
        // lineage, so the answer must carry no stamp; a tables-form run names
        // the save point it restores, and the answer must carry its stamp.
        // Its member must stand, since a prompt held nowhere is seated
        // nowhere.
        let mut loaded = None;
        if seeding_run && state_seam.is_none() {
            return Err(EnterFailure::BeforeLoad(
                LifecycleRefusal::DescriptorsUnusable,
            ));
        }
        // The list of the agent's files that the restored save point names,
        // for the run to hold.
        let mut files = None;
        if !diagnostic {
            let answered = match (state_member, state_seam.as_mut()) {
                (false, None) if payload.restore.is_some() => {
                    return Err(EnterFailure::BeforeLoad(
                        LifecycleRefusal::DescriptorsUnusable,
                    ));
                }
                (false, None) => None,
                (true, None) => {
                    return Err(EnterFailure::BeforeLoad(
                        LifecycleRefusal::DescriptorsUnusable,
                    ));
                }
                (_, Some(seam)) => {
                    // **The state at the cut stands before it is asked for**:
                    // over the save point come the lines that the source
                    // landed up to the cut.
                    if let Some(lines) = played.as_ref().and_then(|held| held.state.as_ref()) {
                        seam.hand(lines);
                    }
                    Some(seam.ask_restored())
                }
            };
            if let Some(Some(crate::state::RestoredAnswer::Lineage(stamp))) = &answered {
                files = stamp.files.clone();
            }
            // **The load names the list before anything lays it**, so a load
            // whose lay fails has named what it could not lay.
            elections.files = files.clone();
            if let Some(answered) = answered
                && let Err(why) = restored_agrees(answered.as_ref(), payload.restore.as_ref())
            {
                eprintln!(
                    "{}",
                    serde_json::json!({
                        "organ": "coordinator",
                        "refusal": "restored-disagrees",
                        "why": why,
                    })
                );
                return Err(EnterFailure::BeforeLoad(
                    LifecycleRefusal::DescriptorsUnusable,
                ));
            }
            // **The load names what landed** (`weaver-trace-Spec` section 3),
            // so no change comes back without the record saying so. Changes
            // landed where none were asked for refuse as a save point nobody
            // named does. **A run that plays on names what its member landed
            // of the source's lines**, and the member must say the source's
            // run and the last line handed. It may count fewer than were
            // handed, since a line that the schema refuses lands nowhere.
            elections.changes = state_seam.as_mut().and_then(|seam| seam.landed.take());
            // A `Seeding` run writes its own state, and what a crash left, or a
            // run that plays on brings, is not in the save point that was loaded.
            if !seeding_run && played.is_none() && elections.changes.is_none() {
                loaded = payload
                    .restore
                    .as_ref()
                    .map(|lineage| lineage.save_point.clone());
            }
            let landed = elections.changes.as_ref();
            let as_asked = match played.as_ref() {
                None => landed.is_none() || payload.land_changes,
                Some(held) => landed.is_some_and(|landed| {
                    let state = held
                        .named
                        .go_on
                        .as_ref()
                        .and_then(|go_on| go_on.state.as_ref());
                    landed.run == held.named.source.run
                        && state.is_some_and(|state| {
                            landed.sequence == state.sequence && landed.count <= state.lines
                        })
                }),
            };
            if !as_asked {
                eprintln!(
                    "{}",
                    serde_json::json!({
                        "organ": "coordinator",
                        "refusal": "restored-disagrees",
                        "why": "the member did not land the changes the enter asked for",
                    })
                );
                return Err(EnterFailure::BeforeLoad(
                    LifecycleRefusal::DescriptorsUnusable,
                ));
            }
        }
        // **A serving load stands only over queries that all prove, and names
        // each with its digest** (`weaver-coordinator-Spec` section 6.1,
        // `state-management-spec-15` VB-QUERIES): the first row that does not
        // prove refuses the load by its name, the stream still clean. A
        // `Seeding` run serves no query and judges none here: a tables-form
        // run may restore a bad row to replace it, and what it writes is
        // judged once written, below.
        if serving {
            match state_seam.as_mut().and_then(|seam| seam.row_queries.take()) {
                None => {}
                Some(crate::state::RowQueries::Proved(held)) => {
                    if let Some(schema) = elections.schema.as_mut() {
                        schema.queries = Some(held);
                    }
                }
                Some(crate::state::RowQueries::Refused(name)) => {
                    return Err(EnterFailure::BeforeLoad(query_refused(&name)));
                }
            }
        }
        // **The serving arm's alone**: the diagnostic record carries no
        // `load` kind and opens with `replay.opened`, which is the loop's
        // to author at the replay, per `weaver-diagnostic-Spec` section 4.
        let mut acts_refusal = None;
        if !diagnostic {
            let load = author
                .author(
                    &mut recorder,
                    Kind::Load,
                    Subsystem::Coordinator,
                    None,
                    Some(Payload::Elections(elections.clone())),
                )
                .map_err(|_| EnterFailure::BeforeLoad(LifecycleRefusal::Malformed))?;
            // **Admin's acts stand directly after `load`**, before anything
            // else the run authors (`weaver-coordinator-Spec` section 6.1). Their
            // refusal is after `load`, so it is carried to the run built below.
            if let Some(records) = handed_acts.as_deref() {
                acts_refusal = record_admin_acts(&author, &mut recorder, load, records).err();
            }
        }

        // **The seated prefix reaches the record beside the load**, per
        // `weaver-coordinator-Spec` section 6.1 and `weaver-trace-PRD` section 5.
        // The accumulation rule of the trace charter's section 3.2 bases the
        // effective context on the identity prefix, and before this the
        // prefix lived in the configuration alone, so a consumer holding the
        // record could not close the reconstruction. The write is one read of
        // what is in hand: the same instruction the elections came from.
        //
        // A refusal here is a defect in the declaration rather than a reason
        // to abandon the load, per `weaver-coordinator-PRD` section 5's fifth
        // case: the door refuses a role that is not system and a load that
        // has already bracketed does not fail on a record it could not
        // write, so what is owed is the account rather than the abort. **The
        // refusal is authored rather than dropped**, because the prefix is
        // seated at the session's open regardless and a dropped refusal
        // launders the declaration by omission - the reader cannot tell an
        // agent that seated no prefix from one that seated an unrecorded
        // one, which is the door's stated purpose defeated by its caller.
        // Where the rule that judges a declaration lands is `weaver-types`'
        // to say, and until it does this is the record's only account.
        //
        // Since 2026-09-04 the write happens below, once the open's material
        // is known: the prefix door authors what the open carries, the
        // store's answer or the declaration's seed, and never the seed
        // alone, per `weaver-coordinator-Spec` section 6.1.

        // **Past this line the bracket stands**, so every refusal below
        // carries the partial run back rather than dropping it: the leave that
        // follows unwinds exactly what stood up, closes the bracket, and
        // drains. Dropping it here would orphan whatever forked and leave an
        // unclosed bracket on the stream.
        // **The leave reads the boundary back**, per `weaver-trace-PRD`
        // section 3.1 as of 2026-09-04, so the enter reads it first: the
        // grants ask goes out once the seam stands under a serving record,
        // and the reading is held on the run for the unload to compare.
        // No member, or a diagnostic record that authors no unload, reads
        // nothing.
        let grants_at_enter = match (recorder.serving().is_some(), state_seam.as_mut()) {
            (true, Some(seam)) => seam.ask_grants(),
            _ => None,
        };
        let mut run = Run {
            classify: None,
            recorder,
            author,
            session,
            seated: false,
            held_prompt: Vec::new(),
            prompt: Vec::new(),
            elections,
            fork: None,
            fork_cut: None,
            files,
            seeded_entries: None,
            loaded,
            turn_context: payload.turn_context,
            operator: payload.operator,
            run: payload.run.clone(),
            spu: None,
            consults: Vec::new(),
            gate: None,
            tools: None,
            shell_con: None,
            leave_anchor: None,
            lower_anchor: None,
            gate_contained: None,
            state: state_seam,
            filtered: crate::filtered::Filtered::default(),
            state_lost_said: false,
            grants_at_enter,
            load: weaver_types::LoadFacts {
                session: SessionId(payload.session.0.clone()),
                run: payload.run.clone(),
                declaration: payload.declaration.clone(),
                // A `Seeding` run binds no model: its artifact is empty.
                artifact: payload
                    .spu_instruction
                    .as_ref()
                    .map(|instruction| instruction.decoder.model_binding.artifact.clone())
                    .unwrap_or_else(|| weaver_types::ArtifactRef(String::new())),
                residual_readout: payload
                    .spu_instruction
                    .as_ref()
                    .is_some_and(|instruction| instruction.decoder.residual_readout_election),
                field: payload.spu_instruction.as_ref().and_then(|instruction| {
                    instruction
                        .decoder
                        .field_election
                        .as_ref()
                        .map(|election| election.depth)
                }),
                surprisal: payload
                    .spu_instruction
                    .as_ref()
                    .is_some_and(|instruction| instruction.decoder.surprisal_election),
                state_election: payload.state_election.clone(),
                state_store: payload.state_store.clone(),
                state_member,
                composer: {
                    let loop_identity = composer;
                    weaver_types::Composer {
                        binary: loop_identity.binary,
                        file: loop_identity.file.map(std::path::PathBuf::from),
                        sha256: loop_identity.sha256,
                    }
                },
                // **The bounds the run holds ride on its facts**, from the
                // enter alone (`weaver-coordinator-Spec` section 6), so admin's
                // deadline reads what this run times its leave by.
                drain_bound: payload.drain_bound,
                wind_down_bound: payload.wind_down_bound,
            },
            contexts: crate::contexts::Contexts::default(),
            pressure_reported: false,
            turn_in_flight: None,
            line_exchange: None,
            world_refusals: 0,
            replies: std::collections::VecDeque::new(),
            spu_ordinal: 0,
            gate_ordinal: 0,
            held_frames: std::collections::VecDeque::new(),
            flow,
            service_held: false,
            // **A restoring run numbers its turns from one**, per
            // `weaver-coordinator-Spec` section 6.1 on the operator's ruling of
            // 2026-10-02 on #59: a restore is a new branch and so a new run,
            // and the lineage's last turn numbers nothing.
            // **One that plays on numbers them on from the cut**, since the
            // draw hangs on the turn's name and the source's turns are fed.
            turn_ordinal: played.as_ref().map_or_else(
                || initial_turn_ordinal(payload.restore.as_ref()),
                |held| held.named.source.through,
            ),
            play_on: played
                .map(|held| feed::PlayOn::of(held, &payload.binding, payload.wires.as_ref())),
            gate_lowered: false,
            files_granted: shell_con_granted(&payload.binding),
            files_dirty: false,
            shell_con_lost: false,
            lowered_gate: None,
            lower_refusal: None,
            drain_bound: payload.drain_bound,
            wind_down_bound: payload.wind_down_bound,
            leave: None,
            carried: None,
            loop_arm: None,
            loop_wires: None,
            loop_decodes: payload
                .wires
                .as_ref()
                .map_or(weaver_types::laid_loop::DECODES_DEFAULT, |wires| {
                    decode_cap(&payload.loops, wires)
                }),
            enter_refused: false,
            seeding: seeding_run,
            diagnostic: payload.spu_instruction.as_ref().filter(|_| diagnostic).map(
                |instruction| DiagnosticSeat {
                    held: held_replay,
                    reader_elected: instruction.decoder.residual_readout_election,
                    artifact: instruction.decoder.model_binding.artifact.0.clone(),
                    replayed: false,
                    admitted: false,
                },
            ),
        };

        macro_rules! after_load {
            ($run:expr, $refusal:expr) => {{
                let mut refused = $run;
                refused.enter_refused = true;
                return Err(EnterFailure::AfterLoad(Box::new(refused), $refusal));
            }};
        }

        if let Some(refusal) = acts_refusal {
            after_load!(run, refusal);
        }

        if let Some(setup) = setup.as_deref_mut() {
            setup.load = Some(Box::new(run.load.clone()));
            if setup.checkpoint().is_err() {
                after_load!(run, LifecycleRefusal::NoResidency);
            }
        }

        // **The `Seeding` run enters the prompt and answers**, per
        // `weaver-coordinator-Spec` section 6.1: one `system` message of the
        // text verbatim, turnless through the identity door, so the record
        // and the tee carry it; no gate, no SPU, no loop and no decode
        // session. Its save point holds this prompt alone, so the leave's
        // `prompt` is the text's sha256. The door's refusal is the enter's,
        // naming the rule, and the run rolls back with nothing published.
        if seeding_run {
            if let Some(prompt) = seeding.as_ref() {
                let message = seeding_message(prompt);
                match run.author.author_identity(&mut run.recorder, &message) {
                    Ok(Ok(_)) => {}
                    Err(unlicensed) => {
                        eprintln!(
                            "{}",
                            serde_json::json!({
                                "organ": "coordinator",
                                "refusal": "seeding-door",
                                "why": format!("{} {}", unlicensed.role, unlicensed.block),
                            })
                        );
                        after_load!(run, LifecycleRefusal::Malformed);
                    }
                    Ok(Err(_)) => after_load!(run, LifecycleRefusal::DescriptorsUnusable),
                }
                run.held_prompt = crate::state::seated_digests(std::slice::from_ref(&message));
            } else {
                // **A tables-form run enters no prompt and keeps the
                // restored one** (`weaver-admin-coordinator-contract` section 3):
                // its `Left` names the prompt the restored save point holds,
                // read by the `identity` ask a serving load makes, and
                // nothing is seated, so no `recall` is recorded.
                let held = run
                    .state
                    .as_mut()
                    .and_then(|seam| seam.ask_identity_within(crate::state::ANSWER_BOUND_MS))
                    .and_then(|answered| crate::state::identity_material(&answered));
                let Some(held) = held else {
                    after_load!(run, LifecycleRefusal::DescriptorsUnusable);
                };
                run.held_prompt = crate::state::seated_digests(&held);
                // **The clear precedes every write** (W(k) follows T1): one
                // turnless `state.clear` naming the tables the entries name,
                // in the nine's order, which the member lands by deleting
                // their rows in the clear's transaction.
                let cleared = seed_entries
                    .as_ref()
                    .map(|(_, _, cleared)| cleared.clone())
                    .unwrap_or_default();
                if run
                    .author
                    .author(
                        &mut run.recorder,
                        weaver_trace::Kind::StateClear,
                        weaver_trace::Subsystem::Coordinator,
                        None,
                        Some(weaver_trace::Payload::StateClear(
                            weaver_trace::StateClear { tables: cleared },
                        )),
                    )
                    .is_err()
                {
                    after_load!(run, LifecycleRefusal::DescriptorsUnusable);
                }
            }
            // **Each entry is written turnless and read back before the
            // next** (`weaver-coordinator-Spec` section 6.1, W(k)): the read must
            // answer the value as spelled and `written` naming this run and
            // the write's sequence. It drains the tee's socket between writes,
            // so no burst of entries loses the tee, and authors no event.
            // `Ready` follows the last read, and the report names the entries
            // only then.
            if let Some((named, entries, _)) = seed_entries {
                for entry in &entries {
                    let value = serde_json::value::RawValue::from_string(entry.spelling.clone())
                        .expect("a canonical spelling is JSON");
                    let written = run.author.author(
                        &mut run.recorder,
                        weaver_trace::Kind::StateWrite,
                        weaver_trace::Subsystem::Coordinator,
                        None,
                        Some(weaver_trace::Payload::StateWrite(
                            weaver_trace::StateWrite {
                                key: entry.key.clone(),
                                value,
                                origin: None,
                                derived_from: Vec::new(),
                            },
                        )),
                    );
                    let Ok(sequence) = written else {
                        after_load!(run, LifecycleRefusal::DescriptorsUnusable);
                    };
                    let lost = run
                        .recorder
                        .serving()
                        .is_some_and(weaver_trace::Recorder::tee_lost);
                    let answer = if lost {
                        None
                    } else {
                        run.state
                            .as_mut()
                            .and_then(|state| state.ask_read(&entry.key))
                    };
                    let why = match answer {
                        Some(crate::state::ReadAnswer::Found { value, written })
                            if value.get() == entry.spelling
                                && written.run == run.run.0
                                && written.sequence == sequence.0 =>
                        {
                            None
                        }
                        Some(crate::state::ReadAnswer::Found { .. }) => {
                            Some("the read answered another write")
                        }
                        Some(crate::state::ReadAnswer::Absent) => Some("the read found nothing"),
                        None if lost => Some("the tee was lost"),
                        None => Some("the read was not answered"),
                    };
                    if let Some(why) = why {
                        eprintln!(
                            "{}",
                            serde_json::json!({
                                "organ": "coordinator",
                                "refusal": "seeding-read-back",
                                "key": entry.key,
                                "why": why,
                            })
                        );
                        after_load!(run, LifecycleRefusal::Malformed);
                    }
                }
                // **The rows of `queries` the run wrote are judged before it
                // answers** (`weaver-coordinator-Spec` section 6.1): the member
                // proves them as they land, its second `restored` answer
                // names the first that does not prove, and that refuses the
                // install with nothing published.
                let wrote_queries = entries.iter().any(|entry| {
                    matches!(
                        weaver_types::table_part(&entry.key, |name| {
                            name == weaver_trace::CLEARED_QUERIES
                        }),
                        weaver_types::TablePart::Part { .. }
                    )
                });
                if wrote_queries && let Some(seam) = run.state.as_mut() {
                    if seam.ask_restored().is_none() {
                        after_load!(run, LifecycleRefusal::DescriptorsUnusable);
                    }
                    if let Some(crate::state::RowQueries::Refused(name)) = seam.row_queries.take() {
                        after_load!(run, query_refused(&name));
                    }
                }
                run.seeded_entries = Some(named);
            }
            return Ok(run);
        }
        // Past the `Seeding` run, every enter carries its SPU instruction.
        let Some(spu_instruction) = payload.spu_instruction.clone() else {
            after_load!(run, LifecycleRefusal::Malformed);
        };

        // **The identity's one source is the member, under both bindings**,
        // per `weaver-coordinator-Spec` section 6.1 on the operator's ruling of
        // 2026-10-06 (#1) that the system prompt is state: the open seats the
        // member's `identity` answer, the turnless `message.system` events of
        // the newest run the holdings carry, which under a serving binding is
        // the prompt a `Seeding` run entered, carried by the save point the
        // load restored, and under a diagnostic binding the preloaded
        // record's own. An empty answer is an agent not yet seeded, which
        // opens with no prefix. The serving ask runs under the bound a member
        // answering from holdings at rest takes; **the diagnostic ask waits
        // on the seal where the door stands**, per
        // `weaver-coordinator-state-contract` section 2, under the parked ask's
        // bound, and what is waited on is named before the wait, so an
        // operator who has not started the driver reads why the load stands
        // still. A missed ask refuses the enter under either binding, the one
        // ask beside `restored` that the dead-peer clause does not convert,
        // because a run whose bounding cannot be read is not a run with no
        // bounding; the refusal is carried under `DescriptorsUnusable`, the
        // enter's own descriptor for the member having proved unusable for
        // the one ask the enter owes it. A serving enter with no member
        // elected has nothing to ask and seats nothing. **Under a serving
        // binding an answer that returned events is recorded as a `recall`**
        // before the open is built from it, per `weaver-trace-Spec` section
        // 3's recall clause; **under a diagnostic binding the enter records
        // nothing**, as it records no load and no prefix: that record opens
        // with `replay.opened`, and the ask that feeds the model there is the
        // replay port's.
        let ask_bound = if diagnostic {
            crate::state::PARKED_ASK_BOUND_MS
        } else {
            crate::state::ANSWER_BOUND_MS
        };
        if diagnostic && state_member {
            eprintln!("{}", parked_ask_notice(ask_bound));
        }
        // **A replay's stream carries its own prompt**: no member stands to be
        // asked, and the same rule reads it from the events the enter handed.
        let handed_prompt = run
            .diagnostic
            .as_ref()
            .and_then(|seat| seat.held.as_ref())
            .map(|held| {
                crate::state::identity_material(&crate::replay::seated_prefix(&held.events))
            });
        let identity = match run.state.as_mut() {
            _ if handed_prompt.is_some() => match handed_prompt.flatten() {
                Some(material) => material,
                None => after_load!(run, LifecycleRefusal::Malformed),
            },
            // The end arrived and the seam did not stand, the clone or the
            // opener's write having failed: the ask the enter owes cannot be
            // made, which is the miss and not the first load.
            None if state_member => after_load!(run, LifecycleRefusal::DescriptorsUnusable),
            None => Vec::new(),
            Some(seam) => match if let Some(setup) = setup.as_deref_mut() {
                seam.ask_identity_managed(ask_bound, &mut |fd, deadline| {
                    setup
                        .wait(fd, nix::poll::PollFlags::POLLIN, Some(deadline))
                        .is_ok()
                })
            } else {
                seam.ask_identity_within(ask_bound)
            } {
                None => after_load!(run, LifecycleRefusal::DescriptorsUnusable),
                Some(answered) => {
                    // **The recall names what the open seats, by digest**
                    // (#617): the messages are parsed first and handed to the
                    // recall's door, which digests them, so `seated` is taken
                    // from the bytes the open is built from, and the recall is
                    // still authored before the open is.
                    let material = crate::state::identity_material(&answered);
                    if !diagnostic && !answered.is_empty() {
                        record_enter_ask(
                            &run.author,
                            &mut run.recorder,
                            &answered,
                            material.as_deref(),
                        );
                    }
                    match material {
                        Some(material) => material,
                        None => after_load!(run, LifecycleRefusal::DescriptorsUnusable),
                    }
                }
            },
        };
        // **The load authors none of the text it seats**, on the operator's
        // ruling of 2026-10-06 (later, #1) that a session's trace and the
        // state it loaded from are not tied together once the agent is
        // unloaded: the load event's lineage names the save point, the
        // recall above names the member's answer and, on the ruling of
        // 2026-11-18 (#617), the digest of each message seated, and the
        // prompt's text is on the trace at its `Seeding` run. The open's messages are the
        // identity, prefix material permanent for the residency, per Spec
        // section 6.1.
        // **The seated fact is the answer's, held here at admission**
        // (ADP-4): an identity message seated is the agent's prompt as the
        // open's prefix, and a loop reads it to yield its own. An empty
        // answer, an agent not yet seeded, seats nothing, whatever
        // start marker the family's renderer puts in the prefix.
        run.seated = !identity.is_empty();
        run.held_prompt = crate::state::seated_digests(&identity);
        run.prompt = identity.clone();
        // **What is fed must follow the prompt that it followed**: the prompt
        // in the state and the one in the stream are of one source, and two
        // that differ refuse the enter before a model stands.
        if let Some(play_on) = run.play_on.as_ref()
            && !play_on.seats(&run.held_prompt)
        {
            after_load!(run, LifecycleRefusal::Malformed);
        }
        let opening = identity.clone();
        if let Some(setup) = setup.as_deref_mut()
            && setup.checkpoint().is_err()
        {
            after_load!(run, LifecycleRefusal::NoResidency);
        }
        // SAFETY: the enter runs on the serving thread, whose lifetime is the
        // worker's.
        let forked = unsafe {
            fork_spu(
                &self.organs.spu,
                &self.parameters.spu_arguments(),
                &spu_instruction.decoder.model_binding.devices,
            )
        };
        run.spu = match forked {
            Ok(channels) => Some(channels),
            Err(refusal) => after_load!(run, refusal),
        };

        // Admit carries the SPU instruction uninterpreted, less the six
        // sampling names, under both bindings: no sampling value reaches the
        // SPU at admit (`weaver-coordinator-spu-contract` section 2), each
        // generation carrying its own.
        run.spu_ordinal += 1;
        let ordinal = run.spu_ordinal;
        let spu = run.spu.as_ref().expect("the arm just stood up");
        let admitted = admitted_instruction(&spu_instruction);
        let admit = if let Some(setup) = setup.as_deref_mut() {
            setup.admit(&spu.lifecycle, ordinal, admitted)
        } else {
            exchange(
                &spu.lifecycle,
                Opener::Coordinator,
                ordinal,
                weaver_types::RefusingOrgan::Spu,
                LifecycleDirective::Admit {
                    instruction: admitted,
                },
            )
            .map(|_| ())
        };
        if let Err(refusal) = admit {
            // A closed channel means the organ is gone: its exit status says
            // whether the placement or the exec failed, which the exchange
            // itself could only report as an absent residency.
            let refusal = match refusal {
                LifecycleRefusal::NoResidency => {
                    let pid = run.spu.as_ref().expect("the arm stood up").pid;
                    let death = if setup.is_some() {
                        diagnostic_setup::classify_death(pid)
                    } else {
                        classify_organ_death(pid)
                    };
                    death.unwrap_or(LifecycleRefusal::NoResidency)
                }
                other => other,
            };
            after_load!(run, refusal);
        }

        if let Some(setup) = setup.as_deref_mut()
            && setup.checkpoint().is_err()
        {
            after_load!(run, LifecycleRefusal::NoResidency);
        }

        // **The decode session opens once residency confirms**, per
        // `weaver-coordinator-Spec` section 6.1: the session opens at the enter
        // fan-out and not at the first turn, so the interior loop 0 grants is
        // a session at rest. The open carries the identity material resolved
        // above as its messages and the run's session as its session. A refused open is a refused enter,
        // returned after-load so the bracket stands for the leave.
        let spu = run.spu.as_ref().expect("residency stands");
        // **The column ask crosses where and only where the binding is
        // diagnostic and the readout is elected**, per `weaver-spu-PRD`
        // section 13.7's cadence election and the decode contract's
        // supplies clause: a serving harness never writes the ask, and a
        // diagnostic load without the readout election has no tap running
        // and no column to ask for - the ask would meet the registry's
        // second arm.
        let column_ask = column_ask_for(
            run.diagnostic.is_some(),
            spu_instruction.decoder.residual_readout_election,
        );
        let opened = if let Some(setup) = setup.as_deref_mut() {
            setup.open(
                &spu.decode,
                SessionId(run.session.0.clone()),
                opening,
                column_ask,
            )
        } else {
            open_session(
                &spu.decode,
                SessionId(run.session.0.clone()),
                opening,
                column_ask,
            )
        };
        let generation_limit = match opened {
            Ok((limit, contexts)) => {
                run.contexts = contexts;
                limit
            }
            Err(refusal) => after_load!(run, refusal),
        };
        // **The load's context reaches the record once the open stands**
        // (`weaver-trace-Spec` section 3, SCL-4): its declared scale and the
        // adapter's identity, after `load` and admin's acts. A diagnostic
        // run's, after `replay.opened`, waits on a diagnostic kind
        // (`weaver-diagnostic-Spec` section 3.2 names none).
        if run.record_load_context().is_err() {
            after_load!(run, LifecycleRefusal::DescriptorsUnusable);
        }
        // **The carried set stands once the session does**: the defaults read
        // at the enter and the ceiling the Open answer stated, one value for
        // every generation of the residency (`weaver-coordinator-Spec` section
        // 6.1).
        run.carried = serving_defaults.map(|sampling| crate::engine::Carried {
            sampling,
            max_tokens: generation_limit,
        });

        if let Some(setup) = setup.as_deref_mut()
            && setup.checkpoint().is_err()
        {
            after_load!(run, LifecycleRefusal::NoResidency);
        }

        // **The further models stand after the decoder and before the
        // classifier** ([`consults`]).
        // SAFETY: as the decoder's fork above.
        let consulted = unsafe {
            consults::stand(
                &mut run,
                &self.organs.spu,
                &self.parameters.spu_arguments(),
                &spu_instruction.consults,
            )
        };
        if let Err(refusal) = consulted {
            after_load!(run, refusal);
        }

        // The classify arm, per `weaver-coordinator-Spec` section 6 and
        // `weaver-spu-PRD` section 15.3: where the declaration carries the
        // binding the fan-out grows this arm, the model having admitted
        // first so a device too small for both refuses deterministically at
        // this arm and names it. Absent binding, no process: the port then
        // serves the missing leg's absence.
        if let Some(instruction) = spu_instruction.classify.as_ref() {
            let Some(binary) = self.organs.classify.as_ref() else {
                // A binding with no binary provisioned is half an arm, and
                // half an arm refuses rather than standing.
                after_load!(
                    run,
                    LifecycleRefusal::ConfigInvalid {
                        field: Some(weaver_types::FieldName("classify".into())),
                    }
                );
            };
            let (channel, child) = match crate::channel::ClassifyChannel::pair() {
                Ok(pair) => pair,
                Err(_) => after_load!(run, LifecycleRefusal::DescriptorsUnusable),
            };
            let Some(device) = instruction.model_binding.devices.first() else {
                after_load!(
                    run,
                    LifecycleRefusal::ConfigInvalid {
                        field: Some(weaver_types::FieldName("classify".into())),
                    }
                );
            };
            let arguments = self.parameters.classify_arguments(instruction, device);
            // SAFETY: as the SPU's fork above, on the serving thread, the
            // child performing only the async-signal-safe calls.
            let (classify_word, classify_stderr) = match crate::spawn::LastWord::stand() {
                Ok(pair) => pair,
                Err(_) => after_load!(run, LifecycleRefusal::DescriptorsUnusable),
            };
            let pid = match unsafe {
                crate::spawn::fork_organ(
                    weaver_types::domain::Domain::Spu,
                    binary,
                    &[child.as_fd()],
                    &arguments,
                    &crate::spawn::device_environment(std::slice::from_ref(device)),
                    Some(std::os::fd::AsRawFd::as_raw_fd(&classify_stderr)),
                )
            } {
                Ok(pid) => pid,
                Err(_) => after_load!(run, LifecycleRefusal::BindFailed),
            };
            drop(child);
            drop(classify_stderr);
            channel.process.set(Some(pid));
            let arm = ClassifyArm {
                channel,
                pid,
                last_word: classify_word,
            };
            if !classifier_stands(
                &mut run,
                arm,
                setup,
                std::time::Duration::from_millis(CLASSIFY_READY_BOUND_MS),
            ) {
                after_load!(run, LifecycleRefusal::NoResidency);
            }
        }

        // **A run that plays on stands no gate yet** (`weaver-coordinator-Spec`
        // section 6.1): `Ready` is answered first, the source's turns are fed,
        // and only a feeding that is certified opens the doors.
        if run.play_on.is_some() {
            return Ok(run);
        }
        match self.stand_doors(&mut run, &payload.binding, payload.wires.as_ref()) {
            Ok(()) => {
                run.recorder.entered();
                Ok(run)
            }
            Err(refusal) => after_load!(run, refusal),
        }
    }

    /// **The enter's last arm, the gate and then the loop**, by which a run is
    /// reached. A run that plays on comes to it once its feeding is certified.
    fn stand_doors(
        &self,
        run: &mut Run,
        binding: &weaver_types::EnterBinding,
        wires: Option<&weaver_types::WiresElection>,
    ) -> Result<(), LifecycleRefusal> {
        // The fan-out's extent follows the kind, per `weaver-coordinator-Spec`
        // section 3: the serving case runs the gate step and the diagnostic
        // case ends the fan-out at the SPU's confirmation - no pair created,
        // no binary forked, no raise opened. The run state's gate arm stays
        // empty for the whole residency, so the leave and the unwind lower
        // what stands, reading the same option they always read.
        let Some((raise, granted)) = gate_raise(
            binding,
            self.coordination.gate_socket(),
            run.files.as_deref(),
        ) else {
            return Ok(());
        };

        // **A worker that cannot open or judge `tools/`, or `shell-con/` where
        // shell-con is granted, stands no gate** (`weaver-coordinator-Spec`
        // section 2.2; `weaver-admin-Spec` 6.1, the worker's row): the gate's
        // arm refuses `BoundaryUnverified`, wrapped `OrganRefused` as any
        // refusal of the gate's arm is, and the load rolls back. Opened once,
        // here, and never resolved by path again.
        let (tools, shell_con) = open_gate_handles(binding)?;
        // The gate pair is created only after the SPU's answer confirms
        // residency: one organ's readiness gates another organ's
        // construction, which neither organ can see from inside its domain.
        let (gate, gate_child) = match OrganChannel::pair() {
            Ok(pair) => pair,
            Err(_) => return Err(LifecycleRefusal::DescriptorsUnusable),
        };
        // SAFETY: as above.
        let (gate_word, gate_stderr) = match crate::spawn::LastWord::stand() {
            Ok(pair) => pair,
            Err(_) => return Err(LifecycleRefusal::DescriptorsUnusable),
        };
        let gate_pid = match unsafe {
            fork_gate(
                &self.organs.gate,
                &gate_child,
                std::os::fd::AsFd::as_fd(&tools),
                shell_con.as_ref().map(std::os::fd::AsFd::as_fd),
                Some(std::os::fd::AsRawFd::as_raw_fd(&gate_stderr)),
            )
        } {
            Ok(pid) => pid,
            Err(_) => return Err(LifecycleRefusal::BindFailed),
        };
        drop(gate_child);
        drop(gate_stderr);
        run.tools = Some(tools);
        run.shell_con = shell_con;
        run.gate_ordinal += 1;
        if let Err(refusal) = exchange(
            &gate,
            Opener::Coordinator,
            run.gate_ordinal,
            weaver_types::RefusingOrgan::Gate,
            raise,
        ) {
            let refusal = match refusal {
                // Only a classified death replaces the exchange's own
                // refusal: an unreadable status is not evidence of a failed
                // bind, and claiming one would tell the peer something this
                // crate does not know.
                LifecycleRefusal::NoResidency => {
                    classify_organ_death(gate_pid).unwrap_or(LifecycleRefusal::NoResidency)
                }
                other => other,
            };
            // The gate stood up far enough to reap even though it refused.
            run.gate = Some(GateChannel {
                channel: gate,
                pid: gate_pid,
                last_word: gate_word,
                // A gate whose raise refused grants no tool.
                granted: crate::tools::GrantedTools::default(),
            });
            return Err(refusal);
        }
        run.gate = Some(GateChannel {
            channel: gate,
            pid: gate_pid,
            last_word: gate_word,
            granted,
        });

        // **The loop comes last**, per `weaver-coordinator-Spec` section 2.5: a
        // loop admin found standing starts once the gate stands, so no
        // organ's fork window ever holds its far end. A start refused, by
        // the launcher, by a runner that does not start, or by a `hello` that
        // is not the one expected, has been killed and reaped, and the load
        // rolls back through the rollback that lowers the gate and the SPU,
        // the launcher's or the runner's last line in the worker's standard
        // error naming why.
        if let Some(wires) = wires {
            let launch =
                self.organs.loop_launch.as_ref().expect(
                    "an enter carrying a loop to a worker handed no launcher refused above",
                );
            // SAFETY: the enter runs on the serving thread, whose lifetime is
            // the worker's, as every organ's fork does.
            unsafe { start_loop(run, launch, wires) }?;
            run.loop_wires = Some(wires.clone());
        }

        Ok(())
    }

    /// The extension seam, crossed at loaded-and-idle: loop 0 hands a standing
    /// interior to whatever loop 1 the binary carries, and takes it back at
    /// the stop and at the leave. A loop composes what this grants or does not
    /// compile - there is no call by which it mints a port.
    pub fn grant_seat(&mut self) -> Option<crate::Ports<'_>> {
        match &mut self.state {
            // **The extension seam is crossed at loaded-and-idle itself.** A
            // turn in flight is the active state, not the idle one, and loop 0
            // has not taken the interior back yet, so there is no standing
            // interior to hand across.
            ChannelState::Entered(run) if run.turn_in_flight.is_some() => None,
            // **No seat over a latched record** (#116).
            ChannelState::Entered(run) if run.recorder.failed() => None,
            ChannelState::Entered(run) => {
                // **A diagnostic run grants no seat here.** Its record holds
                // no working structure and no frame ever arrives to assemble
                // for - the one grant is the run's opening, per Spec 6.2's
                // second criterion - so this seam answers the same
                // nothing-to-hand-across the other arms give rather than
                // panicking on a record shape the guard above never read.
                let structure = run.recorder.structure()?;
                let prompt = crate::assembly::assemble(structure, "", &offered_schemas(run));
                // **An incomplete prompt does not cross the seam.** A
                // message-kind record that did not decode is a hole where a
                // turn's content was, so the count becomes the `fault` event
                // this crate authors and the seat is not granted: handing a
                // loop a prompt with a hole would put the loss in the model's
                // context and nowhere else.
                if prompt.undecodable > 0 {
                    let account = format!(
                        "{{\"organ\":\"coordinator\",\"undecodable-message-records\":{}}}",
                        prompt.undecodable
                    );
                    let turn = run.turn_in_flight.clone();
                    // Latched on a failure (#116), read at the serve loop's next wake.
                    let _ = run.author.author_fault(
                        &mut run.recorder,
                        Subsystem::Coordinator,
                        turn.as_ref(),
                        &crate::authorship::harness_report(
                            weaver_types::FaultCase::MessageRecordUndecodable,
                            &account,
                        ),
                    );
                    return None;
                }
                let spu = run.spu.as_ref()?;
                Some(crate::engine::Ports::grant(
                    &spu.decode,
                    &run.author,
                    &mut run.recorder,
                    &mut run.turn_ordinal,
                    &mut run.turn_in_flight,
                    &run.load,
                    Some(prompt),
                    &self.coordination,
                    // A seat granted outside the serve loop streams without
                    // the ear, the verb slot being the loop's own, and
                    // executes no tools: the dev boundary's seat reasons and
                    // the serve loop's seat reaches the world.
                    None,
                    None,
                    run.state.as_mut(),
                    run.classify.as_ref().map(|arm| &arm.channel),
                    &mut run.contexts,
                    &mut run.pressure_reported,
                    run.seated,
                    run.turn_context,
                    run.carried,
                ))
            }
            // Before enter and after leave there is no standing interior to
            // hand across, which is the bracket discipline being loop 0's.
            _ => None,
        }
    }

    /// Closes the exchange the directive opened. Admin opens every
    /// coordination exchange, so the answer carries the identity that arrived
    /// rather than a fresh one this crate numbered.
    /// The answer goes to the connection the directive arrived on, not to a
    /// channel this crate holds: the listener is what it holds, and each verb
    /// brings its own connection.
    /// **The record holds, or service ends** (#116; `weaver-coordinator-Spec`
    /// section 4): the latch of a failed authoring on the standing run's
    /// record, read before any answer is announced and at every wake, so the
    /// run never answers or serves on over a record it is missing. It ends
    /// service as an organ death the record cannot hold does (62aa181),
    /// tearing nothing down here.
    pub(crate) fn record_holds(&self) -> Result<(), ChannelFault> {
        match &self.state {
            // In a fork the real run's is the one that ends service. A side
            // run's that fails ends the fork ([`Self::serve_loop`]).
            ChannelState::Entered(run)
                if run
                    .fork
                    .as_ref()
                    .map_or_else(|| run.recorder.failed(), |fork| fork.record_failed()) =>
            {
                Err(ChannelFault::Closed)
            }
            _ => Ok(()),
        }
    }

    /// An answer to admin, announced only over a record that holds.
    fn answer(
        &mut self,
        connection: &OrganChannel,
        exchange: &ExchangeId,
        answer: LifecycleAnswer,
    ) -> Result<(), ChannelFault> {
        self.record_holds()?;
        deliver(
            connection,
            &OrganEnvelope {
                exchange: exchange.clone(),
                position: Position::Close,
                payload: weaver_types::Payload::Answer(answer),
            },
        )
    }

    /// A refusal to admin, announced only over a record that holds.
    fn refuse(
        &mut self,
        connection: &OrganChannel,
        exchange: &ExchangeId,
        refusal: LifecycleRefusal,
    ) -> Result<(), ChannelFault> {
        self.record_holds()?;
        deliver(
            connection,
            &OrganEnvelope {
                exchange: exchange.clone(),
                position: Position::Close,
                payload: weaver_types::Payload::Refusal(refusal),
            },
        )
    }
}

/// **An answer the dialer is not there to take ends nothing** (the operator's
/// ruling of 2026-10-08 on #99, N4): the verb's caller went away, an
/// operator's interrupt, a connector's own timeout or a killed invocation,
/// and the run it asked about stands as the directive left it. The send's
/// failure is said on standard error and the serve loop returns to its wait,
/// where the dead connection reads closed, as a verb answered and closed
/// does; only the listener's loss ends service. A run's end is the directive
/// that ended it, never a failed write to the party that asked.
fn deliver(connection: &OrganChannel, envelope: &OrganEnvelope) -> Result<(), ChannelFault> {
    if let Err(fault) = connection.send(envelope) {
        eprintln!(
            "weaver-coordinator: the answer to exchange {} was not delivered ({fault:?}); the dialer is gone and the run stands as the directive left it",
            envelope.exchange.ordinal
        );
    }
    Ok(())
}

/// Leave runs the reverse order and drains before it answers: lower the gate
/// first, author the unload event, drain the writer's queue, and release the
/// SPU. Left is answered only after the drain returns, which is what makes the
/// answer mean that everything admitted reached the stream.
///
/// The match on the options is the checked unwind: a forgotten arm is a
/// compile error rather than a leaked residency.
fn leave(
    run: &mut Run,
    cause: Option<weaver_types::Cause>,
    forced: bool,
) -> Result<(), LifecycleRefusal> {
    let anchor = run
        .leave_anchor
        .take()
        .unwrap_or_else(std::time::Instant::now);
    run.lower_anchor = Some(anchor);
    let shared = shared_deadline(anchor, run.files_granted);
    let (lowered, _) = lower_gate(run, shared);
    stop_loop(run, shared);
    leave_after(run, cause, forced, None, lowered, shared)
}

/// **The classifier's readiness gates service**, per the classify contract:
/// the seam's first message is the admission's outcome, and a typed refusal, a
/// closure, or the bound's expiry refuses the load whole. The wait is bounded
/// because a child hung mid-admission would otherwise hold the load forever,
/// and the expiry path kills before it reaps: a process still loading weights
/// does not exit on a channel it has not read yet. **One that does not stand
/// names itself on the record** (#995), since the load's refusal says neither
/// that it was the classifier nor why. A diagnostic setup keeps the child in
/// the run, for its rollback to end.
fn classifier_stands(
    run: &mut Run,
    arm: ClassifyArm,
    mut setup: Option<&mut diagnostic_setup::Setup<'_>>,
    bound: std::time::Duration,
) -> bool {
    let asked = std::time::Instant::now();
    let ready = if let Some(setup) = setup.as_deref_mut() {
        arm.channel
            .recv_managed(&mut |fd, events| setup.wait(fd, events, Some(asked + bound)))
    } else {
        arm.channel
            .recv_reply_within(u64::try_from(bound.as_millis()).unwrap_or(u64::MAX))
    };
    if matches!(
        ready,
        Ok(crate::channel::ClassifyReply::Answer(
            weaver_types::LabelAnswer::Ready
        ))
    ) {
        run.classify = Some(arm);
        return true;
    }
    // A seam that is silent and still open is one whose time ran out. The
    // clock cannot say so, since a wait may end a fraction before its bound.
    let mut seam = [nix::poll::PollFd::new(
        std::os::fd::AsFd::as_fd(&arm.channel),
        nix::poll::PollFlags::POLLIN,
    )];
    let late = matches!(nix::poll::poll(&mut seam, 0u8), Ok(0));
    let why = classify_not_ready(&ready, late);
    if let Some(setup) = setup {
        // A wait that a leave or a lost peer ended is no fault of the
        // classifier's.
        if setup.checkpoint().is_ok() {
            let mut account = classify_account(&why, &arm);
            say_last_word(&mut account, arm.last_word.take());
            author_unstood_fault(run, &account);
        }
        run.classify = Some(arm);
        return false;
    }
    // Asked before the kill below, which is this worker's own.
    let mut account = classify_account(&why, &arm);
    drop(arm.channel);
    let _ = nix::sys::signal::kill(arm.pid, nix::sys::signal::Signal::SIGKILL);
    reap(arm.pid);
    say_last_word(&mut account, arm.last_word.take());
    author_unstood_fault(run, &account);
    false
}

/// What the record says of a classifier that did not stand: why, and how it
/// ended where its seam closed.
fn classify_account(why: &str, arm: &ClassifyArm) -> serde_json::Value {
    use std::os::fd::AsFd;
    let mut account = serde_json::json!({ "organ": "classify", "death": why });
    if hung_up(arm.channel.as_fd()) {
        crate::ending::tell(&mut account, arm.pid);
    }
    account
}

fn say_last_word(account: &mut serde_json::Value, last_word: Option<String>) {
    if let Some(line) = last_word {
        account["last_word"] =
            serde_json::from_str(&line).unwrap_or(serde_json::Value::String(line));
    }
}

/// Why the classifier did not stand, from what its seam gave in place of
/// `Ready` and whether its time was up: its own refusal's reason, an answer
/// of another kind, the bound passed, or a seam closed before it.
fn classify_not_ready(
    unready: &Result<crate::channel::ClassifyReply, ChannelFault>,
    late: bool,
) -> String {
    use crate::channel::ClassifyReply;
    match unready {
        Ok(ClassifyReply::Refusal(weaver_types::LabelRefusal::NotAdmitted { reason })) => {
            format!("refused its start: {reason}")
        }
        Ok(_) => "answered something else than its readiness".into(),
        // A frame past the seam's bound came all the same, so its time did
        // not run out, whatever the seam gives after it.
        Err(ChannelFault::Undecodable | ChannelFault::Truncated { .. }) => {
            "sent a frame that is no answer of its seam".into()
        }
        Err(_) if late => "not ready in its time".into(),
        Err(_) => "channel closed before it was ready".into(),
    }
}

/// **The fault of a classifier or of a further model that did not stand at a
/// load** (#995, `weaver-coordinator-Spec` section 6): turnless, of the case an
/// organ's death has, naming the organ, why, and its last word where it spoke
/// one.
/// Best-effort: the load is refused already, so a failure has nothing to end.
fn author_unstood_fault(run: &mut Run, account: &serde_json::Value) {
    let _ = run.author.author_fault(
        &mut run.recorder,
        Subsystem::Coordinator,
        None,
        &crate::authorship::harness_report(
            weaver_types::FaultCase::OrganDeathObserved,
            &account.to_string(),
        ),
    );
}

/// **The fault of a loop that did not start** (`weaver-types-Spec` section
/// 4), at a load and of a fresh copy alike: turnless, with the reason and the
/// launcher's or the runner's last line. Latched on a failure (#116).
fn author_loop_not_started(run: &mut Run, reason: &str, last_word: Option<&str>) {
    let account = serde_json::json!({ "reason": reason, "last_word": last_word });
    let _ = run.author.author_fault(
        &mut run.recorder,
        Subsystem::Coordinator,
        None,
        &crate::authorship::harness_report(
            weaver_types::FaultCase::LoopNotStarted,
            &account.to_string(),
        ),
    );
}

/// **Start the loop admin found standing** into `run`, per
/// `weaver-coordinator-Spec` section 2.5, or name why it did not start: a fork
/// that failed refuses `BindFailed`, and a launcher that refused, a runner
/// that did not start, or a `hello` that was not the one expected refuses
/// `ConfigInvalid` naming `loop`, the child killed and reaped, as does a grant
/// path that is not UTF-8, before any fork. Either way the
/// worker's standard error carries one line naming the reason, the launcher's
/// and the grant file's paths, and, where one was said, the launcher's or the
/// runner's last line, so a launcher or a grant that does not stand is named.
/// The record carries the reason too, a turnless `loop_not_started` before
/// the rollback (#995).
///
/// # Safety
///
/// As [`crate::spawn::fork_organ`]: the caller is the serving thread.
unsafe fn start_loop(
    run: &mut Run,
    launch: &crate::loop_arm::LoopLaunch,
    wires: &weaver_types::WiresElection,
) -> Result<(), LifecycleRefusal> {
    // SAFETY: the caller's contract above.
    unsafe { start_loop_saying(run, launch, wires, &mut std::io::stderr()) }
}

/// [`start_loop`], its one line written to `diagnostic`. **A failed write is
/// no fault of the start's**, as at the leave's queue peak: `eprintln!` panics
/// where standard error cannot take the line (a full disk under worker.log),
/// which would end the worker before it answers the enter, so the write's
/// error is dropped.
///
/// # Safety
///
/// As [`start_loop`].
unsafe fn start_loop_saying(
    run: &mut Run,
    launch: &crate::loop_arm::LoopLaunch,
    wires: &weaver_types::WiresElection,
    diagnostic: &mut impl std::io::Write,
) -> Result<(), LifecycleRefusal> {
    let mut say = |line: serde_json::Value| {
        let _ = writeln!(diagnostic, "{line}");
    };
    // SAFETY: the caller's contract above.
    match unsafe { crate::loop_arm::LoopArm::start(launch, wires, run.loop_decodes) } {
        Ok(arm) => {
            run.loop_arm = Some(arm);
            Ok(())
        }
        Err(crate::loop_arm::StartRefused::Fork(why)) => {
            say(serde_json::json!({
                "organ": "coordinator",
                "loop": "not-started",
                "reason": why,
                "launcher": launch.launcher.display().to_string(),
                "grant": launch.grant.display().to_string(),
            }));
            author_loop_not_started(run, &why, None);
            Err(LifecycleRefusal::BindFailed)
        }
        Err(crate::loop_arm::StartRefused::Config(reason)) => {
            say(serde_json::json!({
                "organ": "coordinator",
                "loop": "refused",
                "reason": reason,
                "launcher": launch.launcher.display().to_string(),
                "grant": launch.grant.display().to_string(),
            }));
            author_loop_not_started(run, &reason, None);
            Err(LifecycleRefusal::ConfigInvalid {
                field: Some(weaver_types::FieldName("loop".into())),
            })
        }
        Err(crate::loop_arm::StartRefused::Hello { reason, last_word }) => {
            say(serde_json::json!({
                "organ": "coordinator",
                "loop": "refused",
                "reason": reason,
                "last_word": last_word,
                "launcher": launch.launcher.display().to_string(),
                "grant": launch.grant.display().to_string(),
            }));
            author_loop_not_started(run, &reason, last_word.as_deref());
            Err(LifecycleRefusal::ConfigInvalid {
                field: Some(weaver_types::FieldName("loop".into())),
            })
        }
    }
}

/// **The decode cap of the loop the enter composes with**: the one its laid
/// loop carries, found by the file and the digest `wires` names, and
/// [`weaver_types::laid_loop::DECODES_DEFAULT`] where the enter lists no such
/// loop, as for a loop laid with no cap named.
fn decode_cap(
    loops: &[weaver_types::laid_loop::LaidLoop],
    wires: &weaver_types::WiresElection,
) -> u8 {
    loops
        .iter()
        .find(|laid| laid.file == wires.file && laid.sha256 == wires.sha256)
        .map_or(weaver_types::laid_loop::DECODES_DEFAULT, |laid| {
            laid.max_decodes
        })
}

/// **Whether a loop stands to take a pass**, replacing one that is gone, per
/// `weaver-coordinator-loop-contract` section 3.1. A loop found broken between two
/// turns is named by a turnless `loop_broken` and ended. Then a fresh copy of the
/// text the enter named is started by the same launcher, which judges and
/// walls it as it did the first, its digest expected as at the enter. One that
/// does not start is named by a turnless `loop_not_started`, and answers false.
/// A run that named no loop has none to replace, and answers true: its frame is
/// refused where the arm is read.
fn loop_stands(run: &mut Run, launch: Option<&crate::loop_arm::LoopLaunch>) -> bool {
    if run.loop_arm.is_some() && !loop_ended(run) {
        return true;
    }
    fresh_loop(run, launch)
}

/// **Whether the run's loop is gone**: one found broken here is ended and
/// named by a turnless `loop_broken`. A run that named no loop has none to
/// lose.
fn loop_ended(run: &mut Run) -> bool {
    let Some(arm) = run.loop_arm.as_mut() else {
        return run.loop_wires.is_some();
    };
    let Some(reason) = arm.look() else {
        return false;
    };
    if let Some(arm) = run.loop_arm.take() {
        arm.kill();
    }
    let account = serde_json::json!({ "reason": reason }).to_string();
    // Latched on a failure (#116), read before the dialer is answered.
    let _ = run.author.author_fault(
        &mut run.recorder,
        Subsystem::Coordinator,
        None,
        &crate::authorship::harness_report(weaver_types::FaultCase::LoopBroken, &account),
    );
    true
}

/// Starts a fresh copy of the loop that the run names, as [`loop_stands`]
/// says.
fn fresh_loop(run: &mut Run, launch: Option<&crate::loop_arm::LoopLaunch>) -> bool {
    let (Some(launch), Some(wires)) = (launch, run.loop_wires.clone()) else {
        return true;
    };
    // No loop is started past a record already missing an event.
    if run.recorder.failed() {
        return false;
    }
    // SAFETY: called on the serving thread alone, as the enter's start is.
    match unsafe { crate::loop_arm::LoopArm::start(launch, &wires, run.loop_decodes) } {
        Ok(arm) => {
            run.loop_arm = Some(arm);
            true
        }
        Err(refused) => {
            let (reason, last_word) = match refused {
                crate::loop_arm::StartRefused::Fork(reason)
                | crate::loop_arm::StartRefused::Config(reason) => (reason, None),
                crate::loop_arm::StartRefused::Hello { reason, last_word } => (reason, last_word),
            };
            // Said on the worker's log too, as the enter's failed start is.
            use std::io::Write;
            let _ = writeln!(
                std::io::stderr(),
                "{}",
                serde_json::json!({
                    "organ": "coordinator",
                    "loop": "not-started",
                    "reason": reason,
                    "last_word": last_word,
                    "launcher": launch.launcher.display().to_string(),
                    "grant": launch.grant.display().to_string(),
                })
            );
            author_loop_not_started(run, &reason, last_word.as_deref());
            false
        }
    }
}

/// **Stop the loop**, per `weaver-coordinator-Spec` section 2.5: after the gate
/// is lowered, under every leave, the graceful one after its drain and the
/// forced, the rollback and the unwind with none, and before the save point.
/// The arm is taken, so a leave tried again from S9 finds none to stop. **The
/// runner has [`weaver_types::LOOP_EXIT_BOUND_MS`] to go**, and never past the
/// leave's shared deadline. One killed there is named by a turnless
/// `loop_broken`, on the worker's log too, since the leave's optional records
/// wait on room.
fn stop_loop(run: &mut Run, shared: Option<std::time::Instant>) {
    let Some(arm) = run.loop_arm.take() else {
        return;
    };
    let bound = std::time::Duration::from_millis(weaver_types::LOOP_EXIT_BOUND_MS);
    let own = std::time::Instant::now().checked_add(bound);
    if !arm.stop([own, shared].into_iter().flatten().min()).killed {
        return;
    }
    let account = serde_json::json!({
        "organ": "coordinator",
        "reason": "the loop did not exit when its socket closed, and was killed in the leave",
        "bound_ms": weaver_types::LOOP_EXIT_BOUND_MS,
    });
    use std::io::Write;
    let _ = writeln!(std::io::stderr(), "{account}");
    if has_room(&run.recorder) {
        // Latched on a failure (#116), read at the leave's seal.
        let _ = run.author.author_fault(
            &mut run.recorder,
            Subsystem::Coordinator,
            None,
            &crate::authorship::harness_report(
                weaver_types::FaultCase::LoopBroken,
                &account.to_string(),
            ),
        );
    }
}

/// **The shared deadline** (`weaver-coordinator-Spec` section 6): taken at the
/// lower's start, the leave bound from it, which the trace's drain, the SPU's
/// `Release` and the reaps share with whatever the lower and the save
/// point's legs leave.
fn shared_deadline(anchor: std::time::Instant, files: bool) -> Option<std::time::Instant> {
    anchor.checked_add(std::time::Duration::from_millis(
        weaver_types::leave_bound_ms(files),
    ))
}

/// **Lower the gate**, the leave's first step, taken on its own before the
/// leave's save point (Codex on #94, round 12) so no turn is admitted while
/// the snapshot runs: the lower is an exchange, not a shot, its confirmation
/// being what admin's leave aggregate rests on, so the answer is read before
/// the channel drops rather than raced against it; a refusal is answered to
/// the caller to name as the leave's first. A run with no gate standing
/// lowers nothing.
fn lower_gate(
    run: &mut Run,
    shared: Option<std::time::Instant>,
) -> (Option<LifecycleRefusal>, bool) {
    lower_gate_within(run, weaver_types::LOWER_BOUND_MS, shared)
}

/// [`lower_gate`] under a stated bound, the tests' short one.
fn lower_gate_within(
    run: &mut Run,
    bound_ms: u64,
    shared: Option<std::time::Instant>,
) -> (Option<LifecycleRefusal>, bool) {
    let Some(gate) = run.gate.take() else {
        // From S9, the gate already lowered: a refusal that lower answered
        // is this unwind's first (#140, S15). `tools/` was swept at that
        // lower.
        return (run.lower_refusal.take(), false);
    };
    // Held as its own fact, since a gate that died leaves no gate too: a
    // leave stopped after this stands the run in S9 (3.0).
    run.gate_lowered = true;
    run.gate_ordinal += 1;
    // **The lower's window bounds the gate's reap too**: the save point's
    // legs come after the lower, so a gate that never exits is killed at the
    // lower's bound, never held to the shared deadline (the self-check of B2).
    // **It runs from the leave's anchor** (`weaver-admin-Spec` 6.1; Codex on
    // #167): after an interrupt the window is the one that began there, so a
    // gate past it is reaped at once and the bound is never spent twice.
    let anchor = run
        .lower_anchor
        .take()
        .unwrap_or_else(std::time::Instant::now);
    let window = anchor.checked_add(std::time::Duration::from_millis(bound_ms));
    // Rounded up, so a lower anchored now waits its whole bound.
    let remaining_ms = window.map_or(bound_ms, |window| {
        window
            .saturating_duration_since(std::time::Instant::now())
            .as_micros()
            .div_ceil(1000)
            .try_into()
            .unwrap_or(bound_ms)
    });
    let lowered = lower_exchange(run, &gate.channel, run.gate_ordinal, remaining_ms);
    // **Answered or not, the channel closes and the gate is reaped**: a gate
    // that did not answer inside the bound meets its channel closed, which is
    // death to it (`weaver-coordinator-gate-contract` section 1).
    // **A gate that died at the lower** (S6 x the gate dies) is no refusal
    // of the leave: its death is a `fault`, and the caller turns the leave
    // forced (A). The second value says it died.
    use std::os::fd::AsFd;
    let died = lowered.is_err() && hung_up(gate.channel.as_fd());
    // **The unwind's kill of `tools/`, before `Left`** (6.1, the worker's
    // unwind; `weaver-coordinator-Spec` section 2.2): every leave lowers the gate
    // here, before its save point and its `unload`, so this is the last
    // sweep, the write or one pinned pass, never a wait. After every
    // answered execution `tools/` is already empty.
    // Always the unwind's own sweep, never an earlier kill's result (the
    // Planner's grade of #167): an earlier pass's outcome is spent here.
    // A gate that died at the lower is a death like the others: its kill
    // reaches `shell-con/` too (`weaver-coordinator-Spec` section 2.2).
    run.gate_contained = None;
    let contained = if died {
        contain_at_gate_death(run, crate::tools_cgroup::Context::Leave)
    } else {
        contain_tools(run, crate::tools_cgroup::Context::Leave)
    };
    if died {
        author_gate_death(
            run,
            gate.pid,
            gate.last_word.take(),
            "its channel was lost at the lower",
            contained,
        );
    } else if contained
        .is_some_and(|contained| contained.tools == crate::tools_cgroup::Containment::Undelivered)
    {
        // `Left` is answered all the same, the fault naming the failed
        // containment (6.1, the unwind with both failing): its own case, the
        // gate having lowered and not died.
        author_containment_undelivered(run, contained);
    }
    // **A gate that answered stands on where the agent's files are still to
    // be saved** (`weaver-shell-con-Spec` section 12.1): its channel is
    // closed once they are, or when the run is released.
    if matches!(lowered, Ok(true)) && run.files_granted && run.files_dirty {
        run.lowered_gate = Some(gate);
    } else {
        drop(gate.channel);
        reap_by(gate.pid, [window, shared].into_iter().flatten().min());
    }
    (if died { None } else { lowered.err() }, died)
}

/// **The lower reads its channel until the gate's own answer**, per Spec
/// section 6 (Codex on #94, round 14): a frame the gate admitted before it
/// took the `Lower` reaches this channel ahead of `GateStopped`, and a lower
/// that read one message would take it for a malformed answer, the record
/// silent. Every frame met here is authored as a lifecycle refusal of the
/// leave, so the record has its line; a fault report the gate sends
/// meanwhile is authored as the serve loop authors one. **No response is
/// sent for it** (Codex on #94, round 15): the gate drops its relay and with
/// it every served connection when it takes the `Lower`, before it answers
/// `GateStopped`, so a response written now would be discarded and its
/// dialer reads the end of the connection whatever this crate sends. A
/// graceful leave's drain has already refused, through the gate, what the
/// gate admitted before its quiesce ([`drain_gate`]); this loop meets what a
/// forced leave's lower finds standing.
///
/// **The wait is bounded** (`weaver-coordinator-Spec` section 6, the lower bound):
/// one deadline, `bound_ms` from the `Lower`'s send, and a gate that has not
/// answered by it is not waited on further. That is no refusal of the leave,
/// which goes on; the caller closes the channel and reaps. Each frame met is
/// recorded and the read goes on at once, so a full channel costs the reads
/// and nothing more.
fn lower_exchange(
    run: &mut Run,
    channel: &OrganChannel,
    ordinal: u64,
    bound_ms: u64,
) -> Result<bool, LifecycleRefusal> {
    channel
        .send(&OrganEnvelope {
            exchange: ExchangeId {
                opener: Opener::Coordinator,
                ordinal,
            },
            position: Position::Open,
            payload: weaver_types::Payload::Directive(LifecycleDirective::Lower),
        })
        .map_err(|_| LifecycleRefusal::NoResidency)?;
    let deadline = std::time::Instant::now()
        .checked_add(std::time::Duration::from_millis(bound_ms))
        .ok_or(LifecycleRefusal::Malformed)?;
    loop {
        if !readable_by(channel, deadline) {
            return Ok(false);
        }
        let envelope = channel.recv().map_err(|_| LifecycleRefusal::NoResidency)?;
        match envelope.payload {
            weaver_types::Payload::Frame(_) if envelope.exchange.opener == Opener::Gate => {
                // Recorded, and not answered: the gate dropped this frame's
                // connection when it took the `Lower`.
                author_refusal_on(
                    run,
                    weaver_types::LifecycleAsk::Leave,
                    &LifecycleRefusal::Unloading,
                    Some(envelope.exchange),
                );
            }
            weaver_types::Payload::Fault(report) => {
                // Latched on a failure (#116), read at the leave's seal, which refuses
                // `DescriptorsUnusable`.
                let _ = run
                    .author
                    .author_fault(&mut run.recorder, Subsystem::Gate, None, &report);
            }
            // **Only the lower's own answer ends it** (Codex on #119, round
            // 3): an answer or a refusal to another exchange, the drain's
            // `GateQuiesced` left queued when a join cut the drain short, is
            // read past, so a frame the gate still owes ahead of its
            // `GateStopped` is read and recorded before the channel closes.
            weaver_types::Payload::Answer(_) | weaver_types::Payload::Refusal(_)
                if envelope.exchange
                    != (ExchangeId {
                        opener: Opener::Coordinator,
                        ordinal,
                    }) => {}
            // A save's answer past its wait, or the list of a call already
            // closed, read past the same way.
            weaver_types::Payload::FilesSaved(_) | weaver_types::Payload::ToolFiles(_) => {}
            weaver_types::Payload::Answer(LifecycleAnswer::GateStopped) => return Ok(true),
            weaver_types::Payload::Answer(_) => return Err(LifecycleRefusal::Malformed),
            weaver_types::Payload::Refusal(reason) => {
                return Err(LifecycleRefusal::OrganRefused {
                    organ: weaver_types::RefusingOrgan::Gate,
                    reason: Box::new(reason),
                });
            }
            _ => return Err(LifecycleRefusal::Malformed),
        }
    }
}

/// **A full queue takes nothing more but `unload`**, whose slot the writer
/// reserves (`weaver-trace-Spec` section 7): any other record would block,
/// so the leave's optional records wait on room below the reserve.
fn has_room(recorder: &crate::record::Record) -> bool {
    recorder.pressure().queued < weaver_trace::QUEUE_DEPTH - weaver_trace::UNLOAD_RESERVE
}

/// **The run's one `filtered` ask and its record**, per `weaver-coordinator-Spec`
/// section 4: after a serving turn and in a leave. **An agent with no filter
/// rule laid asks nothing** and records nothing, on the operator's approval of
/// 2026-12-24.
fn record_filtered(run: &mut Run, room: impl Fn(&crate::record::Record) -> bool) {
    if run.load.state_election.carried.is_empty() {
        return;
    }
    run.filtered.record(
        &run.run.0,
        run.state.as_mut(),
        &run.author,
        &mut run.recorder,
        room,
    );
}

/// **The agent's state stopped growing, or can no longer be asked**, said once
/// a run, per `weaver-coordinator-Spec` section 4 on the operator's approval of
/// 2026-12-28: after a serving turn's close and in a leave. The tee's loss
/// names the first event it did not carry. A seam that died on a missed or
/// malformed answer says `null`, since the tee stands beside it and what
/// landed is not known. Either way every
/// later save point refuses, and without this line nothing would say so.
fn report_state_lost(run: &mut Run, room: impl Fn(&crate::record::Record) -> bool) {
    if run.state_lost_said || run.recorder.failed() {
        return;
    }
    let first_missing = run
        .recorder
        .serving()
        .and_then(weaver_trace::Recorder::tee_lost_at);
    let mut account = match first_missing {
        Some(first) => serde_json::json!({
            "organ": "state",
            "lost": "tee",
            "first_missing": first,
        }),
        None if run
            .state
            .as_ref()
            .is_some_and(crate::state::StateSeam::dead) =>
        {
            serde_json::json!({"organ": "state", "lost": "seam", "first_missing": null})
        }
        None => return,
    };
    // A seam lost to a late answer has its member still, and is no death.
    if run
        .state
        .as_ref()
        .is_some_and(crate::state::StateSeam::hung_up)
    {
        crate::ending::tell_no_child(&mut account);
    }
    if !room(&run.recorder) {
        return;
    }
    run.state_lost_said = true;
    // Latched on a failure (#116), read before the next wait and at the
    // leave's seal.
    let _ = run.author.author_fault(
        &mut run.recorder,
        Subsystem::Coordinator,
        None,
        &crate::authorship::harness_report(
            weaver_types::FaultCase::StateLost,
            &account.to_string(),
        ),
    );
}

/// The leave after its gate is lowered: the rest of the unwind, whole.
fn leave_after(
    run: &mut Run,
    cause: Option<weaver_types::Cause>,
    forced: bool,
    forced_by: Option<weaver_types::Cause>,
    lowered: Option<LifecycleRefusal>,
    shared: Option<std::time::Instant>,
) -> Result<(), LifecycleRefusal> {
    // The unwind runs whole whatever refuses along it, because stopping at
    // the first refusal leaks everything after it: a refused lower must not
    // leave a device held. The first refusal in sequence order is what the
    // answer names, per the contract's a-refusal-names-where-it-stopped.
    let first_refusal = lowered;
    release_lowered_gate(run);
    if let Some(classify) = run.classify.take() {
        // Closure is the release, per the classify contract's failure
        // section: the process exits on its seam's close and the reap reads
        // it out, the arm falling second because it stood second to last.
        drop(classify.channel);
        reap_by(classify.pid, shared);
    }
    // The serving arm's bracket close: the diagnostic record carries no
    // `unload`, its own close being `replay.closed`, the loop's to author,
    // per `weaver-diagnostic-Spec` section 4.
    let serving = run.recorder.serving().is_some();
    // The further models fall in the reverse of the order they stood in.
    consults::release(run, serving, shared);
    // **The grant surface read back**, per `weaver-trace-PRD` section 3.1 as
    // of 2026-09-04, before the member is released: where a member stood,
    // the leave asks again and the event carries the comparison, a surface
    // that varied inside the session being a boundary move the record
    // carries and never absorbs, and one unreadable at the close said to be
    // so rather than reported unchanged. Where no member stood there was no
    // boundary to read and the surface is absent.
    let grant_surface = match run.state.as_mut() {
        Some(seam) if serving => {
            let at_leave = seam.ask_grants();
            Some(match (&run.grants_at_enter, at_leave) {
                (Some(entered), Some(left)) if *entered == left => {
                    weaver_trace::GrantSurface::Unchanged
                }
                (Some(_), Some(_)) => weaver_trace::GrantSurface::Varied,
                _ => weaver_trace::GrantSurface::Unreadable,
            })
        }
        _ => None,
    };
    // **The release, before `unload`** (`weaver-coordinator-Spec` section 6,
    // item 6; I9): the SPU by its `Release`, the member by closing the
    // state seam, which has no release exchange. A release unconfirmed is
    // recorded on `unload` and the leave goes on.
    // **The record holds or no `Left`**: a release fault the writer could
    // not take is a writer that has failed, and the drain below refuses the
    // leave on it.
    let spu = release_spu(run, serving, shared);
    // `Closed` says only that the harness closed its ask end, the tee's
    // closing with the writer after `unload` crosses it; one already
    // dead reads `Unconfirmed`, with no fault authored here.
    let member = run.state.take().map(|seam| {
        if seam.dead() {
            weaver_trace::MemberRelease::Unconfirmed
        } else {
            weaver_trace::MemberRelease::Closed
        }
    });
    // The pressure reading, then `unload`, the run's terminal event.
    if has_room(&run.recorder) {
        crate::engine::report_pressure(&mut run.recorder, &run.author, &mut run.pressure_reported);
    }
    // **The trace's drain under the shared deadline**: what the writer has
    // not taken by it is forfeited, named before `unload` where the queue
    // can still take the naming, and forfeited unnamed where it cannot.
    if let Some(deadline) = shared
        && let Ok(weaver_trace::Drained::Expired { queued }) = run.recorder.drain_by(deadline)
        && has_room(&run.recorder)
    {
        let account = serde_json::json!({
            "organ": "coordinator",
            "forfeited": queued,
            "at": "the leave's shared deadline",
        })
        .to_string();
        // Latched on a failure (#116), read at the leave's seal, which refuses
        // `DescriptorsUnusable`.
        let _ = run.author.author_fault(
            &mut run.recorder,
            Subsystem::Coordinator,
            None,
            &crate::authorship::harness_report(
                weaver_types::FaultCase::StreamWriteFailed,
                &account,
            ),
        );
    }
    if serving {
        let payload = Some(weaver_trace::Payload::Unload(weaver_trace::UnloadClose {
            grant_surface,
            cause: cause.map(crate::engine::trace_cause),
            forced,
            forced_by: forced_by.map(crate::engine::trace_cause),
            release: Some(weaver_trace::Release { spu, member }),
        }));
        // Latched on a failure (#116), read at the leave's seal, which refuses
        // `DescriptorsUnusable`.
        let _ = run.author.author(
            &mut run.recorder,
            Kind::Unload,
            Subsystem::Coordinator,
            None,
            payload,
        );
        // **The leave's save point was taken before this event**, by the
        // directive's arm per `weaver-coordinator-Spec` section 6 on the
        // operator's rulings of 2026-10-06 on #1 (A3.0 items 4 and 6), so the
        // record names an unload only when the leave completes; a forced
        // leave took none and the event says so.
    }

    // **The drain's outcome is carried, not discarded.** `Left` means
    // everything admitted reached the stream, so a failed drain must not be
    // answered as one: the peer could not otherwise tell a complete stream
    // from a truncated one.
    // **No `unload` on the stream, no `Left`** (I2, on the Planner's ruling
    // of 2026-10-10): past the shared deadline the wait stops, the tail
    // forfeited, and a drain that did not reach `unload` refuses the leave,
    // admin concluding as for no answer.
    let drained = match shared {
        Some(deadline) => match run.recorder.drain_by(deadline) {
            Ok(weaver_trace::Drained::Emptied) => Ok(()),
            // The writer is abandoned with its queue (#117): the worker
            // must exit, and a stuck sink would otherwise hold it.
            Ok(weaver_trace::Drained::Expired { .. }) => {
                run.recorder.abandon();
                Err(LifecycleRefusal::DescriptorsUnusable)
            }
            Err(_) => Err(LifecycleRefusal::DescriptorsUnusable),
        },
        None => run
            .recorder
            .drain()
            .map_err(|_| LifecycleRefusal::DescriptorsUnusable),
    };
    // **The queue's peak, outside the record** (#120; `weaver-coordinator-Spec`
    // section 4): after the last drain, one line on standard error, which
    // admin's start step points at worker.log. A diagnostic record queues
    // nothing and says nothing. **A failed write is no fault of the leave's**:
    // `eprintln!` panics where standard error cannot take the line (a full
    // disk under worker.log), which would end the worker before its answer,
    // so the write's error is dropped, as `channel.rs` drops its own.
    if serving {
        use std::io::Write;
        let _ = writeln!(
            std::io::stderr(),
            "{}",
            queue_peak_notice(run.recorder.pressure().peak)
        );
    }
    if let Some(refusal) = first_refusal {
        return Err(refusal);
    }
    // **A record missing an event is not answered `Left` either** (#116): the
    // drain sees a writer that failed, and the latch also sees a submission
    // refused on its own, the writer sound.
    if run.recorder.failed() {
        return Err(LifecycleRefusal::DescriptorsUnusable);
    }
    // The stream did not close cleanly, which is a fault the operator learns
    // from the refusal rather than from a silence.
    drained
}

/// **The SPU's release** (`weaver-coordinator-Spec` section 6, item 6): its
/// `Release` answered `Released` is `Confirmed`, anything else `Unconfirmed`,
/// and an SPU absent, already dead, has nothing to release and reads
/// `Unconfirmed` with no second fault. **An SPU that dies in it is a
/// `fault`** (`weaver-coordinator-spu-contract` section 5; 3.0, S7 x the SPU
/// dies), authored here, before `unload`, on a serving record: a diagnostic
/// record carries no `unload` and nothing outside its replay's bracket
/// (`weaver-diagnostic-Spec` section 4).
fn release_spu(
    run: &mut Run,
    serving: bool,
    shared: Option<std::time::Instant>,
) -> weaver_trace::ReleaseOutcome {
    let Some(spu) = run.spu.take() else {
        return weaver_trace::ReleaseOutcome::Unconfirmed;
    };
    run.spu_ordinal += 1;
    let lost = serde_json::json!({
        "organ": "spu",
        "death": "its channel was lost in the release",
    });
    release_channels(run, spu, run.spu_ordinal, lost, serving, shared)
}

/// The release of one SPU process, the decoder's or a further model's, `lost`
/// being the fault's account where its channel is lost in it.
fn release_channels(
    run: &mut Run,
    spu: SpuChannels,
    ordinal: u64,
    lost: serde_json::Value,
    serving: bool,
    shared: Option<std::time::Instant>,
) -> weaver_trace::ReleaseOutcome {
    // **The decode end drops first**, ending the worker's decode phase so
    // the release lands on a seam that is listening, per the serve loop's
    // one-loop rule: from admit until its decode end closes, the worker reads
    // nothing else. Issue 113's repair, and the ordering the seam tests
    // always had.
    drop(spu.decode);
    // The release is the exchange the contract says it is: confirmed after
    // the device is free and never before, so the answer is read before the
    // channel drops.
    // An answer not read by the shared deadline is `Unconfirmed`.
    let released = exchange_by(
        &spu.lifecycle,
        Opener::Coordinator,
        ordinal,
        weaver_types::RefusingOrgan::Spu,
        LifecycleDirective::Release,
        shared,
    );
    let outcome = match released {
        Ok(LifecycleAnswer::Released) => weaver_trace::ReleaseOutcome::Confirmed,
        _ => {
            use std::os::fd::AsFd;
            // Authored where the queue has room below `unload`'s reserve.
            if serving && has_room(&run.recorder) && hung_up(spu.lifecycle.as_fd()) {
                let mut account = lost;
                crate::ending::tell(&mut account, spu.pid);
                let account = account.to_string();
                // Latched on a failure (#116), read at the leave's seal, which refuses
                // `DescriptorsUnusable`.
                let _ = run.author.author_fault(
                    &mut run.recorder,
                    Subsystem::Coordinator,
                    None,
                    &crate::authorship::harness_report(
                        weaver_types::FaultCase::OrganDeathObserved,
                        &account,
                    ),
                );
            }
            weaver_trace::ReleaseOutcome::Unconfirmed
        }
    };
    drop(spu.lifecycle);
    reap_by(spu.pid, shared);
    outcome
}

/// The six sampling defaults a test's declaration carries, at the deploy
/// scripts' constants, so a serving enter's reader reads them whole.
#[cfg(test)]
pub(crate) fn test_tunable_values() -> std::collections::BTreeMap<String, f64> {
    [
        ("temperature", 0.7),
        ("top-k", 40.0),
        ("top-p", 0.95),
        ("repetition-penalty", 1.1),
        ("repetition-window", 64.0),
        ("seed", 11.0),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), value))
    .collect()
}

/// The declaration's six sampling defaults, judged as every generation would
/// judge them, per `weaver-coordinator-Spec` section 6.1.
///
/// A missing name, a value that is not a count where a count belongs, or a
/// value outside its range in `weaver-spu-Spec` section 8 refuses as
/// `ConfigInvalid` on `tunable-values.<name>`. Where the field is elected, a
/// `top-k` above the field's depth, or zero, refuses as `ConfigInvalid` on the
/// field's depth, with one typed line on `diagnostic` naming both numbers
/// (`weaver-spu-Spec` section 7.5).
pub(crate) fn judge_sampling_defaults(
    decoder: &weaver_types::DecoderInstruction,
    diagnostic: &mut impl std::io::Write,
) -> Result<weaver_types::Sampling, LifecycleRefusal> {
    let sampling = decoder
        .sampling_defaults()
        .map_err(|field| LifecycleRefusal::ConfigInvalid { field: Some(field) })?;
    if let Some(election) = decoder.field_election.as_ref()
        && weaver_types::field_below_cutoff(election.depth, sampling.top_k)
    {
        let _ = writeln!(
            diagnostic,
            "{}",
            serde_json::json!({
                "organ": "coordinator",
                "refusal": "field_depth_below_cutoff",
                "depth": election.depth,
                "top_k": sampling.top_k,
            })
        );
        return Err(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName(
                "spu-instruction.decoder.field-election.depth".to_string(),
            )),
        });
    }
    Ok(sampling)
}

/// The instruction the decoder's admit carries: the enter's, less the six
/// sampling names and the further models
/// (`weaver-coordinator-spu-contract` section 2).
pub(crate) fn admitted_instruction(
    instruction: &weaver_types::SpuInstruction,
) -> weaver_types::SpuInstruction {
    weaver_types::SpuInstruction {
        decoder: instruction.decoder.without_sampling_defaults(),
        classify: instruction.classify.clone(),
        // An SPU serves one model, and these carry sampling values, which
        // reach no SPU at admit.
        consults: std::collections::BTreeMap::new(),
    }
}

/// Open the decode session once residency confirms, per
/// `weaver-coordinator-Spec` section 6.1. The identity messages are the open's
/// messages and the run's session its session, and a refusal or a fault below
/// the exchange maps onto the load-refusal set the enter aggregate carries.
fn open_session(
    decode: &DecodeChannel,
    session: SessionId,
    identity: Vec<weaver_traits::Message>,
    column_ask: bool,
) -> Result<(u64, crate::contexts::Contexts), LifecycleRefusal> {
    open_session_with_diagnostic(
        decode,
        session,
        identity,
        column_ask,
        &mut std::io::stderr(),
    )
}

fn open_session_with_diagnostic(
    decode: &DecodeChannel,
    session: SessionId,
    identity: Vec<weaver_traits::Message>,
    column_ask: bool,
    diagnostic: &mut impl std::io::Write,
) -> Result<(u64, crate::contexts::Contexts), LifecycleRefusal> {
    decode
        .send_directive(&TokenDirective::Open {
            session: session.clone(),
            messages: identity,
            column_ask,
        })
        .map_err(|_| LifecycleRefusal::NoResidency)?;
    judge_open_reply(decode.recv_reply(), &session, diagnostic)
}

fn judge_open_reply(
    reply: Result<crate::channel::DecodeReply, ChannelFault>,
    session: &SessionId,
    diagnostic: &mut impl std::io::Write,
) -> Result<(u64, crate::contexts::Contexts), LifecycleRefusal> {
    match reply {
        // Diagnostic and serving callers consume the paired wire too.
        // They validate its exact echo and evidence without authoring a new
        // diagnostic event.
        Ok(crate::channel::DecodeReply::Answer(TokenAnswer::Opened(opened))) => {
            crate::open_evidence::validate(&opened, session)
                .map(|()| {
                    (
                        opened.generation_limit,
                        crate::contexts::Contexts::from_open(&opened),
                    )
                })
                .map_err(|cause| open_evidence_refusal(cause, diagnostic))
        }
        // The emission, matched by name: a fault at open is the residency
        // unfit to serve, not the load's shape refused, and the wildcard
        // below would misname it. No recorder stands this early, so the
        // refusal carries the fact to the aggregate rather than the record.
        Ok(crate::channel::DecodeReply::Answer(TokenAnswer::Fault(_))) => {
            Err(LifecycleRefusal::NoResidency)
        }
        // A typed refusal on the open is the session declining to stand, which
        // the harness carries into the aggregate as the SPU unable to admit
        // what the load asked, the decode seam's refusals having no floor
        // lifecycle case of their own.
        Ok(_) => Err(LifecycleRefusal::DeviceCannotAdmit),
        // A fault below the exchange, the worker gone or the octets
        // undecodable, is the residency lost the moment it was confirmed.
        Err(_) => Err(LifecycleRefusal::NoResidency),
    }
}

fn open_evidence_refusal(
    cause: crate::open_evidence::OpenEvidenceError,
    diagnostic: &mut impl std::io::Write,
) -> LifecycleRefusal {
    // Operator detail stays outside the trace and the closed refusal vocabulary.
    // Do not copy raw model evidence into stderr or let a failed log write change
    // the refusal, matching the existing lifecycle diagnostic writer policy.
    let line = serde_json::json!({ "open_evidence_invalid": { "cause": format!("{cause:?}") } });
    let _ = writeln!(diagnostic, "{line}");
    LifecycleRefusal::NoResidency
}

/// Reads a dead organ's exit status and names what killed it, so a placement
/// fault is not reported to the peer as a residency problem.
///
/// **The child writes no status**, and that is deliberate rather than an
/// omission: a setup-status pipe would put a fourth call between fork and
/// exec, and `weaver-coordinator-Spec` section 2.2 enumerates exactly three "and
/// nothing else". The exit status carries the same fact without adding one,
/// and it is read here - after the exchange observed closure - where the child
/// is already dead and there is no race to lose.
fn classify_organ_death(pid: nix::unistd::Pid) -> Option<LifecycleRefusal> {
    // **The wait does not block.** An organ that closed its end and kept
    // running would otherwise hold the serving thread here forever, which is
    // a worse failure than the misreport this classification exists to
    // prevent. A child still running, or a status this call cannot read,
    // yields nothing and the caller keeps the refusal the exchange produced.
    organ_death_refusal(
        nix::sys::wait::waitpid(pid, Some(nix::sys::wait::WaitPidFlag::WNOHANG)).ok()?,
    )
}

fn organ_death_refusal(status: nix::sys::wait::WaitStatus) -> Option<LifecycleRefusal> {
    match status {
        nix::sys::wait::WaitStatus::Exited(_, crate::spawn::PLACEMENT_FAILED) => {
            // The ends this organ was owed never reached descriptor 3, which
            // is a descriptor fault and not a residency one.
            Some(LifecycleRefusal::DescriptorsUnusable)
        }
        nix::sys::wait::WaitStatus::Exited(
            _,
            crate::spawn::EXEC_FAILED | crate::spawn::DEATH_SIGNAL_REFUSED,
        ) => {
            // The organ binary never ran, its exec failing or the kernel
            // refusing the death signal that binds it to the worker, so
            // nothing it was asked to stand up could have stood up.
            Some(LifecycleRefusal::BindFailed)
        }
        _ => None,
    }
}

/// **The drain's quiesce** (`weaver-coordinator-gate-contract` section 2): the
/// gate is told `Quiesce`, and its channel is read to `GateQuiesced`. Every
/// frame met there, and every frame the loop held behind the turn, is a
/// request this run will not serve: answered the refused close naming the
/// unload on its own exchange, and recorded as a refusal of the leave carrying
/// `Unloading` (S4 x dialer request). A gate whose channel fails meets the
/// lower next, which finds it so. **The wait ends at the declared drain
/// bound** where one stands, or at a join, either of which turns the leave
/// forced.
fn drain_gate(
    run: &mut Run,
    listener: &crate::channel::CoordinationListener,
    leave: &mut crate::engine::PendingLeave,
) {
    use crate::lifecycle_table::Leave;
    use std::os::fd::AsFd;
    let deadline = leave.drain_deadline;
    let refused = render_close("refused", "reason", "the agent is unloading", None);
    // **Recorded, then announced** (#116): the refusal is authored first and
    // the dialer's refused close is sent only over a record that holds; a
    // dialer left unanswered loses its connection at the lower.
    // **A report is no request**: one that waited when a graceful unload began
    // is recorded and answered as at rest (section 6.2, REPLY-ENDED).
    let answer = |run: &mut Run, exchange: ExchangeId, frame: &weaver_types::TurnFrame| {
        let close = if let Ok(Asked::Report(report)) = parse_line(frame) {
            close_report(run, &exchange, frame.dialer, &report)
        } else {
            author_refusal_on(
                run,
                weaver_types::LifecycleAsk::Leave,
                &LifecycleRefusal::Unloading,
                Some(exchange.clone()),
            );
            refused.clone()
        };
        if !run.recorder.failed()
            && let Some(gate) = run.gate.as_ref()
        {
            let (close, _) = close_of(&close, &exchange);
            let _ = gate.channel.send(&OrganEnvelope {
                exchange,
                position: Position::Close,
                payload: weaver_types::Payload::Frame(weaver_types::TurnFrame::carry(
                    close.as_bytes(),
                )),
            });
        }
    };
    // A frame held behind the turn is refused; a fault report the gate
    // sent meanwhile is authored, as the shelf authors one.
    while let Some(held) = run.held_frames.pop_front() {
        match held.payload {
            weaver_types::Payload::Frame(frame) => answer(run, held.exchange, &frame),
            weaver_types::Payload::Fault(report) => {
                // Latched on a failure (#116), read at the leave's seal, which refuses
                // `DescriptorsUnusable`.
                let _ = run
                    .author
                    .author_fault(&mut run.recorder, Subsystem::Gate, None, &report);
            }
            _ => {}
        }
    }
    let Some(gate) = run.gate.as_ref() else {
        return;
    };
    run.gate_ordinal += 1;
    let exchange = ExchangeId {
        opener: Opener::Coordinator,
        ordinal: run.gate_ordinal,
    };
    if gate
        .channel
        .send(&OrganEnvelope {
            exchange: exchange.clone(),
            position: Position::Open,
            payload: weaver_types::Payload::Directive(LifecycleDirective::Quiesce),
        })
        .is_err()
    {
        // **A gate dead before the drain** (S4 x the gate dies): the
        // quiesce's send failing on a hung-up gate is its death, met as the
        // read's below is, (A).
        if run
            .gate
            .as_ref()
            .is_some_and(|gate| hung_up(gate.channel.as_fd()))
        {
            gate_died_in_leave(run, leave);
        }
        return;
    }
    loop {
        let Some(gate) = run.gate.as_ref() else {
            return;
        };
        // **The declared drain bound** (S4 x a bound passes): the quiesce
        // unanswered by it turns the leave forced from where it stands.
        // **The listener is heard beside the gate**: a join turns the leave
        // forced at once, the drain left there (S4 x force-unload).
        // **The listener is scanned before the gate** (Codex on #119, round
        // 3): a gate whose channel never falls quiet must not starve a join.
        match wait_either(listener.as_fd(), gate.channel.as_fd(), deadline) {
            None => {
                leave.progress.leave = Leave::Forced;
                return;
            }
            Some(0) => {
                hear_dials(listener, leave, false, run.recorder.failed());
                if leave.progress.leave == Leave::Forced {
                    return;
                }
                continue;
            }
            Some(_) => {}
        }
        let Ok(envelope) = gate.channel.recv() else {
            // **A gate dead at the drain** (S4 x the gate dies): (A).
            if hung_up(gate.channel.as_fd()) {
                gate_died_in_leave(run, leave);
            }
            return;
        };
        match envelope.payload {
            weaver_types::Payload::Frame(frame) => answer(run, envelope.exchange, &frame),
            weaver_types::Payload::Fault(report) => {
                // Latched on a failure (#116), read at the leave's seal, which refuses
                // `DescriptorsUnusable`.
                let _ = run
                    .author
                    .author_fault(&mut run.recorder, Subsystem::Gate, None, &report);
            }
            weaver_types::Payload::Answer(LifecycleAnswer::GateQuiesced)
                if envelope.exchange == exchange =>
            {
                return;
            }
            // A save's answer past its wait, or the list of a call already
            // closed.
            weaver_types::Payload::FilesSaved(_) | weaver_types::Payload::ToolFiles(_) => {}
            // Anything else ends the drain; the lower meets the gate next.
            _ => return,
        }
    }
}

/// **A turn that lost an organ closes failed** (3.0, S3 and S4 x the SPU or
/// the gate dies, ruling (B)): the turn's close and each dead organ's fault
/// are authored, and only then is the dead organ's channel dropped and the
/// organ reaped. **The record holds or service ends**: a record that cannot
/// be authored refuses before anything is torn down (the Planner's ruling of
/// 2026-10-09). Returns the turn that closed, for its dialer's close.
fn close_turn_on_death(
    run: &mut Run,
    context: crate::tools_cgroup::Context,
) -> Result<Option<TurnKey>, ChannelFault> {
    let turn = run.turn_in_flight.take();
    let mut recorded = true;
    if let Some(turn) = turn.as_ref() {
        recorded &= run
            .author
            .author(
                &mut run.recorder,
                weaver_trace::Kind::TurnClosed,
                Subsystem::Coordinator,
                Some(turn),
                Some(weaver_trace::Payload::TurnClosed(
                    weaver_trace::TurnClosed {
                        close: weaver_trace::TurnClose::Stopped {
                            reason: weaver_trace::StopReason::Fault,
                            cause: None,
                        },
                        exchange: run
                            .line_exchange
                            .as_ref()
                            .and_then(crate::authorship::crossing),
                    },
                )),
            )
            .is_ok();
    }
    // **Which organ died is read from its channel's hang-up**: a gate lost
    // in the tool wait, or the SPU lost in the stream or the re-feed; the
    // caller ended service where neither hung up.
    use std::os::fd::AsFd;
    let gate_dead = run
        .gate
        .as_ref()
        .is_some_and(|gate| hung_up(gate.channel.as_fd()));
    let spu_dead = run
        .spu
        .as_ref()
        .is_some_and(|spu| hung_up(spu.decode.as_fd()));
    // **A gate lost mid-turn has `tools/` killed before its death is
    // named** (`weaver-admin-Spec` 6.1): the engine's kill where a call was
    // open, else the worker's own, in the caller's context, a leave's never
    // waiting.
    let from_call = if gate_dead {
        taken_for_death(run)
    } else {
        None
    };
    let contained = if gate_dead {
        from_call.or_else(|| contain_at_gate_death(run, context))
    } else {
        None
    };
    for (organ, dead) in [("gate", gate_dead), ("spu", spu_dead)] {
        if !dead {
            continue;
        }
        let mut account = serde_json::json!({
            "organ": organ,
            "death": "its channel was lost mid-turn",
        });
        let pid = match organ {
            "gate" => run.gate.as_ref().map(|gate| gate.pid),
            _ => run.spu.as_ref().map(|spu| spu.pid),
        };
        if let Some(pid) = pid {
            crate::ending::tell(&mut account, pid);
        }
        if organ == "gate"
            && let Some(words) = containment_words(contained)
        {
            account["containment"] = serde_json::Value::String(words);
            if let Some(from_call) = from_call {
                account["call"] = serde_json::Value::String(
                    if from_call.shell_con.is_some() {
                        "closed killed by the fault once tools/ and shell-con/ were contained"
                    } else {
                        "closed killed by the fault once tools/ was contained"
                    }
                    .to_string(),
                );
            }
        }
        // **A gate that lost shell-con says so**, in its last word.
        if organ == "gate"
            && let Some(line) = run.gate.as_ref().and_then(|gate| gate.last_word.take())
            && says_shell_con_lost(Some(&line))
        {
            run.shell_con_lost = true;
            account["last_word"] =
                serde_json::from_str(&line).unwrap_or(serde_json::Value::String(line));
        }
        let account = account.to_string();
        recorded &= run
            .author
            .author_fault(
                &mut run.recorder,
                Subsystem::Coordinator,
                turn.as_ref(),
                &crate::authorship::harness_report(
                    weaver_types::FaultCase::OrganDeathObserved,
                    &account,
                ),
            )
            .is_ok();
    }
    if !recorded {
        return Err(ChannelFault::Closed);
    }
    if gate_dead && let Some(gate) = run.gate.take() {
        drop(gate.channel);
        reap_by(gate.pid, lower_window());
    }
    if spu_dead && let Some(spu) = run.spu.take() {
        let pid = spu.pid;
        drop(spu);
        reap_by(pid, lower_window());
    }
    // The turn closed `Stopped { reason: fault }` above, its one close: a
    // `tools/` that would not empty, or a kill not delivered, ends service.
    if ends_service(contained) || lost_while_serving(run, context) {
        return Err(ChannelFault::Closed);
    }
    Ok(turn)
}

/// Whether `channel` has something to read, or has hung up, before
/// `deadline`: a poll for the time remaining, an interrupted wait resumed.
fn readable_by(channel: &OrganChannel, deadline: std::time::Instant) -> bool {
    use nix::poll::{PollFd, PollFlags, poll};
    use std::os::fd::AsFd;
    loop {
        // **Past the deadline, nothing is read**, however readable the
        // channel stays: a peer that floods it cannot hold the wait open
        // (Codex on #119, round 1). An expiry is believed only once the clock
        // agrees.
        if std::time::Instant::now() >= deadline {
            return false;
        }
        let wait = poll_timeout_until(Some(deadline));
        let mut fds = [PollFd::new(channel.as_fd(), PollFlags::POLLIN)];
        match poll(&mut fds, wait) {
            Ok(0) if std::time::Instant::now() < deadline => continue,
            Ok(0) => return false,
            Ok(_) => return true,
            Err(nix::errno::Errno::EINTR) => continue,
            Err(_) => return true,
        }
    }
}

/// **A declared bound's deadline, as checked time** (`weaver-coordinator-Spec`
/// section 6, the bounds): `bound_s` seconds from now, or none where the
/// bound is absent or the clock cannot hold the deadline, either of which is
/// unbounded.
pub(crate) fn deadline_after(bound_s: Option<u64>) -> Option<std::time::Instant> {
    std::time::Instant::now().checked_add(std::time::Duration::from_secs(bound_s?))
}

/// **A gate dying during a leave turns it forced** (`weaver-admin-Spec` 3.0,
/// S4, S5 and S6 x the gate dies, ruling (A)): its death is a `fault`, its
/// channel dropped and the organ reaped, and the leave turns forced from where
/// it stands, no `forced_by`, the graceful caller's cause kept. The save
/// point's legs go on, needing no gate.
fn gate_died_in_leave(run: &mut Run, leave: &mut PendingLeave) {
    if let Some(gate) = run.gate.take() {
        // Inside a leave the worker kills `tools/` and does not wait (6.1).
        let contained = taken_for_death(run)
            .or_else(|| contain_at_gate_death(run, crate::tools_cgroup::Context::Leave));
        author_gate_death(
            run,
            gate.pid,
            gate.last_word.take(),
            "its channel was lost during the leave",
            contained,
        );
        drop(gate.channel);
        reap_by(gate.pid, lower_window());
    }
    leave.progress.leave = crate::lifecycle_table::Leave::Forced;
}

/// **The worker's handle on `tools/`, or the gate's arm's refusal**
/// (`weaver-coordinator-Spec` section 2.2; `weaver-admin-Spec` 6.1, the worker's
/// row): a worker that cannot open or judge it stands no gate, refusing
/// `BoundaryUnverified` wrapped `OrganRefused` as any refusal of the gate's
/// arm is, the reason on standard error.
fn open_tools() -> Result<crate::tools_cgroup::ToolsCgroup, LifecycleRefusal> {
    crate::tools_cgroup::ToolsCgroup::open_from_own()
        .map_err(|refused| gate_unverified("tools/", refused))
}

/// **The gate's handles, or the gate's arm's refusal** (`weaver-coordinator-Spec`
/// section 2.2): `tools/` always, and `shell-con/` only where the enter carries
/// shell-con's grant, so with no grant nothing is opened for 5.
type GateHandles = (
    crate::tools_cgroup::ToolsCgroup,
    Option<crate::tools_cgroup::ShellConCgroup>,
);

fn open_gate_handles(
    binding: &weaver_types::EnterBinding,
) -> Result<GateHandles, LifecycleRefusal> {
    let tools = open_tools()?;
    let shell_con = if shell_con_granted(binding) {
        Some(open_shell_con()?)
    } else {
        None
    };
    Ok((tools, shell_con))
}

/// **The worker's handle on `shell-con/`, or the gate's arm's refusal**
/// (`weaver-coordinator-Spec` section 2.2; `weaver-admin-Spec` 6.1, the gate's
/// handle): opened only where the enter carries shell-con's grant, and
/// refused as `tools/` is.
fn open_shell_con() -> Result<crate::tools_cgroup::ShellConCgroup, LifecycleRefusal> {
    crate::tools_cgroup::ShellConCgroup::open_from_own()
        .map_err(|refused| gate_unverified("shell-con/", refused))
}

/// **The load's `shell_con` member**: the interpreter and tree of the grant's
/// `python`, where the enter carries a grant that holds one.
fn shell_con_identity(
    binding: &weaver_types::EnterBinding,
) -> Option<weaver_trace::ShellConIdentity> {
    let weaver_types::EnterBinding::Serving {
        shell_con: Some(grant),
        ..
    } = binding
    else {
        return None;
    };
    let python = grant.python.as_ref()?;
    Some(weaver_trace::ShellConIdentity {
        // Lossless: the grant reaches the worker only parsed from the enter's
        // JSON, whose strings are UTF-8, and a path that is not cannot be
        // serialized onto the enter at all.
        interpreter: python.interpreter.display().to_string(),
        tree_sha256: python.tree_sha256.clone(),
    })
}

/// Whether this run's member keeps a changes file (`weaver-state-Spec` section
/// 3.1): a serving run's, with no files of its own.
fn keeps_changes(binding: &weaver_types::EnterBinding) -> bool {
    matches!(binding, weaver_types::EnterBinding::Serving { .. }) && !shell_con_granted(binding)
}

/// Whether the enter carries shell-con's grant, which a serving binding
/// alone can.
fn shell_con_granted(binding: &weaver_types::EnterBinding) -> bool {
    matches!(
        binding,
        weaver_types::EnterBinding::Serving {
            shell_con: Some(_),
            ..
        }
    )
}

/// The gate's arm refused `BoundaryUnverified`, wrapped `OrganRefused`, the
/// reason on standard error naming the cgroup.
fn gate_unverified(cgroup: &str, refused: crate::tools_cgroup::OpenRefused) -> LifecycleRefusal {
    eprintln!("weaver-coordinator: the agent's {cgroup} cgroup {refused}");
    LifecycleRefusal::OrganRefused {
        organ: weaver_types::RefusingOrgan::Gate,
        reason: Box::new(LifecycleRefusal::BoundaryUnverified),
    }
}

/// **The gate's fork**: its end at 3, the handle on `tools/` at 4 and, where
/// shell-con is granted, the handle on `shell-con/` at 5, by the channels' own
/// order (`weaver-coordinator-Spec` section 2.2), and no argument.
///
/// # Safety
///
/// [`crate::spawn::fork_organ`]'s: the caller is the serving thread.
unsafe fn fork_gate(
    binary: &std::path::Path,
    end: &crate::channel::ChildEnd,
    tools: std::os::fd::BorrowedFd<'_>,
    shell_con: Option<std::os::fd::BorrowedFd<'_>>,
    stderr: Option<std::os::fd::RawFd>,
) -> Result<nix::unistd::Pid, nix::Error> {
    let mut ends = vec![end.as_fd(), tools];
    ends.extend(shell_con);
    // SAFETY: the caller's.
    unsafe {
        crate::spawn::fork_organ(
            weaver_types::domain::Domain::Gate,
            binary,
            &ends,
            &[],
            &[],
            stderr,
        )
    }
}

use crate::tools_cgroup::Contained;

/// **The unwind's sweep of `tools/` alone** (`weaver-admin-Spec` 6.1, the
/// worker's rows), `None` where no handle was opened (a run with no gate):
/// shell-con is admin's, and the run end ends it with the agent's cgroup.
fn contain_tools(run: &Run, context: crate::tools_cgroup::Context) -> Option<Contained> {
    run.tools.as_ref().map(|tools| Contained {
        context,
        tools: crate::tools_cgroup::contain(tools, context, crate::tools_cgroup::CONTAINMENT_BOUND),
        shell_con: None,
    })
}

/// **An earlier kill, taken by the death that names it**, with `shell-con/`
/// killed now where the run holds one and that kill did not reach it
/// (`weaver-coordinator-Spec` section 2.2): the interrupt's kill past the
/// lower's bound reads no death and contains `tools/` alone, and a death met
/// before the lower takes it here, in the context it was made in.
fn taken_for_death(run: &mut Run) -> Option<Contained> {
    let mut contained = run.gate_contained.take()?;
    if contained.shell_con.is_none()
        && let Some(shell_con) = run.shell_con.as_ref()
    {
        contained.shell_con = Some(crate::tools_cgroup::contain_shell_con(
            shell_con,
            contained.context,
            crate::tools_cgroup::CONTAINMENT_BOUND,
        ));
    }
    Some(contained)
}

/// **The worker's kill at the gate's death** (`weaver-coordinator-Spec` section
/// 2.2): `tools/`, and `shell-con/` beside it where shell-con is granted.
fn contain_at_gate_death(run: &Run, context: crate::tools_cgroup::Context) -> Option<Contained> {
    run.tools.as_ref().map(|tools| {
        crate::tools_cgroup::contain_at_death(
            tools,
            run.shell_con.as_ref(),
            context,
            crate::tools_cgroup::CONTAINMENT_BOUND,
        )
    })
}

/// **The context a gate's death meets `tools/` in** (6.1): a leave held,
/// which the table's at-rest position does not show (a turn's answer that
/// finds the gate gone with a leave the turn held), is a leave's, and
/// nothing waits on `tools/` inside a leave; otherwise the worker serves.
fn death_context(run: &Run) -> crate::tools_cgroup::Context {
    if run.leave.is_some() {
        crate::tools_cgroup::Context::Leave
    } else {
        crate::tools_cgroup::Context::Serving
    }
}

/// **Whether a containment ends service** (6.1, the worker's rows): while
/// serving, a `tools/` that did not empty within the bound, or a kill the
/// write and the fallback both failed to deliver, and **every gate death
/// that reached a granted shell-con**, whatever its containment came to, the
/// shell-con not being needed again within the load (`weaver-coordinator-Spec`
/// section 2.2). Inside a leave nothing ends service; the leave goes on.
fn ends_service(contained: Option<Contained>) -> bool {
    use crate::tools_cgroup::{Containment, Context};
    contained.is_some_and(|contained| {
        contained.context == Context::Serving
            && (matches!(
                contained.tools,
                Containment::PastBound | Containment::Undelivered
            ) || contained.shell_con.is_some())
    })
}

/// What the gate's death account says of the containment.
/// **Each cgroup's outcome, `tools/` then `shell-con/`** (`weaver-coordinator-Spec`
/// section 2.2, on the operator's approval of 2026-12-21), joined by `; ` in
/// the account's one `containment` member, so an account with no shell-con
/// granted reads as before.
fn containment_words(contained: Option<Contained>) -> Option<String> {
    use crate::tools_cgroup::Containment;
    contained.map(|contained| {
        let tools = match contained.tools {
            Containment::Emptied => "tools/ killed and emptied",
            Containment::Delivered => "tools/ killed, not waited on inside the leave",
            Containment::PastBound => "tools/ killed and not empty within the bound: service ends",
            Containment::Undelivered => {
                "containment failed: the write of cgroup.kill and the pinned fallback both failed, the kill not delivered"
            }
        };
        let shell_con = contained.shell_con.map(|shell_con| match shell_con {
            Containment::Emptied => "shell-con/ killed and emptied",
            Containment::Delivered => "shell-con/ killed, not waited on inside the leave",
            Containment::PastBound => "shell-con/ killed and not empty within the bound",
            Containment::Undelivered => {
                "shell-con/ containment failed: the write of cgroup.kill failed, the kill not delivered"
            }
        });
        match shell_con {
            Some(shell_con) => format!("{tools}; {shell_con}"),
            None => tools.to_string(),
        }
    })
}

/// **The unwind's undelivered sweep** as its own `fault`
/// (`tools_containment_undelivered`, `weaver-coordinator-PRD` section 5): the
/// account names the organ whose `tools/` it was and what the containment
/// came to, and no death. Latched on a failure (#116), read at the seal.
fn author_containment_undelivered(run: &mut Run, contained: Option<Contained>) {
    let mut account = serde_json::json!({"organ": "gate"});
    if let Some(words) = containment_words(contained) {
        account["containment"] = serde_json::Value::String(words);
    }
    let _ = run.author.author_fault(
        &mut run.recorder,
        Subsystem::Coordinator,
        None,
        &crate::authorship::harness_report(
            weaver_types::FaultCase::ToolsContainmentUndelivered,
            &account.to_string(),
        ),
    );
}

/// The gate's death as a `fault`, its last word riding the account where it
/// spoke one that parses.
fn author_gate_death(
    run: &mut Run,
    pid: nix::unistd::Pid,
    last_word: Option<String>,
    death: &str,
    contained: Option<Contained>,
) {
    run.shell_con_lost |= says_shell_con_lost(last_word.as_deref());
    let mut account = serde_json::json!({"organ": "gate", "death": death});
    crate::ending::tell(&mut account, pid);
    if let Some(line) = last_word {
        account["last_word"] =
            serde_json::from_str(&line).unwrap_or(serde_json::Value::String(line));
    }
    if let Some(words) = containment_words(contained) {
        account["containment"] = serde_json::Value::String(words);
    }
    // Latched on a failure (#116), read at the leave's seal, which refuses
    // `DescriptorsUnusable`.
    let _ = run.author.author_fault(
        &mut run.recorder,
        Subsystem::Coordinator,
        None,
        &crate::authorship::harness_report(
            weaver_types::FaultCase::OrganDeathObserved,
            &account.to_string(),
        ),
    );
}

/// **The leave's answer to every dialer it holds** (`weaver-admin-Spec`
/// section 3, the seal, step 7): its own and every held join's, the same
/// answer each. A dialer gone is not this leave's failure.
fn answer_all(
    leave: &crate::engine::PendingLeave,
    answer: Result<LifecycleAnswer, LifecycleRefusal>,
    latched: bool,
) {
    // **Over a latched record every held caller is refused
    // `DescriptorsUnusable`** (#116), as the seal refuses: nothing the leave
    // would answer is announced over a record missing an event.
    let answer = if latched {
        Err(LifecycleRefusal::DescriptorsUnusable)
    } else {
        answer
    };
    let payload = match answer {
        Ok(answer) => weaver_types::Payload::Answer(answer),
        Err(refusal) => weaver_types::Payload::Refusal(refusal),
    };
    let dialers = std::iter::once((&leave.connection, &leave.exchange)).chain(
        leave
            .joins
            .iter()
            .map(|(connection, exchange)| (connection, exchange)),
    );
    for (connection, exchange) in dialers {
        let _ = deliver(
            connection,
            &OrganEnvelope {
                exchange: exchange.clone(),
                position: Position::Close,
                payload: payload.clone(),
            },
        );
    }
}

/// **The leave's sweep of the listener's backlog** (`weaver-coordinator-Spec`
/// section 6; `weaver-admin-Spec` section 3, the seal, step 3): every dial
/// pending now is accepted without waiting and heard, a peer that is not
/// root refused at the accept as ever.
fn hear_dials(
    listener: &crate::channel::CoordinationListener,
    leave: &mut crate::engine::PendingLeave,
    fixed: bool,
    latched: bool,
) {
    loop {
        match listener.try_accept_root() {
            Ok(Some(connection)) => hear_dial(connection, leave, fixed, latched),
            Err(ChannelFault::WrongPeer { .. }) => continue,
            Ok(None) | Err(_) => return,
        }
    }
}

/// **One dial heard while a leave is pending** (S4 to S7): its directive is
/// read inside the state seam's answer bound, a dialer that says nothing by
/// then being dropped. A `JoinLeave` joins the leave
/// ([`crate::engine::PendingLeave::join`]), `fixed` from S7 on; an `Observe`
/// answers `InTransition`; any other directive is `OutOfOrder`, a `Leave`
/// meeting a pending leave included (`weaver-coordinator-Spec` section 6).
///
/// **Over a latched record (#116) nothing is answered**: every dial, a join
/// included, is dropped unanswered, admin concluding as for no answer.
fn hear_dial(
    connection: OrganChannel,
    leave: &mut crate::engine::PendingLeave,
    fixed: bool,
    latched: bool,
) {
    // The record latch precedes the read, so a latched record reads and
    // answers nothing.
    if latched {
        return;
    }
    let Some(deadline) = std::time::Instant::now().checked_add(std::time::Duration::from_millis(
        crate::state::ANSWER_BOUND_MS,
    )) else {
        return;
    };
    if !readable_by(&connection, deadline) {
        return;
    }
    let Ok(envelope) = receive_entered(&connection, latched) else {
        return;
    };
    let answer = match envelope.payload {
        weaver_types::Payload::Directive(LifecycleDirective::JoinLeave { cause }) => {
            leave.join(connection, envelope.exchange, cause, fixed);
            return;
        }
        weaver_types::Payload::Directive(LifecycleDirective::Observe) => {
            weaver_types::Payload::Answer(LifecycleAnswer::InTransition {
                constituents: Vec::new(),
            })
        }
        weaver_types::Payload::Directive(_) => {
            weaver_types::Payload::Refusal(LifecycleRefusal::OutOfOrder)
        }
        _ => return,
    };
    let _ = deliver(
        &connection,
        &OrganEnvelope {
            exchange: envelope.exchange,
            position: Position::Close,
            payload: answer,
        },
    );
}

/// **A poll's wait to `deadline`**, `None` being unbounded: the time
/// remaining, rounded up so the wait reaches the deadline rather than
/// stopping short of it by the truncated fraction, and clamped to what a poll
/// takes. The one conversion every deadline wait of the leave and the turn
/// shares.
pub(crate) fn poll_timeout_until(deadline: Option<std::time::Instant>) -> nix::poll::PollTimeout {
    use nix::poll::PollTimeout;
    let Some(deadline) = deadline else {
        return PollTimeout::NONE;
    };
    let remaining = deadline.saturating_duration_since(std::time::Instant::now());
    PollTimeout::try_from(i32::try_from(remaining.as_micros().div_ceil(1000)).unwrap_or(i32::MAX))
        .unwrap_or(PollTimeout::MAX)
}

/// Which of two descriptors is readable or hung up, `0` or `1`, the first
/// argument winning where both are, so the caller ranks them; `None` once
/// `deadline` passes, and with no deadline the wait is unbounded.
fn wait_either(
    first: std::os::fd::BorrowedFd<'_>,
    second: std::os::fd::BorrowedFd<'_>,
    deadline: Option<std::time::Instant>,
) -> Option<usize> {
    use nix::poll::{PollFd, PollFlags, poll};
    loop {
        // Past the deadline, nothing is read, however readable either stays.
        if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
            return None;
        }
        let wait = poll_timeout_until(deadline);
        let mut fds = [
            PollFd::new(first, PollFlags::POLLIN),
            PollFd::new(second, PollFlags::POLLIN),
        ];
        match poll(&mut fds, wait) {
            Ok(0) if deadline.is_some_and(|d| std::time::Instant::now() >= d) => return None,
            Ok(0) | Err(nix::errno::Errno::EINTR) => continue,
            // A failed poll reads as the first readable, whose read then
            // meets the failure.
            Err(_) => return Some(0),
            Ok(_) => {}
        }
        let woken = PollFlags::POLLIN | PollFlags::POLLHUP | PollFlags::POLLERR;
        for (at, fd) in fds.iter().enumerate() {
            if fd
                .revents()
                .is_some_and(|revents| revents.intersects(woken))
            {
                return Some(at);
            }
        }
    }
}

/// Whether the gate's or the SPU's channel hung up, the organ dead.
fn organ_hung_up(run: &Run) -> bool {
    use std::os::fd::AsFd;
    run.gate
        .as_ref()
        .is_some_and(|gate| hung_up(gate.channel.as_fd()))
        || run
            .spu
            .as_ref()
            .is_some_and(|spu| hung_up(spu.decode.as_fd()))
}

/// The organs whose channel their process left, by name.
fn gone(run: &Run) -> Vec<(&'static str, nix::unistd::Pid)> {
    use std::os::fd::AsFd;
    [
        (
            "spu",
            run.spu
                .as_ref()
                .map(|spu| (hung_up(spu.lifecycle.as_fd()), spu.pid)),
        ),
        (
            "gate",
            run.gate
                .as_ref()
                .map(|gate| (hung_up(gate.channel.as_fd()), gate.pid)),
        ),
        (
            "classify",
            run.classify
                .as_ref()
                .map(|arm| (hung_up(arm.channel.as_fd()), arm.pid)),
        ),
    ]
    .into_iter()
    .filter_map(|(name, organ)| organ.filter(|(gone, _)| *gone).map(|(_, pid)| (name, pid)))
    .collect()
}

/// Whether a channel's peer hung up: a zero-timeout poll reading its end.
pub(crate) fn hung_up(fd: std::os::fd::BorrowedFd<'_>) -> bool {
    use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
    let mut fds = [PollFd::new(fd, PollFlags::POLLIN)];
    matches!(poll(&mut fds, PollTimeout::ZERO), Ok(n) if n > 0)
        && fds[0]
            .revents()
            .is_some_and(|revents| revents.intersects(PollFlags::POLLHUP | PollFlags::POLLERR))
}

/// Reaps a forked organ so it does not stay a zombie entry for the life of the
/// worker. The wait is bounded by the organ's own exit: both organs are sent
/// their closing directive and have their channel dropped first, so the read
/// that follows returns closure and the process exits.
fn reap(pid: nix::unistd::Pid) {
    let _ = nix::sys::wait::waitpid(pid, None);
}

/// **A dead organ is reaped inside the lower bound** (`weaver-admin-Spec`
/// 3.0, S4, S5, S6 and S10 x the gate dies: "reaps the gate, inside the
/// lower bound"; and the SPU's death the run serves on past, Codex on #119,
/// round 1): an organ whose channel hung up but whose process lingers is
/// killed at the bound, never waited on unbounded, which would hold the run
/// the table says serves on.
fn lower_window() -> Option<std::time::Instant> {
    std::time::Instant::now().checked_add(std::time::Duration::from_millis(
        weaver_types::LOWER_BOUND_MS,
    ))
}

/// [`reap`] by a deadline where one stands (`weaver-coordinator-Spec` section 6,
/// the shared deadline): an organ not exited by it is killed (`SIGKILL`),
/// then reaped.
fn reap_by(pid: nix::unistd::Pid, deadline: Option<std::time::Instant>) {
    use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
    let Some(deadline) = deadline else {
        return reap(pid);
    };
    loop {
        match waitpid(pid, Some(WaitPidFlag::WNOHANG)) {
            Ok(WaitStatus::StillAlive) => {}
            // Exited, or not this worker's child to wait on.
            _ => return,
        }
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            let _ = nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGKILL);
            return reap(pid);
        }
        std::thread::sleep(remaining.min(std::time::Duration::from_millis(10)));
    }
}

/// [`exchange`] with its answer read by `deadline` where one stands; an
/// answer not there by it is `NoResidency`, the organ unconfirmed.
fn exchange_by(
    channel: &OrganChannel,
    opener: Opener,
    ordinal: u64,
    organ: weaver_types::RefusingOrgan,
    directive: LifecycleDirective,
    deadline: Option<std::time::Instant>,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    let Some(deadline) = deadline else {
        return exchange(channel, opener, ordinal, organ, directive);
    };
    channel
        .send(&OrganEnvelope {
            exchange: ExchangeId { opener, ordinal },
            position: Position::Open,
            payload: weaver_types::Payload::Directive(directive),
        })
        .map_err(|_| LifecycleRefusal::NoResidency)?;
    if !readable_by(channel, deadline) {
        return Err(LifecycleRefusal::NoResidency);
    }
    match channel.recv() {
        Ok(envelope) => match envelope.payload {
            weaver_types::Payload::Answer(answer) => Ok(answer),
            weaver_types::Payload::Refusal(reason) => Err(LifecycleRefusal::OrganRefused {
                organ,
                reason: Box::new(reason),
            }),
            _ => Err(LifecycleRefusal::Malformed),
        },
        Err(_) => Err(LifecycleRefusal::NoResidency),
    }
}

/// Opens one exchange on an organ channel and reads its answer, carrying a
/// refusing organ's reason into the aggregate unchanged.
fn exchange(
    channel: &OrganChannel,
    opener: Opener,
    ordinal: u64,
    organ: weaver_types::RefusingOrgan,
    directive: LifecycleDirective,
) -> Result<LifecycleAnswer, LifecycleRefusal> {
    channel
        .send(&OrganEnvelope {
            exchange: ExchangeId { opener, ordinal },
            position: Position::Open,
            payload: weaver_types::Payload::Directive(directive),
        })
        .map_err(|_| LifecycleRefusal::NoResidency)?;
    match channel.recv() {
        Ok(envelope) => match envelope.payload {
            weaver_types::Payload::Answer(answer) => Ok(answer),
            // The refusing organ is the one the caller spoke to: a gate
            // refusal reported as the SPU's would have the peer acting on the
            // wrong organ.
            weaver_types::Payload::Refusal(reason) => Err(LifecycleRefusal::OrganRefused {
                organ,
                reason: Box::new(reason),
            }),
            _ => Err(LifecycleRefusal::Malformed),
        },
        Err(_) => Err(LifecycleRefusal::NoResidency),
    }
}

pub(crate) fn clear_dumpable() -> Result<(), AdoptionFault> {
    // SAFETY: prctl with PR_SET_DUMPABLE affects only this process.
    let rc = unsafe { nix::libc::prctl(nix::libc::PR_SET_DUMPABLE, 0, 0, 0, 0) };
    if rc == -1 {
        return Err(AdoptionFault::DumpableNotCleared {
            errno: std::io::Error::last_os_error().raw_os_error().unwrap_or(0),
        });
    }
    Ok(())
}

/// The column ask's derivation, per `weaver-coordinator-Spec` section 6.1: the
/// ask is written where and only where the binding is diagnostic and the
/// readout is elected. A serving harness never writes it - the discipline
/// `weaver-spu-PRD` section 13.7 watches on this crate - and a diagnostic
/// load without the election asks nothing, the registry's second arm
/// waiting for exactly that ask.
///
/// conforms: harness-serving-writes-no-column-ask
fn column_ask_for(diagnostic: bool, readout_elected: bool) -> bool {
    diagnostic && readout_elected
}

/// **The trace queue's peak at the leave** (#120; `weaver-coordinator-Spec`
/// section 4): the run's peak depth, the queue's capacity and the high-water
/// mark, one JSON line in the harness's diagnostic form, the evidence for
/// [`weaver_trace::QUEUE_DEPTH`] that the pressure fault, silent below the
/// mark, does not give.
fn queue_peak_notice(peak: usize) -> String {
    serde_json::json!({
        "organ": "coordinator",
        "queue": "trace",
        "peak": peak,
        "depth": weaver_trace::QUEUE_DEPTH,
        "mark": weaver_trace::HIGH_WATER_MARK,
    })
    .to_string()
}

/// The typed line that names what a diagnostic enter waits on, per
/// `weaver-coordinator-Spec` section 6.1 as of 2026-09-06: the door stands under
/// a diagnostic binding alone, so a serving load names no wait.
fn parked_ask_notice(bound_ms: u64) -> String {
    serde_json::json!({
        "organ": "coordinator",
        "waiting": "the state member's preload seal",
        "binding": "diagnostic",
        "bound_ms": bound_ms,
    })
    .to_string()
}

/// **The tee's election from the enter's**, the floor's spelling in and the
/// tee's own out. `carried`, what the operator's rules read, crosses as `keys`
/// does (`weaver-trace-Spec` section 11).
///
/// **`turn.closed` crosses under every election**, as its envelope at least,
/// since a load after a crash lands the changes of finished turns alone
/// (`weaver-state-Spec` section 3.1). It is named here, so the `load` event's
/// `tee` says by itself what reached state.
fn tee_election_of(election: &weaver_types::StateElection) -> weaver_trace::Election {
    let elected = |entries: &[weaver_types::ElectedKindConfig]| {
        entries
            .iter()
            .map(|elected| weaver_trace::ElectedKind {
                kind: elected.kind.clone(),
                paths: elected.paths.clone(),
            })
            .collect::<Vec<_>>()
    };
    let mut keys = elected(&election.keys);
    if !election.all_kinds && !keys.iter().any(|key| key.kind == "turn.closed") {
        keys.push(weaver_trace::ElectedKind {
            kind: "turn.closed".into(),
            paths: Vec::new(),
        });
    }
    weaver_trace::Election {
        all_kinds: election.all_kinds,
        keys,
        carried: elected(&election.carried),
    }
}

/// **Whether the member's answer to `restored` agrees with the enter's
/// lineage**, per `weaver-coordinator-Spec` section 6.1: a miss or a refusal
/// disagrees, an empty answer agrees with an enter naming no save point and
/// with nothing else, and a stamp agrees where its digest, run, sequence and
/// turn equal the lineage's four, `named_at_restore` and `built_from` being
/// admin's resolution and never the member's to answer. The reason names
/// what disagreed, for the diagnostic stream.
fn restored_agrees(
    answered: Option<&crate::state::RestoredAnswer>,
    lineage: Option<&weaver_types::Lineage>,
) -> Result<(), String> {
    use crate::state::RestoredAnswer;
    match (answered, lineage) {
        (None, _) => Err("the restored ask was not answered".into()),
        (Some(RestoredAnswer::Refused(reason)), _) => {
            Err(format!("the member refused the save point: {reason}"))
        }
        (Some(RestoredAnswer::Empty), None) => Ok(()),
        (Some(RestoredAnswer::Empty), Some(lineage)) => Err(format!(
            "the member stood empty where the enter names save point {}",
            lineage.save_point
        )),
        (Some(RestoredAnswer::Lineage(stamp)), None) => Err(format!(
            "the member restored save point {} where the enter names none",
            stamp.digest
        )),
        (Some(RestoredAnswer::Lineage(stamp)), Some(lineage)) => {
            if stamp.digest == lineage.save_point
                && stamp.run == lineage.run.0
                && stamp.sequence == lineage.sequence
                && stamp.turn == lineage.turn
            {
                Ok(())
            } else {
                Err(format!(
                    "the member restored {}:{}:{}:{} where the enter names {}:{}:{}:{}",
                    stamp.digest,
                    stamp.run,
                    stamp.sequence,
                    stamp.turn,
                    lineage.save_point,
                    lineage.run.0,
                    lineage.sequence,
                    lineage.turn
                ))
            }
        }
    }
}

/// A lineage as the record names it.
fn trace_lineage(lineage: &weaver_types::Lineage) -> weaver_trace::Lineage {
    weaver_trace::Lineage {
        save_point: lineage.save_point.clone(),
        run: lineage.run.0.clone(),
        sequence: lineage.sequence,
        turn: lineage.turn,
        named_at_restore: lineage.named_at_restore,
        built_from: lineage
            .built_from
            .as_ref()
            .map(|branch| weaver_trace::Branch {
                parent: branch.parent.0.clone(),
                run: branch.run.0.clone(),
                through: branch.through,
            }),
    }
}

/// **A row of `queries` that does not prove refuses by its name**
/// (`state-management-spec-15` VB-QUERIES): `ConfigInvalid` naming
/// `queries.<name>`, at a load and at an install alike. The member says why on
/// its standard error.
fn query_refused(name: &str) -> LifecycleRefusal {
    eprintln!(
        "{}",
        serde_json::json!({"organ": "coordinator", "refusal": "query-row", "name": name})
    );
    LifecycleRefusal::ConfigInvalid {
        field: Some(weaver_types::FieldName(format!(
            "{}.{name}",
            weaver_trace::CLEARED_QUERIES
        ))),
    }
}

/// **A save point, taken at rest through the seam's four legs and recorded**,
/// per `weaver-coordinator-Spec` section 6 on the operator's rulings of
/// 2026-10-06 on #1: the leave's, before the `unload` event, and the
/// operator's on demand through admin's `save-point` verb. `Ok(None)` is a run
/// with no member or under a diagnostic binding, which takes none; `Err`
/// names the leg that missed, and nothing is authored for it. The `save_point`
/// event is authored on the member's `finished` answer, so the record names
/// only a file that has its finished name, and the report carries the
/// event's own position for admin's manifest.
fn take_save_point(
    run: &mut Run,
    cause: Option<weaver_types::Cause>,
) -> Result<Option<weaver_types::SavePointReport>, weaver_types::SavePointLeg> {
    if run.recorder.serving().is_none() {
        return Ok(None);
    }
    if run.state.is_none() {
        return Ok(None);
    }
    // **No save point after the tee was lost** (the operator's ruling of
    // 2026-10-08 on #99, R1): the tee detaches silently on a stalled or
    // broken seam, and every distillate since is missing from the holdings,
    // while the seam, a clone of the same socket, still answers. A snapshot
    // now would be stale state published as whole, so the leg is the dead
    // member's: the save point and the clean unload refuse, and a force
    // ends the run with the reset recorded.
    if run
        .recorder
        .serving()
        .is_some_and(weaver_trace::Recorder::tee_lost)
    {
        return Err(weaver_types::SavePointLeg::MemberDead);
    }
    // **The files first**, so the member's save point names the list they are
    // in; a miss asks the member nothing.
    save_files(run).map_err(|word| weaver_types::SavePointLeg::Files { word })?;
    let Some(seam) = run.state.as_mut() else {
        return Ok(None);
    };
    let taken = seam.ask_snapshot(run.files.as_deref())?;
    let position = run
        .author
        .author(
            &mut run.recorder,
            Kind::SavePoint,
            Subsystem::Coordinator,
            None,
            Some(weaver_trace::Payload::SavePoint(
                weaver_trace::SavePointTaken {
                    save_point: taken.stamp.digest.clone(),
                    run: taken.stamp.run.clone(),
                    sequence: taken.stamp.sequence,
                    turn: taken.stamp.turn,
                    name: taken.name.clone(),
                    // **The cause the directive carried** (Codex on #94,
                    // round 7), as `unload` carries its own, so a save point
                    // is attributed to the account that asked for it.
                    cause: cause.map(crate::engine::trace_cause),
                    files: taken.stamp.files.clone(),
                },
            )),
        )
        // The record would not take the event: the file stands finished in
        // the member's room, but a save point the trace does not name is
        // not a fact, per the Planner's rule on #1, so the leg is the
        // finished answer's and the operator retries.
        .map_err(|_| weaver_types::SavePointLeg::Finished)?;
    // **The event's run is this run's, the covered position's the stamp's**
    // (Codex on #94, round 6): after a restore the holdings may still stand
    // at the prior run's position, and the manifest's position names the
    // event, which is in the standing run.
    Ok(Some(weaver_types::SavePointReport {
        save_point: taken.stamp.digest,
        name: taken.name,
        run: weaver_types::RunId(taken.stamp.run),
        sequence: taken.stamp.sequence,
        turn: taken.stamp.turn,
        event_run: run.run.clone(),
        position: position.0,
        files: taken.stamp.files,
        prompt: weaver_types::HeldPrompt::of(&run.held_prompt),
        entries: run.seeded_entries.clone(),
        idle_since: run.loaded.clone().filter(|_| run.recorder.idle()),
    }))
}

/// **How long the coordinator loop waits for a save's answer**: the save's
/// bound and past it the time the gate has to end it, its own wait and the
/// loss's kill.
const FILES_SAVE_WAIT: std::time::Duration =
    std::time::Duration::from_millis(weaver_types::FILES_BOUND_MS + 30_000);

/// How long a gate that said it lost shell-con is waited on to exit, so its
/// last word is whole.
const LOST_GATE_EXIT_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// **The save of the agent's files** (`weaver-coordinator-Spec` section 6):
/// asked of the gate where shell-con is granted and a call of its tools was
/// sent since the files were laid or saved. The list saved replaces the run's
/// at once. A run that lost shell-con has no files to save.
fn save_files(run: &mut Run) -> Result<(), weaver_types::FilesWord> {
    use weaver_types::{FilesOutcome, FilesWord};
    if !run.files_granted {
        return Ok(());
    }
    if run.shell_con_lost {
        return Err(FilesWord::ShellConLost);
    }
    if !run.files_dirty {
        return Ok(());
    }
    run.gate_ordinal += 1;
    let lowered = run.gate.is_none();
    // No gate stands: it died, or it did not lower and was closed. Nothing
    // reaches the files again in this run, so they are lost, and no second
    // try could save them.
    let Some(gate) = run.gate.as_ref().or(run.lowered_gate.as_ref()) else {
        run.shell_con_lost = true;
        return Err(FilesWord::ShellConLost);
    };
    let mut dropped = false;
    let answered = ask_files_save(
        &gate.channel,
        run.gate_ordinal,
        &mut run.held_frames,
        &mut dropped,
    );
    if dropped {
        // Said once for a save, as the engine says it once for a call. A
        // failed write latches the record (#116).
        let account = format!(
            "{{\"organ\":\"coordinator\",\"held-frames-bound\":{}}}",
            crate::engine::MAX_HELD_FRAMES
        );
        let _ = run.author.author_fault(
            &mut run.recorder,
            Subsystem::Coordinator,
            None,
            &crate::authorship::harness_report(
                weaver_types::FaultCase::ClientConnectionFailedMidTurn,
                &account,
            ),
        );
    }
    match answered {
        Ok(FilesOutcome::Saved { list, .. }) if weaver_types::is_sha256_hex(&list) => {
            run.files = Some(list);
            run.files_dirty = false;
            release_lowered_gate(run);
            Ok(())
        }
        Ok(FilesOutcome::Saved { .. }) => Err(FilesWord::StoreFailed),
        Ok(FilesOutcome::Failed { word, .. }) => {
            if word == FilesWord::ShellConLost {
                run.shell_con_lost = true;
                if lowered {
                    lowered_gate_died(run);
                }
            }
            Err(word)
        }
        Err(Unsaved::Silent) => Err(FilesWord::TimeOut),
        Err(Unsaved::Refused) => Err(FilesWord::StoreFailed),
        // A raised gate's death is met at its wake; a lowered one here.
        Err(Unsaved::Gone) => {
            if lowered {
                lowered_gate_died(run);
            }
            Err(FilesWord::ShellConLost)
        }
    }
}

/// Why a save has no answer of its own.
enum Unsaved {
    /// The gate's channel is gone.
    Gone,
    /// Nothing came within the wait.
    Silent,
    /// The gate refused the directive.
    Refused,
}

/// One `FilesSave` and its answer. What the gate sends meanwhile of its own,
/// a dialer's frame or a fault, waits on the shelf, and `dropped` says whether
/// a full shelf let one go.
fn ask_files_save(
    channel: &OrganChannel,
    ordinal: u64,
    held: &mut std::collections::VecDeque<OrganEnvelope>,
    dropped: &mut bool,
) -> Result<weaver_types::FilesOutcome, Unsaved> {
    let exchange = ExchangeId {
        opener: Opener::Coordinator,
        ordinal,
    };
    channel
        .send(&OrganEnvelope {
            exchange: exchange.clone(),
            position: Position::Open,
            payload: weaver_types::Payload::FilesSave,
        })
        .map_err(|_| Unsaved::Gone)?;
    let deadline = std::time::Instant::now() + FILES_SAVE_WAIT;
    loop {
        if !readable_by(channel, deadline) {
            return Err(Unsaved::Silent);
        }
        let envelope = channel.recv().map_err(|_| Unsaved::Gone)?;
        match envelope.payload {
            weaver_types::Payload::FilesSaved(outcome) if envelope.exchange == exchange => {
                return Ok(outcome);
            }
            weaver_types::Payload::Refusal(_) if envelope.exchange == exchange => {
                return Err(Unsaved::Refused);
            }
            weaver_types::Payload::Frame(_) | weaver_types::Payload::Fault(_) => {
                if held.len() < crate::engine::MAX_HELD_FRAMES {
                    held.push_back(envelope);
                } else {
                    *dropped = true;
                }
            }
            // An answer to an exchange no one waits on any more.
            _ => {}
        }
    }
}

/// Closes a gate kept past its lower, and reaps it.
fn release_lowered_gate(run: &mut Run) {
    if let Some(gate) = run.lowered_gate.take() {
        drop(gate.channel);
        reap_by(gate.pid, lower_window());
    }
}

/// **A kept gate found dead at its save** is a gate's death like any other:
/// `shell-con/` and `tools/` killed, the `fault` with its last word, and the
/// organ reaped.
fn lowered_gate_died(run: &mut Run) {
    use std::os::fd::AsFd;
    let Some(gate) = run.lowered_gate.take() else {
        return;
    };
    // Whatever it died of, shell-con goes with it and the files with that.
    run.shell_con_lost = true;
    let _ = hangs_up_by(
        gate.channel.as_fd(),
        std::time::Instant::now() + LOST_GATE_EXIT_WAIT,
    );
    let contained = contain_at_gate_death(run, crate::tools_cgroup::Context::Leave);
    author_gate_death(
        run,
        gate.pid,
        gate.last_word.take(),
        "its channel was lost at the save",
        contained,
    );
    drop(gate.channel);
    reap_by(gate.pid, lower_window());
}

/// Whether `fd`'s peer hangs up by `deadline`, nothing read of it.
pub(crate) fn hangs_up_by(fd: std::os::fd::BorrowedFd<'_>, deadline: std::time::Instant) -> bool {
    use nix::poll::{PollFd, PollFlags, poll};
    loop {
        let mut fds = [PollFd::new(fd, PollFlags::empty())];
        let polled = poll(&mut fds, poll_timeout_until(Some(deadline)));
        if fds[0]
            .revents()
            .is_some_and(|events| events.intersects(PollFlags::POLLHUP | PollFlags::POLLERR))
        {
            return true;
        }
        if std::time::Instant::now() >= deadline
            || !matches!(polled, Ok(_) | Err(nix::errno::Errno::EINTR))
        {
            return false;
        }
    }
}

/// Whether the gate's last word is that it lost shell-con.
fn says_shell_con_lost(last_word: Option<&str>) -> bool {
    last_word
        .and_then(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .is_some_and(|line| line == serde_json::json!({"fault": "shell_con_lost"}))
}

/// **What turns a leave forced in its wind-down** (A): an SPU that is dead, so
/// the wind-down cannot run, or a shell-con that is lost, whose files no save
/// point can name. An agent with no state member asks for no save point, so
/// nothing later would say the second.
fn wind_down_cannot_run(run: &Run) -> bool {
    run.spu.is_none() || run.shell_con_lost
}

/// **A lost shell-con ends service**, as a `tools/` that will not empty does:
/// outside a leave, which goes on forced. The caller says which it is, since a
/// leave being carried out is no longer the run's to show.
fn lost_while_serving(run: &Run, context: crate::tools_cgroup::Context) -> bool {
    run.shell_con_lost && context == crate::tools_cgroup::Context::Serving
}

/// **A restoring run numbers its turns from one**, per `weaver-coordinator-Spec`
/// section 6.1 on the operator's ruling of 2026-10-02 on #59: the ordinal a
/// run starts from is zero whatever the lineage carries, its last turn being
/// a recorded fact that numbers nothing, so the first minted turn is one and
/// the derived seeds draw the new run's own streams.
fn initial_turn_ordinal(_restore: Option<&weaver_types::Lineage>) -> u64 {
    0
}

/// The enter's answered identity ask reaches the record as a `recall`
/// event, per `weaver-trace-Spec` section 3's recall clause, before the open
/// is built from it, naming beside the answer's identities the digest of each
/// message the open seats (#617), the load's record of what it seated.
/// **A recall the recorder will not take is named in a fault rather than
/// refusing the enter**, the miss accounting the seated prefix already runs
/// on: what went unrecorded is the provenance of the prefix the run opens
/// under, which is the case that fault names. The failed authoring latches
/// the record (#116), and the answer to admin reads the latch first, so no
/// turn is served over a lost recall.
fn record_enter_ask(
    author: &crate::authorship::Author,
    recorder: &mut crate::record::Record,
    answered: &[crate::state::Recalled],
    seated: Option<&[weaver_traits::Message]>,
) {
    if let Err(failure) = author.author_identity_recall(recorder, answered, seated) {
        let account = serde_json::json!({
            "organ": "coordinator",
            "miss": "recall-unrecorded",
            "failure": format!("{failure:?}"),
        });
        // Latched on a failure (#116): the answer to admin reads the latch first.
        let _ = author.author_fault(
            recorder,
            Subsystem::Coordinator,
            None,
            &crate::authorship::harness_report(
                weaver_types::FaultCase::IdentityPrefixUnrecorded,
                &account.to_string(),
            ),
        );
    }
}

#[cfg(test)]
mod files_tests;
#[cfg(test)]
mod tests;

#[path = "lifecycle/diagnostic_admission.rs"]
pub(crate) mod diagnostic_admission;

mod consults;
pub(crate) use consults::ConsultArm;

#[path = "lifecycle/feed.rs"]
mod feed;
#[path = "lifecycle/fork.rs"]
mod fork;

#[path = "lifecycle/diagnostic_setup.rs"]
mod diagnostic_setup;

pub(crate) use diagnostic_admission::receive_entered;
