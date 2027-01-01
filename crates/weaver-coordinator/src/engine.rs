//! conforms: harness-stop-polled-during-the-invocation
//! conforms: harness-stopped-invocation-feeds-no-generation
//! conforms: harness-loop-mints-no-port
//! conforms: harness-extension-seam-at-loaded-and-idle
//! conforms: harness-turn-authors-the-model-events
//! conforms: harness-stop-polled-during-the-stream
//! conforms: harness-elision-authors-from-the-ask
//!
//! Loop 1's seat and the decode surface it composes, per `weaver-coordinator-Spec`
//! sections 6 and 6.1. The loop itself is the builder's: the wire file laid in
//! the agent's loop folder, run behind the loop relay. No loop is compiled into
//! the worker. What this crate holds is the seat and the granted surface the
//! loop composes against.
//!
//! **The extension seam is crossed at loaded-and-idle itself**: loop 0 hands a
//! standing interior to whatever loop 1 the run stands, and takes it back
//! at the stop and at the leave, the bracket discipline being loop 0's for
//! every loop alike. The interior is handed as a borrow, so a loop holds the
//! surface for exactly as long as loop 0 lends it and cannot outlive the run.
//!
//! **The blade is structural.** A port is a type this crate owns with a
//! constructor no consumer can reach, so a loop composes against the granted
//! surface or does not compile. There is no call by which a loop mints a port:
//! [`Ports`] has private fields and a crate-private constructor, and a loop
//! that needs a port this surface does not offer is a capability change
//! entering through the front door as a charter and contract edit.
//!
//! **The turn is loop 0's machinery, granted.** Loop 1 supplies the delta and
//! receives the outcome, and loop 0 drives the append-and-generate exchange,
//! consumes the stream, reads the close, and authors the record. Loop 1
//! authors nothing, which is the sole-writer property held where the turn runs.

use weaver_trace::{Kind, ModelOutput, Payload, Subsystem, TurnClose};

use crate::record::Record;
use weaver_traits::{ContentBlock, Message, Role};
use weaver_types::{TokenAnswer, TokenDirective, TokenRefusal, TurnKey};

use crate::assembly::Prompt;
use crate::authorship::Author;
use crate::channel::{CoordinationListener, DecodeChannel, OrganChannel};

/// The stop a turn heard, held until its answer: the dialer's exchange, owed
/// a close, and the directive's cause, recorded on the turn's close per
/// `weaver-trace-Spec` section 3 as of 2026-10-03. The exchange is `None` once
/// the stop's connection is gone: the stop holds and is answered to nobody.
type StopSlot = Option<(Option<weaver_types::ExchangeId>, weaver_types::Cause)>;

/// **A leave heard mid-turn, held for the serve loop** (`weaver-admin-Spec`
/// 3.0, S3 x unload and x force-unload): admin's connection, kept open until
/// `Left`, the exchange it is answered on, the leave's cause and kind, and
/// its progress among the table's states, from which the run's position is
/// derived.
pub(crate) struct PendingLeave {
    pub(crate) connection: OrganChannel,
    pub(crate) exchange: weaver_types::ExchangeId,
    pub(crate) cause: weaver_types::Cause,
    pub(crate) rollback: bool,
    /// **The first force that turned the still-graceful leave forced**, a
    /// join's cause, named on `unload` (`weaver-admin-Spec` section 3, the
    /// forced unload, joining); none where a bound, a dead organ or the
    /// directive did, or where no join came.
    pub(crate) forced_by: Option<weaver_types::Cause>,
    pub(crate) progress: crate::lifecycle_table::LeaveProgress,
    /// The drain's deadline, the declared drain bound from the leave's
    /// arrival (`weaver-coordinator-Spec` section 6, the bounds); `None` is
    /// unbounded.
    pub(crate) drain_deadline: Option<std::time::Instant>,
    /// Every `JoinLeave` held for the leave's `Left`, its connection and
    /// exchange, answered the same `Left` at the seal's step 7.
    pub(crate) joins: Vec<(OrganChannel, weaver_types::ExchangeId)>,
}

impl PendingLeave {
    /// **A force joining this leave** (`weaver-admin-Spec` section 3, the
    /// forced unload, joining; S4 to S7 x force-unload): admitted only into
    /// an unload's leave, so one a force (S10) or a rollback directed answers
    /// `OutOfOrder`. Admitted, the join turns a leave still graceful forced,
    /// naming its cause as `forced_by` where it is the first force and the
    /// outcome is not yet `fixed` (S7 on), and is held for the same `Left`.
    /// Answers whether this join turned the leave forced.
    pub(crate) fn join(
        &mut self,
        connection: OrganChannel,
        exchange: weaver_types::ExchangeId,
        cause: weaver_types::Cause,
        fixed: bool,
    ) -> bool {
        use crate::lifecycle_table::Leave;
        if self.rollback || self.progress.directed == Leave::Forced {
            let _ = connection.send(&weaver_types::OrganEnvelope {
                exchange,
                position: weaver_types::Position::Close,
                payload: weaver_types::Payload::Refusal(weaver_types::LifecycleRefusal::OutOfOrder),
            });
            return false;
        }
        let turned = !fixed && self.progress.leave == Leave::Graceful;
        if turned {
            self.progress.leave = Leave::Forced;
            self.forced_by = Some(cause);
        }
        self.joins.push((connection, exchange));
        turned
    }
}

/// The loop's own reply text as a clean close names it: the lowercase hex
/// sha256 of its UTF-8 bytes (`weaver-trace-Spec` section 3).
fn text_sha256(text: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

/// The loop's own reply text as a clean close carries it beside that digest, or
/// `None` where its JSON spelling passes [`weaver_trace::REPLY_TEXT_BOUND`]
/// (`weaver-trace-Spec` section 3). A text of more bytes than the bound is never
/// spelled, since a spelling is never shorter than its text.
fn recorded_reply_text(text: &str) -> Option<String> {
    let bound = weaver_trace::REPLY_TEXT_BOUND;
    let fits = text.len() <= bound
        && serde_json::to_string(text).is_ok_and(|spelled| spelled.len() <= bound);
    fits.then(|| text.to_string())
}

/// The floor's cause in the record's spelling: the two crates link downward
/// only, so the harness converts at authorship.
pub(crate) fn trace_cause(cause: weaver_types::Cause) -> weaver_trace::Cause {
    weaver_trace::Cause { uid: cause.uid }
}

/// The classify answer's bound, generous against a forward of tens of
/// milliseconds: the turn thread's protection, and its expiry retires the
/// arm one-strike, the state seam's economics on the label seam.
pub(crate) const CLASSIFY_ANSWER_BOUND_MS: u64 = 30_000;

/// How many envelopes one run's shelf may hold before the surplus is
/// dropped and the drop recorded: the bound on both the queue and the
/// serve loop's appetite, a refusal of hoarding rather than of the client.
pub(crate) const MAX_HELD_FRAMES: usize = 64;

/// The gate seam's grant to the turn: the channel the execution exchange
/// crosses, the ordinal source for harness-opened exchanges, and the shelf
/// for envelopes that arrive while an execution is awaited - a client's turn
/// frame crossing mid-execution is held for the serve loop, never dropped
/// and never answered out of order, and bounded at [`MAX_HELD_FRAMES`].
pub(crate) struct GatePort<'a> {
    pub(crate) channel: &'a crate::channel::OrganChannel,
    pub(crate) ordinal: &'a mut u64,
    pub(crate) held: &'a mut std::collections::VecDeque<weaver_types::OrganEnvelope>,
    /// The handle on `tools/` the worker kills when the gate dies with a call
    /// open (`weaver-admin-Spec` 6.1), `None` where none was opened.
    pub(crate) tools: Option<&'a crate::tools_cgroup::ToolsCgroup>,
    /// The handle on `shell-con/` the same death kills beside `tools/`, `None`
    /// where shell-con is not granted (`weaver-coordinator-Spec` section 2.2).
    pub(crate) shell_con: Option<&'a crate::tools_cgroup::ShellConCgroup>,
    /// Where that kill's outcome is left for the lifecycle, which names it
    /// in the gate's death and ends service on it while serving.
    pub(crate) contained: Option<&'a mut Option<crate::tools_cgroup::Contained>>,
    /// The tools the enter granted, each with its clock (#29,
    /// `weaver-coordinator-Spec` section 6): only a call naming one of them
    /// crosses to the gate, on that tool's clock or what is left of the
    /// turn's tool time.
    pub(crate) granted: crate::tools::GrantedTools,
    /// Set where a call of one of shell-con's tools is sent: the agent's
    /// files may differ from what was last laid or saved, so the next save
    /// point has them saved (`weaver-coordinator-Spec` section 6).
    pub(crate) called: Option<&'a mut bool>,
    /// The monotonic clock a turn's tool time is read from, lent so a test
    /// drives it.
    pub(crate) now: &'a dyn Fn() -> std::time::Instant,
}

/// A call judged fit to send: its opening envelope, and whose bound the clock
/// on it is.
struct Judged {
    opening: weaver_types::OrganEnvelope,
    clock: crate::tools::ClockOf,
}

impl GatePort<'_> {
    /// **A call judged before anything is sent** (`weaver-coordinator-Spec`
    /// section 6): the execution's opening envelope, at the ordinal the
    /// exchange would take and on the lesser of the named tool's clock and
    /// what is left of the turn's tool time, or the words this crate refuses
    /// the call in. Three refusals: a name the enter did not grant; a turn
    /// whose calls have `spent` its tool time; and a call that does not fit
    /// one message of this seam, judged by the encoder the send itself uses,
    /// on the envelope the send would carry, so the judgment and the send
    /// cannot disagree. `spent` is `None` where a leave is held, which sends
    /// no call and so judges no time.
    fn judge(
        &self,
        call: &weaver_traits::ToolCall,
        spent: Option<std::time::Duration>,
    ) -> Result<Judged, String> {
        let Some(own_ms) = self.granted.clock_ms(&call.name) else {
            let elected = self.granted.elected();
            let elected = if elected.is_empty() {
                "no tool".to_string()
            } else {
                elected.join(", ")
            };
            return Err(format!(
                "{} is not a tool this agent's declaration elects (it elects {elected}) - \
                 nothing ran",
                // The model's own text, quoted so that the whole refusal is
                // under the least answer bound.
                crate::tools::quoted(&call.name)
            ));
        };
        let (clock_ms, clock) = match spent {
            Some(spent) => {
                crate::tools::within_the_turn(self.granted.turn_seconds(), own_ms, spent)?
            }
            None => (own_ms, crate::tools::ClockOf::Call),
        };
        let opening = weaver_types::OrganEnvelope {
            exchange: weaver_types::ExchangeId {
                opener: weaver_types::Opener::Coordinator,
                ordinal: *self.ordinal + 1,
            },
            position: weaver_types::Position::Open,
            payload: weaver_types::Payload::Tool(weaver_types::ToolExecution {
                name: weaver_types::ToolName(call.name.clone()),
                arguments: call.arguments.clone(),
                clock_ms,
            }),
        };
        match self.channel.encode(&opening) {
            Err(crate::failure::ChannelFault::Truncated { bound }) => Err(format!(
                "the call is too large to send: a call crosses as one message of at most \
                 {bound} bytes, its name and arguments together, each quote, backslash and \
                 line end in them counted as escaped - nothing ran. Send a smaller call"
            )),
            // Any other fault is the send's to meet, as it was.
            _ => Ok(Judged { opening, clock }),
        }
    }
}

/// How long a gate that answered `shell_con_lost` is waited on to hang up.
const GATE_EXIT_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// Whether an answer is an error in the word `shell_con_lost`.
fn says_shell_con_lost(outcome: &weaver_types::ToolOutcome) -> bool {
    let weaver_types::ToolOutcome::Errored { detail } = outcome else {
        return false;
    };
    serde_json::from_str::<serde_json::Value>(detail)
        .is_ok_and(|detail| detail["word"] == "shell_con_lost")
}

/// The wind-down turn's user message (`weaver-admin-Spec` 3.0, graceful step
/// 3), the harness's own words, constant so the record says what was asked.
pub(crate) const WIND_DOWN_REQUEST: &str = "The agent is unloading now. Summarize the work so far and where it stands, so that it can be resumed after the agent is reloaded. Do not call any tool; a tool call will not run.";

/// **The pressure reading**, per `weaver-coordinator-Spec` section 4: a `fault`
/// authored once per crossing of the recorder's mark, the flag lowered by a
/// reading under it. Shared by the turn's end and the leave's, the leave
/// reading it after the release and before `unload` (section 6, item 6).
pub(crate) fn report_pressure(recorder: &mut Record, author: &Author, reported: &mut bool) {
    let pressure = recorder.pressure();
    if !pressure.over_mark {
        *reported = false;
        return;
    }
    if *reported {
        return;
    }
    *reported = true;
    let account = format!(
        "{{\"organ\":\"coordinator\",\"queued\":{},\"mark\":{}}}",
        pressure.queued,
        weaver_trace::HIGH_WATER_MARK
    );
    // Latched on a failure (#116): read before the turn's dialer is answered, and at the
    // leave's seal.
    let _ = author.author_fault(
        recorder,
        Subsystem::Coordinator,
        None,
        &crate::authorship::harness_report(
            weaver_types::FaultCase::RecorderCommitPressure,
            &account,
        ),
    );
}

/// The granted surface handed to loop 1 at loaded-and-idle, borrowing the
/// standing interior for the seat's lifetime. Its fields are private and its
/// only constructor is crate-private, which is the blade.
pub struct Ports<'a> {
    decode: &'a DecodeChannel,
    author: &'a Author,
    recorder: &'a mut Record,
    turn_ordinal: &'a mut u64,
    /// The run's turn key while a turn runs, per `weaver-coordinator-Spec`
    /// section 3's observe and stop clauses: set when the bracket opens and
    /// cleared when its close lands, so the run reads `Active` for exactly
    /// the bracket's extent. Lent by the run beside the ordinal because the
    /// engine is where the key is minted and where the close is authored,
    /// and a second site predicting the key would be a second source for
    /// one fact.
    turn_in_flight: &'a mut Option<TurnKey>,
    /// What the run was built from, lent so an observation arriving between
    /// tokens is answered from inside the turn with the facts beside the
    /// state, per `weaver-admin-coordinator-contract` section 3.
    load: &'a weaver_types::LoadFacts,
    assembled: Option<Prompt>,
    /// The coordination listener, waited against beside the decode channel
    /// while a generation streams, per Spec 6.1: the stop is heard
    /// mid-stream by `poll`. Private, so the seat carries the ear without
    /// granting the loop a port.
    coordination: &'a CoordinationListener,
    /// The verb connection being served, shared with loop 0's own wait: a
    /// dial accepted mid-stream lands here and is handed back when the
    /// turn returns. `None` for a seat granted outside the serve loop,
    /// which then streams without the ear.
    pending: Option<&'a mut Option<OrganChannel>>,
    /// The gate seam, for the execution exchange. `None` for a seat granted
    /// where no gate stands, whose turns then carry their calls unexecuted:
    /// the assistant's record holds them and no tool-result turn follows,
    /// which is a fact the record shows rather than hides.
    gate: Option<GatePort<'a>>,
    /// The state port, per `weaver-coordinator-Spec` section 6: the seam's ask
    /// end where the leg stands, and `None` where it does not, which the
    /// port serves as the same absence a missing answer does.
    state: Option<&'a mut crate::state::StateSeam>,
    /// The classify port's seam, per `weaver-coordinator-Spec` section 6: the
    /// label seam's near end where the arm stands, and `None` where the
    /// declaration carried no binding.
    classify: Option<&'a crate::channel::ClassifyChannel>,
    /// The session's contexts, each with its fullness pair as its last
    /// answer carried it, per the context ports of `weaver-coordinator-Spec`
    /// section 6: written by the turn from the decode answer and the cuts,
    /// read by the loop before the wall.
    contexts: &'a mut crate::contexts::Contexts,
    /// The further models, lent by the frame that runs a pass of the
    /// operator's loop. None elsewhere, where no name is known.
    consults: Option<&'a mut [crate::lifecycle::ConsultArm]>,
    /// The scale the decode in progress names, `None` for the declared
    /// scale, sent on every generation of the decode, its tool rounds
    /// included (`weaver-coordinator-Spec` section 6, SCL-1).
    decode_scale: Option<f32>,
    /// Whether the recorder's pressure has been reported since it last
    /// crossed the mark, per `weaver-coordinator-Spec` section 4.
    ///
    /// **The flag outlives the seat because the condition does.** A seat is
    /// granted per turn and a full queue is not a per-turn fact, so a flag
    /// held here would re-report on every turn while the depth stayed high,
    /// which is the repetition the once-per-crossing rule refuses.
    pressure_reported: &'a mut bool,
    /// Where a leave heard mid-turn is held, the run's own slot lent by the
    /// serve loop. `None` for a seat granted outside it, which refuses a
    /// leave mid-turn as not at rest, having nowhere to hold it.
    leave: Option<&'a mut Option<PendingLeave>>,
    /// A call of this turn was ended by the unload's interrupt, or never
    /// sent because the leave was heard first, so the turn closes stopped by
    /// the unload (`TurnCloses { unload_interrupted }`).
    unload_interrupted: bool,
    /// **The unload ended a call of the decode running now**, as
    /// `unload_interrupted` does for the pass: set at the same sites, and
    /// lowered as each decode begins, so a cut in one decode does not end the
    /// next decode's tool round before its calls are recorded.
    decode_interrupted: bool,
    /// The seat runs the leave's wind-down turn (3.0, graceful step 3): no
    /// gate stands to carry a call, so a call the model asks is never sent,
    /// completing killed by the unload as one asked after the leave is.
    winding_down: bool,
    /// The deadline the turn's waits keep for the leave, a declared bound's
    /// (`weaver-coordinator-Spec` section 6, the bounds): the wind-down's, here.
    /// `None` is unbounded.
    leave_deadline: Option<std::time::Instant>,
    /// The leave's cause, for a wind-down its bound cuts short.
    wind_down_cause: Option<weaver_types::Cause>,
    /// **The loop relay waits on the loop**, nothing of the harness's own
    /// running: a stop or an unload heard then halts the pass and cancels
    /// nothing, there being no generation and no call out to cancel.
    loop_waiting: bool,
    /// The declared drain bound in seconds, lent with the leave slot, from
    /// which a leave heard mid-turn takes its drain's deadline.
    drain_bound: Option<u64>,
    /// The leave's deadline passed during the turn, which turns the leave
    /// forced from where it stands.
    deadline_passed: bool,
    /// The leave cut the turn short, its bound passing or a join turning it
    /// forced: the generation cancelled or the call interrupted.
    cut_by_leave: bool,
    /// The gate's channel hung up while the turn waited on something else
    /// (`weaver-admin-Spec` 3.0, S3 to S5 x the gate dies): no longer
    /// watched, its death the run's to author once the turn returns.
    gate_lost: bool,
    /// When the call out was interrupted (`ToolInterrupt`): **the lower's
    /// bound runs from the interrupt** (`weaver-admin-Spec` 6.1, a forced
    /// leave does not wait it out), and past it the call is closed
    /// `Killed { by: fault }` without the gate's answer.
    interrupted_at: std::cell::Cell<Option<std::time::Instant>>,
    /// When a force interrupted the call out: the anchor of the leave that
    /// follows ([`Ports::force_interrupted_at`]). A plain leave's interrupt
    /// sets none.
    force_interrupted_at: std::cell::Cell<Option<std::time::Instant>>,
    /// Whether the open seated a prefix, the run's admission fact lent at
    /// the grant ([`Ports::seated`]).
    seated: bool,
    /// The run's turn-context election, from the enter, lent at the grant:
    /// loop 0's cut before its own turns reads it, until the election's
    /// code retires (`weaver-coordinator-Spec` section 6.1).
    turn_context: weaver_types::TurnContext,
    /// **The mark of the turn's line** (`state-management-spec-15` VB-ORIGIN):
    /// `operator` where the frame's dialer is the operator's uid, and
    /// `external` for every other and for a seat no frame opened.
    line_origin: weaver_trace::Origin,
    /// The crossing of the gate that brought the turn's line
    /// (`weaver-trace-Spec` section 3, `exchange`), none on a turn that nobody
    /// asked for.
    came_by: Option<weaver_trace::Exchange>,
    /// The conversation and the person that the turn's line names, for its
    /// `turn.started` alone: neither goes to the loop or the model
    /// (`weaver-coordinator-Spec` section 2.5).
    line_conversation: Option<String>,
    line_person: Option<String>,
    /// What a run that plays on was asked to change, and at which turn.
    line_changes: Option<&'a weaver_types::replay_stream::ReplayChange>,
    /// The conversation that a run which plays on goes on with, lent by
    /// [`Ports::goes_on`]. `None` in every other run.
    source: Option<Source<'a>>,
    /// What every generation this seat runs carries, the run's own lent at
    /// the grant. `None` where the run opened no serving session.
    carried: Option<Carried>,
    /// **The pass this seat holds open**, version 2 of the loop seam's
    /// bracket per pass (`weaver-coordinator-Spec` section 6): set by
    /// [`Ports::open_pass`], read by every decode and by the flush and
    /// recall ports, and taken by [`Ports::close_pass`]. `None` between
    /// passes, which is when loop 0's own flushes run.
    pass: Option<Pass>,
}

/// What a run that plays on goes on with: the source's run, and whether any
/// turn of it was fed.
pub(crate) struct Source<'a> {
    pub(crate) run: &'a str,
    pub(crate) fed: bool,
}

/// An open pass's state, per `weaver-coordinator-loop-contract` section 3.1's
/// `Open` and `Halted`: its turn, its decodes counted from 1, the stop the
/// pass heard, its sticky halt, and every generation its decodes ran.
#[derive(Debug)]
struct Pass {
    turn: TurnKey,
    /// The turn's line, which the origin of a changed row's values is judged
    /// against, and the sequence of the `turn.started` that carries it.
    line: String,
    opened: weaver_trace::Sequence,
    /// Every answer the pass handed the loop that holds a text, and what the
    /// tool calls of its decodes returned to the model.
    handed: Vec<crate::state_change::Handed>,
    tool_results: Vec<String>,
    decodes: u64,
    /// The stop directive heard in a decode, answered after the close.
    stop: StopSlot,
    /// **Sticky** (section 3.2): once set, every later decode returns it and
    /// generates nothing, and the flush asks the SPU nothing.
    halt: Option<Halt>,
    /// The error a halted decode raised, refused, faulted, unlicensed or
    /// lost, which the close answers as the seat raised it (section 3.3,
    /// invariant 11).
    error: Option<TurnError>,
    /// One slot per decode, its generation where it ran one, so a reply can
    /// name the decode whose text the dialer receives.
    generations: Vec<Option<weaver_types::Generation>>,
    /// One slot per decode, the SPU's own finish for its generation, which a
    /// cut tool round leaves standing where the generation reads `Stopped`.
    spu_finishes: Vec<Option<weaver_types::Finish>>,
    /// Every call the pass's generations could not recover, in order.
    unrecovered: Vec<weaver_types::UnrecoveredCall>,
    /// **The tool rounds the turn has run**, over every decode, held here as
    /// `tool_time` is, so a loop of many decodes has one turn's rounds.
    rounds: usize,
    /// **What the turn's tool calls have taken** (`weaver-coordinator-Spec`
    /// section 6): each from its send to its answer, over every round of
    /// every decode. Held here so a new turn starts whole.
    tool_time: std::time::Duration,
}

impl Pass {
    fn opened(turn: TurnKey, line: String, opened: weaver_trace::Sequence) -> Self {
        Self {
            turn,
            line,
            opened,
            handed: Vec::new(),
            tool_results: Vec::new(),
            decodes: 0,
            stop: None,
            halt: None,
            error: None,
            generations: Vec::new(),
            spu_finishes: Vec::new(),
            unrecovered: Vec::new(),
            rounds: 0,
            tool_time: std::time::Duration::ZERO,
        }
    }
}

/// What one decode's run answers: its last generation, every call its
/// generations could not recover, whether the unload cut its tool round
/// (`round_cut`), whether a halt, the unload's or the stop directive's,
/// left its calls unsent (`left_unsent`), and the SPU's own finish for the
/// generation.
struct Ran {
    generation: weaver_types::Generation,
    unrecovered: Vec<weaver_types::UnrecoveredCall>,
    round_cut: bool,
    left_unsent: bool,
    spu_finish: weaver_types::Finish,
}

/// **Why a pass halted**, per `weaver-coordinator-loop-contract` section 2.2's
/// halt table: the value a decode the seat did not complete returns, and
/// the close the pass then takes whatever the loop asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Halt {
    /// The operator's stop directive, heard in the decode or before it.
    Directive,
    /// A forced unload, a join, or a held leave's bound passing.
    Unload,
    /// The decode seam refused the append, or the decode named an adapter
    /// the load does not declare.
    Refused,
    /// The SPU's fault emission.
    Faulted,
    /// A message of the delta not licensed for its role.
    Unlicensed,
    /// An organ's channel failed or the record latched.
    Lost,
}

impl Halt {
    /// The halt's spelling on the loop seam, `halted`'s value.
    pub fn as_str(self) -> &'static str {
        match self {
            Halt::Directive => "directive",
            Halt::Unload => "unload",
            Halt::Refused => "refused",
            Halt::Faulted => "faulted",
            Halt::Unlicensed => "unlicensed",
            Halt::Lost => "lost",
        }
    }
}

/// **A decode the seat completed**, per `weaver-coordinator-loop-contract`
/// section 2.2: its index in the pass, the last generation's text and
/// finish, and the session's resident count and the load's capacity as the
/// generation closed.
#[derive(Debug, Clone, PartialEq)]
pub struct Generated {
    pub decode: u64,
    pub text: String,
    pub finish: weaver_types::Finish,
    pub resident: u64,
    pub capacity: u64,
    /// **The decode's tool round was cut by the unload**: a held graceful
    /// leave halts no pass, and S4's "finishes what it can without further
    /// input" still cuts a call that waits on outside input, so the decode
    /// answers its generation so far with the cut named here and in its
    /// `loop.ask` (`weaver-coordinator-loop-contract` section 3.2).
    pub cut: bool,
}

/// What a consult answers: the further model's text and how its generation
/// ended, the pass's halt, or the refusal that left the pass open:
/// `unknown_name`, `lost`, or the model's own SPU's, by its kind.
#[derive(Debug, Clone, PartialEq)]
pub enum Consulted {
    Answered {
        text: String,
        finish: weaver_types::Finish,
    },
    Halted(Halt),
    Refused(String),
}

/// What one arm's exchanges came to, before the pass's halt is judged.
enum Further {
    Answered {
        text: String,
        finish: weaver_types::Finish,
    },
    Refused(String),
}

/// The floor's finish in the record's spelling, all three cases carried: an
/// if on the stopped flag flattened Length into Completed, which is issue
/// #218's lie at the record.
fn trace_finish(finish: weaver_types::Finish) -> weaver_trace::Finish {
    match finish {
        weaver_types::Finish::Completed => weaver_trace::Finish::Completed,
        weaver_types::Finish::Stopped => weaver_trace::Finish::Stopped,
        weaver_types::Finish::Length => weaver_trace::Finish::Length,
    }
}

/// What a decode answers: a generation, or the pass's halt.
#[derive(Debug, Clone, PartialEq)]
pub enum Decoded {
    Generated(Generated),
    Halted { decode: u64, halted: Halt },
}

/// **A step's sampling**, per `weaver-coordinator-loop-contract` section 2.2
/// (the operator's ruling of 2026-12-02, ruling 5): a value it names
/// replaces the load's for every generation the decode runs, its tool
/// rounds included, and the rest of the load's set stands.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StepSampling {
    pub temperature: Option<f32>,
    pub seed: Option<u64>,
}

impl StepSampling {
    /// The load's set with this step's values in place of its own.
    fn over(self, load: weaver_types::Sampling) -> weaver_types::Sampling {
        weaver_types::Sampling {
            temperature: self.temperature.unwrap_or(load.temperature),
            seed: self.seed.unwrap_or(load.seed),
            ..load
        }
    }
}

/// **How a pass ends**, of the ends this act carries. C3 of act 7 adds the
/// loop's own text, no reply and the loop's refusal with the relay that
/// asks for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PassEnd {
    /// Loop 0's turn: one decode, closed by the rule a turn always closed
    /// by, the stop directive closing it stopped only where it cut the
    /// generation, and a stop that lost the race to a natural completion
    /// answered at rest over a clean close.
    Turn,
    /// `end` naming this decode of the pass, whose text the dialer receives.
    Decode(u64),
    /// `end` naming the loop's own text, received as it stands.
    Text(String),
    /// `end` with no reply: the dialer receives the `ended` close.
    Ended,
    /// `end` with no reply, or `refuse`, after an ask past the loop's decode
    /// cap, this one: the turn closes stopped at the cap.
    Capped(u8),
    /// The loop's `refuse`: the turn closes stopped by the loop, and service
    /// goes on.
    Refused,
    /// A break of the seam, its one reason line: a `fault` of the case
    /// `loop_broken` before the close, service going on
    /// (`weaver-coordinator-loop-contract` section 3.2).
    Broken(String),
}

/// What the record says of a classify leg that was lost, and how the
/// classifier ended where it is its process that went: a bound that expired is
/// no death.
pub(crate) fn lost_leg(channel: &crate::channel::ClassifyChannel) -> serde_json::Value {
    use std::os::fd::AsFd;
    let mut account = serde_json::json!({"organ": "coordinator", "leg": "classify"});
    if let Some(pid) = channel.process.get()
        && crate::lifecycle::hung_up(channel.as_fd())
    {
        crate::ending::tell(&mut account, pid);
    }
    account
}

/// **What the dialer receives at the close**, read by the frame path's
/// render (`weaver-gate-world-contract` section 3) for a pass the operator's
/// stop did not abort.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivered {
    /// A generation's text, `emission`, its cut marked where it was cut:
    /// loop 0's turn and a reply naming a decode.
    Answer,
    /// The loop's own text, `emission`, with no cut marked.
    LoopText,
    /// Nothing: the `ended` close.
    Nothing,
    /// The loop refused its pass: the stopped close naming it.
    LoopRefused,
    /// The loop asked past its decode cap, this one, and gave no reply:
    /// the stopped close naming the cap (`weaver-coordinator-loop-contract`
    /// section 2.2).
    Capped(u8),
    /// The pass halted by the unload: the stopped close naming it, and no
    /// reply (`weaver-coordinator-loop-contract` section 3.3, invariant 6).
    Unloaded,
}

/// What the relay's wait on the loop ended on ([`Ports::wait_loop`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopWait {
    /// The loop's end is ready.
    Ready,
    /// The wait's bound came: the relay spends what passed and waits again.
    Quiet,
    /// The harness took a wake of its own, spending the duration inside it:
    /// the relay spends what passed less that, the harness's time not being
    /// the loop's (`weaver-coordinator-loop-contract` section 5), and waits
    /// again.
    Heard(std::time::Duration),
    /// [`LoopWait::Heard`] in a pass the operator stopped: the loop has the
    /// stop's bound left at most (section 5).
    Stopped(std::time::Duration),
    /// The wait on the loop's end failed.
    Failed,
}

/// What every generation of a serving residency carries, per
/// `weaver-coordinator-Spec` section 6.1: the declaration's six sampling
/// defaults, read once at the enter, and the session's ceiling as the Open
/// answer stated it in `generation_limit`.
///
/// **One value for the residency.** The wind-down, every loop turn and every
/// tool round of a turn send this same set, so two generations of one
/// turn differ only in the seed the SPU derives for each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Carried {
    pub(crate) sampling: weaver_types::Sampling,
    pub(crate) max_tokens: u64,
}

/// Why a turn did not complete. A refusal the seam typed is the session
/// declining the ask, and a fault below the exchange is the worker gone or the
/// octets unreadable, per the decode contract's closure rule.
#[derive(Debug)]
pub enum TurnError {
    /// The decode seam typed a refusal to the append. **Carries the turn**,
    /// which opened before the refusal arrived, so the close a client
    /// receives can name it, per `weaver-gate-world-contract` section 3.
    Refused {
        turn: TurnKey,
        refusal: TokenRefusal,
    },
    /// The channel faulted or answered something the turn cannot read. No
    /// turn key rides it because service ends here and no close is sent.
    ChannelLost,
    /// The SPU's fault emission arrived while this turn streamed. **The
    /// report is already in the record when the caller sees this**: the
    /// engine authors the `fault` event inside the turn's bracket, before
    /// the close its error path lands, because a turn-attributed event
    /// filed after `turn.closed` would sit outside the bracket that names
    /// it. The report rides the error for the close the caller renders,
    /// never for a second authoring. The exchange terminates at the
    /// emission rather than waiting on a frame the contract says will not
    /// come.
    Faulted {
        turn: TurnKey,
        report: weaver_types::FaultReport,
    },
    /// A message loop 1 supplied is not licensed for its role. The bracket
    /// opened before the delta was judged, so the turn exists and is named.
    Unlicensed { turn: TurnKey },
    /// **A decode named an adapter the load does not declare**, per
    /// `weaver-coordinator-loop-contract` section 2.2: until the SPU holds a
    /// declared set and switches per generation, every name, `"base"`
    /// included, is refused here without reaching the SPU, the pass halting
    /// `"refused"` and closing `Stopped { reason: refused }` with no
    /// `refusal` event (`weaver-trace-Spec` section 3). No wire vocabulary
    /// carries it ahead of the SPU's acts.
    AdapterRefused { turn: TurnKey },
    /// **The loop broke and nothing had halted its pass**, per
    /// `weaver-coordinator-loop-contract` section 3.3, invariant 11: service goes
    /// on, and the harness replaces the loop. The turn it closed, or none
    /// where the break stood before the pass and no turn opened.
    LoopBroken { turn: Option<TurnKey> },
}

/// What a completed turn produced for loop 1: the emission verbatim and how it
/// ended. The record holds more, but this is what the reasoning loop reads to
/// decide its next move.
#[derive(Debug, Clone)]
pub struct TurnOutcome {
    /// What the dialer receives at the close, where the stop did not abort
    /// the turn.
    pub delivered: Delivered,
    /// The turn this outcome closed, so the close a client receives can name
    /// it, per `weaver-gate-world-contract` section 3. Carried from what the
    /// turn already holds rather than rebuilt: a second construction is a
    /// second chance to disagree with the record.
    pub turn: TurnKey,
    pub emission: String,
    pub stopped: bool,
    /// The turn was aborted by the operator's stop rather than running to
    /// its own close: the bracket closed with the directive's reason and
    /// the partial stands. A model-side stop is not this, per the close's
    /// own distinction.
    pub aborted: bool,
    /// The generation was cut at the turn's token limit, the `Length`
    /// finish of `weaver-types-Spec` section 4.4: its own fact rather than
    /// a case of `stopped`, because overloading the stop flag is the same
    /// conflation the finish vocabulary exists to end. The answered close
    /// surfaces it per the world contract.
    pub truncated: bool,
    /// **The answer was cut because the context filled** (the operator's
    /// ruling of 2026-12-02, Loop Page v0.3 amendment 2, ruling 6): the
    /// turn's last generation finished `Stopped` with `resident >= capacity`
    /// and the bracket closed clean. The SPU stops at capacity
    /// (`weaver-spu` `decoder/session.rs`, `CapacityReached`) one slot short
    /// and then lands its terminator, which `resident` counts, so a capacity
    /// stop reports `resident == capacity`. The decode wire carries it as
    /// `Stopped`, the value a cancel gives, and only the stop directive, a
    /// forced unload, a bound or a join cancels a generation, each closing
    /// the bracket stopped: a clean close over a `Stopped` finish is the
    /// capacity stop, a graceful leave held over the turn included. A turn
    /// the stop directive ended carries no marker even where a held leave
    /// closes it clean, as it carries none where the directive closes it.
    /// Derived
    /// from what the record holds, `model.output`'s `finish`, `resident` and
    /// `capacity` and the `turn.closed` that reads clean. **Its limit:** a
    /// capacity stop that crossed a stop directive's cancel on the wire
    /// closes stopped by the directive, and no reading of the wire tells the
    /// two apart. The answered close surfaces it per the world contract.
    pub cut_at_capacity: bool,
    /// The parse's report on every call the turn's generations attempted and
    /// could not recover, in the order they were drawn, per
    /// `weaver-coordinator-Spec` section 6.1 on the operator's ruling of
    /// 2026-10-13 (#31): handed to loop 1 beside the emission so a loop sees
    /// what the parse refused without parsing. What a loop does about it is
    /// state management's to design (#1).
    pub unrecovered: Vec<weaver_types::UnrecoveredCall>,
}

impl<'a> Ports<'a> {
    /// Crate-private: no consumer can reach it, which makes the blade a
    /// compile property. Loop 0 calls it at loaded-and-idle, lending the
    /// interior across the extension seam.
    ///
    /// The arguments are the granted surface itself, one per port, and a
    /// bundling struct would be a second `Ports` wrapping this one, so the
    /// lint is answered rather than obeyed. `seated` is the run's admission
    /// fact for [`Ports::seated`] (ADP-4), an argument rather than a default
    /// so that no grant can leave it out, and `turn_context` the run's
    /// election for loop 0's cut (#423), an argument for the same
    /// reason. `carried` is the run's carried set, an argument for the same
    /// reason again.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn grant(
        decode: &'a DecodeChannel,
        author: &'a Author,
        recorder: &'a mut Record,
        turn_ordinal: &'a mut u64,
        turn_in_flight: &'a mut Option<TurnKey>,
        load: &'a weaver_types::LoadFacts,
        assembled: Option<Prompt>,
        coordination: &'a CoordinationListener,
        pending: Option<&'a mut Option<OrganChannel>>,
        gate: Option<GatePort<'a>>,
        state: Option<&'a mut crate::state::StateSeam>,
        classify: Option<&'a crate::channel::ClassifyChannel>,
        contexts: &'a mut crate::contexts::Contexts,
        pressure_reported: &'a mut bool,
        seated: bool,
        turn_context: weaver_types::TurnContext,
        carried: Option<Carried>,
    ) -> Self {
        Ports {
            decode,
            author,
            recorder,
            turn_ordinal,
            turn_in_flight,
            load,
            assembled,
            coordination,
            pending,
            gate,
            state,
            classify,
            contexts,
            decode_scale: None,
            pressure_reported,
            leave: None,
            consults: None,
            unload_interrupted: false,
            decode_interrupted: false,
            winding_down: false,
            leave_deadline: None,
            drain_bound: None,
            wind_down_cause: None,
            loop_waiting: false,
            deadline_passed: false,
            cut_by_leave: false,
            gate_lost: false,
            interrupted_at: std::cell::Cell::new(None),
            force_interrupted_at: std::cell::Cell::new(None),
            seated,
            turn_context,
            line_origin: weaver_trace::Origin::External,
            came_by: None,
            line_conversation: None,
            line_person: None,
            line_changes: None,
            source: None,
            carried,
            pass: None,
        }
    }

    /// Lends the run's leave slot, so a leave heard mid-turn is held there
    /// for the serve loop rather than refused (3.0, S3 x unload).
    pub(crate) fn hold_leave(
        &mut self,
        slot: &'a mut Option<PendingLeave>,
        drain_bound: Option<u64>,
    ) {
        self.leave = Some(slot);
        self.drain_bound = drain_bound;
    }

    /// Lends the further models, which a pass may consult by name.
    pub(crate) fn lend_consults(&mut self, arms: &'a mut [crate::lifecycle::ConsultArm]) {
        self.consults = Some(arms);
    }

    /// Whether a leave was heard this turn and is held.
    fn leave_held(&self) -> bool {
        self.winding_down || self.leave.as_ref().is_some_and(|held| held.is_some())
    }

    /// **What runs is ended by the unload** (3.0, S4 and S5 x force-unload
    /// and x a bound passes): a call out is interrupted, answered `Killed {
    /// by: unload }`, never cancelled; with none out, the generation is
    /// cancelled on `serves`, the channel it runs on. The one send a leave, a
    /// join and a bound share. `forced` says that the leave is a force's, or
    /// turned forced at this moment.
    fn interrupt_running(
        &self,
        turn: &TurnKey,
        execution: Option<&weaver_types::ExchangeId>,
        serves: &DecodeChannel,
        forced: bool,
    ) -> Result<(), TurnError> {
        if self.loop_waiting {
            return Ok(());
        }
        if execution.is_some() {
            let now = std::time::Instant::now();
            if self.interrupted_at.get().is_none() {
                self.interrupted_at.set(Some(now));
            }
            if forced && self.force_interrupted_at.get().is_none() {
                self.force_interrupted_at.set(Some(now));
            }
        }
        match execution {
            Some(execution) => self
                .gate
                .as_ref()
                .expect("invocation gate")
                .channel
                .send(&weaver_types::OrganEnvelope {
                    exchange: execution.clone(),
                    position: weaver_types::Position::Continue,
                    payload: weaver_types::Payload::ToolInterrupt {
                        by: weaver_types::KillCause::Unload,
                    },
                })
                .map_err(|_| TurnError::ChannelLost),
            None => self.cancel_on(serves, turn),
        }
    }

    /// **The cancel of the generation running on `serves`.** A further
    /// model that cannot be reached is found lost where its answer is read,
    /// so the send's failure there is not the turn's.
    fn cancel_on(&self, serves: &DecodeChannel, turn: &TurnKey) -> Result<(), TurnError> {
        match serves.send_directive(&TokenDirective::Cancel { turn: turn.clone() }) {
            Err(_) if std::ptr::eq(serves, self.decode) => Err(TurnError::ChannelLost),
            _ => Ok(()),
        }
    }

    /// **When a force interrupted this turn's call out**, for the leave that
    /// follows: the lower's window and the leave's shared deadline are both
    /// measured from it (`weaver-admin-Spec` 6.1, a forced leave's bound runs
    /// from the interrupt), so one instant anchors the whole leave. **A plain
    /// leave has none**: its turn goes on and its closing turn follows, and
    /// neither is taken from the time of the lower.
    pub(crate) fn force_interrupted_at(&self) -> Option<std::time::Instant> {
        self.force_interrupted_at.get()
    }

    /// The drain's deadline of a leave held while it stays graceful.
    fn held_drain_deadline(&self) -> Option<std::time::Instant> {
        let held = self.leave.as_ref()?.as_ref()?;
        (held.progress.leave == crate::lifecycle_table::Leave::Graceful)
            .then_some(held.drain_deadline)
            .flatten()
    }

    /// Whether the unload ends the running decode's tool round now: a call
    /// of this decode it interrupted or never sent, or a forced leave held,
    /// which cancels the turn.
    fn unload_ends_turn(&self) -> bool {
        self.decode_interrupted
            || self.leave.as_ref().is_some_and(|held| {
                held.as_ref().is_some_and(|held| {
                    held.progress.directed == crate::lifecycle_table::Leave::Forced
                })
            })
    }

    /// **Whether the unload halts a pass**, per `weaver-coordinator-loop-contract`
    /// section 3.2: a forced leave, a join, or a held leave's bound passing.
    /// A held graceful leave halts nothing, a call it interrupted named as
    /// the decode's cut instead.
    fn unload_halts(&self) -> bool {
        self.cut_by_leave
            || self.leave.as_ref().is_some_and(|held| {
                held.as_ref().is_some_and(|held| {
                    held.progress.directed == crate::lifecycle_table::Leave::Forced
                        || held.progress.leave == crate::lifecycle_table::Leave::Forced
                })
            })
    }

    /// The held leave's position among the table's states, for a turn in
    /// flight: draining as `S4` (a frame's turn being a serving binding's),
    /// or `S10` under a sole force.
    fn held_position(&self) -> Option<(crate::lifecycle_table::Position, weaver_types::Cause)> {
        use crate::lifecycle_table::{Binding, Leave, Position};
        let held = self.leave.as_ref()?.as_ref()?;
        let position = match held.progress.directed {
            Leave::Forced => Position::S10,
            Leave::Graceful => Position::S4(held.progress.leave, Binding::Serving),
        };
        Some((position, held.cause))
    }

    /// The fullness read, per `weaver-coordinator-Spec` section 6's context
    /// ports: the resident token count and the capacity of the context at
    /// `scale` as its last answer carried them, `None` before that
    /// context's first generation, for a scale with no context, and for a
    /// number where the load declares no adapter. `None` names the load's
    /// context. Plain counts whose meaning is the loop's - when a flush is
    /// worth its cost is the loop's business.
    pub fn fullness(&self, scale: Option<f32>) -> Option<(u64, u64)> {
        self.contexts.fullness(scale)
    }

    /// The tokens of the identity prefix of the context at `scale`, which the
    /// fullness ask answers beside the pair (`weaver-coordinator-loop-contract`
    /// section 2.2, row 3): a resident count equal to it is a context that
    /// holds nothing of the conversation.
    pub fn prefix(&self, scale: Option<f32>) -> u64 {
        self.contexts.prefix(scale)
    }

    /// The flush, per `weaver-coordinator-Spec` section 6's context ports: drives
    /// the decode seam's standing flush exchange, valid between generations, and on
    /// confirmation authors the record's `flush` event from the counts the
    /// confirmation carried, the SPU being the one authority on either number.
    /// Since the cut ruling of 2026-08-19 the call takes `keep`, the resident
    /// length the session returns to, forwarded to the directive unjudged: the
    /// seam bounds it below by the identity prefix and above by the resident
    /// count, and the answered pair says what held. Answers the pair, or `None`
    /// where the seam refused or broke, nothing here converting it: under
    /// `continuous` the next turn meets the dead seam properly, and under
    /// `independent` the caller refuses the turn (#423), a refused cut having
    /// left the context as it was and a broken seam the cut's outcome unknown.
    ///
    /// **Inside a pass the flush carries the pass's turn**, the relay's port
    /// being the only one that asks while a pass stands, loop 0's own flushes
    /// running before its bracket opens (`weaver-trace-Spec` section 3). **A
    /// halted pass's flush asks the SPU nothing** and answers `None`, no event
    /// authored (`weaver-coordinator-loop-contract` section 3.3, invariant 7).
    ///
    /// **The flush acts on the context at `scale`** (SCL-3), `None` naming
    /// the load's, and the `flush` event's `scale` is the answer's. A cut
    /// refused `ScaleCacheFailed` closed that context, so its pair is
    /// dropped before the refusal is authored.
    pub fn flush(&mut self, keep: u64, scale: Option<f32>) -> Option<(u64, u64)> {
        let turn = match &self.pass {
            Some(pass) if pass.halt.is_some() => return None,
            Some(pass) => Some(pass.turn.clone()),
            None => None,
        };
        self.decode
            .send_directive(&TokenDirective::Flush { keep, scale })
            .ok()?;
        let (counts, answered) = loop {
            match self.decode.recv_reply().ok()? {
                crate::channel::DecodeReply::Answer(TokenAnswer::Flushed {
                    resident_before,
                    resident_after,
                    scale: answered,
                }) => break ((resident_before, resident_after), answered),
                crate::channel::DecodeReply::Answer(TokenAnswer::AtRest) => continue,
                // **Authored before the port answers**, on the
                // announce-after-record rule: a loop told its cut was
                // refused before the record holds the refusal could act on
                // it and leave no trace of why.
                crate::channel::DecodeReply::Refusal(refusal) => {
                    self.context_failed(&refusal);
                    self.author_refusal(
                        weaver_types::TokenAsk::Flush { keep, scale },
                        refusal,
                        turn.as_ref(),
                    );
                    return None;
                }
                _ => return None,
            }
        };
        // **Past the seam's confirmation the cut has happened**, so the held
        // pair follows it before the authoring can fail, as the elision's
        // does, and a later `fullness` reads what the SPU confirmed.
        self.contexts.cut(answered, counts.1);
        self.author
            .author(
                self.recorder,
                Kind::Flush,
                Subsystem::Coordinator,
                turn.as_ref(),
                Some(Payload::Flush(weaver_trace::FlushCounts {
                    keep,
                    resident_before: counts.0,
                    resident_after: counts.1,
                    scale: answered,
                })),
            )
            .ok()?;
        Some(counts)
    }

    /// **A cut that failed on another context closed it** (SCL-3,
    /// `ScaleCacheFailed` at stage `refill`), so its pair goes with it.
    fn context_failed(&mut self, refusal: &weaver_types::TokenRefusal) {
        if let weaver_types::TokenRefusal::ScaleCacheFailed { scale, .. } = refusal {
            self.contexts.closed(*scale);
        }
    }

    /// **The `model.context` of a context the SPU reports opening** (SCL-4,
    /// `weaver-trace-Spec` section 3), written before the answer's own
    /// events, and the context's pair standing from here, `None` until its
    /// first generation.
    fn author_context(
        &mut self,
        turn: Option<&TurnKey>,
        opened: &weaver_types::ContextOpened,
    ) -> Result<(), TurnError> {
        self.contexts
            .opened(opened.scale, opened.prefix.len() as u64);
        let payload = crate::contexts::opened_context(self.contexts, opened)
            .map_err(|_| TurnError::ChannelLost)?;
        self.author
            .author(
                self.recorder,
                Kind::ModelContext,
                Subsystem::SpuDecoder,
                turn,
                Some(Payload::ModelContext(payload)),
            )
            .map_err(|_| TurnError::ChannelLost)?;
        Ok(())
    }

    /// Report the recorder's pressure once per crossing of the high-water
    /// mark, per `weaver-coordinator-Spec` section 4 and `weaver-trace-Spec`
    /// section 6.
    ///
    /// **This is the obligation the corpus carried and the crate never
    /// met.** `FaultCase::RecorderCommitPressure` stood in the floor with
    /// nothing raising it, which is a capability declared and unimplemented
    /// rather than an absence.
    ///
    /// **Once per crossing and not per submission above the mark.** A fault
    /// for every submission over the mark answers a full queue by filling
    /// it, which is the one direction that cannot help. A pressure report is
    /// a report about a condition, and a condition that persists is one
    /// condition, so nothing is authored again until the depth has fallen
    /// back under the mark.
    /// Lower the crossing flag where the depth has fallen back under the
    /// mark, authoring nothing.
    ///
    /// **Separate from the reporting reading because the two run at
    /// different moments.** Reporting belongs after a turn's events have
    /// landed, and clearing belongs before them: a drain that happened while
    /// the run was idle is only visible to a reading taken before the next
    /// turn fills the queue again.
    fn clear_pressure_if_under(&mut self) {
        if !self.recorder.pressure().over_mark {
            *self.pressure_reported = false;
        }
    }

    fn report_pressure(&mut self) {
        report_pressure(self.recorder, self.author, self.pressure_reported);
    }

    /// Author the record's `refusal` event, per `weaver-coordinator-Spec`
    /// section 6 and the decode contract's clause of 2026-08-22.
    ///
    /// **The ask is named and its values ride only where no other event
    /// holds them.** A refused flush's cut and a refused elision's span
    /// reach no other kind, so they travel here. The open's messages, the
    /// append's delta, and the cancel's turn each reach the record under
    /// their own kinds before the exchange, so the ask is named and left
    /// alone.
    ///
    /// **Never the caller's failure, and never unseen.** The port still
    /// answers what it was going to answer, refusing to report a refusal
    /// twice over leaving the loop with neither the answer nor the record,
    /// and a refusal that could not be recorded is latched on the record
    /// (#116), so the turn's dialer or the wake's answer is never announced
    /// over it: service ends there instead.
    fn author_refusal(
        &mut self,
        asked: weaver_types::TokenAsk,
        refusal: weaver_types::TokenRefusal,
        turn: Option<&TurnKey>,
    ) {
        let record = weaver_types::RefusalRecord::Decode { asked, refusal };
        // Latched on a failure, a render's included (#116), read where the
        // turn or the wake answers.
        let _ = self.author.author_refusal(self.recorder, turn, &record);
    }

    /// The elision ask, per `weaver-coordinator-Spec` section 6 and
    /// `weaver-spu-PRD` section 13.13: the loop names a half-open span of
    /// resident positions, the span is forwarded unjudged, and the answered
    /// pair says what the session held either side.
    ///
    /// **Which span to elide is the loop's election and this crate holds no
    /// policy about it.** A call that judged a span would be this crate
    /// deciding what a context is worth, which is the possession section
    /// 13.9 places with the loop.
    ///
    /// **The record's event is authored from the ask and not the answer.**
    /// The span comes from what the loop named and the counts from what the
    /// seam returned, each party writing what it is the authority on, and
    /// the answer echoes no span for exactly that reason.
    ///
    /// Answers the pair, or `None` where the seam refused or broke.
    ///
    /// **A refused span authors no `elision` and does author a `refusal`**,
    /// per the clerking act of 2026-08-22. Nothing was elided, so an
    /// `elision` event would be a record of a state change that did not
    /// happen. What did happen is that a span was turned away, which the
    /// `refusal` event carries with the span the loop named, no other kind
    /// holding a span that was refused. **This sentence read "authors no
    /// event" until that act**, which was true of the record it was written
    /// against.
    ///
    /// conforms: harness-elision-authors-from-the-ask
    ///
    /// **The span is on the context at `scale`** (SCL-3), `None` naming the
    /// load's, and the `elision` event's `scale` is the answer's.
    pub fn elide(&mut self, from: u64, to: u64, scale: Option<f32>) -> Option<(u64, u64)> {
        self.decode
            .send_directive(&TokenDirective::Elide { from, to, scale })
            .ok()?;
        let (counts, answered) = loop {
            match self.decode.recv_reply().ok()? {
                crate::channel::DecodeReply::Answer(TokenAnswer::Elided {
                    resident_before,
                    resident_after,
                    scale: answered,
                }) => break ((resident_before, resident_after), answered),
                crate::channel::DecodeReply::Answer(TokenAnswer::AtRest) => continue,
                // The span rides the record because no event holds a span
                // that was refused, the `elision` kind recording only
                // removals that happened.
                crate::channel::DecodeReply::Refusal(refusal) => {
                    self.context_failed(&refusal);
                    self.author_refusal(
                        weaver_types::TokenAsk::Elide { from, to, scale },
                        refusal,
                        None,
                    );
                    return None;
                }
                _ => return None,
            }
        };
        // **Past the seam's confirmation the removal has happened**, so this
        // crate's account of the session follows it before anything else can
        // fail. Everything below reports what already holds.
        self.contexts.cut(answered, counts.1);
        let authored = self.author.author(
            self.recorder,
            Kind::Elision,
            Subsystem::Coordinator,
            None,
            Some(Payload::Elision(weaver_trace::ElisionSpan {
                from,
                to,
                resident_before: counts.0,
                resident_after: counts.1,
                scale: answered,
            })),
        );
        // **A failed author answers the counts anyway, and this is where the
        // elision parts company with the flush.** `flush(keep)` is
        // idempotent: a loop that saw `None` and asked again with the same
        // `keep` reaches the same state. `elide(from, to)` is not, because
        // the positions after a removal are not the positions before it, so
        // the same span asked twice removes a second and different region.
        // Answering `None` here would invite exactly that, and `None` is
        // reserved for a refusal or a dead seam, where nothing was removed.
        //
        // **The `StreamWriteFailed` fault this arm authored is retired.** It
        // was reached whenever `author` answered `Err`, and until 2026-08-22
        // that included commit pressure, which is returned on a submission
        // that landed. So the arm wrote a fault saying the record had failed
        // while the record held the event, in the one kind that means the
        // session is unwell. Pressure is now a reading and never an answer,
        // and what remains here is the ordinary authoring failure, which
        // `Recorder` has already discarded by the time it answers.
        //
        // **Since 2026-09-26 the only refusal reachable here is the stream's
        // own standing failure.** The event is always turnless and always
        // paired with its span, and the diagnostic set carries `elision` as
        // of that date, so nothing admits it on one binding and refuses it
        // on the other. A standing failure refuses every later submission,
        // a fault naming this elision included, so the record's ending is
        // the evidence. **The failure is latched on the record** (#116), so
        // the counts are answered to the loop and service ends before the
        // turn's dialer or the wake's answer is announced.
        let _ = authored;
        Some(counts)
    }

    /// The recall ask, per `weaver-coordinator-state-contract` section 2 and
    /// `weaver-coordinator-Spec` section 6's recall-port clause: the
    /// conversation as custody holds it, in landing order, bounded to the
    /// most recent turns where a bound is given. `None` is the dead peer at
    /// the seat, the same absence a missing leg serves.
    ///
    /// **An answered recall reaches the record before it reaches the loop**,
    /// as a `recall` event naming the ask and the identities returned, per
    /// `weaver-trace-Spec` section 3's recall clause: the re-entry a loop
    /// builds after a flush is built from this answer, so a record without
    /// it could not say what the post-flush input was drawn from. A recall
    /// the recorder will not take answers `None`, the flush's rule.
    ///
    /// **Once the tee is lost it answers `None` without asking**, as the read
    /// and the query do (the operator's approval of 2026-12-28): the holdings
    /// stopped growing at the detach, so a member that still answers would
    /// serve a conversation without its newest turns as the whole of it.
    ///
    /// **Turns that did not fit are named in the record**, by their count. A
    /// newest turn that alone did not fit leaves nothing to hand over, and the
    /// loop gets `None`: an empty list would say that nothing was ever said.
    pub fn recall(&mut self, last_turns: Option<u64>) -> Option<Vec<crate::state::Recalled>> {
        if self
            .recorder
            .serving()
            .is_some_and(weaver_trace::Recorder::tee_lost)
        {
            return None;
        }
        let recalled = self.state.as_mut()?.ask_recall(last_turns);
        let crate::state::RecallAnswer {
            events: mut answered,
            omitted,
        } = self.answered(recalled)?;
        // **Inside a pass the recall carries the pass's turn**
        // (`weaver-trace-Spec` section 3), the recorder taking a turned
        // recall from this port's verb alone.
        let turn = self.pass.as_ref().map(|pass| pass.turn.clone());
        self.author
            .author_recall(
                self.recorder,
                crate::authorship::TurnAsk::Recall,
                last_turns,
                &answered,
                omitted,
                turn.as_ref(),
            )
            .ok()?;
        if answered.is_empty() && omitted.is_some() {
            return None;
        }
        // **The source's turns are turns of this conversation** where the run
        // plays on: the loop gets them under this run's name, and the record
        // above names the run that wrote them.
        if let Some(source) = &self.source {
            for event in &mut answered {
                if event.run == source.run {
                    event.run = self.author.run().to_owned();
                }
            }
        }
        Some(answered)
    }

    /// The replay port, per `weaver-coordinator-Spec` section 6's clause of
    /// 2026-08-24: the session's elected events whole, in landing order, as
    /// the member answered them, or `None` where the leg is down, the
    /// answer malformed, or the bound expired - the same dead-peer
    /// conversion the shape port performs. **The bound is this caller's to
    /// pass**, the replay ask being the one whose answer lawfully waits,
    /// parked at an open preload until the seal, and only the asking loop
    /// knowing how long a preload is worth waiting on.
    ///
    /// **An answered replay ask reaches the record as a `recall` before the
    /// loop walks it**, named by the answer's first and last events and its
    /// count, per `weaver-trace-Spec` section 3's recall clause: the replay
    /// feeds the model from this answer, and the ask is recorded by the seat
    /// that made it rather than inferred from the loop's own account of the
    /// holdings. A replay answer the recorder will not take answers `None`.
    /// One past its bound returned no event, so it is no `recall`, and the
    /// loop's close names it.
    pub fn replay(&mut self, bound_ms: u64) -> Option<crate::state::ReplayAnswer> {
        let answered = match self.state.as_mut()?.ask_replay(bound_ms)? {
            crate::state::ReplayAnswer::Events(events) => events,
            past => return Some(past),
        };
        self.author
            .author_recall(
                self.recorder,
                crate::authorship::TurnAsk::Replay,
                None,
                &answered,
                None,
                // The replay port's whole-session recall stays turnless.
                None,
            )
            .ok()?;
        Some(crate::state::ReplayAnswer::Events(answered))
    }

    /// **The task's score**, per `weaver-coordinator-Spec` section 6's score
    /// port and `weaver-trace-Spec` section 3's score clause (#523): the
    /// verdict a task reached on this run, the predicate it answered and
    /// whether that held, with the ratio over the task's denominator where
    /// the task supplies one. The task is the loop's, so the loop hands the
    /// verdict in and the harness authors it.
    ///
    /// **Recorded before the port answers**, on the announce-after-record
    /// rule: `true` means the record holds the verdict. `false` means it does
    /// not, and the port refuses without authoring anything where the call
    /// is malformed or out of place:
    ///
    /// - a turn stands, the score being the run's close and belonging to no
    ///   turn;
    /// - a score already stands for this run, one run carrying one verdict;
    /// - the predicate is empty, a verdict that names nothing;
    /// - one term of the ratio arrives without the other, or the denominator
    ///   is zero, neither being a ratio;
    /// - the record is the diagnostic one, which carries no score, or the
    ///   recorder will not take it.
    ///
    /// conforms: trace-score-records-the-verdict-and-its-terms
    pub fn score(
        &mut self,
        predicate: &str,
        passed: bool,
        measured: Option<u64>,
        denominator: Option<u64>,
    ) -> bool {
        if self.turn_in_flight.is_some() || predicate.is_empty() {
            return false;
        }
        let ratio = match (measured, denominator) {
            (None, None) => None,
            (Some(measured), Some(denominator)) if denominator > 0 => {
                Some(weaver_trace::ScoreRatio {
                    measured,
                    denominator,
                })
            }
            _ => return false,
        };
        let scored = match self.recorder.structure() {
            Some(structure) => structure.iter().any(|r| r.kind == Kind::Score),
            None => return false,
        };
        if scored {
            return false;
        }
        self.author
            .author(
                self.recorder,
                Kind::Score,
                Subsystem::Coordinator,
                None,
                Some(Payload::Score(weaver_trace::TaskScore {
                    predicate: predicate.to_string(),
                    passed,
                    ratio,
                })),
            )
            .is_ok()
    }

    /// The state port, per `weaver-coordinator-Spec` section 6: the shape ask
    /// of `weaver-coordinator-state-contract` section 2, answered from the
    /// member's holdings, or `None` where the leg is down, the answer
    /// malformed, or the bound expired - each the contract's dead peer
    /// converted into the same absence a missing leg serves. An answer past
    /// the bound is `None` too: the member lives, and a fault says the size.
    /// What any count means to the turn is this caller's business, per the
    /// three-way division.
    ///
    /// **Once the tee is lost it answers `None` without asking**, the
    /// recall's rule and for its reason.
    pub fn session_shape(&mut self) -> Option<crate::state::SessionShape> {
        if self
            .recorder
            .serving()
            .is_some_and(weaver_trace::Recorder::tee_lost)
        {
            return None;
        }
        let answered = self.state.as_mut()?.ask_shape();
        self.answered(answered)
    }

    /// What an ask of the state member came to, its miss on the record where
    /// it got no answer and the seam stands.
    fn answered<T>(&mut self, answer: Option<T>) -> Option<T> {
        if answer.is_none() {
            let turn = self.pass.as_ref().map(|pass| pass.turn.clone());
            self.author
                .author_missed_ask(self.recorder, self.state.as_deref_mut(), turn.as_ref());
        }
        answer
    }

    /// **The write port**, per `weaver-coordinator-Spec` section 6 and
    /// `weaver-coordinator-loop-contract` section 2.2's row 8: authors the
    /// record's `state.write`, the key and the value's spelling, inside the
    /// open pass's turn, and answers whether a tee stood after this very
    /// write's feed, read from the recorder once the submit returns, since
    /// the recorder feeds the tee inside a submit that lands. `Some(true)`
    /// reports the tee's taking and not the member's landing; `Some(false)`
    /// is a load that stood no tee, a tee lost before the write, or one this
    /// write's own feed lost, the write then standing on the record and not
    /// in state. **The port sends the member nothing**: the value reaches
    /// state off the tee alone. A pass is required. `None` is a `state.write`
    /// the record did not take, which leaves the record latched and halts the
    /// pass `"lost"`, the relay meeting it as a record that cannot be authored
    /// (the contract's section 3.2), or a call with no pass, which authors
    /// nothing.
    pub fn write(&mut self, key: &str, value: &serde_json::value::RawValue) -> Option<bool> {
        let turn = self.pass.as_ref().map(|pass| pass.turn.clone())?;
        if self.recorder.failed()
            || self
                .author
                .author(
                    self.recorder,
                    Kind::StateWrite,
                    Subsystem::Coordinator,
                    Some(&turn),
                    Some(Payload::StateWrite(weaver_trace::StateWrite {
                        key: key.to_owned(),
                        value: value.to_owned(),
                        origin: None,
                        derived_from: Vec::new(),
                    })),
                )
                .is_err()
        {
            self.halt_lost();
            return None;
        }
        Some(self.recorder.tee_standing())
    }

    /// **The read port**, per `weaver-coordinator-Spec` section 6 and
    /// `weaver-coordinator-loop-contract` section 2.2's row 9: the state
    /// contract's `read` ask, the newest value written under `key` in the
    /// declared session, the value carried as the raw JSON the member served.
    /// `None` where the leg is down, the answer malformed, or the bound
    /// expired, the same dead-peer conversion the shape port performs. **It
    /// authors no event of its own**: the relay's `loop.ask` carries the
    /// answer whole. A pass is required, as for the write: with none it asks
    /// nothing.
    ///
    /// **Once the tee is lost the leg is the dead member's** (the operator's
    /// ruling of 2026-10-08 on #99, R1, which the save point already reads):
    /// the holdings stopped growing at the detach, and a feed the tee gave up
    /// part way can stand on the shared socket ahead of any ask. The port
    /// answers `None` without asking.
    pub fn read(&mut self, key: &str) -> Option<crate::state::ReadAnswer> {
        self.pass.as_ref()?;
        if self
            .recorder
            .serving()
            .is_some_and(weaver_trace::Recorder::tee_lost)
        {
            return None;
        }
        let answered = self.state.as_mut()?.ask_read(key);
        self.answered(answered)
    }

    /// **The query port**, per `weaver-coordinator-Spec` section 6 and
    /// `weaver-coordinator-loop-contract` section 2.2's row 10: the state
    /// contract's `query` ask, a named query of the laid schema, its value
    /// carried as the raw JSON the member served and its mark beside it.
    /// `None` where the leg is down, the answer malformed or late, the tee
    /// lost, or no pass is open, as for the read port. **It authors no event
    /// of its own**: the relay's `loop.ask` carries the answer whole. A
    /// halted pass's query asks nothing, which the relay holds.
    pub fn query(
        &mut self,
        name: &str,
        params: &serde_json::value::RawValue,
    ) -> Option<crate::state::QueryAnswer> {
        self.pass.as_ref()?;
        if self
            .recorder
            .serving()
            .is_some_and(weaver_trace::Recorder::tee_lost)
        {
            return None;
        }
        let answered = self.state.as_mut()?.ask_query(name, params);
        self.answered(answered)
    }

    /// The turn's line crossed the gate under this exchange.
    pub(crate) fn line_came_by(&mut self, exchange: Option<weaver_trace::Exchange>) {
        self.came_by = exchange;
    }

    /// The names the turn's line carried beside its text.
    pub(crate) fn line_names(&mut self, conversation: Option<String>, person: Option<String>) {
        self.line_conversation = conversation;
        self.line_person = person;
    }

    /// What a run that plays on was asked to change, where it is one.
    pub(crate) fn line_changes(
        &mut self,
        change: Option<&'a weaver_types::replay_stream::ReplayChange>,
    ) {
        self.line_changes = change;
    }

    /// Lends what a run that plays on goes on with.
    pub(crate) fn goes_on(&mut self, source: Option<Source<'a>>) {
        self.source = source;
    }

    /// Whether this conversation has no turn yet, as the loop is told it. The
    /// turns that a run which plays on was fed are turns of it.
    pub(crate) fn first_turn(&self) -> bool {
        !self.source.as_ref().is_some_and(|source| source.fed)
            && self
                .assembled()
                .is_none_or(|prompt| prompt.messages.is_empty())
    }

    /// The turn's line is the operator's own.
    pub(crate) fn line_is_the_operators(&mut self) {
        self.line_origin = weaver_trace::Origin::Operator;
    }

    /// **The change port**, per `weaver-coordinator-Spec` section 6 and
    /// `weaver-coordinator-loop-contract` section 2.2's row 13: one row of a
    /// declared table added, changed or removed through an append or a write of
    /// the laid schema. In the order of `weaver-coordinator-state-contract` section
    /// 2: the member says what the change would do and refuses here, before any
    /// record stands; the harness fills its columns, computes the origin and
    /// records the change whole, the old row in it; the tee carries the record
    /// to the member, which runs it; and the member's outcome is read.
    ///
    /// `None` is a record that did not take the change, as for the write port:
    /// the pass halts `"lost"`, and the relay sends the loop nothing more.
    pub fn change_state(
        &mut self,
        name: &str,
        values: &[(String, weaver_types::write_grammar::Strict)],
    ) -> Option<crate::state_change::Changed> {
        use crate::state_change::{
            Changed, Does, PrepareAnswer, StateChanged, filled, origin_of_row,
        };
        use weaver_types::write_grammar::{Strict, written};
        let turn = self.pass.as_ref().map(|pass| pass.turn.clone())?;
        if self.recorder.failed() {
            self.halt_lost();
            return None;
        }
        // With no tee the change could not reach the member, so none is made.
        if !self.recorder.tee_standing() {
            return Some(StateChanged::Unanswered.into());
        }
        let Some(state) = self.state.as_mut() else {
            return Some(StateChanged::Unanswered.into());
        };
        let Ok(spelled) = written(&Strict::Object(values.to_vec())) else {
            return Some(StateChanged::Refused("values").into());
        };
        let prepared = state.ask_prepare(name, &spelled);
        let prepared = match self.answered(prepared) {
            None => return Some(StateChanged::Unanswered.into()),
            Some(PrepareAnswer::Refused(reason)) => {
                return Some(StateChanged::Refused(reason).into());
            }
            Some(PrepareAnswer::Prepared(prepared)) => prepared,
        };
        let run = self.author.run().to_owned();
        let pass = self.pass.as_ref()?;
        let origin = origin_of_row(
            values,
            &prepared,
            &pass.line,
            self.line_origin,
            &pass.handed,
        );
        // Every record that handed the loop something in this pass, the turn's
        // line first, since which of them it used cannot be seen.
        let derived_from = std::iter::once(pass.opened)
            .chain(pass.handed.iter().map(|each| each.sequence))
            .map(|sequence| weaver_trace::SourceRef {
                run: run.clone(),
                sequence,
            })
            .collect();
        let Some(values) = filled(
            values,
            &prepared.fills,
            &format!("{run}/{}", turn.0),
            origin,
            crate::authorship::wall_clock_millis(),
        ) else {
            return Some(StateChanged::Refused("values").into());
        };
        let table = prepared.table;
        let (kind, payload) = match (prepared.does, prepared.before) {
            (Does::Change, Some(before)) => (
                Kind::StateChange,
                Payload::StateChange(weaver_trace::RowWrite {
                    table,
                    write: name.to_owned(),
                    values,
                    before: before.spelled,
                    origin,
                    derived_from,
                }),
            ),
            (Does::Remove, Some(before)) => (
                Kind::StateRemove,
                Payload::StateRemove(weaver_trace::RowWrite {
                    table,
                    write: name.to_owned(),
                    values,
                    before: before.spelled,
                    origin,
                    derived_from,
                }),
            ),
            // The parse holds `before` to a change and a remove.
            (Does::Add, _) | (_, None) => (
                Kind::StateAppend,
                Payload::StateAppend(weaver_trace::StateAppend {
                    table,
                    append: name.to_owned(),
                    values,
                    origin,
                    derived_from,
                }),
            ),
        };
        let recorded = self.author.author(
            self.recorder,
            kind,
            Subsystem::Coordinator,
            Some(&turn),
            Some(payload),
        );
        let Ok(sequence) = recorded else {
            self.halt_lost();
            return None;
        };
        // A tee lost at this record leaves the member to run nothing or all of
        // it, so nothing is asked.
        let landed = if self.recorder.tee_standing() {
            let landed = self
                .state
                .as_mut()
                .and_then(|state| state.ask_append(&run, sequence.0));
            self.answered(landed)
        } else {
            None
        };
        Some(Changed {
            came_to: match landed {
                Some(true) => StateChanged::Landed,
                Some(false) => StateChanged::Refused("landing-refused"),
                None => StateChanged::Unanswered,
            },
            written: Some(weaver_trace::Written {
                run,
                sequence: sequence.0,
                landed: None,
            }),
        })
    }

    /// The classify port, per `weaver-coordinator-Spec` section 6: content in,
    /// the artifact's scored labels back in the head's own order, or `None`
    /// where the leg is down, was never declared, refused typed, or
    /// answered malformed - each converted at the seat into the same
    /// absence a missing leg serves.
    ///
    /// **The exchange is recorded whole and its second half chooses a
    /// kind**, as of 2026-08-22: the ask authors `classify.request`, a
    /// scored answer authors `classify.output`, a typed refusal authors
    /// `refusal`, and a lost leg authors a `fault`, a death not being a
    /// refusal per the classify contract's section 5. **The seat's `None`
    /// covers all four absences alike** and the record is where they part,
    /// which is the division the port was built on rather than a new one.
    /// The turn member is absent because the seat lends between turns,
    /// which is when a loop holds it to ask.
    pub fn classify(&mut self, content: &str) -> Option<Vec<(String, f64)>> {
        let channel = self.classify?;
        // The one-strike retirement, the state seam's economics: an arm
        // that missed its bound once is not asked again.
        if channel.retired() {
            return None;
        }
        self.author
            .author(
                self.recorder,
                Kind::ClassifyRequest,
                Subsystem::Coordinator,
                None,
                Some(Payload::ClassifyRequest(weaver_trace::ClassifyAsk {
                    content: content.to_string(),
                })),
            )
            .ok()?;
        let asked = channel.send_directive(&weaver_types::LabelDirective::Classify {
            turn: None,
            content: content.to_string(),
        });
        if asked.is_err() {
            channel.retire();
            self.author_classify_lost(channel);
            return None;
        }
        match channel.recv_answer_by(CLASSIFY_ANSWER_BOUND_MS) {
            Ok(crate::channel::ClassifyReply::Answer(weaver_types::LabelAnswer::Scored {
                labels,
                ..
            })) => {
                let scored: Vec<(String, f64)> = labels
                    .into_iter()
                    .map(|scored| (scored.label, scored.score))
                    .collect();
                self.author
                    .author(
                        self.recorder,
                        Kind::ClassifyOutput,
                        Subsystem::Coordinator,
                        None,
                        Some(Payload::ClassifyOutput(weaver_trace::ClassifyScored {
                            labels: scored.clone(),
                        })),
                    )
                    .ok()?;
                Some(scored)
            }
            // A late readiness is not this exchange's answer. The channel
            // skips it against the ask's one deadline, per
            // `weaver-coordinator-Spec` section 6, so it never arrives here,
            // and the arm below answers it as the lost leg were it to.
            Ok(crate::channel::ClassifyReply::Answer(weaver_types::LabelAnswer::Ready)) => {
                channel.retire();
                self.author_classify_lost(channel);
                None
            }
            // The in-flight fault is this exchange's typed answer, per
            // the contract, and the record's fault event carries it by
            // the fault custody rule.
            Ok(crate::channel::ClassifyReply::Answer(weaver_types::LabelAnswer::Fault(report))) => {
                // Latched on a failure, a render's included (#116), read before
                // the dialer is answered.
                let _ = self
                    .author
                    .author_fault(self.recorder, Subsystem::Spu, None, &report);
                None
            }
            Ok(crate::channel::ClassifyReply::Refusal(refusal)) => {
                // **The case travels whole where it used to be flattened
                // to a name.** `Oversized { requested, bound }` reached
                // the record as the word "oversized", so a reader learned
                // that a bound was exceeded and never which bound or by
                // how much. The class carries the seam's own case.
                self.author_classify_refusal(refusal);
                None
            }
            // The bound expired or the channel faulted: the arm retires
            // one-strike, and the record carries the loss as a `fault`
            // rather than leaving the request unanswered. **A lost leg
            // is a death and not a refusal**, per the classify
            // contract's section 5, so it does not reach the record
            // under `Kind::Refusal`, which carries this seam's typed
            // cases and nothing else.
            Err(_) => {
                channel.retire();
                self.author_classify_lost(channel);
                None
            }
        }
    }

    /// The refused outcome is the record's own fact, per the charter's
    /// eighteenth kind: authored where a typed refusal closed the exchange,
    /// never fabricated into an answer.
    fn author_classify_refusal(&mut self, refusal: weaver_types::LabelRefusal) {
        let record = weaver_types::RefusalRecord::Classify { refusal };
        // Latched on a failure, a render's included (#116), read where the
        // turn or the wake answers.
        let _ = self.author.author_refusal(self.recorder, None, &record);
    }

    /// The label leg was lost mid-exchange, which is not a refusal.
    ///
    /// **The contract draws this line and the old code crossed it**: "a
    /// typed refusal is not a death, and the seam keeps serving after one",
    /// per `weaver-coordinator-spu-classify-contract` section 5. A lost peer and
    /// a bound that expired both end the leg, and both were authored as a
    /// `classify.output` whose refusal read "channel_lost", which put a
    /// death in the shape of an answer the seam had given.
    ///
    /// A death is recorded per the fault custody rule, so it reaches the
    /// record as this crate's observation of a closure rather than as the
    /// dead party's report. The asking loop still loses its judgment and
    /// never its turn, the leg converting to the same absence a missing one
    /// serves.
    fn author_classify_lost(&mut self, channel: &crate::channel::ClassifyChannel) {
        let account = lost_leg(channel).to_string();
        // Latched on a failure (#116), read before the dialer is answered.
        let _ = self.author.author_fault(
            self.recorder,
            Subsystem::Coordinator,
            None,
            &crate::authorship::harness_report(
                weaver_types::FaultCase::OrganDeathObserved,
                &account,
            ),
        );
    }

    /// The prompt loop 0 assembled from the working structure, a read loop 1
    /// has over the granted surface.
    pub fn assembled(&self) -> Option<&Prompt> {
        self.assembled.as_ref()
    }

    /// **Whether the open seated a prefix**, per `weaver-coordinator-Spec`
    /// section 6's seated read (ADP-4): true where the state member's
    /// `identity` answer at admission carried any identity message, the
    /// agent's prompt seated as the open's prefix. The prefix itself is not
    /// handed out, its source being the open's alone (section 6.1). A loop
    /// reads this, and not [`Prompt::identity`] or the open's token count, to
    /// decide whether a prompt of its own would be a second system turn.
    pub fn seated(&self) -> bool {
        self.seated
    }

    /// **Run one turn of one decode**, per `weaver-coordinator-Spec` section 6.1:
    /// version 1's turn, which no production path calls since the relay
    /// speaks version 2. Loop 0's own turn, the wind-down, runs the same
    /// bracket, and the engine's suite drives it as
    /// the scripted turn. The caller supplies the delta as canonical
    /// messages, and loop 0 drives the exchange and authors the record: the
    /// turn bracket, the delta as message events, the three model events
    /// across the boundary, and the assistant's turn as a message event.
    ///
    /// The seam is append-only, so only the delta crosses, the SPU holding the
    /// resident session from the open at enter. The model events splice what
    /// the SPU rendered, the request and the measurement carried opaque and the
    /// output shaped from the emission and finish this crate consumes.
    ///
    /// **`request` is what the turn was handed**, the text the relay
    /// received, and opens the bracket as `turn.started`'s payload
    /// (`weaver-trace-Spec` section 3), so the record shows the request
    /// before any ask.
    #[cfg(test)]
    pub(crate) fn turn(
        &mut self,
        request: &str,
        delta: Vec<Message>,
    ) -> Result<TurnOutcome, TurnError> {
        self.bracketed(request, delta)
    }

    /// **Loop 0's own turns answer the turn-context election** (#423,
    /// `weaver-coordinator-Spec` section 6's turn-context read): the wind-down
    /// turn crosses the dev boundary nowhere, so where the run
    /// elects `independent` loop 0 makes the cut loop 1 makes before every turn
    /// it drives, zero, which the seam bounds at the identity prefix, directly
    /// before the bracket opens. **Its confirmation gates the turn**, as loop
    /// 1's does: a cut refused, the context standing as it was, or a seam that
    /// closes before confirming it, the cut's outcome unknown and no `flush`
    /// event authored, answers `ChannelLost` and the turn does not run, the
    /// refusal itself authored by the flush port. A seam that stays open and
    /// silent holds the turn unbounded, the flush port's wait having no
    /// deadline (#527).
    ///
    /// **The cut reaches every context, the load's first** (SCL-3,
    /// `weaver-coordinator-Spec` section 6). A context other than the load's
    /// that the cut closed (`ScaleCacheFailed`), its pair gone, does not stop
    /// the wind-down. Any other failure on any context does.
    fn flush_if_independent(&mut self) -> Result<(), TurnError> {
        if self.turn_context != weaver_types::TurnContext::Independent {
            return Ok(());
        }
        if self.flush(0, None).is_none() {
            return Err(TurnError::ChannelLost);
        }
        for scale in self.contexts.others() {
            if self.flush(0, Some(scale)).is_none() && self.contexts.others().contains(&scale) {
                return Err(TurnError::ChannelLost);
            }
        }
        Ok(())
    }

    /// **The leave's wind-down turn** (`weaver-admin-Spec` 3.0, graceful
    /// step 3): one bracketed turn whose user message is
    /// [`WIND_DOWN_REQUEST`], authored as every turn's is, so the record
    /// carries the model's account of where the work stands for the reload.
    /// A call the model asks is never sent, the gate being drained. **Its
    /// generation is cancelled at `deadline`**, the declared wind-down bound
    /// (S5 x a bound passes); the second value says whether it was, which
    /// turns the leave forced.
    pub(crate) fn wind_down(
        &mut self,
        deadline: Option<std::time::Instant>,
        cause: weaver_types::Cause,
    ) -> (Result<TurnOutcome, TurnError>, bool) {
        self.winding_down = true;
        self.leave_deadline = deadline;
        self.wind_down_cause = Some(cause);
        let request = Message {
            role: weaver_traits::Role::User,
            content: vec![ContentBlock::Text {
                text: WIND_DOWN_REQUEST.into(),
            }],
        };
        // Under `independent` the wind-down sees the prefix alone, not the
        // last turn's context (#423), or does not run.
        if let Err(refused) = self.flush_if_independent() {
            return (Err(refused), self.cut_by_leave);
        }
        let ran = self.bracketed(WIND_DOWN_REQUEST, vec![request]);
        (ran, self.cut_by_leave)
    }

    /// One bracketed turn of loop 0's or version 1's: the pass opened, one
    /// decode, and the close version 1 always took, the delta authored as the
    /// turn's messages.
    fn bracketed(&mut self, request: &str, delta: Vec<Message>) -> Result<TurnOutcome, TurnError> {
        // A failure to open the bracket leaves no bracket to close, so it
        // returns before there is anything to unwind.
        self.open_pass(request)?;
        let _ = self.decode_inner(delta, None, None, None, true);
        self.close_pass(PassEnd::Turn)
    }

    /// Whether the open pass has halted (`weaver-coordinator-loop-contract`
    /// section 3.1's `Halted`). False with no pass open.
    pub fn pass_halted(&self) -> bool {
        self.pass.as_ref().is_some_and(|pass| pass.halt.is_some())
    }

    /// Whether the open pass heard the operator's stop, whatever halted it
    /// first: a stop ends a loop that does not answer after a refused decode
    /// too. False with no pass open.
    pub fn pass_stopped(&self) -> bool {
        self.pass.as_ref().is_some_and(|pass| pass.stop.is_some())
    }

    /// **The pass opens its turn**, per `weaver-coordinator-Spec` section 6 and
    /// `weaver-coordinator-loop-contract` section 3.2: the turn key minted and
    /// `turn.started` authored with `request`, the text the pass was handed,
    /// before anything the pass causes. Answers the key, or `ChannelLost`
    /// where the record would not take the open or a pass already stands,
    /// either leaving no bracket to close.
    /// **The pass halts on a lost record**: an answered ask whose `loop.ask`
    /// did not author leaves the record latched, so the pass halts `"lost"`
    /// where it had not halted, and its close answers `ChannelLost`.
    fn halt_lost(&mut self) {
        if let Some(pass) = self.pass.as_mut()
            && pass.halt.is_none()
        {
            pass.halt = Some(Halt::Lost);
            pass.error = Some(TurnError::ChannelLost);
        }
    }

    /// **One answered ask's `loop.ask`**, inside the open pass's turn, after
    /// the port's own events and before the relay sends the `return`
    /// (`weaver-coordinator-loop-contract` section 2.2). A record that has
    /// latched authors nothing, and a `loop.ask` that does not author halts
    /// the pass `"lost"`. Answers whether the record took it, which the relay
    /// reads before it sends the `return` (section 3.2).
    pub fn record_ask(
        &mut self,
        ask: &str,
        tag: u64,
        arguments: &serde_json::value::RawValue,
        value: &serde_json::value::RawValue,
        written: Option<&weaver_trace::Written>,
    ) -> bool {
        self.record_ask_marked(ask, tag, arguments, value, written, None)
    }

    /// [`Ports::record_ask`] with the answer's mark, `origin`, where the ask
    /// names one: a query's, as the member answered it (`weaver-trace-Spec`
    /// section 3).
    pub fn record_ask_marked(
        &mut self,
        ask: &str,
        tag: u64,
        arguments: &serde_json::value::RawValue,
        value: &serde_json::value::RawValue,
        written: Option<&weaver_trace::Written>,
        origin: Option<weaver_trace::Origin>,
    ) -> bool {
        let Some(turn) = self.pass.as_ref().map(|pass| pass.turn.clone()) else {
            return false;
        };
        let recorded = (!self.recorder.failed())
            .then(|| {
                self.author.author_loop_ask(
                    self.recorder,
                    &turn,
                    ask,
                    tag,
                    arguments,
                    value,
                    written,
                    origin,
                )
            })
            .and_then(Result::ok);
        let Some(sequence) = recorded else {
            self.halt_lost();
            return false;
        };
        self.hold_handed(ask, sequence, value.get(), origin);
        true
    }

    /// **Hold an answer a changed row's text may copy**, by the mark
    /// `state-management-spec-15` VB-ORIGIN gives it: a decode's is `model`, or
    /// `external` where it holds what a tool returned, and a consult's the
    /// same, a model having said it too; a query's is the one the
    /// member named; a `read`'s and a `recall`'s, which name none, are
    /// `external`, the least trusted. An answer of any other ask holds no text
    /// but the harness's own.
    fn hold_handed(
        &mut self,
        ask: &str,
        sequence: weaver_trace::Sequence,
        value: &str,
        marked: Option<weaver_trace::Origin>,
    ) {
        use weaver_trace::Origin;
        let Some(pass) = self.pass.as_mut() else {
            return;
        };
        let mut said = None;
        let origin = match ask {
            _ if value == "null" => return,
            "decode" | "consult" => {
                let answer: Option<serde_json::Value> = serde_json::from_str(value).ok();
                said = answer.and_then(|answer| answer["text"].as_str().map(str::to_owned));
                let held = said.as_ref().is_some_and(|text| {
                    let results = &pass.tool_results;
                    results
                        .iter()
                        .any(|result| crate::state_change::holds_of(text, result))
                });
                if held {
                    Origin::External
                } else {
                    Origin::Model
                }
            }
            // A query with no mark read the operator's own rows alone.
            "query" => marked.unwrap_or(Origin::Operator),
            "read" | "recall" => Origin::External,
            _ => return,
        };
        pass.handed.push(crate::state_change::Handed {
            sequence,
            origin,
            value: value.to_owned(),
            said,
        });
    }

    /// **The relay's wait on the loop, with the harness's ear open**
    /// (`weaver-coordinator-loop-contract` section 5): the loop's end for
    /// `events`, the verb connection or the listener while none stands, the
    /// gate's death and a held leave's deadline, until `until`. A stop
    /// directive or a forced unload heard here halts the open pass, and
    /// cancels nothing, nothing running (section 3.2): `Ready` once the
    /// loop's end is, `Quiet` at `until`, `Heard` after a wake the harness
    /// took.
    ///
    /// **A harness that has lost its own channel stops listening**: once the
    /// pass has halted `"lost"` or the record has latched, a wake the
    /// harness cannot take would stand on its descriptor and be found again
    /// at once, so the wait watches the loop's end alone, and the relay
    /// reads the loop's end before the close answers the loss. A failure
    /// heard here halts the pass `"lost"` whatever halted it before, as a
    /// decode's failure does.
    pub fn wait_loop(
        &mut self,
        end: std::os::fd::BorrowedFd<'_>,
        events: nix::poll::PollFlags,
        until: std::time::Instant,
    ) -> LoopWait {
        let lost = self.recorder.failed()
            || self
                .pass
                .as_ref()
                .is_some_and(|pass| pass.halt == Some(Halt::Lost));
        if lost {
            return crate::seat::wait_alone(end, events, until);
        }
        let wake = match self.exchange_wake_on(end, events, Some(until)) {
            Ok(ExchangeWake::Work) => return LoopWait::Ready,
            Ok(ExchangeWake::Quiet) => return LoopWait::Quiet,
            Ok(wake) => wake,
            Err(error) => {
                if let Some(pass) = self.pass.as_mut() {
                    pass.halt = Some(Halt::Lost);
                    pass.error = Some(error);
                }
                return LoopWait::Heard(std::time::Duration::ZERO);
            }
        };
        let Some((turn, mut stop)) = self
            .pass
            .as_mut()
            .map(|pass| (pass.turn.clone(), pass.stop.take()))
        else {
            return LoopWait::Quiet;
        };
        let took = std::time::Instant::now();
        self.loop_waiting = true;
        let heard = self.handle_turn_control(wake, &turn, &mut stop, None, self.decode);
        self.loop_waiting = false;
        let spent = took.elapsed();
        let unload = self.unload_halts();
        let pass = self
            .pass
            .as_mut()
            .expect("the pass stands through the wait");
        let stopped = stop.is_some();
        pass.stop = stop;
        match heard {
            Err(error) => {
                pass.halt = Some(Halt::Lost);
                pass.error = Some(error);
            }
            // An unload outranks the directive, as after a decode.
            Ok(()) if unload && matches!(pass.halt, None | Some(Halt::Directive)) => {
                pass.halt = Some(Halt::Unload);
            }
            Ok(()) if pass.halt.is_none() && stopped => pass.halt = Some(Halt::Directive),
            Ok(()) => {}
        }
        if self.pass_stopped() {
            return LoopWait::Stopped(spent);
        }
        LoopWait::Heard(spent)
    }

    pub fn open_pass(&mut self, request: &str) -> Result<TurnKey, TurnError> {
        if self.pass.is_some() {
            return Err(TurnError::ChannelLost);
        }
        // **Clear-only, before this turn authors anything.** The flag is
        // lowered by a reading that finds the depth under the mark, and
        // without a reading here a queue that drained and crossed again
        // entirely between two turns would never be seen below it: the
        // end-of-turn reading would find the depth high, find the flag still
        // standing from the earlier crossing, and report nothing. This
        // reading authors no fault of its own, a depth under the mark being
        // nothing to report.
        self.clear_pressure_if_under();
        *self.turn_ordinal += 1;
        let turn = TurnKey(format!("t-{}", self.turn_ordinal));
        let opened = self
            .author
            .author(
                self.recorder,
                Kind::TurnStarted,
                Subsystem::Coordinator,
                Some(&turn),
                Some(Payload::TurnStarted(weaver_trace::TurnStarted {
                    request: request.to_owned(),
                    source: None,
                    loop_name: None,
                    // Absent, not `null`, where the line names none: the
                    // channel's setting is not yet written here.
                    conversation: self.line_conversation.clone().map(Some),
                    person: self.line_person.clone(),
                    exchange: self.came_by,
                })),
            )
            .map_err(|_| TurnError::ChannelLost)?;
        // **The first new turn of a run that plays on says what came instead**
        // (`weaver-trace-Spec` section 3, `replay.changed`): the digest of the
        // source's own line, and of this one, both as typed.
        if let Some(change) = self
            .line_changes
            .filter(|change| change.at == *self.turn_ordinal)
            && let Some(from_sha256) = &change.from_sha256
        {
            self.author
                .author(
                    self.recorder,
                    Kind::ReplayChanged,
                    Subsystem::Coordinator,
                    Some(&turn),
                    Some(Payload::ReplayChanged(weaver_trace::ReplayChanged {
                        at: change.at,
                        what: change.what.clone(),
                        from_sha256: from_sha256.clone(),
                        to_sha256: text_sha256(request),
                    })),
                )
                .map_err(|_| TurnError::ChannelLost)?;
        }
        // **The key stands from here until the close lands.** The run's
        // slot is what the observe and stop arms read, and it is set at the
        // one site that knows the key rather than predicted by a caller.
        *self.turn_in_flight = Some(turn.clone());
        self.pass = Some(Pass::opened(turn.clone(), request.to_owned(), opened));
        Ok(turn)
    }

    /// **`decode` is the port that generates**, per `weaver-coordinator-Spec`
    /// section 6 and `weaver-coordinator-loop-contract` section 2.2's row 7:
    /// the delta appended and authored as the turn's messages, generated
    /// against under the load's sampling with `sampling`'s values in place,
    /// the generation's tool rounds run through the gate, and the last
    /// generation answered. It delivers nothing to the dialer, and its delta
    /// and answer stay resident until the loop flushes.
    ///
    /// **A halt is sticky.** A stop heard in the decode halts the pass
    /// `directive`, an unload that ends it `unload`, and a decode the seat
    /// refused, faulted, found unlicensed or lost halts it with that case.
    /// A decode that completed before the halt was heard answers its
    /// generation; one the halt cut answers the halt. Every later decode of
    /// the pass answers the halt and generates nothing. `adapter` is `null`
    /// alone until the SPU holds a declared set: any name halts the pass
    /// `refused` without a frame to the SPU.
    ///
    /// **`scale` reaches every generation of the decode unchanged** (SCL-1
    /// and SCL-2), `None` the declared scale, and the SPU judges a number. A
    /// scale that is not finite halts the pass `refused` without a frame to
    /// the SPU, never written as `null`.
    pub fn decode(
        &mut self,
        delta: Vec<Message>,
        sampling: Option<StepSampling>,
        adapter: Option<&str>,
        scale: Option<f32>,
    ) -> Decoded {
        self.decode_inner(delta, sampling, adapter, scale, true)
    }

    fn decode_inner(
        &mut self,
        delta: Vec<Message>,
        sampling: Option<StepSampling>,
        adapter: Option<&str>,
        scale: Option<f32>,
        author_delta: bool,
    ) -> Decoded {
        let Some(pass) = self.pass.as_mut() else {
            return Decoded::Halted {
                decode: 0,
                halted: Halt::Lost,
            };
        };
        pass.decodes += 1;
        pass.generations.push(None);
        pass.spu_finishes.push(None);
        let decode = pass.decodes;
        if let Some(halted) = pass.halt {
            return Decoded::Halted { decode, halted };
        }
        let turn = pass.turn.clone();
        if adapter.is_some() {
            pass.halt = Some(Halt::Refused);
            pass.error = Some(TurnError::AdapterRefused { turn });
            return Decoded::Halted {
                decode,
                halted: Halt::Refused,
            };
        }
        if scale.is_some_and(|scale| !scale.is_finite()) {
            pass.halt = Some(Halt::Refused);
            pass.error = Some(TurnError::Refused {
                turn,
                refusal: weaver_types::TokenRefusal::SamplingOutOfRange {
                    member: weaver_types::SamplingMember::Scale,
                },
            });
            return Decoded::Halted {
                decode,
                halted: Halt::Refused,
            };
        }
        let mut stop = pass.stop.take();
        self.decode_scale = scale;
        let ran = self.run_decode(&turn, delta, &mut stop, author_delta, sampling);
        self.decode_scale = None;
        let ran = match ran {
            Ok(ran) => Ok(ran),
            // **The SPU's report is authored first, inside the bracket.** A
            // `fault` event carrying a turn key must land before that turn's
            // close, or the record shows a closed turn followed by an event
            // attributed to it. A report that cannot author leaves the record
            // untrustworthy one event early, so the pass halts lost.
            Err(TurnError::Faulted {
                turn: faulted,
                report,
            }) => match self.author.author_fault(
                self.recorder,
                Subsystem::Spu,
                Some(&faulted),
                &report,
            ) {
                Ok(_) => Err(TurnError::Faulted {
                    turn: faulted,
                    report,
                }),
                Err(_) => Err(TurnError::ChannelLost),
            },
            Err(error) => Err(error),
        };
        // **An unload outranks the directive**, as the lifecycle table's
        // close does for a turn (3.0, S4 and S10 x turn closes).
        let halt_now = match &ran {
            Ok(_) if self.unload_halts() => Some(Halt::Unload),
            Ok(_) if stop.is_some() => Some(Halt::Directive),
            Ok(_) => None,
            Err(TurnError::Refused { .. } | TurnError::AdapterRefused { .. }) => {
                Some(Halt::Refused)
            }
            Err(TurnError::Faulted { .. }) => Some(Halt::Faulted),
            Err(TurnError::Unlicensed { .. }) => Some(Halt::Unlicensed),
            // No decode answers a broken loop, which is the relay's to find.
            Err(TurnError::ChannelLost | TurnError::LoopBroken { .. }) => Some(Halt::Lost),
        };
        let pass = self
            .pass
            .as_mut()
            .expect("the pass stands through its decode");
        pass.stop = stop;
        pass.halt = halt_now;
        match ran {
            Err(error) => {
                pass.error = Some(error);
                Decoded::Halted {
                    decode,
                    halted: halt_now.expect("an error halts the pass"),
                }
            }
            Ok(Ran {
                generation,
                unrecovered,
                round_cut,
                left_unsent,
                spu_finish,
            }) => {
                pass.unrecovered.extend(unrecovered);
                let cut = matches!(generation.finish, weaver_types::Finish::Stopped);
                let answer = Generated {
                    decode,
                    text: generation.emission.clone(),
                    finish: generation.finish,
                    resident: generation.resident,
                    capacity: generation.capacity,
                    cut: round_cut,
                };
                pass.generations[(decode - 1) as usize] = Some(generation);
                pass.spu_finishes[(decode - 1) as usize] = Some(spu_finish);
                // **A decode the halt cuts answers the halt** (contract
                // section 2.2): a generation it stopped, or one whose calls it
                // left unsent, the unload's or the stop directive's. A
                // generation that completed with no call left to run answers
                // itself, a stop that lost that race included.
                match halt_now {
                    Some(halted) if cut || left_unsent => Decoded::Halted { decode, halted },
                    _ => Decoded::Generated(answer),
                }
            }
        }
    }

    /// **One further model asked, from empty**, per
    /// `weaver-coordinator-Spec` section 6: its context is flushed to
    /// nothing, the messages are the whole of what it is given, and no tool
    /// is offered or run. Its answer is no message, so it reaches neither the
    /// decoder's context nor the loop's recall. A stop or an unload ends it
    /// as it ends a decode. One that is refused or lost leaves the pass open.
    pub fn consult(
        &mut self,
        name: &str,
        messages: Vec<Message>,
        sampling: Option<StepSampling>,
    ) -> Consulted {
        let Some(pass) = self.pass.as_mut() else {
            return Consulted::Halted(Halt::Lost);
        };
        if let Some(halted) = pass.halt {
            return Consulted::Halted(halted);
        }
        let turn = pass.turn.clone();
        // Taken out for the ask, so that the arm and these ports are borrowed
        // apart.
        let mut arms = self.consults.take();
        let found = arms
            .as_deref_mut()
            .and_then(|arms| arms.iter_mut().find(|arm| arm.name == name));
        let consulted = match found {
            None => Consulted::Refused("unknown_name".into()),
            Some(arm) if arm.lost => Consulted::Refused("lost".into()),
            Some(arm) => self.consult_arm(arm, &turn, messages, sampling),
        };
        self.consults = arms;
        consulted
    }

    /// The ask of one standing arm, and the halt the pass takes from what
    /// was heard while it ran.
    fn consult_arm(
        &mut self,
        arm: &mut crate::lifecycle::ConsultArm,
        turn: &TurnKey,
        messages: Vec<Message>,
        sampling: Option<StepSampling>,
    ) -> Consulted {
        let mut stop = self.pass.as_mut().and_then(|pass| pass.stop.take());
        let asked = self.ask_further(arm, turn, messages, sampling, &mut stop);
        // **An unload outranks the directive**, as after a decode.
        let halt = match &asked {
            Err(_) => Some(Halt::Lost),
            Ok(_) if self.unload_halts() => Some(Halt::Unload),
            Ok(_) if stop.is_some() => Some(Halt::Directive),
            Ok(_) => None,
        };
        let pass = self
            .pass
            .as_mut()
            .expect("the pass stands through its consult");
        pass.stop = stop;
        pass.halt = halt;
        let asked = match asked {
            Ok(asked) => asked,
            Err(error) => {
                pass.error = Some(error);
                return Consulted::Halted(Halt::Lost);
            }
        };
        // **A consult the halt cuts answers the halt**, and one that
        // completed answers itself, a stop that lost that race included.
        match (halt, asked) {
            (Some(halted), Further::Refused(_)) => Consulted::Halted(halted),
            (
                Some(halted),
                Further::Answered {
                    finish: weaver_types::Finish::Stopped,
                    ..
                },
            ) => Consulted::Halted(halted),
            (_, Further::Answered { text, finish }) => Consulted::Answered { text, finish },
            (None, Further::Refused(reason)) => Consulted::Refused(reason),
        }
    }

    /// The exchanges of one consult on the arm's own channel, and its events.
    /// An error is the turn's own, never the arm's.
    fn ask_further(
        &mut self,
        arm: &mut crate::lifecycle::ConsultArm,
        turn: &TurnKey,
        messages: Vec<Message>,
        step: Option<StepSampling>,
        stop: &mut StopSlot,
    ) -> Result<Further, TurnError> {
        use std::os::fd::AsFd;
        // **Each ask starts empty.** No `flush` event, which speaks of the
        // decoder.
        let flush = TokenDirective::Flush {
            keep: 0,
            scale: None,
        };
        if arm.decode().send_directive(&flush).is_err() {
            return self.further_lost(arm, turn);
        }
        loop {
            match arm.decode().recv_reply() {
                Ok(crate::channel::DecodeReply::Answer(TokenAnswer::Flushed { .. })) => break,
                // A cancel that crossed the last generation's close.
                Ok(crate::channel::DecodeReply::Answer(TokenAnswer::AtRest)) => continue,
                Ok(crate::channel::DecodeReply::Answer(TokenAnswer::Fault(report))) => {
                    return self.further_fault(arm, turn, &report);
                }
                Ok(crate::channel::DecodeReply::Refusal(refusal)) => {
                    let asked = weaver_types::TokenAsk::Flush {
                        keep: 0,
                        scale: None,
                    };
                    return self.further_refused(arm, turn, asked, refusal);
                }
                _ => return self.further_lost(arm, turn),
            }
        }
        let sampling = step.map_or(arm.sampling, |step| step.over(arm.sampling));
        let max_tokens = arm.generation_limit;
        let asked = TokenDirective::AppendAndGenerate {
            turn: turn.clone(),
            delta: messages,
            tool_schemas: Vec::new(),
            sampling,
            max_tokens,
            scale: None,
        };
        if arm.decode().send_directive(&asked).is_err() {
            return self.further_lost(arm, turn);
        }
        let generation = loop {
            match self.exchange_wake(arm.decode().as_fd())? {
                ExchangeWake::Work => match arm.decode().recv_reply() {
                    Ok(crate::channel::DecodeReply::Answer(
                        TokenAnswer::Token { .. } | TokenAnswer::AtRest,
                    )) => continue,
                    Ok(crate::channel::DecodeReply::Answer(TokenAnswer::Generated(generation))) => {
                        break generation;
                    }
                    Ok(crate::channel::DecodeReply::Answer(TokenAnswer::Fault(report))) => {
                        return self.further_fault(arm, turn, &report);
                    }
                    Ok(crate::channel::DecodeReply::Refusal(refusal)) => {
                        let asked = weaver_types::TokenAsk::AppendAndGenerate {
                            sampling,
                            max_tokens,
                            scale: None,
                        };
                        return self.further_refused(arm, turn, asked, refusal);
                    }
                    _ => return self.further_lost(arm, turn),
                },
                wake => self.handle_turn_control(wake, turn, stop, None, arm.decode())?,
            }
        };
        arm.contexts
            .generated(generation.scale, (generation.resident, generation.capacity));
        let request = weaver_trace::ConsultRequest {
            name: arm.name.clone(),
            request: generation.request,
        };
        let output = weaver_trace::ConsultOutput {
            name: arm.name.clone(),
            emission: generation.emission.clone(),
            finish: trace_finish(generation.finish),
            resident: generation.resident,
            capacity: generation.capacity,
            measurement: generation.measurement,
            invalid_utf8: crate::record::invalid_utf8(&generation.invalid_utf8),
        };
        for (kind, payload) in [
            (Kind::ConsultRequest, Payload::ConsultRequest(request)),
            (Kind::ConsultOutput, Payload::ConsultOutput(output)),
        ] {
            self.author
                .author(
                    self.recorder,
                    kind,
                    Subsystem::SpuDecoder,
                    Some(turn),
                    Some(payload),
                )
                .map_err(|_| TurnError::ChannelLost)?;
        }
        Ok(Further::Answered {
            text: generation.emission,
            finish: generation.finish,
        })
    }

    /// **A further model's process or channel is gone**: one fault, inside
    /// the turn, and it is asked nothing more.
    fn further_lost(
        &mut self,
        arm: &mut crate::lifecycle::ConsultArm,
        turn: &TurnKey,
    ) -> Result<Further, TurnError> {
        arm.lost = true;
        let mut account = serde_json::json!({
            "organ": "consult",
            "name": arm.name,
            "death": "its channel was lost in a consult",
        });
        crate::ending::tell(&mut account, arm.pid());
        if let Some(line) = arm.last_word() {
            account["last_word"] =
                serde_json::from_str(&line).unwrap_or(serde_json::Value::String(line));
        }
        let report = crate::authorship::harness_report(
            weaver_types::FaultCase::OrganDeathObserved,
            &account.to_string(),
        );
        self.author
            .author_fault(self.recorder, Subsystem::Coordinator, Some(turn), &report)
            .map_err(|_| TurnError::ChannelLost)?;
        Ok(Further::Refused("lost".into()))
    }

    /// A further model's own `Fault`, authored as a decode's is. It is asked
    /// nothing more.
    fn further_fault(
        &mut self,
        arm: &mut crate::lifecycle::ConsultArm,
        turn: &TurnKey,
        report: &weaver_types::FaultReport,
    ) -> Result<Further, TurnError> {
        arm.lost = true;
        self.author
            .author_fault(self.recorder, Subsystem::Spu, Some(turn), report)
            .map_err(|_| TurnError::ChannelLost)?;
        Ok(Further::Refused("lost".into()))
    }

    /// A further model's refusal, on the record under its name. Answers the
    /// refusal's kind as the wire spells it.
    fn further_refused(
        &mut self,
        arm: &crate::lifecycle::ConsultArm,
        turn: &TurnKey,
        asked: weaver_types::TokenAsk,
        refusal: weaver_types::TokenRefusal,
    ) -> Result<Further, TurnError> {
        let kind = serde_json::to_value(&refusal)
            .ok()
            .and_then(|spelled| spelled["kind"].as_str().map(str::to_owned))
            .ok_or(TurnError::ChannelLost)?;
        let record = weaver_types::RefusalRecord::Consult {
            name: arm.name.clone(),
            asked,
            refusal,
        };
        self.author
            .author_refusal(self.recorder, Some(turn), &record)
            .map_err(|_| TurnError::ChannelLost)?;
        Ok(Further::Refused(kind))
    }

    /// **The pass closes its turn once**, per `weaver-coordinator-Spec` section 6
    /// and `weaver-coordinator-loop-contract` section 3.3's invariants 2 and 11:
    /// `turn.closed` authored with the close `end` and the pass's halt name,
    /// the stop directive answered after the record holds it, and the turn's
    /// outcome answered, or the error a halted decode raised, as the seat
    /// raised it.
    pub fn close_pass(&mut self, end: PassEnd) -> Result<TurnOutcome, TurnError> {
        let Some(mut pass) = self.pass.take() else {
            return Err(TurnError::ChannelLost);
        };
        // **A break's fault stands directly before the close**, whatever the
        // close is (`weaver-coordinator-loop-contract` section 3.2), and a record
        // that has latched authors neither.
        if let PassEnd::Broken(reason) = &end {
            let report = crate::authorship::harness_report(
                weaver_types::FaultCase::LoopBroken,
                &serde_json::json!({ "reason": reason }).to_string(),
            );
            if self.recorder.failed()
                || self
                    .author
                    .author_fault(
                        self.recorder,
                        Subsystem::Coordinator,
                        Some(&pass.turn),
                        &report,
                    )
                    .is_err()
            {
                return Err(TurnError::ChannelLost);
            }
        }
        let broken = matches!(end, PassEnd::Broken(_));
        let answered = match pass.error.take() {
            Some(error) => self.close_failed(&pass.turn, error, &mut pass.stop),
            None => match end {
                PassEnd::Turn => self.close_one_decode(&mut pass),
                end => self.close_ended(&mut pass, end),
            },
        };
        // **A break keeps service** (contract section 3.3, invariant 11): a
        // pass that had halted answers as its halt does, a lost one still
        // `ChannelLost`, and an open one names the broken loop.
        let answered = match answered {
            Ok(outcome)
                if broken && outcome.delivered == Delivered::Nothing && !outcome.aborted =>
            {
                Err(TurnError::LoopBroken {
                    turn: Some(outcome.turn),
                })
            }
            answered => answered,
        };
        // **The reading is taken after everything this turn authors**, the
        // close on the error path included. A turn is where events arrive in
        // bulk, so it is where the depth can have moved, and taking it here
        // rather than per submission keeps the report about the condition
        // rather than about an event. **Taking it before the close would miss
        // a crossing the close itself caused**, which is the event most
        // likely to be the one that crosses, being the last of the turn.
        self.report_pressure();
        answered
    }

    /// **Every exit past the open closes the bracket.** A pass that lost the
    /// channel or met a refusal must not leave a `turn.started` without its
    /// `turn.closed`, which a consumer pairing the bracket would read as a
    /// turn that never ended. The stop slot rides out here so a cancel that
    /// crossed before the failure still gets its answer: an exchange the
    /// dialer opened is owed a close on every path, and a turn that died of a
    /// refusal keeps serving, so a dropped exchange would hold that dialer
    /// forever.
    ///
    /// **A failed close is itself a failure the caller must learn.** The
    /// recorder can be broken when the turn fails, so authoring the close
    /// can fail too, and swallowing that would leave a `turn.started` with no
    /// `turn.closed` and no error naming it. The original error is returned
    /// only when the close lands, and a close that cannot author returns
    /// `ChannelLost` because the record is now untrustworthy whatever the
    /// first cause was. **One close for one bracket, its reason chosen
    /// here**: a refused turn ended because a seam turned an ask away, or the
    /// adapter rule did, and the record says so, per `weaver-trace-PRD`
    /// section 3.1's clause of 2026-08-22.
    fn close_failed(
        &mut self,
        turn: &TurnKey,
        error: TurnError,
        stop: &mut StopSlot,
    ) -> Result<TurnOutcome, TurnError> {
        let reason = match &error {
            TurnError::Refused { .. } | TurnError::AdapterRefused { .. } => {
                weaver_trace::StopReason::Refused
            }
            _ => weaver_trace::StopReason::Fault,
        };
        match self.author.author(
            self.recorder,
            Kind::TurnClosed,
            Subsystem::Coordinator,
            Some(turn),
            Some(Payload::TurnClosed(weaver_trace::TurnClosed {
                close: TurnClose::Stopped {
                    reason,
                    // A fault or a refusal, which nobody asked for.
                    cause: None,
                },
                exchange: self.came_by,
            })),
        ) {
            Ok(_) => {
                // The close landed, so no turn stands: cleared here and not
                // on the arm below, because a close that could not author
                // leaves the bracket open and the key standing for the
                // unwind to name.
                *self.turn_in_flight = None;
                // **Announce after record**, on the failure path as on the
                // clean one: the turn the stop asked to end has ended, its
                // close in the record naming the fault, and the interior
                // stands at rest for the dialer's purpose. Best-effort,
                // because the fault may already be taking the service down,
                // and closure then signals what the answer could not.
                self.announce_stop(turn, false, stop);
                Err(error)
            }
            Err(_) => Err(TurnError::ChannelLost),
        }
    }

    /// Version 1's close of its one decode, the rule [`Self::close_turn`]
    /// keeps.
    fn close_one_decode(&mut self, pass: &mut Pass) -> Result<TurnOutcome, TurnError> {
        let spu_finish = pass.spu_finishes.last().copied().flatten();
        let Some(Some(generation)) = pass.generations.last().cloned() else {
            return self.close_failed(&pass.turn.clone(), TurnError::ChannelLost, &mut pass.stop);
        };
        let turn = pass.turn.clone();
        let (aborted, clean) = self.close_turn(&turn, &generation, &mut pass.stop)?;
        let cut_at_capacity = Self::cut_at_capacity_of(clean, aborted, spu_finish, &generation);
        Ok(TurnOutcome {
            delivered: Delivered::Answer,
            turn,
            emission: generation.emission,
            stopped: matches!(generation.finish, weaver_types::Finish::Stopped),
            aborted,
            truncated: matches!(generation.finish, weaver_types::Finish::Length),
            cut_at_capacity,
            unrecovered: std::mem::take(&mut pass.unrecovered),
        })
    }

    /// **A pass the loop ended**, per `weaver-coordinator-loop-contract` section
    /// 3.2: a halted pass closes with its halt's close whatever the loop
    /// asks, and an open one as its end says, `Clean` naming the reply, the
    /// `ended` close's `Clean` naming none, or stopped by the loop for a
    /// refusal or a break. A reply naming no decode that completed is a
    /// break the relay meets before it asks for this close (section 4);
    /// reached anyway, the pass closes stopped by the loop and answers
    /// `ChannelLost`.
    fn close_ended(&mut self, pass: &mut Pass, end: PassEnd) -> Result<TurnOutcome, TurnError> {
        let turn = pass.turn.clone();
        let named = match &end {
            PassEnd::Decode(reply) => reply
                .checked_sub(1)
                .and_then(|index| pass.generations.get(index as usize).cloned().flatten()),
            _ => None,
        };
        let named_finish = match &end {
            PassEnd::Decode(reply) => reply
                .checked_sub(1)
                .and_then(|index| pass.spu_finishes.get(index as usize).copied().flatten()),
            _ => None,
        };
        let held_cause = self.held_position().map(|(_, cause)| cause);
        let stopped_by_loop = TurnClose::Stopped {
            reason: weaver_trace::StopReason::Loop,
            cause: None,
        };
        let (close, aborted, delivered) = match (pass.halt, &end) {
            (Some(Halt::Directive), _) => (
                TurnClose::Stopped {
                    reason: weaver_trace::StopReason::Directive,
                    cause: pass.stop.as_ref().map(|(_, cause)| trace_cause(*cause)),
                },
                true,
                Delivered::Nothing,
            ),
            (Some(Halt::Unload), _) => (
                TurnClose::Stopped {
                    reason: weaver_trace::StopReason::Unload,
                    cause: held_cause.or(self.wind_down_cause).map(trace_cause),
                },
                false,
                Delivered::Unloaded,
            ),
            (_, PassEnd::Decode(reply)) if named.is_some() => (
                TurnClose::Clean {
                    reply: Some(weaver_trace::Reply::Decode(*reply)),
                    reply_text: None,
                },
                false,
                Delivered::Answer,
            ),
            (_, PassEnd::Text(text)) => (
                TurnClose::Clean {
                    reply: Some(weaver_trace::Reply::TextSha256(text_sha256(text))),
                    reply_text: recorded_reply_text(text),
                },
                false,
                Delivered::LoopText,
            ),
            (_, PassEnd::Ended) => (
                TurnClose::Clean {
                    reply: None,
                    reply_text: None,
                },
                false,
                Delivered::Nothing,
            ),
            (_, PassEnd::Capped(cap)) => (
                TurnClose::Stopped {
                    reason: weaver_trace::StopReason::Capped,
                    cause: None,
                },
                false,
                Delivered::Capped(*cap),
            ),
            (_, PassEnd::Refused) => (stopped_by_loop, false, Delivered::LoopRefused),
            // A reply naming no completed decode, and a break.
            _ => (stopped_by_loop, false, Delivered::Nothing),
        };
        let unnamed = matches!(end, PassEnd::Decode(_)) && named.is_none() && pass.halt.is_none();
        let clean = matches!(close, TurnClose::Clean { .. });
        self.author
            .author(
                self.recorder,
                Kind::TurnClosed,
                Subsystem::Coordinator,
                Some(&turn),
                Some(Payload::TurnClosed(weaver_trace::TurnClosed {
                    close,
                    exchange: self.came_by,
                })),
            )
            .map_err(|_| TurnError::ChannelLost)?;
        // The close landed, so no turn stands.
        *self.turn_in_flight = None;
        self.announce_stop(&turn, aborted, &mut pass.stop);
        if unnamed {
            return Err(TurnError::ChannelLost);
        }
        let (emission, finish, cut_at_capacity) = match (&end, delivered) {
            (PassEnd::Text(text), Delivered::LoopText) => (text.clone(), None, false),
            (_, Delivered::Answer) => {
                let generation = named.expect("an answer names its decode");
                (
                    generation.emission.clone(),
                    Some(generation.finish),
                    Self::cut_at_capacity_of(clean, aborted, named_finish, &generation),
                )
            }
            _ => (String::new(), None, false),
        };
        Ok(TurnOutcome {
            delivered,
            turn,
            emission,
            stopped: matches!(finish, Some(weaver_types::Finish::Stopped)),
            aborted,
            truncated: matches!(finish, Some(weaver_types::Finish::Length)),
            cut_at_capacity,
            unrecovered: std::mem::take(&mut pass.unrecovered),
        })
    }

    /// **Announce after record**: the stop's answer follows the close it
    /// reports, carrying the turn's fate, aborted or completed-at-rest, both
    /// truthful at the moment of answering. **Not over a record missing an
    /// event** (#116): the latch is read first, and a latched record leaves
    /// the stop unanswered, the frame path ending service on the same read.
    fn announce_stop(&mut self, turn: &TurnKey, aborted: bool, stop: &mut StopSlot) {
        if !self.recorder.failed()
            && let Some((Some(exchange), _)) = stop.take()
            && let Some(slot) = self.pending.as_deref_mut()
            && let Some(connection) = slot.as_ref()
        {
            let answer = if aborted {
                weaver_types::LifecycleAnswer::TurnAborted { turn: turn.clone() }
            } else {
                weaver_types::LifecycleAnswer::AtRest
            };
            let _ = connection.send(&weaver_types::OrganEnvelope {
                exchange,
                position: weaver_types::Position::Close,
                payload: weaver_types::Payload::Answer(answer),
            });
        }
    }

    /// One decode's body, run inside the pass [`Self::open_pass`] opened. It
    /// authors the delta, drives the exchange and its tool rounds, and
    /// authors the answer, and every error it returns is the pass's halt,
    /// closed by [`Self::close_pass`]. Answers what [`Ran`] holds.
    fn run_decode(
        &mut self,
        turn: &TurnKey,
        delta: Vec<Message>,
        stop: &mut StopSlot,
        author_delta: bool,
        sampling: Option<StepSampling>,
    ) -> Result<Ran, TurnError> {
        self.decode_interrupted = false;
        // **A tool-result message in loop 1's delta refuses before anything
        // is authored**, per `weaver-coordinator-Spec` section 6: the role's one
        // door is the grant's, inside this turn's own execution loop, so a
        // supplied result is a fabrication whatever it carries.
        if delta
            .iter()
            .any(|message| matches!(message.role, Role::ToolResult))
        {
            return Err(TurnError::Unlicensed { turn: turn.clone() });
        }

        // The delta is authored as the turn's user messages, before the
        // exchange so the record reads the ask before the answer.
        if author_delta {
            for message in &delta {
                self.author
                    .author_message(self.recorder, message, turn)
                    .map_err(|_| TurnError::Unlicensed { turn: turn.clone() })?
                    .map_err(|_| TurnError::ChannelLost)?;
            }
        }

        // **The execution loop**, per the tool workflow's opening act: each
        // round appends a delta and generates, and a generation whose parse
        // recovered calls executes them through the gate, the granted
        // results becoming the next round's delta. The bound refuses further
        // rounds and never the turn: the final emission stands whatever the
        // model still wanted.
        let mut delta = delta;
        // **The bound is the turn's, over all its decodes.**
        let mut rounds = self.pass.as_ref().map_or(0, |pass| pass.rounds);
        let mut unrecovered = Vec::new();
        // Calls the unload left unsent when the round loop ended on it.
        let mut unload_unsent;
        // Calls the stop directive left unsent where the round would have
        // run them: a gate standing to carry them and the bound not reached.
        let mut stop_unsent;
        // The SPU's own finish for the generation the decode answers, before
        // a cut tool round marks it stopped: the capacity marker reads this.
        let mut spu_finish;
        let generation = 'rounds: loop {
            let mut generation = self.generate_once(turn, delta, stop, sampling)?;
            spu_finish = generation.finish;
            unrecovered.extend(generation.unrecovered.iter().cloned());
            let calls: Vec<weaver_traits::ToolCall> = generation
                .content
                .iter()
                .filter_map(|block| match block {
                    ContentBlock::ToolCall(call) => Some(call.clone()),
                    _ => None,
                })
                .collect();
            unload_unsent = !calls.is_empty() && self.unload_ends_turn();
            stop_unsent = !calls.is_empty()
                && stop.is_some()
                && (self.gate.is_some() || self.winding_down)
                && rounds < crate::tools::MAX_TOOL_ROUNDS;
            if calls.is_empty()
                || stop.is_some()
                || self.unload_ends_turn()
                || (self.gate.is_none() && !self.winding_down)
                || rounds >= crate::tools::MAX_TOOL_ROUNDS
            {
                break generation;
            }
            rounds += 1;
            if let Some(pass) = self.pass.as_mut() {
                pass.rounds = rounds;
            }
            let mut next_delta = Vec::with_capacity(calls.len());
            for call in calls {
                let grant = self.execute_call(turn, &call, stop)?;
                // A call the unload ended closes the turn there without it
                // (3.0, S4 x tool return), as a stop does.
                if stop.is_some() || self.unload_ends_turn() {
                    generation.finish = weaver_types::Finish::Stopped;
                    break 'rounds generation;
                }
                // The record and the seam read one construction: the grant
                // authors the tool-result event at its one door, and the
                // same content crosses to the SPU as the next delta.
                let message = Message {
                    role: Role::ToolResult,
                    content: vec![ContentBlock::ToolResult(grant.block())],
                };
                self.author
                    .author_tool_result(self.recorder, &grant, turn)
                    .map_err(|_| TurnError::ChannelLost)?;
                if let Some(pass) = self.pass.as_mut() {
                    pass.tool_results.push(grant.block().content);
                }
                next_delta.push(message);
            }
            delta = next_delta;
        };

        Ok(Ran {
            generation,
            unrecovered,
            round_cut: unload_unsent || self.decode_interrupted,
            left_unsent: unload_unsent || stop_unsent,
            spu_finish,
        })
    }

    /// **The parse's report, authored at the answer**, per
    /// `weaver-coordinator-Spec` section 6.1 on the operator's ruling of
    /// 2026-10-13 (#31): one `model.unrecovered_call` per entry, in its order,
    /// after `model.measurement` and before the turn's `message.assistant`,
    /// whose `UnrecoveredCall` blocks hold the same fragments. The one helper
    /// both the generation's and the re-feed's authoring call, through the
    /// one road a failed render latches on.
    fn author_unrecovered(
        &mut self,
        turn: &TurnKey,
        generation: &weaver_types::Generation,
    ) -> Result<(), TurnError> {
        for report in &generation.unrecovered {
            self.author
                .author_unrecovered_call(self.recorder, turn, report)
                .map_err(|_| TurnError::ChannelLost)?;
        }
        Ok(())
    }

    /// **One execution through the gate**, per `weaver-coordinator-gate-contract`
    /// section 2: the exchange opens with the call as the parse recovered it,
    /// and completes with one of the four contents, the grant constructed
    /// from the completion whichever arrived. This function holds every site
    /// that constructs a grant: that completion, and the three this crate
    /// closes in its own word (a gate's death, the leave, and its refusal of
    /// an ungranted tool, of a call too large for one message or of one past
    /// the turn's tool time). The tool bracket's events ride the exchange: started as the harness's
    /// dispatch, completed as the gate's answer, the deferred payloads
    /// carrying the call and the outcome as this crate renders them.
    fn execute_call(
        &mut self,
        turn: &TurnKey,
        call: &weaver_traits::ToolCall,
        stop: &mut StopSlot,
    ) -> Result<crate::tools::ToolResult, TurnError> {
        // **A call naming a tool the enter did not grant opens no exchange,
        // and neither does one too large for one message, or one asked with
        // the turn's tool time used up** (#29, `weaver-coordinator-Spec` section
        // 6): this crate closes it `Refused` in its own word, naming the tool
        // as not elected beside what is, the message's bound or the turn's,
        // and the tool-result turn carries the refusal to the model. Nothing
        // crosses the gate, which refuses an unelected name too, the second
        // wall, and an oversize call is no channel fault. Judged before the
        // leave's branch wherever a gate stands, so a call that could never
        // have run reads `Refused` during a wind-down too, never killed by
        // the unload. The time is not judged with a leave held, since the
        // call could run in a later turn. A wind-down with no gate left keeps
        // the leave's word below.
        let spent = self.pass.as_ref().map(|pass| pass.tool_time);
        let spent = spent.filter(|_| !self.leave_held());
        let judged = self.gate.as_ref().map(|gate| gate.judge(call, spent));
        // **The start line follows the judgement** (`weaver-coordinator-Spec`
        // section 6): it carries the exchange of a call that goes out, and
        // none of a call that does not, and nothing refuses between the line
        // and the send.
        let crossed = match &judged {
            Some(Ok(judged)) if !self.leave_held() => {
                crate::authorship::crossing(&judged.opening.exchange)
            }
            _ => None,
        };
        let started = serde_json::json!({
            "name": call.name,
            "arguments": call.arguments,
        });
        let started =
            crate::authorship::crossed_payload(&started, crossed).ok_or(TurnError::ChannelLost)?;
        self.author
            .author(
                self.recorder,
                Kind::ToolCallStarted,
                Subsystem::Coordinator,
                Some(turn),
                Some(started),
            )
            .map_err(|_| TurnError::ChannelLost)?;
        let judged = match judged {
            Some(Err(reason)) => {
                let outcome = weaver_types::ToolOutcome::Refused { reason };
                let completed = crate::authorship::crossed_payload(&outcome, None)
                    .ok_or(TurnError::ChannelLost)?;
                self.author
                    .author(
                        self.recorder,
                        Kind::ToolCallCompleted,
                        Subsystem::Coordinator,
                        Some(turn),
                        Some(completed),
                    )
                    .map_err(|_| TurnError::ChannelLost)?;
                return Ok(crate::tools::ToolResult::granted(
                    &outcome,
                    crate::tools::ClockOf::Call,
                ));
            }
            Some(Ok(judged)) => Some(judged),
            None => None,
        };

        // **A call asked after the leave was heard is never sent** (3.0, S4 x
        // tool return): it completes killed by the unload in this crate's own
        // word, never finished and re-runnable at the reload.
        if self.leave_held() {
            let outcome = weaver_types::ToolOutcome::Killed {
                partial: None,
                by: weaver_types::KillCause::Unload,
            };
            let completed =
                crate::authorship::crossed_payload(&outcome, None).ok_or(TurnError::ChannelLost)?;
            self.author
                .author(
                    self.recorder,
                    Kind::ToolCallCompleted,
                    Subsystem::Coordinator,
                    Some(turn),
                    Some(completed),
                )
                .map_err(|_| TurnError::ChannelLost)?;
            self.unload_interrupted = true;
            self.decode_interrupted = true;
            return Ok(crate::tools::ToolResult::granted(
                &outcome,
                crate::tools::ClockOf::Call,
            ));
        }
        self.interrupted_at.set(None);
        let gate = self
            .gate
            .as_mut()
            .expect("execute_call runs only with a gate");
        // The envelope judged above is the one sent, at the ordinal it was
        // judged with.
        let Judged { opening, clock } = judged.expect("a gate that stands judged the call");
        *gate.ordinal = opening.exchange.ordinal;
        let exchange = opening.exchange.clone();
        let sent = (gate.now)();
        if gate.channel.send(&opening).is_err() {
            // **A call that has a start line has an end**: the send failed, so
            // nothing ran, and the turn ends on the loss as it did.
            let outcome = weaver_types::ToolOutcome::Errored {
                detail: "the call could not be sent to the gate - nothing ran".into(),
            };
            if let Some(completed) = crate::authorship::crossed_payload(&outcome, crossed) {
                // Best-effort: the turn ends on the loss returned below.
                let _ = self.author.author(
                    self.recorder,
                    Kind::ToolCallCompleted,
                    Subsystem::Coordinator,
                    Some(turn),
                    Some(completed),
                );
            }
            return Err(TurnError::ChannelLost);
        }
        // A sent call counts whatever it answers.
        if weaver_types::SHELL_CON_TOOLS.contains(&call.name.as_str())
            && let Some(called) = gate.called.as_mut()
        {
            **called = true;
        }

        // Whether this call has recorded a line dropped past the shelf's bound.
        let mut dropped = false;
        // Whether its list of changed files is written: a call has one.
        let mut listed = false;
        // Await the completion. A turn frame arriving mid-execution is a
        // client speaking while the turn runs, held for the serve loop per
        // the one-turn discipline; a fault report is held the same way. The
        // exchange identity is the correlation, per the contract: nothing
        // else closes this ordinal.
        let outcome = loop {
            use std::os::fd::AsFd;
            let wake =
                self.exchange_wake(self.gate.as_ref().expect("invocation gate").channel.as_fd())?;
            // **Past the lower's bound from the interrupt the call is closed
            // without the gate** (`weaver-admin-Spec` 6.1, a forced leave's
            // reap past the lower's bound): `Killed { by: fault }`, its
            // outcome indeterminate and never re-run, `tools/` killed once
            // and not waited on, the leave going on. The gate's late answer,
            // if any, is read past at a plain leave's drain and at the lower.
            if matches!(wake, ExchangeWake::InterruptBound) {
                let gate = self.gate.as_mut().expect("invocation gate");
                // No death is read here, so `shell-con/` is not reached: the
                // lower reaps the gate, and a gate found dead there is.
                if let Some(tools) = gate.tools {
                    let context = crate::tools_cgroup::Context::Leave;
                    let contained = crate::tools_cgroup::Contained {
                        context,
                        tools: crate::tools_cgroup::contain(
                            tools,
                            context,
                            crate::tools_cgroup::CONTAINMENT_BOUND,
                        ),
                        shell_con: None,
                    };
                    if let Some(slot) = gate.contained.as_mut() {
                        **slot = Some(contained);
                    }
                }
                // A force's interrupt stays for the leave's lower, whose window
                // runs from it: a gate past that is reaped there at once. A
                // plain leave's drain waits for the gate, and its lower has its
                // whole window.
                self.unload_interrupted = true;
                self.decode_interrupted = true;
                let outcome = weaver_types::ToolOutcome::Killed {
                    partial: None,
                    by: weaver_types::KillCause::Fault,
                };
                let completed = crate::authorship::crossed_payload(&outcome, crossed)
                    .ok_or(TurnError::ChannelLost)?;
                // The harness's own word: the gate never answered.
                self.author
                    .author(
                        self.recorder,
                        Kind::ToolCallCompleted,
                        Subsystem::Coordinator,
                        Some(turn),
                        Some(completed),
                    )
                    .map_err(|_| TurnError::ChannelLost)?;
                return Ok(crate::tools::ToolResult::granted(
                    &outcome,
                    crate::tools::ClockOf::Call,
                ));
            }
            if !matches!(wake, ExchangeWake::Work) {
                self.handle_turn_control(wake, turn, stop, Some(&exchange), self.decode)?;
                continue;
            }
            let gate = self.gate.as_mut().expect("invocation gate");
            let envelope = match gate.channel.recv() {
                Ok(envelope) => envelope,
                // **A call open at a gate that died is closed killed by the
                // fault** (`weaver-admin-Spec` 3.0, S3, S4, S5 and S10 x the
                // gate dies; `weaver-coordinator-gate-contract` section 5): its
                // outcome indeterminate and never re-run automatically.
                // **The worker kills `tools/` first** (6.1, the worker's
                // rows): serving, it waits a full bound from its own kill
                // before it closes the call; with a leave held, it kills and
                // does not wait. The outcome is left for the lifecycle.
                Err(_) => {
                    let context = if self.leave.as_ref().is_some_and(|slot| slot.is_some()) {
                        crate::tools_cgroup::Context::Leave
                    } else {
                        crate::tools_cgroup::Context::Serving
                    };
                    // Only a gate that hung up is dead: a live gate's
                    // unreadable frame ends service without a kill, the
                    // unwind's lower sweeping what remains.
                    let dead = {
                        use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
                        use std::os::fd::AsFd;
                        let mut fds = [PollFd::new(gate.channel.as_fd(), PollFlags::POLLIN)];
                        matches!(poll(&mut fds, PollTimeout::ZERO), Ok(n) if n > 0)
                            && fds[0].revents().is_some_and(|revents| {
                                revents.intersects(PollFlags::POLLHUP | PollFlags::POLLERR)
                            })
                    };
                    // The death reaches `shell-con/` beside `tools/` where the
                    // shell-con is granted (`weaver-coordinator-Spec` section 2.2).
                    if let Some(tools) = gate.tools.filter(|_| dead) {
                        let contained = crate::tools_cgroup::contain_at_death(
                            tools,
                            gate.shell_con,
                            context,
                            crate::tools_cgroup::CONTAINMENT_BOUND,
                        );
                        if let Some(slot) = gate.contained.as_mut() {
                            **slot = Some(contained);
                        }
                    }
                    let outcome = weaver_types::ToolOutcome::Killed {
                        partial: None,
                        by: weaver_types::KillCause::Fault,
                    };
                    if let Some(completed) = crate::authorship::crossed_payload(&outcome, crossed) {
                        // Best-effort: the turn ends on the loss returned below.
                        let _ = self.author.author(
                            self.recorder,
                            Kind::ToolCallCompleted,
                            Subsystem::Coordinator,
                            Some(turn),
                            Some(completed),
                        );
                    }
                    return Err(TurnError::ChannelLost);
                }
            };
            if envelope.exchange == exchange && envelope.position == weaver_types::Position::Close {
                match envelope.payload {
                    weaver_types::Payload::ToolAnswer(outcome) => {
                        // Only a call the interrupt actually ended is the
                        // unload's; a result that crossed it stands.
                        if matches!(
                            outcome,
                            weaver_types::ToolOutcome::Killed {
                                by: weaver_types::KillCause::Unload,
                                ..
                            }
                        ) {
                            self.unload_interrupted = true;
                            self.decode_interrupted = true;
                        }
                        break outcome;
                    }
                    _ => return Err(TurnError::ChannelLost),
                }
            } else if envelope.exchange == exchange
                && envelope.position == weaver_types::Position::Continue
                && let weaver_types::Payload::ToolFiles(text) = &envelope.payload
            {
                // **The files the call changed, written as they arrive**, so
                // they stand before `tool.call.completed` however the call
                // ends, under its `exchange`. The model is given none of it. A
                // text that is no list is the gate's or shell-con's fault: it
                // is not written, and the worker's log says so.
                let id = format!("{:016x}", exchange.ordinal);
                let list = crate::files_list::read(text, &id).filter(|_| !listed);
                let Some(payload) =
                    list.and_then(|list| crate::authorship::crossed_payload(&list, crossed))
                else {
                    eprintln!("{}", serde_json::json!({"files_list": "refused", "id": id}));
                    continue;
                };
                listed = true;
                self.author
                    .author(
                        self.recorder,
                        Kind::ToolFiles,
                        Subsystem::Gate,
                        Some(turn),
                        Some(payload),
                    )
                    .map_err(|_| TurnError::ChannelLost)?;
            } else if gate.held.len() >= MAX_HELD_FRAMES {
                // **The shelf is bounded.** A client that keeps speaking
                // through a long execution would otherwise grow it - and the
                // drain's stack with it - without limit. The surplus envelope
                // is dropped and the drop is recorded: the connection that
                // spoke loses its exchange, which is the case the fault
                // names. **Once for each call**, so the record is bounded as
                // the shelf is: every further fault would say the same words.
                if std::mem::replace(&mut dropped, true) {
                    continue;
                }
                let account = format!(
                    "{{\"organ\":\"coordinator\",\"held-frames-bound\":{MAX_HELD_FRAMES}}}"
                );
                // Latched on a failure (#116), read before the dialer is answered.
                let _ = self.author.author_fault(
                    self.recorder,
                    Subsystem::Coordinator,
                    Some(turn),
                    &crate::authorship::harness_report(
                        weaver_types::FaultCase::ClientConnectionFailedMidTurn,
                        &account,
                    ),
                );
            } else {
                gate.held.push_back(envelope);
            }
        };
        // **The turn's tool time is spent at the answer**, the gate's own
        // waits and the containment past a kill included. The arms above that
        // close a call without the gate's answer spend nothing: no call of
        // the turn is sent after either.
        if let (Some(gate), Some(pass)) = (self.gate.as_ref(), self.pass.as_mut()) {
            let took = (gate.now)().saturating_duration_since(sent);
            pass.tool_time = pass.tool_time.saturating_add(took);
        }

        let completed =
            crate::authorship::crossed_payload(&outcome, crossed).ok_or(TurnError::ChannelLost)?;
        self.author
            .author(
                self.recorder,
                Kind::ToolCallCompleted,
                Subsystem::Gate,
                Some(turn),
                Some(completed),
            )
            .map_err(|_| TurnError::ChannelLost)?;

        // **A gate that lost shell-con ends with the call**, so the turn ends
        // here and not at the model's next step. The word alone does not say
        // it, shell-con's own answers crossing as sent: the gate's hang-up
        // does.
        if says_shell_con_lost(&outcome)
            && let Some(gate) = self.gate.as_ref()
        {
            use std::os::fd::AsFd;
            let by = std::time::Instant::now() + GATE_EXIT_WAIT;
            if crate::lifecycle::hangs_up_by(gate.channel.as_fd(), by) {
                return Err(TurnError::ChannelLost);
            }
        }

        Ok(crate::tools::ToolResult::granted(&outcome, clock))
    }

    /// Coordination during either kind of live exchange shares the same
    /// credential checks, observations, refusals, and stop acknowledgment.
    fn handle_turn_control(
        &mut self,
        wake: ExchangeWake,
        turn: &TurnKey,
        stop: &mut StopSlot,
        execution: Option<&weaver_types::ExchangeId>,
        serves: &DecodeChannel,
    ) -> Result<(), TurnError> {
        match wake {
            // **The leave's bound passed** (S4 and S5 x a bound passes):
            // the generation is cancelled as a stop's is, a call out
            // interrupted, and the leave turns forced from where it stands.
            // **The gate died while the turn waited on the SPU** (3.0, S3 to
            // S5 x the gate dies): with no leave held the turn goes on, its
            // answer lost and the death authored once it returns (S3); a
            // leave held still graceful turns forced at that moment (A),
            // the turn cancelled (S4, S5).
            ExchangeWake::GateLost => {
                self.gate_lost = true;
                let turned = match self.leave.as_deref_mut() {
                    Some(Some(held))
                        if held.progress.leave == crate::lifecycle_table::Leave::Graceful =>
                    {
                        held.progress.leave = crate::lifecycle_table::Leave::Forced;
                        true
                    }
                    _ => false,
                };
                if turned {
                    self.unload_interrupted = true;
                    self.decode_interrupted = true;
                    self.cut_by_leave = true;
                    self.interrupt_running(turn, execution, serves, true)?;
                }
            }
            ExchangeWake::Deadline => {
                self.deadline_passed = true;
                self.cut_by_leave = true;
                // A held leave turns forced from where it stands, the turn
                // ending by the unload (S4 x a bound passes).
                if let Some(Some(held)) = self.leave.as_deref_mut() {
                    held.progress.leave = crate::lifecycle_table::Leave::Forced;
                    self.unload_interrupted = true;
                    self.decode_interrupted = true;
                }
                self.interrupt_running(turn, execution, serves, true)?;
            }
            // Taken by `execute_call` before it reaches here.
            ExchangeWake::InterruptBound => {}
            ExchangeWake::Dial => {
                let Some(slot) = self.pending.as_deref_mut() else {
                    return Ok(());
                };
                match self.coordination.accept_root() {
                    Ok(connection) => *slot = connection,
                    // A refused peer never reaches an exchange, and the
                    // stream continues.
                    Err(crate::failure::ChannelFault::WrongPeer { .. }) => {}
                    Err(_) => return Err(TurnError::ChannelLost),
                }
            }
            ExchangeWake::Directive => {
                // **No answer to admin mid-turn over a latched record**
                // (#116): the turn ends on the loss, its one close authored
                // by the bracket, and the frame path ends service.
                if self.recorder.failed() {
                    return Err(TurnError::ChannelLost);
                }
                // Read before the slot is borrowed: whether a leave is
                // pending, and whether one is held here to join.
                let in_transition = self.leave_held();
                let joinable = self.leave.as_ref().is_some_and(|held| held.is_some());
                let Some(slot) = self.pending.as_deref_mut() else {
                    return Ok(());
                };
                let Some(connection) = slot.as_ref() else {
                    return Ok(());
                };
                match crate::lifecycle::receive_entered(connection, self.recorder.failed()) {
                    Ok(envelope) => {
                        let exchange = envelope.exchange.clone();
                        match envelope.payload {
                            weaver_types::Payload::Directive(
                                weaver_types::LifecycleDirective::Stop { cause },
                            ) if stop.is_none() && !in_transition => {
                                // The cancel crosses at once, and the
                                // stream is consumed to the close it
                                // will produce, the answer owed after
                                // the record, not here.
                                if self.loop_waiting {
                                    // Nothing runs to cancel: the pass halts.
                                } else if let Some(execution) = execution {
                                    self.gate
                                        .as_ref()
                                        .expect("invocation gate")
                                        .channel
                                        .send(&weaver_types::OrganEnvelope {
                                            exchange: execution.clone(),
                                            position: weaver_types::Position::Continue,
                                            payload: weaver_types::Payload::ToolCancel,
                                        })
                                        .map_err(|_| TurnError::ChannelLost)?;
                                } else {
                                    self.cancel_on(serves, turn)?;
                                }
                                *stop = Some((Some(exchange), cause));
                            }
                            // **An observation is answered from inside
                            // the turn**, per `weaver-admin-coordinator-contract`
                            // section 3: the state is `Active` for exactly
                            // the turn's extent and the facts are the run's,
                            // lent to this seat, so the seam reaches what
                            // the watch reaches. It touches no bracket.
                            // **A leave pending answers `InTransition`**
                            // (`weaver-types-Spec` section 3.1): the run is
                            // between states, and no state is claimed.
                            weaver_types::Payload::Directive(
                                weaver_types::LifecycleDirective::Observe,
                            ) if in_transition => {
                                let _ = connection.send(&weaver_types::OrganEnvelope {
                                    exchange,
                                    position: weaver_types::Position::Close,
                                    payload: weaver_types::Payload::Answer(
                                        weaver_types::LifecycleAnswer::InTransition {
                                            constituents: Vec::new(),
                                        },
                                    ),
                                });
                            }
                            weaver_types::Payload::Directive(
                                weaver_types::LifecycleDirective::JoinLeave { cause },
                            ) if joinable => {
                                let connection = slot.take().expect("the join arrived on it");
                                let held = self
                                    .leave
                                    .as_deref_mut()
                                    .and_then(Option::as_mut)
                                    .expect("a leave is held");
                                // **The join cancels what runs**, as a
                                // forced leave does (S4 and S5 x
                                // force-unload): a call out interrupted, the
                                // generation cancelled.
                                if held.join(connection, exchange, cause, false) {
                                    self.unload_interrupted = true;
                                    self.decode_interrupted = true;
                                    self.cut_by_leave = true;
                                    self.interrupt_running(turn, execution, serves, true)?;
                                }
                            }
                            weaver_types::Payload::Directive(
                                weaver_types::LifecycleDirective::Observe,
                            ) => {
                                let _ = connection.send(&weaver_types::OrganEnvelope {
                                    exchange,
                                    position: weaver_types::Position::Close,
                                    payload: weaver_types::Payload::Answer(
                                        weaver_types::LifecycleAnswer::State {
                                            state: weaver_types::AgentState::Active,
                                            load: Some(Box::new(self.load.clone())),
                                            constituents: Vec::new(),
                                            replay: None,
                                            changes: None,
                                        },
                                    ),
                                });
                            }
                            // **A leave heard mid-turn is held** (3.0, S3 x
                            // unload and x force-unload), where the serve
                            // loop lent its slot: admin's connection moves
                            // into the held leave, answered at `Left`. A
                            // forced leave cancels the turn as a stop does,
                            // a call out interrupted rather than cancelled
                            // (`ToolInterrupt`, answered `Killed { by:
                            // unload }`); a graceful one interrupts a call
                            // out and lets the turn go on. **A stop still
                            // pending refuses neither**: its caller is gone,
                            // or the invocation lock would have kept this
                            // leave away. So nobody waits for that
                            // stop's answer, and the next caller to dial
                            // must not be given it.
                            weaver_types::Payload::Directive(
                                weaver_types::LifecycleDirective::Leave {
                                    cause,
                                    forced,
                                    rollback,
                                },
                            ) if self.leave.as_ref().is_some_and(|held| held.is_none()) => {
                                use crate::lifecycle_table::{
                                    Leave, LeaveProgress, LeaveStep, leave_on_arrival,
                                };
                                let directed = if forced {
                                    Leave::Forced
                                } else {
                                    Leave::Graceful
                                };
                                let connection = slot.take().expect("the leave arrived on it");
                                if let Some((answered, _)) = stop {
                                    *answered = None;
                                }
                                // A call out is interrupted by any leave; a
                                // forced one with none out cancels the turn.
                                if execution.is_some() || forced {
                                    self.interrupt_running(turn, execution, serves, forced)?;
                                }
                                if let Some(held) = self.leave.as_deref_mut() {
                                    *held = Some(PendingLeave {
                                        connection,
                                        exchange,
                                        cause,
                                        rollback,
                                        forced_by: None,
                                        progress: LeaveProgress {
                                            directed,
                                            // The turn runs, so the gate and
                                            // the SPU stand: (A) is met at
                                            // rest, by the serve loop.
                                            leave: leave_on_arrival(directed, false),
                                            step: LeaveStep::Draining,
                                        },
                                        drain_deadline: crate::lifecycle::deadline_after(
                                            self.drain_bound,
                                        ),
                                        joins: Vec::new(),
                                    });
                                }
                            }
                            // A leave and a save point are refused as not
                            // at rest; a second stop and everything else
                            // are out of order for a turn in flight,
                            // refused and not queued.
                            // A save point is taken at rest, per the
                            // admin-harness contract section 3: mid-turn it
                            // is refused as not at rest, which tells the
                            // caller to retry, and never `OutOfOrder`, which
                            // reads as a run that takes none (#99 area 3, C2).
                            // **Meeting a pending leave they are `OutOfOrder`**
                            // (`weaver-coordinator-Spec` section 6), as the
                            // leave's sweeps answer them at rest; a stop
                            // meeting one falls to the arm below the same.
                            weaver_types::Payload::Directive(
                                weaver_types::LifecycleDirective::Leave { .. }
                                | weaver_types::LifecycleDirective::SavePoint { .. },
                            ) => {
                                let _ = connection.send(&weaver_types::OrganEnvelope {
                                    exchange,
                                    position: weaver_types::Position::Close,
                                    payload: weaver_types::Payload::Refusal(if in_transition {
                                        weaver_types::LifecycleRefusal::OutOfOrder
                                    } else {
                                        weaver_types::LifecycleRefusal::ActivityNotAtRest
                                    }),
                                });
                            }
                            weaver_types::Payload::Directive(_) => {
                                let _ = connection.send(&weaver_types::OrganEnvelope {
                                    exchange,
                                    position: weaver_types::Position::Close,
                                    payload: weaver_types::Payload::Refusal(
                                        weaver_types::LifecycleRefusal::OutOfOrder,
                                    ),
                                });
                            }
                            _ => return Err(TurnError::ChannelLost),
                        }
                    }
                    Err(crate::failure::ChannelFault::Closed) => {
                        // The dialer left, and the stream continues. A stop
                        // it sent holds, and is answered to nobody.
                        *slot = None;
                        if let Some((answered, _)) = stop {
                            *answered = None;
                        }
                    }
                    Err(_) => return Err(TurnError::ChannelLost),
                }
            }
            ExchangeWake::Work | ExchangeWake::Quiet => {
                unreachable!("work and quiet are consumed by the wait")
            }
        }
        Ok(())
    }

    /// One append-and-generate round: the delta crosses, the stream is
    /// consumed to the close, and the three model events author at engine
    /// grain.
    fn generate_once(
        &mut self,
        turn: &TurnKey,
        delta: Vec<Message>,
        stop: &mut StopSlot,
        step: Option<StepSampling>,
    ) -> Result<weaver_types::Generation, TurnError> {
        // **The run's carried set rides every generation**, per
        // `weaver-coordinator-Spec` section 6.1. A seat holds one wherever a
        // serving session opened, which is every seat that reaches here, so
        // its absence is the run's own state broken and ends service the way
        // an absent seam does.
        let carried = self.carried.ok_or(TurnError::ChannelLost)?;
        // **A step's sampling replaces the load's values it names** for this
        // generation, every round of the decode alike, and the rest of the
        // load's set stands (`weaver-coordinator-loop-contract` section 2.2).
        let sampling = step.map_or(carried.sampling, |step| step.over(carried.sampling));
        // Append and generate. The delta crosses, the SPU appends it at the
        // resident end, and the stream returns each token before the close.
        self.decode
            .send_directive(&TokenDirective::AppendAndGenerate {
                turn: turn.clone(),
                delta,
                // This engine sends canonical messages alone, and no tool
                // schemas beside them.
                tool_schemas: Vec::new(),
                sampling,
                max_tokens: carried.max_tokens,
                scale: self.decode_scale,
            })
            .map_err(|_| TurnError::ChannelLost)?;

        // Consume the stream to the close, hearing the stop while it runs,
        // per Spec 6.1: `poll` sleeps against the decode channel, the
        // coordination listener, and the verb connection if one stands, and
        // wakes on the first ready. A stop dialed mid-stream cancels the
        // turn at the seam, the outstanding generation answering with its
        // partial marked stopped and the tokens already streamed standing
        // in the close. A dialer that connects and then sends nothing holds
        // only its own connection, never the streaming turn.
        let generation = loop {
            match self.stream_wake()? {
                ExchangeWake::Work => match self
                    .decode
                    .recv_reply()
                    .map_err(|_| TurnError::ChannelLost)?
                {
                    crate::channel::DecodeReply::Answer(TokenAnswer::Token { .. }) => continue,
                    // **The field authors as it arrives**, per
                    // `weaver-coordinator-Spec` section 6: one `model.field`
                    // per intermediate, written at the moment it lands
                    // rather than accumulated, because a generation's worth
                    // would hold megabytes to write them at a close that
                    // has other work. It closes no exchange, so the loop
                    // goes on waiting for one that does.
                    crate::channel::DecodeReply::Answer(TokenAnswer::Field {
                        position,
                        ranked,
                        realized,
                    }) => {
                        self.author
                            .author(
                                self.recorder,
                                Kind::ModelField,
                                Subsystem::SpuDecoder,
                                Some(turn),
                                Some(Payload::ModelField(weaver_trace::ModelField {
                                    position,
                                    ranked: ranked
                                        .into_iter()
                                        .map(|candidate| weaver_trace::Candidate {
                                            token: candidate.token,
                                            probability: candidate.probability,
                                        })
                                        .collect(),
                                    realized,
                                })),
                            )
                            .map_err(|_| TurnError::ChannelLost)?;
                        continue;
                    }
                    crate::channel::DecodeReply::Answer(TokenAnswer::Generated(generation)) => {
                        break generation;
                    }
                    // **A context the generation made** is reported before
                    // its stream (SCL-3), and its `model.context` is written
                    // before the generation's events or its refusal's.
                    crate::channel::DecodeReply::Answer(TokenAnswer::Context(opened)) => {
                        self.author_context(Some(turn), &opened)?;
                        continue;
                    }
                    crate::channel::DecodeReply::Answer(TokenAnswer::AtRest) => continue,
                    // The emission, matched by name rather than left to a
                    // wildcard that would misfile it as channel loss and
                    // discard the report. It closes no exchange, so this
                    // turn ends without waiting on a frame the contract says
                    // will not come.
                    crate::channel::DecodeReply::Answer(TokenAnswer::Fault(report)) => {
                        return Err(TurnError::Faulted {
                            turn: turn.clone(),
                            report,
                        });
                    }
                    crate::channel::DecodeReply::Refusal(refusal) => {
                        // **The refusal is authored inside the turn's
                        // bracket and the close names it outside**, which is
                        // the division a fault already runs on here: the
                        // event says what was refused and the close says the
                        // bracket ended. The ask is the append, named
                        // without its delta, which the turn's message kinds
                        // carried into the record before this exchange.
                        self.author_refusal(
                            weaver_types::TokenAsk::AppendAndGenerate {
                                sampling,
                                max_tokens: carried.max_tokens,
                                scale: self.decode_scale,
                            },
                            refusal.clone(),
                            Some(turn),
                        );
                        return Err(TurnError::Refused {
                            turn: turn.clone(),
                            refusal,
                        });
                    }
                    // **The column rides this exchange too**, per the decode
                    // contract's third intermediate: the stream carries it
                    // wherever the open's ask stood, and a consumer that
                    // read it as channel loss would kill service on a frame
                    // the contract licenses. No harness flow produces it on
                    // a serving record today - a serving open writes no ask
                    // - but the seam's discipline is the contract's, not
                    // this crate's flows'.
                    crate::channel::DecodeReply::Answer(TokenAnswer::Column {
                        position,
                        layers,
                    }) => {
                        self.author_residual_column(turn, position, layers)?;
                        continue;
                    }
                    crate::channel::DecodeReply::Answer(_) => return Err(TurnError::ChannelLost),
                },
                wake => self.handle_turn_control(wake, turn, stop, None, self.decode)?,
            }
        };

        // **The pair follows every generation**, a tool round's included, and
        // before its events are authored, as a flush's does: a later round
        // refused or an event the record does not take leaves these tokens
        // resident all the same.
        self.contexts
            .generated(generation.scale, (generation.resident, generation.capacity));

        // The three model events author across the boundary at engine grain,
        // `SpuDecoder` rather than `Spu`, per issue #103's ruling: the organ
        // will hold more than a decoder and a reader of a model event wants
        // the engine first. Each is spliced or shaped by the custody model:
        // the request and the measurement carried opaque, the output shaped
        // from the emission and finish.
        self.author
            .author(
                self.recorder,
                Kind::ModelRequest,
                Subsystem::SpuDecoder,
                Some(turn),
                Some(Payload::ModelRequest(generation.request.clone())),
            )
            .map_err(|_| TurnError::ChannelLost)?;
        self.author
            .author(
                self.recorder,
                Kind::ModelOutput,
                Subsystem::SpuDecoder,
                Some(turn),
                Some(Payload::ModelOutput(ModelOutput {
                    emission: generation.emission.clone(),
                    finish: trace_finish(generation.finish),
                    // The same reading the fullness port answers from,
                    // written down: an analysis placing a turn in the
                    // context has no other source once the run is over.
                    resident: generation.resident,
                    capacity: generation.capacity,
                    invalid_utf8: crate::record::invalid_utf8(&generation.invalid_utf8),
                })),
            )
            .map_err(|_| TurnError::ChannelLost)?;
        self.author
            .author(
                self.recorder,
                Kind::ModelMeasurement,
                Subsystem::SpuDecoder,
                Some(turn),
                Some(Payload::ModelMeasurement(generation.measurement.clone())),
            )
            .map_err(|_| TurnError::ChannelLost)?;

        self.author_unrecovered(turn, &generation)?;

        // The assistant's turn enters the record as a message event, the
        // canonical parse beside the verbatim the output holds: the family
        // module's own bridge crossed the seam in the generation, text as
        // text, every recovered call as a `ToolCall` block, and every call
        // it could not recover as a marked `UnrecoveredCall` block, per the
        // tool workflow's opening act and #31.
        let assistant = Message {
            role: Role::Assistant,
            content: generation.content.clone(),
        };
        self.author
            .author_message(self.recorder, &assistant, turn)
            .map_err(|_| TurnError::Unlicensed { turn: turn.clone() })?
            .map_err(|_| TurnError::ChannelLost)?;

        Ok(generation)
    }

    /// The replay's turn bracket opens, per `diagnostic-replay-loop`
    /// section 2: the recorded turn's own key, carried rather than minted,
    /// because the derived seed of `weaver-spu-Spec` section 8.5 hashes the
    /// key and a re-fed generation under a fresh key would draw from a seed
    /// the source never used.
    #[cfg(test)]
    pub(crate) fn replay_turn_started(&mut self, turn: &TurnKey) -> Result<(), TurnError> {
        self.author
            .author(
                self.recorder,
                Kind::TurnStarted,
                Subsystem::Coordinator,
                Some(turn),
                None,
            )
            .map_err(|_| TurnError::ChannelLost)?;
        *self.turn_in_flight = Some(turn.clone());
        Ok(())
    }

    /// The replay's turn bracket closes clean: a re-fed turn has no stop to
    /// hear and no execution to await, and a seam refusal mid-turn closes
    /// through the refusal path instead.
    #[cfg(test)]
    pub(crate) fn replay_turn_closed(&mut self, turn: &TurnKey) -> Result<(), TurnError> {
        self.author
            .author(
                self.recorder,
                Kind::TurnClosed,
                Subsystem::Coordinator,
                Some(turn),
                // A re-fed turn has no dialer, so its clean close names no
                // reply.
                Some(Payload::TurnClosed(
                    TurnClose::Clean {
                        reply: None,
                        reply_text: None,
                    }
                    .into(),
                )),
            )
            .map_err(|_| TurnError::ChannelLost)?;
        *self.turn_in_flight = None;
        Ok(())
    }

    /// The replay's bracket closed stopped, the serving close's own rule -
    /// every exit past the open closes the bracket - applied to a re-fed
    /// turn a seam refusal or fault ended early.
    #[cfg(test)]
    pub(crate) fn replay_turn_stopped(
        &mut self,
        turn: &TurnKey,
        reason: weaver_trace::StopReason,
    ) -> Result<(), TurnError> {
        self.author
            .author(
                self.recorder,
                Kind::TurnClosed,
                Subsystem::Coordinator,
                Some(turn),
                Some(Payload::TurnClosed(
                    TurnClose::Stopped {
                        reason,
                        cause: None,
                    }
                    .into(),
                )),
            )
            .map_err(|_| TurnError::ChannelLost)?;
        *self.turn_in_flight = None;
        Ok(())
    }

    /// One re-feed exchange, the mirror of [`Self::generate_once`] against
    /// the decode contract's sixth exchange: the recorded rendered form and
    /// the recorded path cross, the SPU computes each draw as a generation
    /// would and appends the recorded token whatever the draw said, and the
    /// answer's own variant carries the generation shape with the recomputed
    /// draws in the measurement's output slots, per `weaver-spu-PRD` section
    /// 13.14. No token intermediate arrives, there being no drawn piece to
    /// stream, while the field's intermediates author as they arrive exactly
    /// as a generation's do.
    ///
    /// The four authorings mirror the serving ones event for event, which is
    /// what makes the diagnostic record readable by the serving record's
    /// instruments, per `weaver-diagnostic-Spec` section 4.
    #[cfg(test)]
    pub(crate) fn refeed(
        &mut self,
        turn: &TurnKey,
        rendered: String,
        input_tokens: Vec<u32>,
        path: Vec<u32>,
        sampling: weaver_types::Sampling,
    ) -> Result<weaver_types::Generation, TurnError> {
        self.decode
            .send_directive(&TokenDirective::ReFeed {
                turn: turn.clone(),
                rendered,
                input_tokens,
                path,
                sampling,
                scale: None,
            })
            .map_err(|_| TurnError::ChannelLost)?;

        let generation = loop {
            match self.stream_wake()? {
                ExchangeWake::Work => match self
                    .decode
                    .recv_reply()
                    .map_err(|_| TurnError::ChannelLost)?
                {
                    crate::channel::DecodeReply::Answer(TokenAnswer::Field {
                        position,
                        ranked,
                        realized,
                    }) => {
                        self.author
                            .author(
                                self.recorder,
                                Kind::ModelField,
                                Subsystem::SpuDecoder,
                                Some(turn),
                                Some(Payload::ModelField(weaver_trace::ModelField {
                                    position,
                                    ranked: ranked
                                        .into_iter()
                                        .map(|candidate| weaver_trace::Candidate {
                                            token: candidate.token,
                                            probability: candidate.probability,
                                        })
                                        .collect(),
                                    realized,
                                })),
                            )
                            .map_err(|_| TurnError::ChannelLost)?;
                        continue;
                    }
                    // **The column intermediate authors as it arrives**,
                    // per `weaver-diagnostic-Spec` section 3.2 and the
                    // decode contract's third intermediate: the replay
                    // drives the pass and the columns ride it where the ask
                    // stood, one `residual.column` event per sampled
                    // position, the seventeenth kind and the harness's own
                    // authoring. It closes no exchange.
                    crate::channel::DecodeReply::Answer(TokenAnswer::Column {
                        position,
                        layers,
                    }) => {
                        self.author_residual_column(turn, position, layers)?;
                        continue;
                    }
                    crate::channel::DecodeReply::Answer(TokenAnswer::ReFed(generation)) => {
                        break generation;
                    }
                    crate::channel::DecodeReply::Answer(TokenAnswer::AtRest) => continue,
                    crate::channel::DecodeReply::Answer(TokenAnswer::Fault(report)) => {
                        return Err(TurnError::Faulted {
                            turn: turn.clone(),
                            report,
                        });
                    }
                    crate::channel::DecodeReply::Refusal(refusal) => {
                        self.author_refusal(
                            weaver_types::TokenAsk::ReFeed { scale: None },
                            refusal.clone(),
                            Some(turn),
                        );
                        return Err(TurnError::Refused {
                            turn: turn.clone(),
                            refusal,
                        });
                    }
                    crate::channel::DecodeReply::Answer(_) => return Err(TurnError::ChannelLost),
                },
                // A re-feed keeps no leave deadline; one met is spent.
                ExchangeWake::Deadline => self.deadline_passed = true,
                // Only the loop relay's wait is bounded from outside.
                ExchangeWake::Quiet => {}
                // A diagnostic replay stands no gate; a hang-up is not
                // watched again.
                ExchangeWake::GateLost => self.gate_lost = true,
                // Only an execution waits on the interrupt's bound.
                ExchangeWake::InterruptBound => {}
                // The coordination channel is heard while the re-feed
                // streams, exactly as a generation hears it. Observe reads
                // the running replay's facts without changing its bracket.
                // Other directives retain the existing refusal: replay has no stop
                // semantics of its own in this act, the run being the work.
                ExchangeWake::Dial => {
                    let Some(slot) = self.pending.as_deref_mut() else {
                        continue;
                    };
                    match self.coordination.accept_root() {
                        Ok(connection) => *slot = connection,
                        Err(crate::failure::ChannelFault::WrongPeer { .. }) => {}
                        Err(_) => return Err(TurnError::ChannelLost),
                    }
                }
                ExchangeWake::Directive => {
                    // No answer to admin over a latched record (#116).
                    if self.recorder.failed() {
                        return Err(TurnError::ChannelLost);
                    }
                    let Some(slot) = self.pending.as_deref_mut() else {
                        continue;
                    };
                    let Some(connection) = slot.as_ref() else {
                        continue;
                    };
                    match crate::lifecycle::receive_entered(connection, self.recorder.failed()) {
                        Ok(envelope) => {
                            let exchange = envelope.exchange.clone();
                            match envelope.payload {
                                weaver_types::Payload::Directive(
                                    weaver_types::LifecycleDirective::Observe,
                                ) => {
                                    let _ = connection.send(&weaver_types::OrganEnvelope {
                                        exchange,
                                        position: weaver_types::Position::Close,
                                        payload: weaver_types::Payload::Answer(
                                            weaver_types::LifecycleAnswer::State {
                                                state: weaver_types::AgentState::Active,
                                                load: Some(Box::new(self.load.clone())),
                                                constituents: Vec::new(),
                                                replay: None,
                                                changes: None,
                                            },
                                        ),
                                    });
                                }
                                weaver_types::Payload::Directive(_) => {
                                    let _ = connection.send(&weaver_types::OrganEnvelope {
                                        exchange,
                                        position: weaver_types::Position::Close,
                                        payload: weaver_types::Payload::Refusal(
                                            weaver_types::LifecycleRefusal::ActivityNotAtRest,
                                        ),
                                    });
                                }
                                _ => return Err(TurnError::ChannelLost),
                            }
                        }
                        Err(crate::failure::ChannelFault::Closed) => {
                            *slot = None;
                        }
                        Err(_) => return Err(TurnError::ChannelLost),
                    }
                }
            }
        };

        self.author
            .author(
                self.recorder,
                Kind::ModelRequest,
                Subsystem::SpuDecoder,
                Some(turn),
                Some(Payload::ModelRequest(generation.request.clone())),
            )
            .map_err(|_| TurnError::ChannelLost)?;
        self.author
            .author(
                self.recorder,
                Kind::ModelOutput,
                Subsystem::SpuDecoder,
                Some(turn),
                Some(Payload::ModelOutput(ModelOutput {
                    emission: generation.emission.clone(),
                    finish: trace_finish(generation.finish),
                    resident: generation.resident,
                    capacity: generation.capacity,
                    invalid_utf8: crate::record::invalid_utf8(&generation.invalid_utf8),
                })),
            )
            .map_err(|_| TurnError::ChannelLost)?;
        self.author
            .author(
                self.recorder,
                Kind::ModelMeasurement,
                Subsystem::SpuDecoder,
                Some(turn),
                Some(Payload::ModelMeasurement(generation.measurement.clone())),
            )
            .map_err(|_| TurnError::ChannelLost)?;
        self.author_unrecovered(turn, &generation)?;
        let assistant = Message {
            role: Role::Assistant,
            content: generation.content.clone(),
        };
        self.author
            .author_message(self.recorder, &assistant, turn)
            .map_err(|_| TurnError::Unlicensed { turn: turn.clone() })?
            .map_err(|_| TurnError::ChannelLost)?;

        Ok(generation)
    }

    /// One `residual.column` event authored from the seam's column frame,
    /// per `weaver-diagnostic-Spec` section 3.2: the seventeenth kind, the
    /// harness's own authoring, shared by the generate and re-feed streams
    /// because the contract's third intermediate rides both exchanges.
    fn author_residual_column(
        &mut self,
        turn: &TurnKey,
        position: u64,
        layers: Vec<Vec<f32>>,
    ) -> Result<(), TurnError> {
        let column = weaver_diagnostic::ResidualColumn {
            position,
            layers: layers.len() as u32,
            width: layers.first().map(|l| l.len()).unwrap_or(0) as u32,
            values: layers,
        };
        self.author
            .author_diagnostic(
                self.recorder,
                weaver_diagnostic::Kind::ResidualColumn,
                Some(turn),
                Some(weaver_diagnostic::Payload::ResidualColumn(column)),
            )
            .map_err(|_| TurnError::ChannelLost)?;
        Ok(())
    }

    /// One replay-native event authored, the loop's own kinds, per
    /// `weaver-diagnostic-Spec` section 3: the bracket's open, the identity
    /// it established, and the close with its outcome.
    #[cfg(test)]
    pub(crate) fn author_replay(
        &mut self,
        kind: weaver_diagnostic::Kind,
        payload: weaver_diagnostic::Payload,
    ) -> Result<(), TurnError> {
        self.author
            .author_diagnostic(self.recorder, kind, None, Some(payload))
            .map_err(|_| TurnError::ChannelLost)?;
        Ok(())
    }

    /// Latches the record by a submission refused on its own, a foreign
    /// session's, as `a_directive_mid_turn_is_not_answered_over_a_latched_record`
    /// does, so a test can drive a port over a latched record.
    #[cfg(test)]
    pub(crate) fn latch_record(&mut self) {
        let foreign = Author::new(
            &weaver_types::SessionId("s-foreign".into()),
            &weaver_types::RunId("r-1".into()),
        );
        let _ = foreign.author_fault(
            self.recorder,
            Subsystem::Coordinator,
            None,
            &crate::authorship::harness_report(weaver_types::FaultCase::OrganDeathObserved, "{}"),
        );
        assert!(self.recorder.failed(), "the foreign submission latches");
    }

    /// The declared session's name, for the identity event that carries it.
    #[cfg(test)]
    pub(crate) fn session_name(&self) -> String {
        self.author.session().to_string()
    }

    /// The capacity marker's test, apart so each input is held by a test:
    /// a clean close the stop directive did not end, over the SPU's own
    /// `Stopped` finish at the load's capacity
    /// (`TurnOutcome::cut_at_capacity`). `spu_finish` is the SPU's, never a
    /// tool round's cut, which marks the generation stopped after the SPU
    /// completed it.
    fn cut_at_capacity_of(
        clean: bool,
        aborted: bool,
        spu_finish: Option<weaver_types::Finish>,
        generation: &weaver_types::Generation,
    ) -> bool {
        clean
            && !aborted
            && matches!(spu_finish, Some(weaver_types::Finish::Stopped))
            && generation.resident >= generation.capacity
    }

    /// **The close names what ended the turn**, and the announce follows the
    /// record. Split from the rounds so one bracket closes however many
    /// generations ran inside it: the turn is the conversation's unit and the
    /// executions are its interior. Returns whether the stop directive aborted
    /// the turn, and whether the close was clean.
    fn close_turn(
        &mut self,
        turn: &TurnKey,
        generation: &weaver_types::Generation,
        stop: &mut StopSlot,
    ) -> Result<(bool, bool), TurnError> {
        let stopped = matches!(generation.finish, weaver_types::Finish::Stopped);
        // **The close names what ended the turn.** A model-side stop, the
        // generation reaching capacity or its own stop token, is a completed
        // turn whose truncation is recorded in the output's finish and the
        // bracket closes clean. A turn the operator's stop cancelled closes
        // with the directive's reason, the partial standing. The cancel
        // losing the race to a natural completion is the first case: the
        // turn completed, and the stop is answered at rest. An invocation
        // stop sets the local finish to Stopped even when its answer is a
        // Result, because the turn stops before the next generation.
        let stop_cut = stop.is_some() && stopped;
        let by_directive = || TurnClose::Stopped {
            reason: weaver_trace::StopReason::Directive,
            cause: stop.as_ref().map(|(_, cause)| trace_cause(*cause)),
        };
        // **Under a held leave the close is the lifecycle table's** (3.0, S4
        // and S10 x turn closes): clean where the turn finished, stopped by
        // the unload with the leave's cause where the unload ended it.
        let held = if self.winding_down {
            None
        } else {
            self.held_position()
        };
        // **A clean close names its reply** (`weaver-trace-Spec` section 3):
        // a turn of version 1 is one decode, its tool rounds inside it, whose
        // text the dialer receives, so it names the first decode. The
        // wind-down's has no dialer and names none.
        let reply = if self.winding_down {
            None
        } else {
            Some(weaver_trace::Reply::Decode(1))
        };
        let close = match held {
            // **The wind-down closes to S6** (3.0, S5 x turn closes): its
            // calls never sent and recorded interrupted, the turn itself
            // finished, so the close is clean.
            None if self.winding_down => {
                use crate::lifecycle_table::{Event, Position, Response, respond};
                debug_assert_eq!(
                    respond(
                        Position::S5,
                        Event::TurnCloses {
                            unload_interrupted: self.unload_interrupted,
                        },
                    ),
                    Response::WindDownClosesToS6
                );
                // A wind-down its bound or a join cut short is a stop
                // naming the unload, with the leave's cause, the graceful
                // caller's.
                if self.cut_by_leave {
                    TurnClose::Stopped {
                        reason: weaver_trace::StopReason::Unload,
                        cause: self.wind_down_cause.map(trace_cause),
                    }
                } else {
                    TurnClose::Clean {
                        reply,
                        reply_text: None,
                    }
                }
            }
            Some((position, cause)) => {
                use crate::lifecycle_table::{Event, Response, respond};
                match respond(
                    position,
                    Event::TurnCloses {
                        unload_interrupted: self.unload_interrupted,
                    },
                ) {
                    Response::CloseStoppedUnloadToS5 | Response::CancelTurnNoWindDown => {
                        TurnClose::Stopped {
                            reason: weaver_trace::StopReason::Unload,
                            cause: Some(trace_cause(cause)),
                        }
                    }
                    // The unload did not end the turn, and the stop heard
                    // before the leave did.
                    _ if stop_cut => by_directive(),
                    // Clean where the turn finished; no other cell answers
                    // a turn's close in S4 or S10.
                    _ => TurnClose::Clean {
                        reply,
                        reply_text: None,
                    },
                }
            }
            None if stop_cut => by_directive(),
            None => TurnClose::Clean {
                reply,
                reply_text: None,
            },
        };
        let clean = matches!(close, TurnClose::Clean { .. });
        // A turn that the unload ended after the stop is the unload's.
        let aborted = matches!(
            close,
            TurnClose::Stopped {
                reason: weaver_trace::StopReason::Directive,
                ..
            }
        );
        self.author
            .author(
                self.recorder,
                Kind::TurnClosed,
                Subsystem::Coordinator,
                Some(turn),
                Some(Payload::TurnClosed(weaver_trace::TurnClosed {
                    close,
                    exchange: self.came_by,
                })),
            )
            .map_err(|_| TurnError::ChannelLost)?;
        // The close landed, so no turn stands.
        *self.turn_in_flight = None;
        self.announce_stop(turn, aborted, stop);
        Ok((aborted, clean))
    }

    /// One wake from the streaming wait, per Spec 6.1: the decode channel
    /// first, then the verb connection if one stands, then the listener
    /// while none does, the same serial discipline as the idle wait's.
    fn stream_wake(&self) -> Result<ExchangeWake, TurnError> {
        use std::os::fd::AsFd;
        self.exchange_wake(self.decode.as_fd())
    }

    fn exchange_wake(&self, work: std::os::fd::BorrowedFd<'_>) -> Result<ExchangeWake, TurnError> {
        self.exchange_wake_on(work, nix::poll::PollFlags::POLLIN, None)
    }

    /// The exchange wait over `work` for `events`, ending with
    /// [`ExchangeWake::Quiet`] at `until` where one is given: the loop relay's
    /// wait on the loop's end, under what is left of its pass's bound.
    fn exchange_wake_on(
        &self,
        work: std::os::fd::BorrowedFd<'_>,
        events: nix::poll::PollFlags,
        until: Option<std::time::Instant>,
    ) -> Result<ExchangeWake, TurnError> {
        use nix::poll::{PollFd, PollFlags, poll};
        use std::os::fd::AsFd;
        loop {
            if until.is_some_and(|until| std::time::Instant::now() >= until) {
                return Ok(ExchangeWake::Quiet);
            }
            let mut fds: Vec<PollFd<'_>> = Vec::with_capacity(3);
            let mut wakes: Vec<ExchangeWake> = Vec::with_capacity(3);
            fds.push(PollFd::new(work, events));
            wakes.push(ExchangeWake::Work);
            match self.pending.as_ref().map(|slot| slot.as_ref()) {
                Some(Some(connection)) => {
                    fds.push(PollFd::new(connection.as_fd(), PollFlags::POLLIN));
                    wakes.push(ExchangeWake::Directive);
                }
                Some(None) => {
                    fds.push(PollFd::new(self.coordination.as_fd(), PollFlags::POLLIN));
                    wakes.push(ExchangeWake::Dial);
                }
                // A seat granted outside the serve loop streams without the
                // ear, the slot being the loop's own.
                None => {}
            }
            // **The gate is watched for its death** while the turn waits on
            // the SPU (3.0, S3 to S5 x the gate dies): no events asked, so a
            // client's frame queued there wakes nothing and a hang-up does.
            // During an execution the gate is the work and is read already.
            if let Some(gate) = self.gate.as_ref()
                && !self.gate_lost
                && std::os::fd::AsRawFd::as_raw_fd(&gate.channel.as_fd())
                    != std::os::fd::AsRawFd::as_raw_fd(&work)
            {
                fds.push(PollFd::new(gate.channel.as_fd(), PollFlags::empty()));
                wakes.push(ExchangeWake::GateLost);
            }
            // **The leave's deadline bounds the wait** where one stands and
            // has not passed: the wind-down's, or a held leave's drain while
            // it stays graceful. Past it the wake is the deadline's.
            let deadline = self.leave_deadline.or_else(|| self.held_drain_deadline());
            let deadline = deadline.filter(|_| !self.deadline_passed);
            // **The interrupted call's bound**, while the gate is the work.
            let interrupt = self
                .interrupted_at
                .get()
                .filter(|_| {
                    self.gate.as_ref().is_some_and(|gate| {
                        std::os::fd::AsRawFd::as_raw_fd(&gate.channel.as_fd())
                            == std::os::fd::AsRawFd::as_raw_fd(&work)
                    })
                })
                .and_then(|at| {
                    at.checked_add(std::time::Duration::from_millis(
                        weaver_types::LOWER_BOUND_MS,
                    ))
                });
            if interrupt.is_some_and(|d| std::time::Instant::now() >= d) {
                return Ok(ExchangeWake::InterruptBound);
            }
            let deadline = match (deadline, interrupt) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let bounded = match (deadline, until) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            // **The clock is read before every wait** (Codex on #119, round
            // 1): a generation that keeps its channel readable never lets the
            // wait time out, and it is the one the bound exists to cut.
            if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
                return Ok(ExchangeWake::Deadline);
            }
            let wait = crate::lifecycle::poll_timeout_until(bounded);
            match poll(&mut fds, wait) {
                Ok(0) if interrupt.is_some_and(|d| std::time::Instant::now() >= d) => {
                    return Ok(ExchangeWake::InterruptBound);
                }
                Ok(0) if deadline.is_some_and(|d| std::time::Instant::now() >= d) => {
                    return Ok(ExchangeWake::Deadline);
                }
                Ok(_) => {}
                Err(nix::errno::Errno::EINTR) => continue,
                Err(_) => return Err(TurnError::ChannelLost),
            }
            let woken = PollFlags::POLLIN | PollFlags::POLLHUP | PollFlags::POLLERR | events;
            if fds.iter().any(|fd| {
                fd.revents()
                    .is_some_and(|revents| revents.contains(PollFlags::POLLNVAL))
            }) {
                return Err(TurnError::ChannelLost);
            }
            // **The lifecycle wakes are scanned before the work** (Codex on
            // #119, round 3; 3.0, S3 x force-unload): an SPU that keeps its
            // channel readable must not starve a directive, a dial or the
            // gate's death, the work being taken once none of them is ready.
            let ready = |wake: &ExchangeWake, fd: &PollFd<'_>| {
                fd.revents()
                    .is_some_and(|revents| revents.intersects(woken))
                    && !matches!(wake, ExchangeWake::Work)
            };
            if let Some((_, wake)) = fds.iter().zip(&wakes).find(|(fd, wake)| ready(wake, fd)) {
                return Ok(*wake);
            }
            for (fd, wake) in fds.iter().zip(&wakes) {
                if fd
                    .revents()
                    .is_some_and(|revents| revents.intersects(woken))
                {
                    return Ok(*wake);
                }
            }
        }
    }
}

/// What the current exchange wait woke on.
#[derive(Clone, Copy)]
enum ExchangeWake {
    Work,
    /// The loop relay's own bound came first.
    Quiet,
    Dial,
    Directive,
    /// The leave's deadline passed.
    Deadline,
    /// The gate's channel hung up.
    GateLost,
    /// The lower's bound passed from the interrupt of the call out, the
    /// gate not having answered it.
    InterruptBound,
}

/// The carried set a test lends the seat, where no enter read the defaults
/// and no Open stated the ceiling: the deploy scripts' constants and a bound
/// of 64.
// Test-only hook kept here (#118): the engine and replay suites reach it as `crate::engine`.
#[cfg(test)]
pub(crate) fn test_carried() -> Carried {
    Carried {
        sampling: weaver_types::Sampling {
            temperature: 0.7,
            top_k: 40,
            top_p: 0.95,
            repetition_penalty: 1.1,
            repetition_window: 64,
            seed: 11,
        },
        max_tokens: 64,
    }
}

/// The load facts a test lends the seat, where no enter built them.
// Test-only hook kept here (#118): the engine and replay suites reach it as `crate::engine`.
#[cfg(test)]
pub(crate) fn test_load_facts() -> weaver_types::LoadFacts {
    weaver_types::LoadFacts {
        session: weaver_types::SessionId("s".into()),
        run: weaver_types::RunId("r-1".into()),
        declaration: String::new(),
        artifact: weaver_types::ArtifactRef("a".into()),
        residual_readout: false,
        field: None,
        surprisal: false,
        state_election: Default::default(),
        state_store: Default::default(),
        state_member: false,
        composer: weaver_types::Composer {
            binary: "test".into(),
            file: None,
            sha256: None,
        },
        drain_bound: None,
        wind_down_bound: None,
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tool_time_tests;
