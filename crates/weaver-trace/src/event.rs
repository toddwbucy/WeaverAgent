//! conforms: trace-identity-newtypes-harness-converts
//! conforms: trace-load-carries-the-tee-election
//! conforms: trace-kind-explicit-renames
//! conforms: trace-subsystem-case-set
//! conforms: trace-kind-enum-exhaustive
//! conforms: trace-turn-optional-never-inferred
//! conforms: trace-message-payloads-splice
//! conforms: trace-envelope-flattens
//! conforms: trace-no-envelope-field-named-payload
//! conforms: trace-payload-untagged-kind-discriminant
//! conforms: trace-bracket-kind-omits-payload
//! conforms: trace-turn-close-internally-tagged
//! conforms: trace-kind-payload-mapping-total
//! conforms: trace-splice-or-shape
//! conforms: trace-payload-serialize-only
//!
//! The event: the envelope, the kind set, and the payload shapes, per
//! `weaver-trace-Spec` section 3. The envelope flattens into the event and the
//! payload does not, so a line renders flat with `kind` at the top level, which
//! is what every consumer keys on first.

use std::sync::Arc;

use serde::Serialize;
use serde_json::value::RawValue;

use crate::canonical::{MonotonicNs, Sequence};

/// One event: the envelope's members and at most one `payload` member.
///
/// A bracket kind carries no payload member at all rather than a null one,
/// which `skip_serializing_if` carries. No field added to [`Envelope`] may be
/// named `payload` - the flatten puts both layers' members in one object.
#[derive(Debug, Clone, Serialize)]
pub struct Event {
    #[serde(flatten)]
    pub envelope: Envelope,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<Payload>,
}

/// The identity and ordering fields every event carries.
///
/// `turn` is optional and `causal_parent` is optional, and nothing else is. A
/// run-level event belongs to no turn, and the recorder never infers one: a
/// turn the recorder supplied would be a key that never travelled with the
/// work. The absent options emit no member, on the same argument the payload's
/// absence carries.
#[derive(Debug, Clone, Serialize)]
pub struct Envelope {
    pub session: SessionRef,
    pub run: RunRef,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn: Option<TurnRef>,
    pub sequence: Sequence,
    pub kind: Kind,
    pub subsystem: Subsystem,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub causal_parent: Option<Sequence>,
    pub wall_ms: u64,
    pub monotonic_ns: MonotonicNs,
}

/// A session's identity as the harness converts it at the submit call, per
/// `weaver-trace-Spec` section 1: this crate links no internal crate, so the
/// floor's `SessionId` does not appear here and the harness converts at one
/// call site.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionRef(pub String);

/// The run's identity within its session, carried without interpretation.
///
/// **Not an ordinal.** It is minted by the party that performs the load and
/// is distinct within its session rather than positioned in a sequence, per
/// `weaver-admin-PRD` section 10. This crate neither mints it nor reads it,
/// which is why the change is a rename here and an election elsewhere. It
/// stops being `Copy` with the shape: a string is owned, and a run reference
/// crosses this crate once per submit rather than in a loop, so nothing here
/// wanted the copy.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunRef(pub String);

/// The turn's identity as the harness converts it, the join key carried and
/// never invented.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TurnRef(pub String);

/// The producing party, at the granularity a reader needs.
///
/// Four cases are the crates that can produce a report. `Tool` is a producing
/// party and not a crate, because a tool's result reaches the record through
/// the harness and a record attributing it to the harness would lose the one
/// fact an operator reading a tool result wants first. **`SpuDecoder` is that
/// argument one level down**, per `weaver-trace-Spec` section 3: the SPU's
/// domain is every semantic operation in the text modality, so an event
/// stamped `Spu` loses which engine produced it once more than one lives
/// behind the organ. The three model events carry it; residency, admit,
/// release, and fault attribution stay `Spu`, being the organ's rather than
/// any engine's.
///
/// **A case arrives per producing party at the granularity a reader needs,
/// with its first emitter, a floor edit in the same act.** The encoder's
/// case, `spu_encoder`, is deliberately absent until the act that builds an
/// encoder gives it an emitter: a case with no producer is a reserved slot in
/// enum form, per apex section 9.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Subsystem {
    Admin,
    Coordinator,
    Spu,
    SpuDecoder,
    Gate,
    Tool,
}

/// The forty-six event kinds, exhaustive, matching the charter's section 3.1
/// exactly. Every kind carries an explicit rename because no scheme produces
/// the charter's dotted names, and the enum is exhaustive because the set is
/// closed by ruling: an attribute that let a consumer absorb a further kind
/// into a wildcard would defeat the closure the corpus keys on. **The count
/// is pinned in `tests/kinds.rs`**, an array of forty-six checked against an
/// exhaustive match over this enum, so a kind added here and answered in the
/// crate's own matches stops at that file's match. An act that writes the new
/// arm there too and leaves the array alone still passes, which is issue
/// #633's to close.
///
/// It reads as well as it writes, so a name is judged against these spellings
/// and no second list ([`Kind::named`]); no event is read back by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
pub enum Kind {
    #[serde(rename = "load")]
    Load,
    #[serde(rename = "unload")]
    Unload,
    #[serde(rename = "session.closed")]
    SessionClosed,
    #[serde(rename = "turn.started")]
    TurnStarted,
    #[serde(rename = "turn.closed")]
    TurnClosed,
    #[serde(rename = "message.system")]
    MessageSystem,
    #[serde(rename = "message.user")]
    MessageUser,
    #[serde(rename = "message.assistant")]
    MessageAssistant,
    #[serde(rename = "message.tool_result")]
    MessageToolResult,
    #[serde(rename = "tool.call.started")]
    ToolCallStarted,
    #[serde(rename = "tool.call.completed")]
    ToolCallCompleted,
    #[serde(rename = "fault")]
    Fault,
    #[serde(rename = "elision")]
    Elision,
    /// A typed refusal on any seam, per charter section 3.1's twenty-first
    /// kind: which ask was refused, which seam answered, and that seam's own
    /// case with the values it carries.
    #[serde(rename = "refusal")]
    Refusal,
    #[serde(rename = "flush")]
    Flush,
    #[serde(rename = "model.request")]
    ModelRequest,
    #[serde(rename = "model.output")]
    ModelOutput,
    #[serde(rename = "model.measurement")]
    ModelMeasurement,
    /// The probability field at one decode position, per charter section
    /// 3.1's nineteenth kind. The first kind recorded per position rather
    /// than per turn, and the first recorded only while an election
    /// stands.
    #[serde(rename = "model.field")]
    ModelField,
    #[serde(rename = "classify.request")]
    ClassifyRequest,
    #[serde(rename = "classify.output")]
    ClassifyOutput,
    /// An answered ask on the state seam, per charter section 3.1's
    /// twenty-second kind: which ask the harness made and the identities of
    /// the events custody answered with, never their contents.
    #[serde(rename = "recall")]
    Recall,
    /// One message of a restored conversation, seated at a restoring load's
    /// open ahead of every turn, per charter section 3.1's twenty-third
    /// kind: the message whole, its role and its content, turnless as the
    /// identity is. A kind of its own so the four turned message kinds stay
    /// turn-required and a restored message never reads as the identity.
    #[serde(rename = "message.restored")]
    MessageRestored,
    /// A task's verdict on its run, per charter section 3.1's twenty-fourth
    /// kind (#523): the predicate the task answered, whether it held, and the
    /// ratio over the task's denominator where one exists. Authored at the
    /// run's close, between turns, so it belongs to none.
    #[serde(rename = "score")]
    Score,
    /// A save point taken, per charter section 3.1's twenty-fifth kind, on
    /// the operator's ruling of 2026-10-02 on #58's fourth question: which
    /// save point, by digest, and the trace position it covers. Authored
    /// after the holdings it names were taken, turnless, and outside every
    /// election, so the tee never sends it to state and no save point holds
    /// its own event.
    #[serde(rename = "save_point")]
    SavePoint,
    /// A call the emission attempted and the family parse could not
    /// recover, per charter section 3.1's twenty-sixth kind, on the
    /// operator's ruling of 2026-10-13 on #31: the fragment as written, the
    /// parse's reason, and the grammar that judged it, beside the verbatim
    /// `model.output` keeps. Turned, an emission belonging to the turn that
    /// drew it, and a fact rather than a fault.
    #[serde(rename = "model.unrecovered_call")]
    ModelUnrecoveredCall,
    /// One answered ask of a loop's pass, per charter section 3.1's
    /// twenty-seventh kind, on the operator's ruling of 2026-12-02 ("Each ask
    /// writes an event with its name and what it returned"): the ask, its
    /// tag, its arguments and the value returned, each argument and value in
    /// one of two forms, whole or by digest and length, under
    /// [`LOOP_ASK_LINE_BOUND`]. Turned, every ask of a pass falling inside
    /// its turn (`weaver-coordinator-loop-contract` section 2.2).
    #[serde(rename = "loop.ask")]
    LoopAsk,
    /// One value a loop wrote into state under a key, per charter section
    /// 3.1's twenty-eighth kind, on the planning seat's acceptance of
    /// 2026-12-03 of act 4's plan (`weaver-coordinator-loop-contract` version 3,
    /// section 2.2): the key and the value whole, the value bounded by
    /// [`STATE_WRITE_VALUE_BOUND`] so it is never digested, authored before
    /// the write's `loop.ask`. Turned, and carried whole by the tee under
    /// every election (`weaver-trace-Spec` section 11).
    #[serde(rename = "state.write")]
    StateWrite,
    /// One act admin ran on the agent, per charter section 3.1's twenty-ninth
    /// kind, on the operator's word of 2026-12-11 that every admin act on an
    /// agent writes a timed record to that agent's trace: admin composes the
    /// floor's `AdminActRecord`, the enter hands it, and the harness authors
    /// it directly after `load`, turnless, `subsystem` `admin`, its payload
    /// bounded by [`ADMIN_ACT_BOUND`]. It never crosses the tee
    /// (`weaver-trace-Spec` sections 3 and 11).
    #[serde(rename = "admin.act")]
    AdminAct,
    /// One context the session made, per `weaver-trace-Spec` section 3 on
    /// the operator's approval of 2026-12-15 (the adapter scale amendment,
    /// SCL-4): the scale it was attached at and the adapter's identity, and
    /// for a context other than the load's, the identity prefix it holds and
    /// the capture window's records of its making. Turn-optional: the load's
    /// is written right after `load`, and a context a generation makes falls
    /// inside that generation's turn.
    #[serde(rename = "model.context")]
    ModelContext,
    /// One state of a turn's path, per `weaver-trace-Spec` section 3's
    /// thirty-first kind (`state-management-spec-15` VB-LOOP): tagged by
    /// `state`, turned save its `answer_dropped`, which is turnless.
    #[serde(rename = "turn.path")]
    TurnPath,
    /// One match, recorded once at its end, per section 3's thirty-second kind
    /// (VB-MATCH). Turned.
    #[serde(rename = "match")]
    Match,
    /// The clearing of the nine tables before a tables-form install's rows
    /// land, per section 3's thirty-third kind. Turnless, once, in a
    /// tables-form `Seeding` run alone.
    #[serde(rename = "state.clear")]
    StateClear,
    /// One row an action appended through a named append, per section 3's
    /// thirty-fourth kind (VB-APPEND). Turned.
    #[serde(rename = "state.append")]
    StateAppend,
    /// A channel's current conversation as the operator set it through
    /// admin, per section 3's thirty-fifth kind. Turnless.
    #[serde(rename = "conversation.set")]
    ConversationSet,
    /// What the operator's rules landed in state and what they refused, per
    /// section 3's thirty-sixth kind, on the operator's approval of
    /// 2026-12-17 (`state-management-spec-16` TF-RECORD). Turnless: the
    /// harness authors it after a turn's close or in a leave, and each entry
    /// names its event by sequence.
    #[serde(rename = "state.filtered")]
    StateFiltered,
    /// One row a loop's prepared write changed, per section 3's
    /// thirty-seventh kind, on the operator's approval of 2026-12-28. Turned.
    #[serde(rename = "state.change")]
    StateChange,
    /// One row a loop's prepared write removed, per section 3's thirty-eighth
    /// kind, on the same approval. Turned.
    #[serde(rename = "state.remove")]
    StateRemove,
    /// What became of a reply that went to the gate, per section 3's
    /// thirty-ninth kind, on the operator's approval of 2026-12-29. Turnless:
    /// its turn is closed by then, and the payload names it.
    #[serde(rename = "reply.ended")]
    ReplyEnded,
    /// The turns of an earlier run that the model was fed again before a run
    /// that plays on takes its first message, per section 3's fortieth kind,
    /// on the operator's word of 2026-12-30. Turnless: they are no turns of
    /// this run.
    #[serde(rename = "replay.fed")]
    ReplayFed,
    /// What a run that plays on changed at its first turn, per section 3's
    /// forty-first kind, on the same word. Turned, directly after that turn's
    /// `turn.started`.
    #[serde(rename = "replay.changed")]
    ReplayChanged,
    /// The list of the files that a tool call changed, per section 3's
    /// forty-second kind (`weaver-gate-shell-con-contract` section 3). Turned: it
    /// stands before the call's `tool.call.completed` with the same
    /// `exchange` and opens no pair of its own. No model is given it.
    #[serde(rename = "tool.files")]
    ToolFiles,
    /// What a further model was asked, per section 3's forty-third kind. No
    /// message, so nothing of it reaches the context. Turned.
    #[serde(rename = "consult.request")]
    ConsultRequest,
    /// What a further model answered, per section 3's forty-fourth kind.
    /// Turned.
    #[serde(rename = "consult.output")]
    ConsultOutput,
    /// A fork began beside this run, per section 3's forty-fifth kind, on the
    /// operator's approval of 2026-12-31. Turnless: the run is set aside.
    #[serde(rename = "fork.opened")]
    ForkOpened,
    /// That fork ended and the run goes on, per section 3's forty-sixth kind,
    /// on the same approval. Turnless.
    #[serde(rename = "fork.closed")]
    ForkClosed,
}

impl Kind {
    /// **The kind the canonical form spells `name`**, or none where the
    /// vocabulary holds no such spelling: what the harness judges a trace
    /// filter rule's kind by at the enter (`weaver-coordinator-Spec` section 6.1).
    pub fn named(name: &str) -> Option<Kind> {
        use serde::Deserialize as _;
        use serde::de::IntoDeserializer as _;
        let name: serde::de::value::StrDeserializer<'_, serde::de::value::Error> =
            name.into_deserializer();
        Kind::deserialize(name).ok()
    }
}

/// **The bound on an `admin.act` payload**, 4096 bytes of its compact
/// spelling, per `weaver-trace-Spec` section 3: the floor's `ADMIN_ACT_BOUND`,
/// which the harness pins equal at compile time since this crate links no
/// floor crate. The recorder refuses a payload past it before the line takes
/// a sequence.
pub const ADMIN_ACT_BOUND: usize = 4096;

/// **The bound on a `loop.ask` line**, the whole rendered line with its
/// newline, per `weaver-trace-Spec` section 3's two forms: the author picks
/// the forms against it, the value giving way first, and the recorder
/// refuses a `loop.ask` line past it. It bounds this kind alone.
pub const LOOP_ASK_LINE_BOUND: usize = 1024 * 1024;

/// **The bound on a `state.write` value**, 61440 bytes of its spelling, per
/// `weaver-trace-Spec` section 3: set so the value crosses every line on its
/// path whole, the tee's nonblocking socket the tightest, its distillate kept
/// under a third of the socket's default send buffer
/// (`weaver-coordinator-loop-contract` section 2.2). The recorder refuses a value
/// past it before the line takes a sequence.
pub const STATE_WRITE_VALUE_BOUND: usize = 61440;

/// **The bound on a clean close's `reply_text`**, 61440 bytes of its JSON
/// spelling, per `weaver-trace-Spec` section 3: a written value's bound, for
/// the same reason, the close crossing the same lines.
pub const REPLY_TEXT_BOUND: usize = STATE_WRITE_VALUE_BOUND;

/// **The bound on a `state.write` key**, 255 bytes, per `weaver-trace-Spec`
/// section 3: a key is a string of 1 to 255 bytes, and the recorder refuses an
/// empty one or a longer one before the line takes a sequence. The crate's own,
/// since the Spec names the number and no constant.
pub(crate) const STATE_WRITE_KEY_BOUND: usize = 255;

/// What an event carries beside its envelope. Untagged: the envelope's `kind`
/// is the discriminant, because a tag would wrap the spliced message bytes in
/// an object of this crate's making, the double encoding the `RawValue`
/// election exists to avoid. Admission enforces the kind-to-payload pairing,
/// since serde no longer can.
///
/// Derives `Serialize` and not `Deserialize`: this crate never reads an event
/// back, the working structure holding rendered lines, and the asymmetry is a
/// compile property pinned at the crate root.
///
/// The kind-to-payload mapping is total, forty-six kinds and forty
/// dispositions, the payload-free case counting as one of them.
/// **`pairing_licensed` in `writer.rs` enforces the mapping and is the
/// authority on it**, this comment naming only which variant of this enum
/// each kind reaches. Variants throughout rather than the shapes they hold,
/// so a row reads against the licensing match with no translation step, and
/// because six variants hold `Box<RawValue>` and a shape cannot tell them
/// apart: `session.closed` carries nothing, `turn.started` carries
/// `TurnStarted`, `unload`
/// carries `Unload` where a member stood and nothing where none did, `load`
/// carries `Elections`, the five message kinds carry `Message`,
/// `turn.closed` carries `TurnClosed`, `fault` carries `Fault`, `flush`
/// carries `Flush`, `elision` carries `Elision`, `refusal` carries
/// `Refusal`, the four model kinds carry their four own variants, the
/// classify pair carries its two, `recall` carries `Recall`, `score` carries
/// `Score`, `save_point` carries `SavePoint`, `loop.ask` carries `LoopAsk`,
/// `state.write` carries `StateWrite`, `admin.act` carries `AdminAct`,
/// `model.context` carries `ModelContext`, the five kinds of
/// `state-management-spec-15` carry `TurnPath`, `Match`, `StateClear`,
/// `StateAppend` and `ConversationSet`, `state.filtered` carries
/// `StateFiltered`, `state.change` and `state.remove` carry `StateChange` and
/// `StateRemove`, `reply.ended` carries `ReplyEnded`, `fork.opened` and
/// `fork.closed` carry `ForkOpened` and `ForkClosed`, `model.unrecovered_call`
/// carries `UnrecoveredCall`, and the tool bracket's two and `tool.files`
/// carry `Deferred`.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Payload {
    /// A message payload the harness pre-rendered, spliced as the bytes stand.
    Message(Box<RawValue>),
    /// The turn's close, the one payload the merged corpus fixes today.
    TurnClosed(TurnClosed),
    /// The leave's reading of the store's boundary, per `weaver-trace-PRD`
    /// section 3.1 as of 2026-09-04, carried where a member stood and
    /// absent where none did.
    Unload(UnloadClose),
    /// The floor's fault-report shape: the reporting organ renders its
    /// account and names its case, the harness serializes the report whole
    /// and splices it, per apex section 5.2's custody rule. Formerly
    /// "rendered by the harness", which was true of the code until the act
    /// that shaped the report, and corrected in that act rather than ahead
    /// of it.
    Fault(Box<RawValue>),
    /// The request the model received, the SPU-rendered content the harness
    /// splices, per the custody act of 2026-08-11: the rendered prompt with
    /// its template and effective sampling, the organ's shape the record
    /// carries opaque.
    ModelRequest(Box<RawValue>),
    ModelOutput(ModelOutput),
    /// One decode position's ranked candidates, per charter section 3.1.
    /// Shaped rather than spliced on the same test the output meets: a
    /// decode position, a vector of pairs, and an index, all plain values
    /// the harness holds typed on their way through.
    ModelField(ModelField),
    /// The diagnostic elections the load declared, carried by its `load`
    /// event so a record declares the posture it was written in, per
    /// charter section 3.2. Boxed, as the lineage inside it is (#475): the
    /// boundary, the cause and the library path of 2026-10-03 took the case
    /// past the enum's size bound, and a box crosses as its contents do.
    Elections(Box<Elections>),
    /// The flush's account: the `keep` it was asked with and the resident
    /// token counts before and after, per charter section 3.1's sixteenth
    /// kind. Both counts from the SPU's confirmation, the one authority on
    /// either number.
    Flush(FlushCounts),
    /// The elision's span and the resident counts either side, per
    /// `weaver-trace-PRD` section 3.1's twentieth kind.
    Elision(ElisionSpan),
    /// The refusing party's own account, spliced.
    ///
    /// **Spliced rather than shaped**, on the custody rule that already
    /// governs `Fault`: a refusal is produced by the party that refused, and
    /// its shape is the floor's `refusal-record` rather than this crate's.
    /// A typed payload declared here would make this crate hold four seam
    /// vocabularies and version them as seams change, which its own
    /// no-dependency rule forbids.
    Refusal(Box<RawValue>),
    /// The instrument readings, the SPU-rendered measurement the harness
    /// splices, its unproduced members produced absent by the SPU rather than
    /// omitted by a serde election of this crate's.
    ModelMeasurement(Box<RawValue>),
    /// The label seam's request side, shaped on the flush's precedent:
    /// plain small data the harness authors from typed wire answers, per
    /// charter section 3.1's seventeenth kind.
    ClassifyRequest(ClassifyAsk),
    /// The label seam's response side: the scored labels alone, per charter
    /// section 3.1's eighteenth kind.
    ///
    /// **A refused classify authors no output at all** and reaches the
    /// record under `Refusal`, as of 2026-08-22. The guarantee this variant
    /// carried is unchanged and moved with it: a typed refusal the exchange
    /// met is the record's own fact and never a fabricated answer. What
    /// changed is that one kind stopped meaning two things.
    ClassifyOutput(ClassifyScored),
    /// A recall's account, shaped on the flush's precedent: plain small data
    /// the harness authors from the state seam's answer, per charter section
    /// 3.1's twenty-second kind.
    Recall(RecallAccount),
    /// A task's verdict, shaped on the flush's precedent: plain small data the
    /// task hands the harness at the run's close, per charter section 3.1's
    /// twenty-fourth kind.
    Score(TaskScore),
    /// A save point taken, shaped on the flush's precedent: plain small data
    /// the harness authors from the state seam's `snapshot` answer, per
    /// charter section 3.1's twenty-fifth kind.
    SavePoint(SavePointTaken),
    /// An unrecovered call's report, spliced on the `refusal` precedent: the
    /// floor's shape the harness renders from the decode answer, per charter
    /// section 3.1's twenty-sixth kind.
    UnrecoveredCall(Box<serde_json::value::RawValue>),
    /// One context the session made (SCL-4), shaped on `model.field`'s
    /// ground with its placement spliced.
    ModelContext(ModelContext),
    /// The tool bracket's two payloads, spliced as raw bytes: the call at the
    /// start, and the floor's `ToolOutcome` at the end, per
    /// `weaver-trace-Spec` section 3. A typed variant would change no byte.
    Deferred(Box<RawValue>),
    /// What the turn was handed, on the operator's ruling of 2026-12-02: the
    /// pass's text, or loop 0's own turn's user text, so the record shows the
    /// request before any ask.
    TurnStarted(TurnStarted),
    /// One answered ask of a pass, per `weaver-trace-Spec` section 3.
    LoopAsk(LoopAsk),
    /// One value a loop wrote into state, per `weaver-trace-Spec` section 3.
    StateWrite(StateWrite),
    /// One admin act's record, spliced: the floor's `AdminActRecord` as the
    /// harness rendered it, per `weaver-trace-Spec` section 3.
    AdminAct(Box<RawValue>),
    /// One state of a turn's path, per `weaver-trace-Spec` section 3.
    TurnPath(TurnPath),
    /// One match at its end, per `weaver-trace-Spec` section 3.
    Match(Match),
    /// The tables a tables-form install cleared, per section 3.
    StateClear(StateClear),
    /// One row an action appended, per section 3.
    StateAppend(StateAppend),
    /// A channel's current conversation, per section 3.
    ConversationSet(ConversationSet),
    /// What the operator's rules landed and refused, per section 3.
    StateFiltered(StateFiltered),
    /// One row a prepared write changed, per section 3.
    StateChange(RowWrite),
    /// One row a prepared write removed, per section 3.
    StateRemove(RowWrite),
    /// What became of a reply, per section 3.
    ReplyEnded(ReplyEnded),
    /// The turns fed again before a run that plays on, per section 3.
    ReplayFed(ReplayFed),
    /// What a run that plays on changed, per section 3.
    ReplayChanged(ReplayChanged),
    /// A further model's request, per section 3.
    ConsultRequest(ConsultRequest),
    /// A further model's answer, per section 3.
    ConsultOutput(ConsultOutput),
    /// A fork that began beside this run, per section 3.
    ForkOpened(ForkOpened),
    /// That fork's end, per section 3.
    ForkClosed(ForkClosed),
}

/// **One crossing of the gate, by the exchange ID the channel gave it**
/// (`weaver-trace-Spec` section 3, `exchange`): who opened it, and its number
/// on that side. Unique within its run. This crate links no crate of the
/// program, so the shape stands here, spelled as the floor's exchange ID is,
/// and the coordinator loop's tests hold the two spellings together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Exchange {
    pub opener: Opener,
    pub ordinal: u64,
}

/// Who opened an exchange at the gate: the gate, for a line of the world's,
/// or the coordinator loop, for a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Opener {
    Gate,
    Coordinator,
}

/// `turn.closed`'s payload: how the turn closed, and the request whose turn
/// it was, absent on a turn that nobody asked for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TurnClosed {
    #[serde(flatten)]
    pub close: TurnClose,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exchange: Option<Exchange>,
}

impl From<TurnClose> for TurnClosed {
    /// A close that answers no line of the world's.
    fn from(close: TurnClose) -> Self {
        TurnClosed {
            close,
            exchange: None,
        }
    }
}

/// `replay.fed`'s payload, per `weaver-trace-Spec` section 3: the run whose
/// turns were fed and the last of them, how many `turns` and `tokens` went
/// through the model, the sha256 of the stream they came in, how the feeding
/// ended, spelled as the diagnostic record's `replay.closed` spells its
/// `outcome`, and whether the run that goes on has its `tools`.
#[derive(Debug, Clone, Serialize)]
pub struct ReplayFed {
    pub run: String,
    pub through: u64,
    pub turns: u64,
    pub tokens: u64,
    pub sha256: String,
    pub outcome: Box<RawValue>,
    pub tools: String,
}

/// `replay.changed`'s payload, per `weaver-trace-Spec` section 3: the turn
/// `at`, `what` differs there, and the sha256 of the source's line and of the
/// line that came, each as typed. The two are equal where nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReplayChanged {
    pub at: u64,
    pub what: String,
    pub from_sha256: String,
    pub to_sha256: String,
}

/// `consult.request`'s payload, per `weaver-trace-Spec` section 3: the further
/// model's name in the declaration, and its SPU's own request block spliced as
/// `model.request` splices the decoder's.
#[derive(Debug, Clone, Serialize)]
pub struct ConsultRequest {
    pub name: String,
    pub request: Box<RawValue>,
}

/// `consult.output`'s payload, per `weaver-trace-Spec` section 3: the members
/// of `model.output` under the model's name, and its SPU's measurement
/// spliced, since no `model.measurement` speaks of it.
#[derive(Debug, Clone, Serialize)]
pub struct ConsultOutput {
    pub name: String,
    pub emission: String,
    pub finish: Finish,
    pub resident: u64,
    pub capacity: u64,
    pub measurement: Box<RawValue>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub invalid_utf8: Vec<InvalidUtf8>,
}

/// `fork.opened`'s payload, per `weaver-trace-Spec` section 3: the side run's
/// name, and the turn of the source that it goes on after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ForkOpened {
    pub run: String,
    pub source: ForkSource,
}

/// Where a side run begins: a run of a session, through one of its turns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ForkSource {
    pub session: String,
    pub run: String,
    pub through: u64,
}

/// `fork.closed`'s payload, per `weaver-trace-Spec` section 3: the side run's
/// name, how its feeding ended, spelled as `replay.fed`'s `outcome` with
/// `stopped` and `context_kept` beside it, and how many of its lines were
/// `lost`.
#[derive(Debug, Clone, Serialize)]
pub struct ForkClosed {
    pub run: String,
    pub outcome: Box<RawValue>,
    pub lost: u64,
}

/// `reply.ended`'s payload, per `weaver-trace-Spec` section 3: the reply's
/// exchange and turn, what became of it, and the exchange of the line that
/// said so, which a failed send has none of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReplyEnded {
    pub exchange: Exchange,
    pub turn: TurnRef,
    pub end: ReplyEnd,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<Exchange>,
}

/// What became of a reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplyEnd {
    /// The world reported that it holds the reply.
    Delivered,
    /// The coordinator loop could not hand the reply to the gate.
    Failed,
}

/// `turn.started`'s payload, per `weaver-trace-Spec` section 3: the text the
/// turn was handed. A pass's is the text the harness received; loop 0's own
/// turns carry their own user text, the wind-down its request.
///
/// **From the loop contract's version 7** it carries `source`, the verified
/// dialer and the route that matched it, and `loop`, the laid loop the route
/// names, both absent on Loop 0's own turn; and `conversation`, the channel's
/// current conversation when the turn starts, `null` where none is set. Absent
/// and `null` are two values of `conversation`: `None` renders it absent, and
/// `Some(None)` renders `null`, and the floor reads it back the same way.
/// `person` is who sent the message, as the request's line names them, absent
/// where it names nobody and on Loop 0's own turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TurnStarted {
    pub request: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<TurnSource>,
    #[serde(rename = "loop", skip_serializing_if = "Option::is_none")]
    pub loop_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    /// The request that opened the turn, absent on Loop 0's own turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exchange: Option<Exchange>,
}

/// **The verified dialer a turn came from**, and the route that matched it
/// (`state-management-spec-15` VB-ROUTE): the dialer's uid, its groups as the
/// gate read them, and the matched route's `position`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TurnSource {
    pub dialer: u32,
    pub groups: Vec<u32>,
    pub route: u64,
}

/// **A channel's current conversation**, as the operator set it through admin
/// (`weaver-trace-Spec` section 3, `conversation.set`): the channel, the
/// `position` of the route it names, the name the operator gave or `null`
/// where it was cleared, and the uid admin's act ran for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConversationSet {
    pub channel: u64,
    pub conversation: Option<String>,
    pub uid: u32,
}

/// **The origin of what a state record holds**, in the envelope amendment's six
/// spellings, carried in the payload until the cutover (`weaver-trace-Spec`
/// section 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Operator,
    External,
    Model,
    Loop,
    Tool,
    Runtime,
}

/// **One source of a state record's content**: the record that carried it, by
/// its run and its sequence, so a source in an earlier run is named the same
/// way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceRef {
    pub run: String,
    pub sequence: Sequence,
}

/// **One state of a turn's path** (`state-management-spec-15` VB-LOOP,
/// `weaver-trace-Spec` section 3), tagged by `state`. Each is turned but
/// `answer_dropped`, which an unload writes when no turn stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum TurnPath {
    Held {
        by: HeldBy,
        risky: Vec<RiskyHit>,
        #[serde(skip_serializing_if = "Option::is_none")]
        english: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        ste: Option<String>,
        hold_ms: u64,
        deadline_ns: MonotonicNs,
        deadline_wall_ms: u64,
    },
    Released {
        line: String,
        uid: u32,
    },
    Refused {
        cause: RefusedCause,
        #[serde(skip_serializing_if = "Option::is_none")]
        line: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        uid: Option<u32>,
    },
    Untranslated {
        tag: u64,
    },
    Withheld {
        by: RowRef,
    },
    AnswerDropped {
        of_turn: TurnRef,
        of_sequence: Sequence,
    },
}

/// One `risky_words` row that fired, by its key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RiskyHit {
    pub word: String,
    pub risky_verb: String,
}

/// What held a turn: a loop's `tripwire` ask that fired, or its `hold` ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HeldBy {
    Tripwire,
    Hold,
}

/// Why a hold ended with no release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusedCause {
    Person,
    HoldMs,
    Unload,
    Stop,
    Fault,
}

/// **A behaviour row by its key, or a supervisory rule by its `id`.**
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum RowRef {
    Behaviour {
        side: BehaviourSide,
        verb: String,
        noun_kind: String,
    },
    Rule {
        id: String,
    },
}

/// A pass's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    GateInput,
    ModelOutput,
    StateOutput,
    Supervisory,
}

/// **A behaviour row's side**: never `supervisory`, whose rules are named by
/// `id`, so a [`RowRef`] cannot name a supervisory rule as a behaviour row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BehaviourSide {
    GateInput,
    ModelOutput,
    StateOutput,
}

/// **One match, recorded once, at its end** (`state-management-spec-15`
/// VB-MATCH, `weaver-trace-Spec` section 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Match {
    pub state: MatchEnd,
    pub side: Side,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer_of: Option<Sequence>,
    pub at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pair: Option<Pair>,
    pub hop: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<Sequence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<RowRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bound: Option<BoundHit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<FailedCause>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<Translation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translate_ns: Option<u64>,
    pub started_ns: MonotonicNs,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script_ns: Option<u64>,
}

/// How a match ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchEnd {
    NoMatch,
    Failed,
    Stopped,
    Acted,
}

/// **An answer put through the adapter**: its STE, or that the adapter could
/// not put it into STE.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Translation {
    Ste(String),
    Untranslated,
}

/// A matched pair: the verb, the noun as found, and its kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pair {
    pub verb: String,
    pub noun: String,
    pub noun_kind: String,
}

/// **A Stopped match's bound**: which, the value it would have passed, and for
/// `repeat` the match that already ran the action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BoundHit {
    pub name: String,
    pub value: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earlier: Option<Sequence>,
}

/// A Failed match's cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FailedCause {
    Timeout,
    Digest,
    StatementBound,
    SaveRefused,
    AppendRefused,
    AppendUnanswered,
    ValueBound,
    Unresolved,
}

/// **The nine tables cleared before a tables-form install's rows land**, in
/// their order, or `routes` alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StateClear {
    pub tables: Vec<String>,
}

/// **The nine, in their order**, the `tables` a `state.clear` names where the
/// laid schema declares them all; `routes` alone where it declares none of the
/// eight (`weaver-trace-Spec` sections 3 and 5). Either is followed by
/// [`CLEARED_QUERIES`] where the schema declares that table.
pub const CLEARED_TABLES: [&str; 9] = [
    "vocabulary",
    "gate_input",
    "state_output",
    "model_output",
    "supervisory",
    "risky_words",
    "tools",
    "settings",
    "routes",
];

/// **The table of queries**, named last by a `state.clear` where the laid
/// schema declares it (`state-management-spec-15` VB-QUERIES).
pub const CLEARED_QUERIES: &str = "queries";

/// **One row an action appended through a named append**: the declared
/// table, the append, the values it binds spliced as one object, the origin
/// the harness bound and the records of its sources.
#[derive(Debug, Clone, Serialize)]
pub struct StateAppend {
    pub table: String,
    pub append: String,
    pub values: Box<RawValue>,
    pub origin: Origin,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub derived_from: Vec<SourceRef>,
}

/// **One row a prepared write changed or removed** (`weaver-trace-Spec`
/// section 3, `state.change` and `state.remove`): the declared table, the
/// write, the values it binds as one object, `before`, the whole row as it
/// stood, the origin the harness computed and the records of its sources. The
/// state member runs the write only where the row is still `before`.
#[derive(Debug, Clone, Serialize)]
pub struct RowWrite {
    pub table: String,
    pub write: String,
    pub values: Box<RawValue>,
    pub before: Box<RawValue>,
    pub origin: Origin,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub derived_from: Vec<SourceRef>,
}

/// **What the operator's rules landed in state and what they refused**
/// (`weaver-trace-Spec` section 3, `state-management-spec-16` TF-RECORD), as
/// the state member answered the harness's `filtered` ask. Each member is
/// absent where it has nothing to say: `through`, the highest sequence the
/// member had landed when it answered; `outcomes`, each rule's outcome on one
/// event, only those not recorded before; `gap`, where the member could hold
/// no more outcomes between asks; `unanswered`, true where the member did not
/// answer inside two seconds or the seam was dead; and `tee_lost_at`, the
/// first sequence the tee did not carry, once the tee has detached.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct StateFiltered {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub through: Option<Sequence>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outcomes: Vec<RuleOutcome>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap: Option<RuleGap>,
    #[serde(skip_serializing_if = "is_false")]
    pub unanswered: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tee_lost_at: Option<Sequence>,
}

/// `unanswered` is written where it is true and absent otherwise.
fn is_false(flag: &bool) -> bool {
    !*flag
}

/// **One rule's outcome on one event**: its number `n` in the run, from 1 in
/// landing order, the event's `sequence`, the `rule`'s name, and beside them
/// either `row`, the key the store assigned, or `refused`, the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleOutcome {
    pub n: u64,
    pub sequence: Sequence,
    pub rule: String,
    #[serde(flatten)]
    pub result: RuleResult,
}

/// **What a matched rule did**: the row it landed, by its key, or why its row
/// was refused. It renders as the one member `row` or `refused`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleResult {
    Row(i64),
    Refused(RuleRefusal),
}

/// **Why a rule's row was refused** (`state-management-spec-16` TF-RUN and
/// TF-BOUND): a copied value its column does not take, a required column
/// whose member the event lacks, a row or a member past its bound, the rule
/// tables' bound together, or the table refusing the row for a constraint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuleRefusal {
    TypeMismatch,
    MissingMember,
    RowTooLarge,
    TablesFull,
    LandingRefused,
}

/// **The outcomes the member did not hold** between two asks, one contiguous
/// run of numbers: the numbers and the event sequences of the first and the
/// last, and how many of them landed and how many were refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RuleGap {
    pub from_n: u64,
    pub through_n: u64,
    pub from_sequence: Sequence,
    pub through_sequence: Sequence,
    pub landed: u64,
    pub refused: u64,
}

/// `loop.ask`'s payload, per `weaver-trace-Spec` section 3. **Exactly one
/// form of each stands**: `arguments` whole, or `arguments_sha256` with
/// `arguments_bytes`, and the same for the value, the recorder refusing any
/// other combination. The whole forms are canonical renderings spliced as
/// they stand; a digest is the lowercase hex sha256 of that rendering and
/// the byte count its length.
#[derive(Debug, Clone, Serialize)]
pub struct LoopAsk {
    pub ask: String,
    pub tag: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_bytes: Option<u64>,
    /// **The write a found `read` answered**, as the state member named it
    /// (`weaver-trace-Spec` section 3, on the operator's ruling of 2026-12-09
    /// that state records the order it admits writes in), or **the record a
    /// `change_state` made**: present on a found read's `loop.ask` and on a
    /// change's whose record stands, and whole in either form of the value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written: Option<Written>,
    /// **The adapter decode's time** where a `translate` ask ran one, and a
    /// script's own time where a tool ask ran one, in nanoseconds (the loop
    /// contract's version 7); a replay sets both values aside.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translate_ns: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script_ns: Option<u64>,
    /// The origin of the value the ask returned, where the ask names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
}

/// **The write a found `read` answered**, as the state member named it: its
/// `run` and `sequence`, which name its `state.write` on the record, and
/// `landed`, its place in the landing order of the holdings the member read
/// it from (`weaver-coordinator-state-contract` section 2). A `change_state` names
/// the record it made the same way and has no `landed`, since a table's row has
/// no such place; whether it landed is the ask's value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Written {
    pub run: String,
    pub sequence: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub landed: Option<u64>,
}

impl LoopAsk {
    /// Whether exactly one form of the arguments and exactly one of the value
    /// stand, the digest form whole (its sha256 and its length together).
    pub fn forms_hold(&self) -> bool {
        let one = |whole: bool, sha256: bool, bytes: bool| {
            (whole && !sha256 && !bytes) || (!whole && sha256 && bytes)
        };
        one(
            self.arguments.is_some(),
            self.arguments_sha256.is_some(),
            self.arguments_bytes.is_some(),
        ) && one(
            self.value.is_some(),
            self.value_sha256.is_some(),
            self.value_bytes.is_some(),
        )
    }
}

/// `state.write`'s payload, per `weaver-trace-Spec` section 3: the loop's key,
/// a string of 1 to 255 bytes, and the value written, **spliced as its
/// spelling** (the loop contract's compact form, an object's members in the
/// order the loop sent them) and never re-rendered, so the record holds the
/// bytes the loop wrote and the tee carries them on. It has no digest form:
/// the recorder refuses a value past [`STATE_WRITE_VALUE_BOUND`] instead.
///
/// **It carries `origin` and `derived_from`** before the cutover
/// (`weaver-trace-Spec` section 3): the origin the harness bound, and the
/// records whose content the value holds, each absent where none stands.
#[derive(Debug, Clone, Serialize)]
pub struct StateWrite {
    pub key: String,
    pub value: Box<RawValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub derived_from: Vec<SourceRef>,
}

/// How a turn closed. Internally tagged under the two floor Specs' shared
/// test, rendering `{"close":"clean","reply":...}` and
/// `{"close":"stopped","reason":...}`, one shape for both closes.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "close", rename_all = "snake_case")]
pub enum TurnClose {
    /// **A clean close names its reply**, on the operator's answer of
    /// 2026-12-02 to the survey's third choice: what the dialer received,
    /// `null` where it received none (the world's `ended` close), and never
    /// skipped, so a clean close always carries the member. `reply_text` is
    /// the loop's own text beside its digest, on the operator's ruling of
    /// 2026-12-28, absent for every other reply and for a text past
    /// [`REPLY_TEXT_BOUND`], whose digest alone stands.
    Clean {
        reply: Option<Reply>,
        #[serde(skip_serializing_if = "Option::is_none")]
        reply_text: Option<String>,
    },
    /// The cause is the stop directive's, and absent where a fault, which
    /// nobody asked for, stopped the turn.
    Stopped {
        reason: StopReason,
        #[serde(skip_serializing_if = "Option::is_none")]
        cause: Option<Cause>,
    },
}

/// Why a stopped turn stopped. A satellite election per `weaver-trace-Spec`
/// section 12: the stop directive is today's one clean interrupt and a fault
/// is the other way a turn ends early.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    Directive,
    Fault,
    /// The turn ended because a seam refused an ask it carried, per the
    /// charter's clause of 2026-08-22.
    ///
    /// **The close and the `refusal` event are two records of two facts.**
    /// This says the bracket ended and which kind of ending it was, the
    /// event says what was refused, and neither is recoverable from the
    /// other. It is the division `Fault` already runs on.
    Refused,
    /// The agent's unload ended the turn, the forced leave's cancel or a
    /// graceful leave's turn closed without a tool return the drain blocked,
    /// per `weaver-trace-Spec` section 3 (the lifecycle act, 2026-10-09).
    Unload,
    /// The loop refused its pass, or the pass broke, on the operator's
    /// answer of 2026-12-02 to the survey's first choice
    /// (`weaver-coordinator-loop-contract` section 4). A break's close follows a
    /// `fault` of the case `loop_broken`; a refusal's follows none, which is
    /// what tells the two apart.
    Loop,
    /// **A hold ended the pass without a release** (the loop contract's
    /// version 7, section 2.5): the `turn.path` `refused` before the close
    /// names its cause.
    Held,
    /// **The loop asked past its decode cap and gave the pass no reply** (`weaver-coordinator-loop-contract` section 2.2): the `loop.ask`
    /// whose value is `{"capped": n}`, before the close, names the cap.
    Capped,
}

/// What a clean close's dialer received, per `weaver-trace-Spec` section 3:
/// the pass's nth decode, whose text the record already holds as that
/// decode's `message.assistant`, or the loop's own text named by the sha256
/// of its UTF-8 bytes, the text itself beside it in the close's `reply_text`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Decode(u64),
    TextSha256(String),
}

/// The `keep` the flush was asked with, and the resident token counts either
/// side of it, both the SPU's own, as its confirmation carried them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FlushCounts {
    pub keep: u64,
    pub resident_before: u64,
    pub resident_after: u64,
    /// The scale of the context the flush cut, from the SPU's answer, `null`
    /// on a base-only load (the adapter scale amendment, SCL-4).
    pub scale: Option<f32>,
}

/// A task's verdict on its run: which predicate it answered and whether that
/// held, and where the task supplies a denominator, the ratio as its terms.
///
/// **The ratio is carried as its two terms and never as a quotient.** A float
/// would enter the record rounded, and two readers dividing one recorded pair
/// agree to the bit where two recorded quotients need not, so the record holds
/// what was counted and a reader computes the quotient.
///
/// **Absent is absent.** A task that supplies no denominator records no ratio,
/// never a zero or a one standing for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskScore {
    pub predicate: String,
    pub passed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ratio: Option<ScoreRatio>,
}

/// A save point taken, per `weaver-trace-Spec` section 3: the save point by
/// its digest, the trace position it covers, the run and sequence of the
/// last distillate it holds and the last turn that run holds in it, and the
/// name the member wrote it under in its own room, so the operator can find
/// the file the digest names. Never its path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavePointTaken {
    pub save_point: String,
    pub run: String,
    pub sequence: u64,
    pub turn: u64,
    pub name: String,
    /// Who asked, the uid admin's directive carried, as `unload` carries
    /// its cause (Codex on #94, round 7): a save point on demand is
    /// attributed to the account that asked for it, the leave's to the
    /// leave's cause.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<Cause>,
    /// The sha256 of the list of the agent's files that the save point
    /// names (`weaver-shell-con-Spec` section 11). Absent where it names
    /// none, never null.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files: Option<String>,
}

/// The ratio's two terms: what the run measured over what the task supplies,
/// the turns taken over the optimal count where the task is a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ScoreRatio {
    pub measured: u64,
    pub denominator: u64,
}

/// An answered ask on the state seam: what was asked, and which events
/// custody answered with.
///
/// **Identities and never contents.** The events a recall returns are
/// already in the record under their own identities, so the account names
/// them by run, turn, sequence and kind and carries none of their pairs: a
/// reader who wants a returned event's content reads it where it stands. What
/// the record lacked before this kind was the ask itself and which events
/// answered it, which is the input a loop then builds the next turn from.
///
/// **A partial answer lists every identity and a whole-session answer its
/// bounds.** A bounded recall is exactly the case where which events came
/// back is the fact, so each is named. The replay port's answer is the source
/// session from its first event to its last, so it is named by those two
/// and the count, and never by a list as long as the session.
///
/// **Only an answered ask is recorded here.** A seam that refused or died
/// answered nothing, and that fact is the refusal event's or the fault's, per
/// `weaver-trace-Spec` section 3's recall clause.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecallAccount {
    pub ask: RecallAsk,
    pub returned: Vec<RecalledIdentity>,
    /// How many events answered, carried where `returned` holds the
    /// answer's bounds rather than every identity: a whole-session replay
    /// answer is identified by its first and last events and this count.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<u64>,
    /// The digest of each message the open seated, in seating order: sha256
    /// hex over the UTF-8 bytes of the message's text blocks joined in order,
    /// so a prompt `seed` entered, one message of one text block, is
    /// named by the sha256 of its text. Carried on the identity ask's recall
    /// alone, the load's record of what it seated, per section 3's recall
    /// clause on the operator's ruling of 2026-11-18 (#617). Absent on the
    /// other verbs, whose answers feed a turn and never the open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seated: Option<Vec<String>>,
}

/// The ask as the harness sent it: which of the state seam's asks, and the
/// turn bound where the ask carried one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RecallAsk {
    pub verb: RecallVerb,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_turns: Option<u64>,
}

/// Which state-seam ask returned the events: the enter's identity ask, a
/// recall, the enter's under a restoring load and the seat's after a flush
/// alike, or the replay port's whole-session ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RecallVerb {
    Identity,
    Recall,
    Replay,
}

/// One returned event's identity as custody answered it. The turn is absent
/// where the event belongs to none, a seated prefix among them, and the
/// sequence is the decimal string the record spelled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecalledIdentity {
    pub run: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn: Option<String>,
    pub sequence: String,
    pub kind: String,
}

/// What an elision removed and what the session held either side.
///
/// **The span is on the event because the counts cannot stand in for it.**
/// A flush is fully described by what it leaves, its outcome being a
/// prefix. An elision removes an interior, so two elisions reporting
/// identical counts can have removed different positions and left
/// different sequences. An edit that does not say where it fell is not
/// replayable, and the replay is this crate's own promise.
///
/// **The span comes from the harness's ask and the counts from the SPU's
/// answer**, each party writing what it is the authority on, per the decode
/// contract.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ElisionSpan {
    pub from: u64,
    pub to: u64,
    pub resident_before: u64,
    pub resident_after: u64,
    /// The scale of the context the elision cut, from the SPU's answer,
    /// `null` on a base-only load (SCL-4).
    pub scale: Option<f32>,
}

/// **One context the session made**, per `weaver-trace-Spec` section 3 (the
/// adapter scale amendment, SCL-4). Shaped on `model.field`'s ground: the
/// scale, the identity and the identifiers are plain values the harness
/// holds typed. `placement` is the SPU's own account, spliced on
/// `refusal`'s ground. `prefix` and `placement` are absent on the load's
/// context.
#[derive(Debug, Clone, Serialize)]
pub struct ModelContext {
    /// The scale the context was attached at, the f32 itself, `0` for the
    /// base model, `null` for a base-only load.
    pub scale: Option<f32>,
    /// The adapter's identity, `null` for a base-only load.
    pub adapter: Option<ContextAdapter>,
    /// The identity prefix's token identifiers, a context other than the
    /// load's alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefix: Option<Vec<u32>>,
    /// The capture window's records of the context's making, recorded and
    /// never compared, a context other than the load's alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placement: Option<Box<RawValue>>,
}

/// The adapter a context attached, by its artifact and digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ContextAdapter {
    pub artifact: String,
    pub sha256: String,
}

/// The classify ask's account: the content the loop sent, per
/// `weaver-trace-Spec` section 3 as of the classifier act.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClassifyAsk {
    pub content: String,
}

/// The classify answer's account: every label of the artifact's head
/// scored.
///
/// **A struct rather than an enum, as of 2026-08-22.** It held two variants
/// and the second, a free-form `Refused { refusal: String }`, moved to the
/// `refusal` kind when the refusal class took every seam's typed refusal
/// into one. A single-variant enum kept against a second that may come is a
/// reserved slot for a reader that does not exist, so what is left takes a
/// struct and a later outcome brings its own shape in the act that adds it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClassifyScored {
    pub labels: Vec<(String, f64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelOutput {
    pub emission: String,
    pub finish: Finish,
    /// The session's token count as this generation closed and the ceiling
    /// the load resolved, per `weaver-trace-Spec` section 3: the pair the
    /// flush's counts and the overflow refusal carry, recorded here because
    /// a generation moves the resident context as a flush does. The harness
    /// reads them at this same close to answer the seat's fullness port, so
    /// the record and the loop take one reading rather than two.
    pub resident: u64,
    pub capacity: u64,
    /// Each sequence of the emission's bytes that was not UTF-8, as the SPU
    /// answered it, per `weaver-trace-Spec` section 3 and `weaver-spu-Spec`
    /// section 6 (#493): the emission is the replaced decode and this says
    /// where, so the record holds the model's bytes exactly. Absent where
    /// the emission was UTF-8.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub invalid_utf8: Vec<InvalidUtf8>,
}

/// One replaced sequence of an emission: the byte offset of its U+FFFD in
/// the emission text and the replaced bytes in lowercase hexadecimal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InvalidUtf8 {
    pub at: u64,
    pub bytes: String,
}

/// One decode position's probability field, per `weaver-trace-Spec`
/// section 3: the ranked candidates with their probabilities and the rank
/// the draw landed on.
///
/// **Recorded only while the field election of `weaver-spu-PRD` section
/// 13.11 stands**, which makes it the first kind of which that is true.
/// Whether the election stood is the `load` event's to say, per charter
/// section 3.2, so an absent field is distinguishable from an election
/// that stood and produced nothing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelField {
    pub position: u64,
    pub ranked: Vec<Candidate>,
    pub realized: u32,
}

/// One ranked candidate: the token and the probability the distribution
/// gave it at that position.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Candidate {
    pub token: u32,
    pub probability: f32,
}

/// The `unload` event's payload, per `weaver-trace-PRD` section 3.1 as of
/// 2026-09-04: the grant surface read back at the leave against the reading
/// taken at the enter.
///
/// The grant surface is absent where no member stood, and the cause rides
/// every unload a leave directive asked for, per `weaver-trace-Spec` section 3
/// as of 2026-10-03, absent where the worker unwound itself after a fault,
/// which nobody asked for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UnloadClose {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grant_surface: Option<GrantSurface>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<Cause>,
    /// **The leave's state at its end**, per `weaver-trace-Spec` section 3 and
    /// `weaver-admin-Spec` section 3's one definition: directed forced,
    /// joined, a declared bound passing, or a dead gate or SPU; a load's
    /// rollback writes it true as the named exemption from I2. It does not
    /// say the save point was lost: a forced leave takes one as any leave
    /// does, and whether it was taken is the `save_point` event before
    /// `unload`, or a refusal of the leave naming the leg.
    pub forced: bool,
    /// **The first force that turned a still-graceful leave forced**, per
    /// `weaver-trace-Spec` section 3 (the lifecycle act): absent where no
    /// force joined, never written null.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forced_by: Option<Cause>,
    /// **How the run's organs let go**, the release coming before `unload`
    /// (I9). Optional at the read: absent means the record predates the member
    /// and the release was not recorded, never that it was confirmed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release: Option<Release>,
}

/// The release outcome `unload` carries, per `weaver-trace-Spec` section 3.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Release {
    pub spu: ReleaseOutcome,
    /// Absent where the run stands no member.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub member: Option<MemberRelease>,
}

/// The SPU's release: its `Release` answered `Released`, or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseOutcome {
    Confirmed,
    Unconfirmed,
}

/// The member's release: it has no release exchange, so `Closed` says only that
/// the harness closed its ask end of the state seam, never that the member was
/// seen to exit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberRelease {
    Closed,
    Unconfirmed,
}

/// What the leave found, in the envelope the confirm drivers carry: the
/// surface read the same, read different, or not readable at the close, the
/// last said rather than reported unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GrantSurface {
    Unchanged,
    Varied,
    Unreadable,
}

/// The store the state member stands on, per `weaver-trace-PRD` section 3.1:
/// the engine by its name. Written whole on the load. This crate spells the
/// shape itself, as it does the loop's, because the floor's election type is
/// the declaration's and the record names what was resolved.
#[derive(Default, Debug, Clone, PartialEq, Serialize)]
pub struct StoreIdentity {
    pub engine: String,
}

/// The diagnostic elections a load declared, per charter section 3.2.
///
/// **Each is named individually and none is bundled under a profile
/// name.** A named set drifts as members join it, and every record already
/// carrying the name silently becomes a record of something else. Naming
/// each is what keeps a record's posture recoverable from the record:
/// without it, a record holding no field and a record whose election stood
/// and produced nothing are one absence on disk, a configuration and a
/// fault wearing one face.
/// The loop that composes a run's prompts, named on the `load` event per
/// `weaver-trace-Spec` section 3. `binary` is the worker's own name for
/// itself. Where the loop is a file the worker reads, `file` is the path it
/// resolved and `sha256` the digest of that file as read at the load, both
/// absent for a loop compiled into the binary. The digest is the file at
/// the load and not at each crossing, a bound the Spec states.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LoopIdentity {
    pub binary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

impl LoopIdentity {
    /// A loop compiled into the binary: no file, no digest.
    pub fn compiled(binary: &str) -> LoopIdentity {
        LoopIdentity {
            binary: binary.to_string(),
            file: None,
            sha256: None,
        }
    }

    /// A loop the binary read from a file, with the digest where the file
    /// could be read at the load.
    pub fn file(binary: &str, path: &std::path::Path, sha256: Option<String>) -> LoopIdentity {
        LoopIdentity {
            binary: binary.to_string(),
            file: Some(path.display().to_string()),
            sha256,
        }
    }
}

/// **One laid loop as the `load` event names it** (`weaver-trace-Spec`
/// section 3): its name, its wire file's path, the sha256 of the bytes admin
/// read and its decode cap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LaidLoopIdentity {
    pub name: String,
    pub file: String,
    pub sha256: String,
    pub max_decodes: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Elections {
    pub residual_readout: bool,
    /// The field's declared depth where its election stood, absent where
    /// it did not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<u32>,
    /// Whether the per-position surprisal was elected, per
    /// `weaver-spu-PRD` section 13.12.
    ///
    /// **Serialized even when false**, which is the opposite election from
    /// the field's option above. The field's absence is the whole of what
    /// an unelected field has to say. This one distinguishes a record
    /// whose operator declined the vector from a record written before the
    /// election existed, where the member is absent altogether: absent,
    /// false, and true are three states and the shape keeps them three.
    pub surprisal: bool,
    /// Whether the state member's end arrived on the enter, per
    /// `weaver-trace-Spec` section 3 as of 2026-09-03: the harness's own
    /// knowledge and never a read of the deployment. **Serialized even
    /// when false**, for the same three-state reason as the surprisal: a
    /// record written before the member existed is absent, not false.
    pub state_member: bool,
    /// The store the member stands on, per `weaver-trace-PRD` section 3.1
    /// as of 2026-09-04: the engine by its name, copied from the enter.
    /// Written beside `state_member` because the two answer different
    /// questions: the election is what the deployment asked for and the
    /// member is whether an end arrived.
    pub state_store: StoreIdentity,
    /// The declaration file's digest the load was built from, as admin read
    /// it at the inventory and the enter carried it, per `weaver-trace-PRD`
    /// section 3.1 as of 2026-09-04: a record names its own declaration
    /// rather than leaning on a deposit beside it.
    pub declaration: String,
    /// The loop that assembled this run's prompts, per `weaver-trace-Spec`
    /// section 3: the binary that ran it, and the file and its digest at
    /// the load where the loop is a file. Two loops assemble different
    /// prompts from one declaration, so a record that does not name its
    /// composer cannot be compared with one that does.
    pub composer: LoopIdentity,
    /// **Every loop laid at the load**, in name order, each by name with its
    /// wire file, digest and decode cap as admin carried them on the enter
    /// (`weaver-trace-Spec` section 3, several loops): `composer` names the
    /// one the run composes with. Absent where none is laid, which is every
    /// diagnostic run.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub loops: Vec<LaidLoopIdentity>,
    /// The tee's rule, this crate's own `Election`, written whole on every
    /// `load` the harness authors: every load has an election, a deployment
    /// that elects nothing running under the default, per
    /// `weaver-trace-Spec` section 3. The `Option` is the reader's, per the
    /// compatibility rule: absence means the record predates the member and
    /// the rule that built the state is unrecoverable, never that the
    /// election was the default, so such a record replays its token path
    /// and cannot be certified for state.
    pub tee: Option<crate::tee::Election>,
    /// Where the load restored a save point, per `weaver-trace-Spec`
    /// section 3 on the operator's rulings of 2026-10-02 on #58: the save
    /// point's digest, the position it covers, whether the operator
    /// supplied it and where the builder cut it from, copied from the enter.
    /// Absent otherwise, never null.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lineage: Option<Box<Lineage>>,
    /// **The list of the agent's files that the load lays**
    /// (`weaver-shell-con-Spec` section 12.2), as the member's `restored`
    /// answer named it: there only where the load restored a save point that
    /// names a list, and absent otherwise, never null.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files: Option<String>,
    /// **What the load landed that no save point held**, per
    /// `weaver-trace-Spec` section 3 on the operator's approval of
    /// 2026-12-29: over the save point `lineage` names, and over an empty
    /// store where none is named. Absent where nothing landed, never null.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changes: Option<LandedChanges>,
    /// **The run whose model a side run uses** (`weaver-trace-Spec` section 3),
    /// on a fork's `load` alone. Absent otherwise, never null.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beside: Option<String>,
    /// The reset the load records, beside the lineage and apart from it,
    /// per the same section: present only where the agent's last run did
    /// not end in a clean unload, whether or not a save point stands, the
    /// prior run and the reason as admin resolved them and the save point
    /// reset to being the lineage's. Absent otherwise, never null.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reset: Option<Reset>,
    /// The digests of the organ binaries admin started, keyed by name, per
    /// the same section, so a record is sufficient for its own conditions.
    pub stack: std::collections::BTreeMap<String, String>,
    /// **No longer written**, per `weaver-trace-Spec` section 3: the sha256
    /// hex of the agent's boundary file, `roles.toml`, which retired with the
    /// trace door on the operator's approval of 2026-12-17. The member stays,
    /// skipped where absent, since a member is never retired (section 3's
    /// growth by addition), so a record older than the approval still reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boundary: Option<String>,
    /// Who asked for this load.
    pub cause: Cause,
    /// The engine libraries' directory the run loaded, where the agent's
    /// root names one. Absent otherwise, never null.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub library_path: Option<String>,
    /// **The run's turn-context election**, per `weaver-trace-Spec` section 3
    /// (#423): whether every turn was answered from the identity prefix and
    /// its own request, `independent`, or from the session's accumulation,
    /// `continuous`, copied from the enter's resolved election. **Serialized
    /// even where it is the default**, for the surprisal's three-state reason:
    /// a record written before the election is absent, not `continuous`.
    pub turn_context: TurnContext,
    /// **The agent's schema**, per `weaver-trace-Spec` section 3 on the
    /// operator's rulings of 2026-12-11: the laid file's sha256, Weaver Web's
    /// `version` and the producer's `origin`, as the declaration names them
    /// and admin judged them, copied from the enter. Absent where the enter
    /// carried none, never null, which a reader takes as the schema being
    /// unrecoverable from the record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema: Option<SchemaIdentity>,
    /// **No longer written**, per `weaver-trace-Spec` section 3: shell-con's
    /// interpreter and tree under the name the program had before. The member
    /// stays, skipped where absent, since a member is never retired (section
    /// 3's growth by addition), so a record of that time still reads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runner: Option<ShellConIdentity>,
    /// **shell-con's interpreter and tree**, per `weaver-trace-Spec`
    /// section 3 on the operator's approval of 2026-12-21: present only
    /// where the enter carried shell-con's grant, copied from it, and
    /// absent otherwise, never null.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shell_con: Option<ShellConIdentity>,
}

/// **shell-con as the load event names it** (`weaver-trace-Spec` section
/// 3): the pinned interpreter's path and the sha256 hex of its tree's
/// manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShellConIdentity {
    pub interpreter: String,
    pub tree_sha256: String,
}

/// **The agent's schema as the load event names it** (`weaver-trace-Spec`
/// section 3): this crate's spelling, the floor's own being `weaver-types`'.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SchemaIdentity {
    pub sha256: String,
    pub version: u64,
    pub origin: String,
    /// **The queries held as rows, each named with its digest**, on the
    /// operator's approval of 2026-12-28 (`state-management-spec-15`
    /// VB-QUERIES): what the member proved from the state this load restored,
    /// in name order. Absent where the schema declares no `queries`, so such a
    /// load is spelled as it was, and in a `Seeding` run, which serves none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queries: Option<Vec<QueryIdentity>>,
}

/// **One query held as a row, as the load event names it**: its name, the
/// sha256 hex of its text's bytes, and that of its `frame`, the sentence that
/// hands its rows to the model, absent where the row holds none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QueryIdentity {
    pub name: String,
    pub sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame_sha256: Option<String>,
}

/// The turn-context election as the load event names it, per
/// `weaver-trace-Spec` section 3: this crate's spelling, the floor's own
/// being `weaver-types`'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TurnContext {
    Continuous,
    Independent,
}

/// Who asked for a change, per `weaver-trace-Spec` section 3: the uid sudo
/// reported to admin, or 0 at a root shell. This crate's spelling, the floor's
/// own being `weaver-types`'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Cause {
    pub uid: u32,
}

/// **The changes a load landed from the state member's changes file**, per
/// `weaver-trace-Spec` section 3: `run` and `sequence` are the last landed
/// change's, and `count` is of the whole file, which after two crashes in a
/// row holds the changes of two runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LandedChanges {
    pub run: String,
    pub count: u64,
    pub sequence: u64,
}

/// A save point's lineage as the load event names it, per `weaver-trace-Spec`
/// section 3: `save_point` is the digest, `run` and `sequence` the position
/// it covers, `turn` the last turn that run holds in it, `named_at_restore`
/// whether the operator named it through admin's `restore` verb rather than
/// the inventory selecting the latest published (as of A3.2, replacing
/// `operator_supplied` on the operator's ruling of 2026-10-06 on #1), and
/// `built_from`, present only where the load plays on from a replay, the
/// source's session and cut: a play-on and nothing else.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Lineage {
    pub save_point: String,
    pub run: String,
    pub sequence: u64,
    pub turn: u64,
    pub named_at_restore: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub built_from: Option<Branch>,
}

/// Where a play-on cut its source: the source's session as `parent`, the run
/// the cut falls in, and the last turn that was fed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Branch {
    pub parent: String,
    pub run: String,
    pub through: u64,
}

/// The reset a load records, per `weaver-trace-Spec` section 3: the run that
/// did not end in a clean unload and the reason as admin resolved it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reset {
    pub prior_run: String,
    pub reason: String,
}

#[cfg(test)]
mod lineage_tests;

/// How the generation ended, per the charter: completed or stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Finish {
    Completed,
    Stopped,
    /// The turn's token limit reached, and that limit alone: this crate's
    /// mirror of the floor's case, converted by the harness at the one
    /// site, per `weaver-trace-Spec` section 3.
    Length,
}

/// The measurement and the request retired their typed shapes with the custody
/// act of 2026-08-11: both are the SPU's rendering the record carries opaque,
/// so their satellites, the model and template identities, the weights hash,
/// the token identifier, the per-token bits, the prompt block, and the decode
/// timings, are the SPU's construction shape and no longer this crate's, per
/// `weaver-trace-Spec` section 3. `ModelOutput` alone stays shaped, its
/// emission a string the harness consumes and its finish the turn's close.
///
/// A pre-rendered payload arrives as validated octets: `RawValue` construction
/// validates JSON, and the separator check ahead of it closes the hole
/// validation leaves - JSON holds no raw newline inside a string, but holds
/// them freely between tokens, so pretty-printed octets are valid JSON that
/// would split the frame. A legitimately escaped newline inside a string is
/// the two octets `\` `n`, so scanning for the raw byte has zero false
/// positives on well-formed payloads. The render path holds the same check as
/// the backstop for a `RawValue` built any other way.
pub fn raw_payload(octets: &str) -> Option<Box<RawValue>> {
    if octets.contains('\n') || octets.contains('\r') {
        return None;
    }
    RawValue::from_string(octets.to_string()).ok()
}

/// The line type both sinks hold: one rendering, two holders.
pub type Line = Arc<str>;
