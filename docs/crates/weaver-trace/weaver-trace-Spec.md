# weaver-trace - Spec

**Status:** MERGED. Cut 2026-08-01, third of the Spec pass and the last of the floor's
build order. Code is written against it under the gates of Working Process section 6.

**Date filed:** 2026-08-01
**Document ID:** `weaver-trace-Spec`
**Parent:** `weaver-trace-PRD`
**Editorial:** Per the Working Rules.
**Landing PR:** #891

---

## 0. What this document is

Build instructions for `weaver-trace`: the module layout, the item signatures, the
canonical byte rule, the in-memory representation of the working structure, the
writer's shape, and the elections a builder would otherwise invent. It is derived
from `weaver-trace-PRD` and from `weaver-coordinator-trace-contract`, which is the one
contract this crate is party to.

Level discipline. The charter says what the crate needs and why. This document says
how it is represented, and per gate G2 as ruled on 2026-08-01 it elects against
grounds the charter states rather than developing grounds of its own. Where this
document and the charter disagree the charter yields nothing.

**This document declares its crate's assertion records, less two claims stated
elsewhere,** per Document Format sections 3 and 4 as of the notation of 2026-08-03,
which retired the no-records sentence this paragraph replaces. It sources no other
record. The charter stays the source of this crate's node, its parent edge, and its
six vocabulary definitions, and a Spec that restated them would give the mapper two
sources for one record, per Document Format section 1. `asserts` runs from the crate
rather than from this document, so the document still needs no node of its own.
**Two claims this Spec states are declared elsewhere and carry no record here.** The
close-on-exec test of section 10 is owed to `weaver-coordinator-Spec` and discharged at
that document's section 8, an assertion belonging where its test lives. The tagging
test section 3 applies to `TurnClose` is the one `weaver-types-Spec` section 4.3
declares, node and both edges, as the test the two floor Specs share so they cannot
drift, and this crate applying it is not a third party to it. Declaring either here
would be the duplicate the format forbids, and dropping either silently would leave
part of this crate's set with nothing recording where it went.

**It is written from the merged corpus alone.** The old tree carried four Specs for
this crate, including one for the durability primitive, and the ruling of
2026-08-01 keeps them out of the Spec pass. The charter's staged item asking how
much of that implementation's weight survives is therefore answered from this
crate's own obligations and from measurement, per section 12, rather than by
reading what a different program built against different obligations.

## 1. The crate

**Layout.** One module per obligation, re-exported at the root.

    src/lib.rs        re-exports, and nothing else
    src/event.rs      the envelope, the kind set, the payload shapes, section 3
    src/canonical.rs  the byte rule, section 2
    src/structure.rs  the working structure, section 4
    src/writer.rs     the stream writer and the commit boundary, section 6
    src/failure.rs    the failure vocabulary, section 9
    src/tee.rs        the distillation surface, section 11

**Edition and toolchain.** Edition 2024 on the pinned nightly, no nightly feature
used.

**The dependency set is two crates and no internal one.** `serde` with `derive`,
and `serde_json` with `derive`'s companion feature **`raw_value`**, which section 3
elects for splicing the coordinator loop's pre-rendered message payloads without
re-encoding them. The feature is named here rather than discovered at build time,
the same way the floor Specs name `derive`. **No `weaver-*` dependency at
all**, which is the charter's section 1 claim read as a manifest property: this
crate depends on nothing internal, and gate H2 reads that against a graph in which
it declares no `floor-link` and one `seam` tagged `link`.

```graph
node: trace-serde-json-raw-value-feature
kind: assertion
tag: manifest

edge: asserts
from: weaver-trace
to: trace-serde-json-raw-value-feature

node: trace-no-internal-dependency
kind: assertion
tag: manifest

edge: asserts
from: weaver-trace
to: trace-no-internal-dependency
```

**The identity fields are opaque newtypes here, and the coordinator loop converts, which
is the election the no-dependency rule forces.** The envelope identifies a session, a
run, and a turn, and `weaver-types` owns `SessionId` and `TurnKey` for the wire.
Linking that crate to reuse them would give this crate an internal dependency the
charter forbids and would make the floor's wire vocabulary a dependency of the
recorder, which records rather than speaks. So this crate defines
`SessionRef`, `RunRef`, and `TurnRef` as newtypes over owned strings, carries
them without interpreting them, and the coordinator loop, which links both
crates, converts at the submit call. The cost is that one concept has two type
names in two crates. The alternative costs the charter's central structural claim,
and the conversion is a total function at one call site rather than a judgment
spread across the crate.

```graph
node: trace-identity-newtypes-harness-converts
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-identity-newtypes-harness-converts
```

## 2. Canonical form

One rule, used everywhere, per charter section 4.2.

**An event renders to exactly one line of UTF-8 JSON with no interior newline, and
the newline that terminates it is the record separator.** This is what makes the
stream NDJSON without a framing layer above it. Verified against serde_json 1.x:
`to_string` emits no raw newline for any value, escaping an embedded newline in a
string to `\n`, so a payload carrying prose cannot split one event into two lines.

```graph
node: trace-one-line-per-event
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-one-line-per-event
```

**Every integer that can exceed the double-safe range serializes as a decimal
string.** That is the monotonic reading in nanoseconds and the sequence, and it is
elected because a consumer parsing JSON numbers as doubles gets a silently
different value with no error and no way back. Verified: `9007199254740993`
rendered bare and read as a double returns `9007199254740992`, and the same value
rendered as `"9007199254740993"` round-trips exactly. The wall-clock stamp in
milliseconds stays a bare number, being far below the range where the loss begins.

```graph
node: trace-large-integers-as-decimal-strings
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-large-integers-as-decimal-strings
```

**Field order is declaration order and the renderer is deterministic.** The same
event renders to the same bytes on every run of every build, because the working
structure and the stream hold that one rendering and a consumer comparing two
copies of one event is comparing bytes. Serde's derive emits struct fields in
declaration order, so this is a property of not reordering fields rather than of
sorting them at render time. **No instrument reaches byte-identity across builds,
so the property is review's,** a suite running inside one build being able to
confirm that one rendering reaches two holders and not that two builds agree.

```graph
node: trace-render-deterministic
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-render-deterministic
```

## 3. The event

**The lead "Specified, not yet built:" marks a kind, or a member of a kind, that this
section states and no build writes yet**, and says what the item waits for; a kind or a
member stated here without it is built.

```rust
pub struct Event {
    #[serde(flatten)]
    pub envelope: Envelope,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<Payload>,
}

pub struct Envelope {
    pub session: SessionRef,
    pub run: RunRef,
    pub turn: Option<TurnRef>,
    pub sequence: Sequence,
    pub kind: Kind,
    pub subsystem: Subsystem,
    pub causal_parent: Option<Sequence>,
    pub wall_ms: u64,
    pub monotonic_ns: MonotonicNs,
}

#[serde(rename_all = "snake_case")]
pub enum Subsystem { Admin, Coordinator, Spu, SpuDecoder, Gate, Tool }

pub enum Kind {
    #[serde(rename = "load")]                 Load,
    #[serde(rename = "unload")]               Unload,
    #[serde(rename = "session.closed")]       SessionClosed,
    #[serde(rename = "turn.started")]         TurnStarted,
    #[serde(rename = "turn.closed")]          TurnClosed,
    #[serde(rename = "flush")]                Flush,
    #[serde(rename = "elision")]              Elision,
    #[serde(rename = "refusal")]              Refusal,
    #[serde(rename = "message.system")]       MessageSystem,
    #[serde(rename = "message.user")]         MessageUser,
    #[serde(rename = "message.assistant")]    MessageAssistant,
    #[serde(rename = "message.tool_result")]  MessageToolResult,
    #[serde(rename = "tool.call.started")]    ToolCallStarted,
    #[serde(rename = "tool.call.completed")]  ToolCallCompleted,
    #[serde(rename = "fault")]                Fault,
    #[serde(rename = "model.request")]        ModelRequest,
    #[serde(rename = "model.output")]         ModelOutput,
    #[serde(rename = "model.field")]          ModelField,
    #[serde(rename = "model.measurement")]    ModelMeasurement,
    #[serde(rename = "model.context")]        ModelContext,
    #[serde(rename = "classify.request")]     ClassifyRequest,
    #[serde(rename = "classify.output")]      ClassifyOutput,
    #[serde(rename = "recall")]               Recall,
    #[serde(rename = "message.restored")]     MessageRestored,
    #[serde(rename = "score")]                Score,
    #[serde(rename = "save_point")]           SavePoint,
    #[serde(rename = "model.unrecovered_call")] ModelUnrecoveredCall,
    #[serde(rename = "loop.ask")]             LoopAsk,
    #[serde(rename = "state.write")]          StateWrite,
    #[serde(rename = "admin.act")]            AdminAct,
    #[serde(rename = "turn.path")]            TurnPath,
    #[serde(rename = "match")]                Match,
    #[serde(rename = "state.clear")]          StateClear,
    #[serde(rename = "state.append")]         StateAppend,
    #[serde(rename = "conversation.set")]     ConversationSet,
    #[serde(rename = "state.filtered")]       StateFiltered,
    #[serde(rename = "state.change")]         StateChange,
    #[serde(rename = "state.remove")]         StateRemove,
    #[serde(rename = "reply.ended")]          ReplyEnded,
    #[serde(rename = "replay.fed")]           ReplayFed,
    #[serde(rename = "replay.changed")]       ReplayChanged,
    #[serde(rename = "tool.files")]           ToolFiles,
    #[serde(rename = "consult.request")]      ConsultRequest,
    #[serde(rename = "consult.output")]       ConsultOutput,
    #[serde(rename = "fork.opened")]          ForkOpened,
    #[serde(rename = "fork.closed")]          ForkClosed,
}

#[serde(untagged)]
pub enum Payload {
    Message(Box<serde_json::value::RawValue>),
    TurnClosed(TurnClosed),
    Unload(UnloadClose),
    Fault(Box<serde_json::value::RawValue>),
    ModelRequest(Box<serde_json::value::RawValue>),
    ModelOutput(ModelOutput),
    ModelField(ModelField),
    Elections(Box<Elections>),
    Flush(FlushCounts),
    Elision(ElisionSpan),
    Refusal(Box<serde_json::value::RawValue>),
    ModelMeasurement(Box<serde_json::value::RawValue>),
    ModelContext(ModelContext),
    ClassifyRequest(ClassifyAsk),
    ClassifyOutput(ClassifyScored),
    Recall(RecallAccount),
    Score(TaskScore),
    SavePoint(SavePointTaken),
    UnrecoveredCall(Box<serde_json::value::RawValue>),
    Deferred(Box<serde_json::value::RawValue>),
    TurnStarted(TurnStarted),
    LoopAsk(LoopAsk),
    StateWrite(StateWrite),
    AdminAct(Box<serde_json::value::RawValue>),
    TurnPath(TurnPath),
    Match(Match),
    StateClear(StateClear),
    StateAppend(StateAppend),
    ConversationSet(ConversationSet),
    StateFiltered(StateFiltered),
    ReplyEnded(ReplyEnded),
    ConsultRequest(ConsultRequest),
    ConsultOutput(ConsultOutput),
    ForkOpened(ForkOpened),
    ForkClosed(ForkClosed),
}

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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exchange: Option<Exchange>,
}

/// One crossing of the gate (section 3, `exchange`). This crate links no crate
/// of the program, so the shape stands here, and a test of the coordinator
/// loop's holds its spelling to the floor's `ExchangeId`.
pub struct Exchange {
    pub opener: Opener,
    pub ordinal: u64,
}

#[serde(rename_all = "snake_case")]
pub enum Opener { Gate, Coordinator }

/// How the turn closed, and the request whose turn it was.
pub struct TurnClosed {
    #[serde(flatten)]
    pub close: TurnClose,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exchange: Option<Exchange>,
}

/// What became of a reply that went to the gate (section 3, `reply.ended`).
/// `exchange` is the reply's, `report` the exchange of the line that said it.
pub struct ReplyEnded {
    pub exchange: Exchange,
    pub turn: TurnRef,
    pub end: ReplyEnd,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<Exchange>,
}

#[serde(rename_all = "snake_case")]
pub enum ReplyEnd { Delivered, Failed }

/// The turns that the model was fed again before a run that plays on
/// (section 3, `replay.fed`). `outcome` is spelled as `replay.closed`'s.
pub struct ReplayFed {
    pub run: String,
    pub through: u64,
    pub turns: u64,
    pub tokens: u64,
    pub sha256: String,
    pub outcome: Box<RawValue>,
    pub tools: String,
}

/// What a run that plays on changed (section 3, `replay.changed`).
pub struct ReplayChanged {
    pub at: u64,
    pub what: String,
    pub from_sha256: String,
    pub to_sha256: String,
}

/// A side run that began beside this one (section 3, `fork.opened`).
pub struct ForkOpened {
    pub run: String,
    pub source: ForkSource,
}

pub struct ForkSource {
    pub session: String,
    pub run: String,
    pub through: u64,
}

/// That side run's end (section 3, `fork.closed`).
pub struct ForkClosed {
    pub run: String,
    pub outcome: Box<RawValue>,
    pub lost: u64,
}

/// A channel's current conversation, as the operator set it through admin
/// (section 3, `conversation.set`). `conversation` null clears it.
pub struct ConversationSet {
    pub channel: u64,
    pub conversation: Option<String>,
    pub uid: u32,
}

/// The verified dialer a turn came from, and the route that matched it
/// (`state-management-spec-15` VB-ROUTE).
pub struct TurnSource { pub dialer: u32, pub groups: Vec<u32>, pub route: u64 }

pub struct LoopAsk {
    pub ask: String,
    pub tag: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Box<serde_json::value::RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Box<serde_json::value::RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written: Option<Written>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translate_ns: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script_ns: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
}

/// The write a found `read` answered, as the state member named it.
pub struct Written {
    pub run: String,
    pub sequence: u64,
    pub landed: u64,
}

pub struct StateWrite {
    pub key: String,
    pub value: Box<serde_json::value::RawValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub derived_from: Vec<SourceRef>,
}

/// One source of a state record's content: the record that carried it, by its
/// run and its sequence, so a source in an earlier run is named the same way.
pub struct SourceRef {
    pub run: String,
    pub sequence: Sequence,
}

/// The origin of what a state record holds, in `weaver-trace-Spec-amendment`
/// TRACE-ENVELOPE's six spellings, carried in the payload until the cutover.
#[serde(rename_all = "snake_case")]
pub enum Origin { Operator, External, Model, Loop, Tool, Runtime }

/// One state of a turn's path (`state-management-spec-15` VB-LOOP).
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
    Released { line: String, uid: u32 },
    Refused {
        cause: RefusedCause,
        #[serde(skip_serializing_if = "Option::is_none")]
        line: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        uid: Option<u32>,
    },
    Untranslated { tag: u64 },
    Withheld { by: RowRef },
    AnswerDropped { of_turn: TurnRef, of_sequence: Sequence },
}

pub struct RiskyHit { pub word: String, pub risky_verb: String }

/// What held a turn: a loop's `tripwire` ask that fired, or its `hold` ask.
#[serde(rename_all = "snake_case")]
pub enum HeldBy { Tripwire, Hold }

#[serde(rename_all = "snake_case")]
pub enum RefusedCause { Person, HoldMs, Unload, Stop, Fault }

/// A behaviour row by its key, or a supervisory rule by its `id`.
#[serde(untagged)]
pub enum RowRef {
    Behaviour { side: BehaviourSide, verb: String, noun_kind: String },
    Rule { id: String },
}

#[serde(rename_all = "snake_case")]
pub enum Side { GateInput, ModelOutput, StateOutput, Supervisory }

/// A behaviour row's side: never `supervisory`, whose rules are named by `id`,
/// so a `RowRef` cannot name a supervisory rule as a behaviour row.
#[serde(rename_all = "snake_case")]
pub enum BehaviourSide { GateInput, ModelOutput, StateOutput }

/// One match, recorded once, at its end (`state-management-spec-15` VB-MATCH).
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

#[serde(rename_all = "snake_case")]
pub enum MatchEnd { NoMatch, Failed, Stopped, Acted }

/// An external tool's return, or a named query's answer marked external, put
/// through the adapter: its STE, or that the adapter could not put it into STE.
#[serde(rename_all = "snake_case")]
pub enum Translation { Ste(String), Untranslated }

pub struct Pair { pub verb: String, pub noun: String, pub noun_kind: String }

pub struct BoundHit {
    pub name: String,
    pub value: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earlier: Option<Sequence>,
}

#[serde(rename_all = "snake_case")]
pub enum FailedCause {
    Timeout, Digest, StatementBound, SaveRefused, AppendRefused, AppendUnanswered,
    ValueBound, Unresolved,
}

/// The nine tables, and `queries`, cleared before a tables-form install's rows land.
pub struct StateClear { pub tables: Vec<String> }

/// One row an action appended through a named append.
pub struct StateAppend {
    pub table: String,
    pub append: String,
    pub values: Box<serde_json::value::RawValue>,
    pub origin: Origin,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub derived_from: Vec<SourceRef>,
}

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

pub struct RuleOutcome {
    pub n: u64,
    pub sequence: Sequence,
    pub rule: String,
    #[serde(flatten)]
    pub result: RuleResult,
}

#[serde(rename_all = "snake_case")]
pub enum RuleResult {
    Row(i64),
    Refused(RuleRefusal),
}

#[serde(rename_all = "kebab-case")]
pub enum RuleRefusal {
    TypeMismatch,
    MissingMember,
    RowTooLarge,
    TablesFull,
    LandingRefused,
}

pub struct RuleGap {
    pub from_n: u64,
    pub through_n: u64,
    pub from_sequence: Sequence,
    pub through_sequence: Sequence,
    pub landed: u64,
    pub refused: u64,
}

pub struct ModelOutput {
    pub emission: String,
    pub finish: Finish,
    pub resident: u64,
    pub capacity: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub invalid_utf8: Vec<InvalidUtf8>,
}

pub struct InvalidUtf8 {
    pub at: u64,
    pub bytes: String,
}

pub struct ModelField {
    pub position: u64,
    pub ranked: Vec<Candidate>,
    pub realized: u32,
}

pub struct Candidate {
    pub token: u32,
    pub probability: f32,
}

pub struct Elections {
    pub residual_readout: bool,
    pub field: Option<u32>,
    pub surprisal: bool,
    pub state_member: bool,
    pub state_store: StoreIdentity,
    pub declaration: String,
    pub composer: LoopIdentity,
    pub loops: Vec<LaidLoopIdentity>,
    pub tee: Option<Election>,
    pub lineage: Option<Lineage>,
    pub files: Option<String>,
    pub changes: Option<LandedChanges>,
    pub beside: Option<String>,
    pub reset: Option<Reset>,
    pub stack: BTreeMap<String, String>,
    pub boundary: Option<String>,
    pub cause: Cause,
    pub library_path: Option<String>,
    pub turn_context: TurnContext,
    pub schema: Option<SchemaIdentity>,
    pub runner: Option<ShellConIdentity>,
    pub shell_con: Option<ShellConIdentity>,
}

pub struct LaidLoopIdentity {
    pub name: String,
    pub file: String,
    pub sha256: String,
    pub max_decodes: u8,
}

pub struct ShellConIdentity {
    pub interpreter: String,
    pub tree_sha256: String,
}

pub struct SchemaIdentity {
    pub sha256: String,
    pub version: u64,
    pub origin: String,
    pub queries: Option<Vec<QueryIdentity>>,
}

/// One query held as a row: its name and the sha256 hex of its text, and of
/// its frame where it holds one.
pub struct QueryIdentity { pub name: String, pub sha256: String, pub frame_sha256: Option<String> }

pub enum TurnContext {
    Continuous,
    Independent,
}

pub struct Cause {
    pub uid: u32,
}

pub struct Lineage {
    pub save_point: String,
    pub run: String,
    pub sequence: u64,
    pub turn: u64,
    pub named_at_restore: bool,
    pub built_from: Option<Branch>,
}

pub struct Branch {
    pub parent: String,
    pub run: String,
    pub through: u64,
}

pub struct LandedChanges {
    pub run: String,
    pub count: u64,
    pub sequence: u64,
}

pub struct Reset {
    pub prior_run: String,
    pub reason: String,
}

pub struct LoopIdentity {
    pub binary: String,
    pub file: Option<String>,
    pub sha256: Option<String>,
}

pub struct StoreIdentity {
    pub engine: String,
}

pub struct UnloadClose {
    pub grant_surface: Option<GrantSurface>,
    pub cause: Option<Cause>,
    pub forced: bool,
    pub forced_by: Option<Cause>,
    pub release: Option<Release>,
}

pub struct Release {
    pub spu: ReleaseOutcome,
    pub member: Option<MemberRelease>,
}

pub enum ReleaseOutcome {
    Confirmed,
    Unconfirmed,
}

pub enum MemberRelease {
    Closed,
    Unconfirmed,
}

pub enum GrantSurface {
    Unchanged,
    Varied,
    Unreadable,
}

pub struct Election {
    pub all_kinds: bool,
    pub keys: Vec<ElectedKind>,
    pub carried: Vec<ElectedKind>,
}

pub struct ElectedKind {
    pub kind: String,
    pub paths: Vec<String>,
}

pub struct ElisionSpan {
    pub from: u64,
    pub to: u64,
    pub resident_before: u64,
    pub resident_after: u64,
    pub scale: Option<f32>,
}

pub struct FlushCounts {
    pub keep: u64,
    pub resident_before: u64,
    pub resident_after: u64,
    pub scale: Option<f32>,
}

/// One context the session made, per `weaver-spu-adapter-scale-Spec-amendment`
/// SCL-4. `prefix` and `placement` are absent on the load's context.
pub struct ModelContext {
    pub scale: Option<f32>,
    pub adapter: Option<ContextAdapter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefix: Option<Vec<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placement: Option<Box<serde_json::value::RawValue>>,
}

pub struct ContextAdapter {
    pub artifact: String,
    pub sha256: String,
}

pub struct ClassifyAsk {
    pub content: String,
}

pub struct ClassifyScored {
    pub labels: Vec<(String, f64)>,
}

#[serde(tag = "close", rename_all = "snake_case")]
pub enum TurnClose {
    Clean { reply: Option<Reply>, reply_text: Option<String> },
    Stopped { reason: StopReason, cause: Option<Cause> },
}

#[serde(rename_all = "snake_case")]
pub enum Reply {
    Decode(u64),
    TextSha256(String),
}
```

**Every kind carries an explicit rename, because no scheme produces the charter's
names.** Charter section 3.1 spells them with dots, and verified against serde 1.x
the derive default emits `"MessageUser"` and `rename_all = "snake_case"` emits
`"message_user"`, while only a per-variant rename emits `"message.user"`. Leaving
it to a scheme would put a second spelling of every kind on the wire, which is the
one-name-two-nodes defect the Document Format rules against for identifiers and
which reads the same way for a consumer keying on a kind. The mapping is total:
forty-six variants, forty-six renames, and the wire spelling is the charter's.

```graph
node: trace-kind-explicit-renames
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-kind-explicit-renames
```

**The envelope carries no version member, and the vocabulary grows by addition
alone.** Charter section 6 rules why: while the schema only extends, every
vintage of the record is the one schema met at a different moment and a reader
needs nothing to key on, so a version member would be a field whose only reader
is unbuilt. This section represents that as an absence in `Envelope` above,
which is the whole of it on the writing side. Growth is a variant added with
its own wire spelling beside the ones standing, and the count above moves in
the act that adds it. The word rename is kept for the breaking change alone
here, the attribute that carries a variant's wire spelling being called a
rename two paragraphs above and the two senses being one word apart otherwise.
What this Spec may never do without an apex act first is rename a variant,
retire one, change a payload member's type, or change what a member already
there means, each of those being the breaking change apex section 3 names
rather than the extension section 9 permits.

**A member added to a payload is optional at the read, and the act adding it
says what its absence means**, per charter section 6's both-directions rule. On
the writing side that is `Option` with `skip_serializing_if` where the member
has nothing to report for a run, matching the treatment `payload` and the
envelope's `turn` already take, so a record written before the member existed
and a record whose run had nothing to report are the same shape on the wire and
no reader has to tell them apart. What this Spec does not do is let a default
stand in silently: an absent member reaches a reader as absent, and the charter
forbids recovering it by deriving it from the members beside it.

**The instrument is review rather than perturbation, and the reason is worth
stating.** No run of this crate can fail because a later act reshaped a kind,
the damage landing on a reader of an older record rather than on the writer, so
there is no behaviour here for a test to perturb. What holds the line is the
gate at each act, which is why the rule is written where an author of the next
act will meet it rather than only in the charter.

```graph
node: trace-no-version-member
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-no-version-member
```

**`Subsystem` names the producing party at the granularity a reader needs, and
takes the plain snake-case scheme.** **The case set is this Spec's election and
the charter fixes only that the field exists**, so the grounds are stated here
rather than assumed. Four cases are the crates that can produce a report,
`weaver-admin`, `weaver-coordinator`, `weaver-spu`, and `weaver-gate`. `Tool` is a
producing party and not a crate, because a tool's result reaches the record
through the coordinator loop and a record that attributed it to the harness would lose
the one fact an operator reading a tool result wants first. **`SpuDecoder` is
that argument one level down, per the ruling gathered on issue #103**: the
SPU's chartered domain is every semantic operation in the text modality, so as
engines accumulate behind the one organ, an event stamped `spu` loses the fact
a reader wants first, which engine produced it. The three model events carry
it, and `model.unrecovered_call` with them, the parse that judged the fragment being
the decoder's. **`Spu` stays beside it**, because residency, admit, and release belong
to the organ rather than to any engine inside it, and a fault report is the
organ's for the same reason. The rule an earlier wording keyed on crates is
retired: **a case arrives per producing party at the granularity a reader
needs, with its first emitter, as a floor edit in the same act.** The encoder's
case, `spu_encoder`, is deliberately absent until the act that builds an
encoder gives it an emitter, a case with no producer being a reserved slot in
enum form, per apex section 9. **`admin` gains its first emitter with `admin.act`**,
the twenty-ninth kind: admin is the producing party and the coordinator loop submits, as
a tool's result reaches the record, so the case says whose act it was. A record written
before 2026-12-30 spells the value `coordinator` as `harness`, and a reader takes both.

```graph
node: trace-subsystem-case-set
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-subsystem-case-set
```

**Forty-six kinds, exhaustive.** `fork.opened` and `fork.closed` join on the
operator's approval of 2026-12-31 of a fork in the loaded agent, the charter edited in
that act. `consult.request` and `consult.output` join on the
operator's approval of 2026-12-30 of asking a further model, the charter edited in that
act. `tool.files` joins on the operator's approval of 2026-12-29 of shell-con
(`weaver-gate-shell-con-contract` section 3), the charter edited in that act.
`replay.fed` and `replay.changed` join on the operator's word of 2026-12-30 on playing
on, the charter edited in that act. `reply.ended` joins on the operator's approval of
2026-12-29 of the gate table, the charter edited in that act. `state.change` and
`state.remove` join on the operator's approval of 2026-12-28 that an agent changes and
removes rows of its own tables, the charter edited in that act. `loop.ask` joined on the
operator's ruling of 2026-12-02 ("Each ask writes an event with its name and what it
returned"), the charter edited in the same act, `state.write` on the planning seat's
acceptance of 2026-12-03 of act 4's plan, the charter edited in that act, and
`admin.act` on the operator's word of 2026-12-11 that every admin act on an agent writes
a timed record to its trace, the charter edited in that act. `model.context` joins on
the operator's approval of 2026-12-15 (`weaver-spu-adapter-scale-Spec-amendment`,
SCL-4). `turn.path`, `match`, `state.clear` and `state.append` join on the operator's
approval of 2026-12-15 of `state-management-spec-15` and its rulings of 2026-12-16, and
`conversation.set` on the operator's rulings of 2026-12-16 at 18:42 and 18:43 UTC, and
`state.filtered` on the operator's approval of 2026-12-17 of `state-management-spec-16`.
Charter section 3.1 lists each of them. The enum is exhaustive rather than
`#[non_exhaustive]` because the set is closed by ruling and adding one is an edit to the
charter and to every contract naming the set: an attribute that let a consumer absorb a
further kind into a wildcard would defeat the closure the corpus keys on.

```graph
node: trace-kind-enum-exhaustive
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-trace
to: trace-kind-enum-exhaustive

edge: grounds
from: trace-kind-enum-exhaustive
to: axiom-contract-is-a-complete-interface
```

**`turn` is optional and `causal_parent` is optional, and nothing else is.** A
run-level event belongs to no turn, which is what the option expresses, and the
recorder never infers one, per the contract's section 3. A malformed submission
carrying no turn on a turn-level kind is refused rather than defaulted.

**The never-inferred half is what the join-key invariant asks of a recorder.** A
turn the recorder supplied would be a key that never travelled with the work, and
an event carrying one would be attributed by the recorder's guess rather than by
the key the coordinator loop held. The option is therefore the absence of a turn and
never a turn the recorder has yet to work out.

```graph
node: trace-turn-optional-never-inferred
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-turn-optional-never-inferred

edge: grounds
from: trace-turn-optional-never-inferred
to: axiom-join-key-travels-with-the-work
```

**The message payloads splice rather than nest, and the mechanism is elected
rather than assumed.** This crate neither defines the message model nor decodes
it, per charter section 3, so the coordinator loop supplies those three payloads
pre-rendered. Verified against serde_json 1.x: holding them as a `String` and
rendering the enclosing event escapes them into a JSON string,
`"payload":"{\"role\":\"user\"...}"`, which every consumer must then unescape
and which is a second representation arriving by the back door.
`serde_json::value::RawValue` splices the bytes as they stand,
`"payload":{"role":"user",...}`, and it is what `Payload::Message` holds.

```graph
node: trace-message-payloads-splice
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-message-payloads-splice
```

**That election sharpens why admission precedes the fan-out.** `RawValue` splices
whatever bytes it holds, so a malformed rendering from the coordinator loop would become
a corrupt line rather than a refused submission. The octet well-formedness check of
the admission step is the only thing standing between the two, which is a
concrete reason for an ordering the charter states abstractly. `RawValue`
construction validates, so the check has a mechanism rather than a promise.

**The envelope flattens into the event and the payload does not, which is an
election and takes an argument.** An event renders as one flat object,
`{"session":...,"run":0,"kind":"load","subsystem":"coordinator"}`, rather than nesting
the envelope under a member of its own. The reason is the reader: this line is what
Weaver Web and every reader after it consume, and every such consumer keys on `kind`
first, so a
nesting level between the line and its kind is a level every consumer pays on every
event. Verified against serde 1.x that the flatten path preserves what section 2
claims, one line with no interior newline, declaration order with `payload` last,
and byte-identical output across renders, since flatten serializes through a map
and the determinism claim had to survive that.

**The instrument is `bracket_kind_omits_payload_and_line_is_flat` in
`tests/recorder.rs`.** Removing `serde(flatten)` from `Event.envelope` nests the
envelope, and the test fails at its assertion that the line has no `envelope`
member.

```graph
node: trace-envelope-flattens
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-envelope-flattens
```

**Nothing collides because no `Envelope` field is named `payload`, and that becomes
a constraint on every later envelope edit.** Flattening puts the envelope's members
and the payload member in one object, so a field added to `Envelope` later and
named `payload` would produce two members of one name. The constraint lives here
rather than nowhere: **no field added to `Envelope` may be named `payload`.**

```graph
node: trace-no-envelope-field-named-payload
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-no-envelope-field-named-payload
```

**The sibling Spec's envelope elects the opposite layout, and the difference is
principled rather than accidental.** `weaver-types-Spec` section 4.1 states that
nothing is flattened in `OrganEnvelope`, because its payload is adjacently tagged
and carries `kind` and `body` members of its own, so flattening would put two
layers' keys in one object and widen the collision surface the adjacent tagging was
elected to close. This crate's payload is untagged and contributes exactly one
member, so the same flatten costs nothing and buys the reader a level. Two
envelopes, two exposures, two elections, and each says why.

**`Payload` is untagged and the envelope's `kind` is its discriminant, which is a
fourth case the floor Specs' shared test does not cover.** That test elects a
tagging scheme from a variant's shape, and it has no case for an enum that may not
be tagged at all. This one may not: a tag would wrap the spliced message bytes in
an object of this crate's making, which is the double encoding the `RawValue`
election exists to avoid. So the scheme is untagged, the `kind` already present in
the envelope selects the variant, and **admission is what enforces the pairing**,
since serde no longer can. A submission whose kind and payload shape disagree is
refused at step one of section 5 rather than rendered, which is another thing the
ordering buys.

```graph
node: trace-payload-untagged-kind-discriminant
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-payload-untagged-kind-discriminant
```

**A bracket kind carries no payload member at all, rather than a null one.**
`session.closed` is identified entirely by its envelope, so `payload` is
`Option<Payload>` and that kind carries `None` with `skip_serializing_if`, emitting
`{"kind":"session.closed"}`. **Specified, not yet built:** no build writes
`session.closed`; it waits for the operator's ruling on what cues its authoring
(`weaver-admin-PRD` section 10, session close).
`turn.started` was among them until the operator's ruling
of 2026-12-02 and carries `TurnStarted` from then: `request`, the pass's text as the
coordinator loop received it, so the record shows what the loop was handed before any
ask. **From the loop contract's version 7 it carries `source` and `loop`** as well
(`weaver-coordinator-loop-contract` section 2.5): `source` is the frame's `dialer`, its
`groups` as the gate read them, and `route`, the `position` of the `routes` row that
matched (`state-management-spec-15` VB-ROUTE). `loop` is the name of the laid loop the
route names. Both are absent on Loop 0's own turn, which no source opened.
**Specified, not yet built:** no build writes `source` or `loop`; they arrive with the
code act of the loop contract's version 7 (the same section 2.5).
**`conversation` is the one the request's line names**, on the operator's approval of
2026-12-29, and that name wins over the channel's setting
(`weaver-gate-world-contract` section 2). **Where the line names none, `conversation` is
the channel's current conversation when the turn starts**, on the
operator's ruling of 2026-12-16 at 18:42 UTC: the channel is the matched route, by its
`position`, and its conversation is the one the operator last set for it through admin
(`conversation.set`, below), `null` where none is set and on Loop 0's own turn, which
no source opened. **It stands on every `turn.started` the coordinator loop authors once
the store's `turn` table stands**, so its presence is the marker: a `turn.started`
without it was written before, and lands no `turn` row (`weaver-state-Spec` section 3).
**Specified, not yet built:** no build writes the channel's setting or `null` as
`conversation`, so the member does not yet stand on every `turn.started`; both arrive
with the loop's code act D4b (`weaver-coordinator-Spec` section 2.5). Until D4b a line
that names none leaves the member absent.
**`person` is who sent the message, as the request's line names them**, on the same
approval, and absent where the line names nobody and on Loop 0's own turn. It is the
dialer's word and not the kernel's: `source.dialer` is the account that the channel
verified, and that account answers for the name.
**Absent and `null` are two values**: the floor reads the member with a deserializer
that keeps them apart (`absent_or_null`, `weaver-types-Spec` section 4.3, absent reading
`None` and `null` reading `Some(None)`), since serde's plain `Option` reads both as
`None`. It stands on a reader's type, since this crate's payloads derive no
`Deserialize`. **These members are
the record of a turn's channel, conversation and loop**, before the foundation cutover
and after it, so a
reader of the record, the store's landing and WeaverAnalysis's rebuild among them,
finds a turn's keys on its `turn.started` alone.
**Loop 0's own turn records its own user text as `request`**: the wind-down its request
text. A `Seeding` run serves no turn, and its prompt is the run's turnless
`message.system`. The diagnostic
record keeps its `turn.started` payload-free (`weaver-diagnostic-Spec` section 3.2).
`unload` was among them until
2026-09-04 and always carries `UnloadClose` from 2026-10-03, on the operator's rulings
on #50: its `cause` on every unload a leave directive asked for, absent where the worker
unwound itself after a fault, which nobody asked for, as a stopped turn's close carries
none for a fault, and its grant surface, read back at the leave
against the enter's reading as unchanged, varied, or unreadable, per `weaver-trace-PRD`
section 3.1, only where a state member stood, absent where none did and there was no
boundary to read. **It is the whole of the payload-free set**, per the kind table below.
Neither bracket that opens a scope nor the turn's closing one is among them: `load`
carries `Elections` and `turn.closed` carries `TurnClosed`. This clause named `load` as
its example until 2026-08-25, which was wrong from the act of 2026-08-21 that gave the
load its elections. Verified against serde_json 1.x: a unit variant inside an untagged
enum renders `"payload":null` instead, which is a member whose only content is the
statement that there is no content, and a consumer keying on member presence would see
two stream shapes for one absence.

**The same recorder test watches the absent payload member on a payload-free
`session.closed`**, `unload` having left the payload-free set on 2026-10-03 and
`turn.started` on 2026-12-02, the case moving with each. Removing `skip_serializing_if` from `Event.payload` emits a null
member and fails the assertion that the line has no `payload` member.

```graph
node: trace-bracket-kind-omits-payload
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-bracket-kind-omits-payload
```

**`TurnClosed` carries the close kind, internally tagged under the shared test.**
`Clean` is fieldless and `Stopped` is struct-shaped, so the enum falls in the
test's second case and renders `{"close":"clean"}` and `{"close":"stopped",
"reason":...}`, one shape for both closes. Verified that the default emits a bare
string for the first and an object for the second, which is two shapes for one
field. This is the one payload the merged corpus fixes today, per
`weaver-coordinator-trace-contract` section 3 and charter section 3.1. **The test
itself is not this crate's claim,** its node and both its edges living at
`weaver-types-Spec` section 4.3 where the two floor Specs share it so they cannot
drift, and what this clause asserts is the election the test yields here.

**The instrument is `turn_close_is_internally_tagged` in `tests/recorder.rs`.**
Removing `tag = "close"` from `TurnClose` changes the clean close's rendering and
fails the expected `{"close":"clean"}` payload assertion.

```graph
node: trace-turn-close-internally-tagged
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-turn-close-internally-tagged
```

**The kind-to-payload mapping is total, forty-six kinds and forty dispositions**,
the payload-free case counting as one of them. `refusal` carries `Refusal`, spliced, the
organ's own account of what it turned away. `session.closed` carries `None`,
`turn.started` carries `TurnStarted`, and `unload` carries `UnloadClose`, its grant
surface present where a member stood, its cause where a leave directive asked, and, as
of A3.2 on the operator's ruling of 2026-10-06 on #1 (A3.0 item 6), `forced`, the
leave's state at its end per `weaver-admin-Spec` section 3's definition (directed
forced, joined, a declared bound passing, or a dead gate or SPU), a forced leave
lowering the gate at once and cancelling the turn in flight. **A load's rollback also
writes `forced` true and is the named exemption from I2** (`weaver-admin-Spec` section
3, S1 x Leave): the coordinator loop tells it by the `Leave`'s `rollback`, never by its
own position, takes no save point for it, and admin leaves the marker `Open` once `load`
is on the trace, so its `unload` says `forced` over a run that kept nothing and agrees
with no closed marker. Since the lifecycle act (2026-10-09, the lifecycle state table
approved by the operator that day, recorded on #1, which `weaver-admin-Spec` section 3
holds) `forced` no longer says the leave's save point was lost: a forced leave takes it
as any leave does, and whether it was taken is told by the `save_point` event before
`unload`, or, where it could not be, by a `refusal` of the leave naming
`save_point_not_taken` and its leg, so the record says what state the operator's choice
kept. **`forced_by` names the account that forced a leave another account asked for**
(`weaver-admin-Spec` section 3, the forced unload, joining, and I2): where a
`force-unload` joined a graceful unload's pending leave, `cause` stays the leave's own,
the graceful caller's, and `forced_by` carries the cause of the first force that turned
the still-graceful leave forced, so the record keeps both accounts rather than
attributing the force to the caller who asked for a graceful unload. A later join
receives the same answer and is named nowhere, as is a join into a leave a declared
bound already turned forced, the bound having been first. It is absent where no force
joined, a sole forced unload included, whose `cause` already names it, and a leave
turned forced by a declared bound, whose `cause` stays the graceful caller's, and is
never written null. It is absent at the read in a record written before the lifecycle
act, which no force could join, so the absence reads the same, per section 3's rule for
an added member. An optional member on a standing kind's payload, it names no new kind.
**`release` says how the run's organs let go**, on the lifecycle act's I9
(`weaver-admin-Spec` section 3): the SPU and the member are released before `unload` is
authored, so `unload` is the run's terminal event and carries the outcome. The SPU's is
`Confirmed` or `Unconfirmed`, its `Release` answered `Released` or not, per
`weaver-coordinator-spu-contract` section 5, and an SPU that dies in its release is a
`fault` authored before `unload`, its outcome `Unconfirmed`. The member's is `Closed` or
`Unconfirmed`, absent where the run stands no member: the member has no release
exchange, so this crate closes its ask end of the state seam, the tee's end closing with
the writer after `unload` crosses it, and the member retires on its own
(`weaver-admin-Spec` section 6), and `Closed` says only that the ask end was closed,
never that the member was seen to exit. `Unconfirmed` says the seam was already dead or
the close failed. **`release` is optional at the read**, per section 3's rule for an
added member: this crate always writes it, so a current record always carries it, and
its absence means only that the record was written before the member existed and the
release was not recorded, never that it was confirmed. The `unload` event's `forced` and
`forced_by` agree with the `Left` answer's `forced`, each the leave's state at its end,
and the marker is the conclusion's outcome row for that `Left` (`weaver-admin-Spec`
section 3), per I2, the rollback excepted by name. `load` carries `Elections`. The five
message kinds carry `Message`. `turn.closed` carries `TurnClosed`. `fault` carries
`Fault`. `flush` carries `FlushCounts`, the `keep` the flush was asked with and the
resident token counts before and after, all plain integers, `keep` added on the
operator's ruling of 2026-12-02 so a loop's cut reads back off the record. **`elision`
carries `ElisionSpan` and not those counts**: an elision names the interior span it made
absent, `from` and `to` beside the resident counts either side, and a flush that
returned the context to its prefix names no span. **Both carry `scale`**, the number of
the context they cut, `null` on a base-only load, taken from the SPU's answer and never
from the loop's argument, on the operator's approval of 2026-12-15
(`weaver-spu-adapter-scale-Spec-amendment`, SCL-4). A cut refused `ScaleCacheFailed`
records the refusal with its scale, so the record holds the close of that context. A
`flush` or `elision` event without `scale` predates that amendment, and the replay
refuses it by name once the election lands its replay rows. Until then the interim
replay reads a recall that carries no scale and refuses neither (SCL-4's interim). The
two were one shape in the first draft of the act that added elision and have not been
since. The six model kinds carry their six own shapes, one each,
`model.unrecovered_call`'s `UnrecoveredCall` spliced and `model.context`'s
`ModelContext` shaped. The classify pair carries its two own shapes, `ClassifyAsk` and
`ClassifyScored`. **A refused classify authors no output at all** and reaches the record
under `refusal`, so a refusal the exchange met is still the record's fact and never a
fabricated answer, carried by the kind the class gives it rather than by the outcome's
own variant. The tool bracket's two and `tool.files` carry `Deferred`. `recall` carries
`RecallAccount`. `score` carries `TaskScore`. `save_point` carries `SavePointTaken`.
`loop.ask` carries `LoopAsk`, `state.write` carries `StateWrite` (below), and
`admin.act` carries `AdminAct`, spliced, the floor's `AdminActRecord`. `turn.path`
carries `TurnPath`, `match` carries `Match`, `state.clear` carries `StateClear` and
`state.append` carries `StateAppend` (below), `conversation.set` carries
`ConversationSet`, `state.filtered` carries `StateFiltered`, `state.change` and
`state.remove` carry `RowWrite`, each under its own variant, `reply.ended` carries
`ReplyEnded`, `replay.fed` carries `ReplayFed`, `replay.changed` carries
`ReplayChanged`, `consult.request` and `consult.output` carry `ConsultRequest` and
`ConsultOutput`, and `fork.opened` and `fork.closed` carry `ForkOpened` and `ForkClosed`
(below). Three plus one plus five plus one plus one plus two plus six
plus two plus two plus one plus one plus one plus one plus one plus one plus one plus
four plus one plus one plus two plus one plus two plus one plus two plus two is forty-six:
the twenty-nine kinds through `admin.act`, `model.context`, the four of
`state-management-spec-15`, `conversation.set`, `state.filtered`, `state.change`,
`state.remove`, `reply.ended`, `replay.fed`, `replay.changed`, `tool.files`,
`consult.request`, `consult.output`, `fork.opened` and `fork.closed`, each in
charter section 3.1.

**The count is stated because it has twice been wrong, and the second time
it was wrong silently.** An earlier draft assigned thirteen and left
`turn.started` homeless. Then the acts of 2026-08-19 and 2026-08-21 added
`flush`, the classify pair, `model.field`, and the load's elections to the
kind set and to the code, and this paragraph and the enum above it were
recounted in neither, so both stood at eighteen kinds and eleven dispositions
while the crate compiled thirteen. **A mapping that is stale reads exactly
like a mapping that is total**, which is why the recount lands as prose here
and as a member list above rather than as a claim about totality alone.

**The kind count stopped being prose alone on 2026-09-16**, `tests/kinds.rs` checking
an array of every kind against an exhaustive match over the kind set, so an act that
adds a kind and answers the crate's own matches stops at that test's match. **It does
not reach an act that writes the new arm there too and leaves the array alone**, both
of the test's assertions walking the array and so never reaching a kind the array does
not name, which means the count can still drift by one act. Closing that wants the
array written against the match rather than beside it, a representation election issue
#633 carries beside the rest.

**The record below keeps its `review` tag even so**, because the pin reaches the
count and the membership and reaches neither the disposition count nor totality. Those
two are properties of `pairing_licensed`, and what puts them out of the pin's reach is
where the pin was placed rather than anything about this crate: `writer.rs` carries no
test module, and a unit module there would see the function and reach all three claims.
A tag moved for one of the three would claim the instrument for the other two, which is
the overclaim section 10 refuses where it splits a divided claim into two records.
**That split is the shape this record needs and issue #633 carries it**, with the
measurement behind it.

```graph
node: trace-kind-payload-mapping-total
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-kind-payload-mapping-total
```

**What is spliced and what is shaped, and the custody model of 2026-08-11
draws the line.** The trace owns the boxes and the organ owns the contents, so
a payload whose content an organ produced splices, and a payload this crate
consumes and shapes is the exception. `Fault` splices, `fault-report` being the
floor's shape the reporting organ renders. `AdminAct` splices the same way,
`AdminActRecord` being the floor's shape admin composes and the coordinator loop judges
and renders (`weaver-types-Spec` section 4.2). `UnrecoveredCall` splices on the
`refusal` precedent, the parse's report being the floor's shape the coordinator loop
renders from the decode answer. The classify pair shapes on the
flush's precedent: plain small data the coordinator loop authors from typed wire
answers, no organ-rendered box standing to splice. **`model.request` and
`model.measurement` splice on the same rule, reversing an earlier reading of
this section.** The earlier text shaped the measurement here because its
readings are what no other crate defines, but the streaming ruling made the SPU
the definer and the producer of those readings, so under the custody model they
are the organ's content and the coordinator loop splices them exactly as it splices a
fault. The request the model was asked this turn, the turn's delta as rendered
with its template and its effective sampling per the ruling of 2026-08-12, is
the family library's rendering and the SPU's, so
it splices whole rather than being assembled here from members this crate would
have to parse the splice to read. **`model.output` is the one model payload
this crate shapes,** because its emission is a plain string the coordinator loop holds
typed and consumes into the working structure, and its finish is a two-case
enum the turn's close reads, so neither is an opaque blob and shaping them
forces no transform. The rule is the charter's section 2.5 read through the
custody model: this crate defines the record's own schema, the envelope and the
kinds and the finish, and carries every organ-produced content opaque.

**The session's two counts join it 2026-08-20 and meet the same test.** The
resident count and the capacity as the generation closed are plain integers
the coordinator loop already holds typed, reading them at every close to answer the
seat's fullness port, so shaping them forces no transform either and this
crate's own `FlushCounts` is the standing precedent for a count in its
schema. The charter's grounds are its accumulation ruling: a generation
moves the resident context as a flush does, and the pair is what makes the
accumulation checkable rather than merely reconstructible. **They land in
this payload rather than in the measurement's splice**, which is the
election worth stating, because the measurement is the SPU's rendering
carried opaque and a coordinator loop that opened it to insert two members would be
editing an organ's content, retiring the splice rule in the same breath
that invoked it. The output is where the coordinator loop's own reading of the
generation belongs, beside the finish it converts at its one site.

**The emission's mark joins it 2026-11-08 and meets the same test**, per
`weaver-spu-Spec` sections 6 and 9 on the operator's ruling of that date
(#493). An emission whose bytes are not UTF-8 is kept as the replaced decode
rather than faulted, and `invalid_utf8` names each replacement: the byte
offset of its U+FFFD in the emission and the bytes it replaced, in lowercase
hexadecimal, so the record holds the model's bytes exactly. It is a plain list
the coordinator loop holds typed, shaped like the counts and for their reason, and it
is absent where the emission was UTF-8 as the SPU saw it, so every line written
before it reads unchanged. On the Native container the tokenizer replaces
before the SPU sees bytes and no mark is made, per that section, so there an
unmarked U+FFFD may be the tokenizer's.

**The engine and device blocks join the measurement 2026-11-11 and change nothing
here**, per `weaver-spu-Spec` sections 3.1 and 6 on the operator's ruling of that
date. They are the SPU's content inside the spliced measurement, so this crate learns
no member name, shapes nothing and adds no kind. The `load` event does not carry them,
because the coordinator loop authors it before the SPU starts. A line written before
them lacks the two members, which reads as those settings being unrecorded and never as
a default.

```graph
node: trace-splice-or-shape
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-splice-or-shape
```

**`model.field` is shaped here and not spliced, on the same test the
output meets.** Its members are a decode position, a vector of pairs, and an index,
all of them plain values the coordinator loop holds typed on their way through, so
shaping forces no transform and the splice rule's subject does not arise.
It is the record's first per-position kind, and the granularity is the
charter's rather than this document's election.

**The `load` event carries an `Elections` payload**, per the charter's
same-act edit, naming each diagnostic election of the load individually.
A boolean for the readout and the field's depth where it stands, absent
where it does not. **The shape refuses a profile name deliberately**:
a set named once drifts as members join it, and every record already
carrying that name becomes a record of something else without any event
saying so. Naming each election is what keeps a record's posture
recoverable from the record.

**The `load` event names its loop and its member**, as of 2026-09-03, per the charter's
section 3.1. `composer` is the loop that assembles the run's prompts: `binary` names the
worker that ran it, the coordinator loop's own name for itself. A diagnostic run
composes no loop and authors no `load`: its record opens with `replay.opened`
(`weaver-diagnostic-Spec` section 4). A run composed by a loop
admin found standing (`weaver-coordinator-Spec` section 2.5) writes the same `binary`, `file`
as the wire file's path as admin read it, `/etc/weaver/<agent>/loop/<name>.py`, and
`sha256` as the digest admin read and the loop's `hello` named, and no further member.
**`loops` names every laid loop**, from the operator contract's version 10 (several
loops, by name, `weaver-admin-Spec` section 4), written after `composer`: an array in
name order, each loop an object of `name`, `file`, `sha256` and `max_decodes` in that
order, as admin read them and the enter carried them. `composer` names the one the run
composes with, the loop `default` where it is laid, else the first by name. The member
is absent where no loop is laid, as on every diagnostic run, so a record written before
it reads the same. Weaver Web keys which loop ran on `sha256` and compares no path, and
its readers admit the new member (the planning seat's note of 2026-12-17). The serving
cutover's `LoadRecord` is unchanged and waits for that cutover.
The load is authored before the loop starts, so the digest written is the election's,
and a `hello` naming another refuses the load, which rolls back: a run that serves past
its enter carries the digest its `hello` named. The optional fields first carried the
historical file-loaded loop: its resolved path and the digest read at load. Retirement
of the Python worker on 2026-10-20 (#180) removes its execution path and preserves this
recorded shape. `state_member` is whether the state member's end arrived on the enter,
the coordinator loop's own knowledge and never a read of the deployment. `state_store`
is the store the member stands on, `StoreIdentity` by engine name, copied from the
enter's resolved election as of 2026-09-04 and written beside the member because the two
answer different questions, the election being what the deployment asked for and the
member whether an end arrived. Both ride the same `Elections` payload rather than a
second member on the event, because the payload is the record's declaration of its
posture and these are posture, and each is named individually for the drift reason
above. Historical file digests describe the file at load, not each crossing. They do not
certify later edits to a Python loop. No per-crossing Python provenance work is owed
after the retirement.

```graph
node: trace-load-names-its-loop-and-its-member
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-load-names-its-loop-and-its-member
```

**The `load` event names the run's turn-context election** until the code act that
retires it (`weaver-types-Spec` section 2, the operator's ruling of 2026-12-02 that
context management is the loop's). `turn_context` is `continuous` or `independent`,
copied from the enter's resolved election, and says only what the declaration
carried: no behaviour of the coordinator loop follows from it, and whether a turn stood
on the session's accumulation is read from the record's own `flush` events, each one a
flush the loop asked. It is posture and rides the `Elections` payload on
the drift reason above, written even where it is the default, so a record older than
this act lacks the member, which reads as the election being unrecoverable and never as
`continuous`. The coordinator loop authors what the enter carried and reads it from no
deployment. Enforced by perturbation-verified tests: each value renders by its spelling,
the default included, and a load authored through the enter names the enter's election.
Watched to fail when the member is skipped, when it is skipped where it is the default,
and when the load names `continuous` regardless of the enter.

**The `load` event names its lineage and its stack**, as of 2026-09-06, the lineage
reshaped on the operator's rulings of 2026-10-02 on #58, per the charter's section 3.1.
`lineage` is present where the load restores a save point and absent otherwise, never
null: `save_point` is the save point's digest, `run` and `sequence` the position it
covers, `turn` the last turn that run holds in it, `named_at_restore` whether the
operator named it through admin's `restore` verb rather than the inventory selecting the
latest published, on the operator's ruling of 2026-10-06 on #1 that there is no
operator-supplied save point (`operator_supplied` retired with A3.2), and `built_from`,
present only where the load plays on from a replay (`weaver-admin-operator-contract`
section 8.21.1), carries the source's session as `parent`, the run the cut falls in as
`run`, and the last turn that was fed as `through`. **It means a play-on and nothing
else**: a reader takes a `load` that has it as no part of the agent's own line of runs.
Another use would need another member. `reset` stands beside `lineage` and apart from
it, present only where the agent's last run did not end in a clean unload, whether or not a save point stands,
and carries that run as `prior_run` and the reason as admin resolved it,
`no-clean-unload` or, as of A3.2, `forced-unload` where the operator's `force-unload`
closed that run and its leave save point could not be taken. Both are copied from the
enter per `weaver-types-Spec` section 4 and never the save point's path, which the
coordinator loop does not hold. **`files` stands beside `lineage`**: the SHA-256 of the
list of the agent's files that the load lays, its format in `weaver-shell-con-Spec`
section 11, as the state member answered it at `restored`. It is there only where the
load restored a save point that names a list, and is never null. `stack` is the digests
of the organ binaries admin started and of the agent's SPU and the gate it hands the
worker to fork, keyed by the binary's name, sha256 hex, copied from the enter, so a
record is sufficient for its own conditions without a deposit beside it. Both ride the
`Elections` payload on the drift reason above, and a record older than this act lacks
the members, which reads as those facts being unrecoverable and never as a default.
Neither is read from the deployment: the coordinator loop authors what the enter
carried, as it authors the store's identity.

**The `load` event names what it landed that no save point held**, on the operator's
approval of 2026-12-29 (`weaver-state-Spec` section 3.1): `changes`,
`{"run":R,"count":N,"sequence":S}`, present only where the state member landed changes
from its changes file, never null. `run` and `sequence` are those of the last change
landed. `count` is of the whole file, which after two crashes in a row holds the changes
of two runs. They were landed over the save point that `lineage` names, and over an empty
store where the event carries no `lineage`: `changes` stands there too. The coordinator
loop copies the three from the member's `restored` answer, before the event is authored,
so no build lands a change and is silent on the record.

**The `load` event names shell-con's interpreter and tree**, on the operator's approval
of 2026-12-21, for `weaver-types-Spec` section 2's claim that the record names the
interpreter and the tree every `run_python` call of the run ran under. `shell_con` is
present only where the enter carries a shell-con grant that holds `python`, and absent
otherwise, a `write_file` elected alone included, never null: its
`interpreter` is the pinned interpreter's path and its `tree_sha256` the sha256 hex of
that interpreter's tree's manifest, both copied from the grant admin authored
(`weaver-gate-shell-con-contract` section 9) and read from no deployment, and named in
the record's snake_case. A path is not a binary's digest, so neither joins `stack`. It
rides the `Elections` payload by section 3's growth by addition, and a record older
than the approval lacks it, which reads as the fact being unrecoverable. A record of
the time when shell-con had its earlier name carries the same two facts as `runner`:
that member stays in the listing and no build writes it. Watched to
fail when the member is written without a grant, written null without one, or carries
a value other than the grant's.

**The `load` event declares the cause of every change to the agent**, as of 2026-10-03,
on the operator's rulings on #50 and #63, per the charter's section 3.1. **`boundary`
is no longer written.** It was sha256 hex of the agent's boundary file, `roles.toml`,
which retired with the trace door on the operator's approval of 2026-12-17: the record's
one reader on the agent's machine is the weaver-admin service, and no file of the
agent's names it (`weaver-admin-operator-contract` section 8.5). The member stays in
`Elections` as an `Option` skipped where absent, since a member is never retired
(section 3's growth by addition), so a record older than the approval still reads. Its
`boundary` is **marked boundary and never constitution** and joins neither the
declaration's digest nor the tuple. `cause` is who changed the agent, the uid sudo
reports and nothing else, which person asked being WeaverWeb's record and never this
one. It rides the `load` event, the `unload` event's `UnloadClose` where a leave asked,
beside `forced_by` where a force joined another account's leave, the worker's own unwind
after a fault carrying none, and a turn closed by the operator's stop or by the agent's
unload, where `Stopped` carries it, the stop's cause or the leave's, and every other
stop reason carries none. The coordinator loop authors all three from what admin handed
it, admin never writing this record. A read or a refusal changes nothing in the agent
and is admin's operations log's, never the trace's.

**The `load` event names its declaration by digest**, as of 2026-09-04 per issue #435,
per the charter's section 3.1: `declaration` is sha256 hex of the declaration's bytes
as admin read them at the inventory, copied from the enter and never a path, which
admin alone holds, riding the `Elections` payload on the drift reason above. **It names
no prompt**, on the operator's ruling of 2026-10-06 (#1): the system prompt is state,
not a file the load was given, so the record of which prompt was in force is the
turnless `message.system` event the coordinator loop authors in the `Seeding` run from
the enter's text, per `weaver-coordinator-Spec` section 6.1, the `recall` of the
identity ask at each load, which names the seated prompt by digest under the recall
clause below (#617), and the save point the load's `lineage` names, which carries the
prefix. The digest rides the recall and not this event because the coordinator loop
authors the load before it asks the member what to seat. A load authors no prefix, on
the operator's ruling of 2026-10-06 (later, #1) that a session's trace and the state it
loaded from are not tied together once the agent is unloaded. The `identity_file` digest
of #57 (2026-10-02) never reached a merged build and is not a member.

**A serving `load` names the queries held as rows**, on the operator's approval of
2026-12-28 (`state-management-spec-15` VB-QUERIES). `schema.queries` lists each row of
the agent's `queries` table in name order, as the state member proved it from the state
this load restored: its `name` and the `sha256` of its text, and `frame_sha256`, the
sha256 of its `frame`, absent where the row holds none. A changed frame changes what the
model reads and not the text, so it has a digest of its own. The list is an empty list
where the table holds no row. The member is absent where the schema declares no such
table, so that `load` is spelled as it was, and absent from a `Seeding` run's `load`,
which serves no query.

**The `load` event names the agent's schema**, on the operator's rulings of 2026-12-11
that the agent owns its schema and that a changed schema is a new agent
(`weaver-types-Spec` section 2.1). `schema` is `SchemaIdentity`: `sha256`, the sha256
hex of the schema file's bytes as laid, `version`, Weaver Web's number for it, and
`origin`, the producer's opaque string, each as the declaration's `[state-schema]`
names it and admin judged it against the laid bytes at the inventory, copied from the
enter and never read from the deployment. Every `load` this crate writes names it, a
serving and a `Seeding` run each standing under a declaration that binds a schema and
each standing a state member, since a declaration electing the store `none` refuses at
the parse (`weaver-types-Spec` section 2). It rides the `Elections` payload on the
drift reason above, so a record older than this act lacks the member, which reads as
the schema being unrecoverable from the record and never as none. **A rebuild counts
such a `load` as a schema of its own** (`weaver-state-Spec` section 3): a record mixing
it with loads that name a schema names more than one and is refused whole, and a record
whose loads name none anywhere is outside this act, since an agent made before it is
recreated (no old layout is carried forward, the operator's ruling of 2026-10-08). The
declaration's digest covers the `[state-schema]` text, and the member is named apart
because the record carries no declaration bytes, so a reader finds which schema stood,
and which template it came from, off the record alone. **The schema file's bytes are
not on the record**, and the preload door does not carry them in this act, so a rebuild
from the record reproduces the event and field rows and no declared table's, saying
that it rebuilt none (`weaver-state-Spec` section 3). Bringing the schema to the
preload seam is a later act's, with WeaverAnalysis.
Enforced by a perturbation-verified test: a load authored through an enter carrying a
schema names its three members, watched to fail when the member is dropped from the
shape and when a member is copied from anywhere but the enter.

**`elision` carries its coordinates and `flush` does not need to.** An
earlier draft of this section gave the elision `FlushCounts` on the reading
that the two operations report the same two facts. They do not. **A flush is
fully described by the count it leaves**, its outcome being a prefix, so
`resident_after` names the surviving sequence exactly. An elision removes an
interior, and two elisions with identical counts can remove different
positions and leave different sequences, so the counts alone say how much
went and never which.

**Without the span the record cannot support the replay this crate promises.**
Charter section 3.2 has a consumer reconstruct a context by replaying the
edits, and an edit that does not say where it fell is not replayable. So
`ElisionSpan` carries `from` and `to` beside the two counts, and the counts
stay because they are the SPU's own account of the outcome against the
coordinator loop's account of the ask, which is a disagreement worth being able to
see.

**`recall` records an answered ask on the state seam, the twenty-second kind**, on the
operator's ruling of 2026-09-26 under epic #690. The M1 run `m1-002` flushed at
sequence 255 and re-entered at 257, and the `recall(4)` between them decided what the
model's post-flush input was drawn from and left no event, so the record could not say
what the re-entry was built from (#673, item 2). **The account names the ask and the
identities of the events custody answered with, never their contents**: `ask` carries
the verb, `identity`, `recall` or `replay`, and `last_turns` where the ask was bounded,
and `returned` carries each event's `run`, `turn` where it has one, `sequence`, and
`kind`. **A partial answer lists every identity and a whole-session answer its bounds**:
a bounded recall is exactly the case where which events came back is the fact, so each
is named, and the replay port's answer is the source session from its first event to its
last, so `returned` names those two and `count` says how many answered, never a list as
long as the session. The contents are already in the record under those identities, and
a reader grouping by turn reads the turn from the account without a second lookup.

**The identity ask's recall names what the load seated, by digest**, on the operator's
ruling of 2026-11-18 (#617) that what a load writes names the prompt it seated. Beside
`ask` and `returned`, the `recall` of the `identity` verb carries `seated`: one sha256
hex per message the open seats, in seating order, each taken over the UTF-8 bytes of
that message's text blocks joined in order, which is the text the model family renders
for the message. A prompt the `Seeding` run entered is one message of one text block, so
its entry is the sha256 of the prompt's text, which a party holding the text, the
console among them, computes without the record. **`seated` names no content**: a digest
is not the text, so the account still never carries what custody answered. The
coordinator loop takes it from the messages the open is built from, per
`weaver-coordinator-Spec` section 6.1, which says how a reader tells nothing seated from
a recall lost. The `recall` and `replay` verbs carry no `seated`, since their answers
feed a turn and never the open's prefix. **On a current record the member is absent only
where the answer did not parse into messages**, and the enter's `refusal` follows the
recall, nothing having been seated. A record older than #617 lacks the member with no
such refusal, which reads as the digest being unrecoverable from the recall, never as
nothing seated. `seated` crosses the tee only where an election names it, and the
diagnostic election of `weaver-analysis-Spec` section 3 names `ask`, `returned` and
`count`, unchanged by this clause.

**The coordinator loop authors one for every answered ask that returns events, before
the answer reaches its consumer**, per `weaver-coordinator-Spec` section 6: the seat's
recall port, the seat's replay port, and the enter's identity ask, one kind and the verb
naming which, the enter's recall under a restoring load retiring with the record restore
on the operator's rulings of 2026-10-02 on #58. The replay's ask is recorded by the
seat that made it and not inferred from `replay.identity`, which is the loop's finding
about the holdings rather than the seam's answer. **Under a diagnostic binding the enter
records nothing**, as it records no load and no prefix there: that record opens with
`replay.opened`, per `weaver-diagnostic-Spec` section 4, and the ask that feeds the
model is the replay port's, recorded inside the bracket. It is authored on the
announce-after-record rule the flush follows, so a loop or an open never builds from an
answer the record does not hold. **An enter's recall belongs to no turn**:
the enter's asks precede the first turn. **A loop's recall carries its pass's turn**
since the operator's ruling of 2026-12-02, as a loop's flush does (the clause on
`flush` and `recall` below).
**Only an answered ask is a recall.** A seam that refused or died answered nothing, and
that fact is the `refusal` event's or the fault's under the rule that what a seam
refused is in the record, so the kind never carries an empty account standing for a
miss. The grants ask returns a surface and no events and is not a recall.

**A recall the recorder will not take at the enter is a fault and not a refused
enter**, the miss accounting the seated prefix already runs on, named
`identity_prefix_unrecorded` with `recall-unrecorded` as the miss. **That fault stops
the run certifying**, as of 2026-09-26: the diagnostic replay's identity step refuses a
source whose holdings carry an `identity_prefix_unrecorded` fault, per
`diagnostic-replay-loop` section 2, the analysis crate's diagnostic election carrying a
fault's case so the fault reaches the holdings at all. **A seat's recall missing after
a flush stops it too**: on a record carrying the kind, the same step refuses a source
whose post-flush request has no recall of the `recall` verb before it, per the same
section.

```graph
node: trace-recall-records-the-ask-and-its-identities
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-recall-records-the-ask-and-its-identities
```

**`ClassifyOutcome` becomes `ClassifyScored` and stops being an enum.** It
held two variants and one of them, the free-form `Refused { refusal: String
}`, moved to the `refusal` kind on 2026-08-22. **What is left is one shape
and takes a struct**, because a single-variant enum kept against a second
that may come is a reserved slot for a reader that does not exist, which
this corpus refuses. A second outcome arriving later brings its own shape in
the act that adds it.

**The kind-to-payload mapping is unchanged in its counts.** One disposition
retires and one arrives in the same act, `ClassifyOutcome` for
`ClassifyScored`, so the counts held at twenty-one kinds and sixteen dispositions. A
refused classify authors no `classify.output` at all.

**`refusal` splices where `elision` and the flush shape**, which is the
custody line rather than an inconsistency: a refusal is the refusing party's
account and this crate carries an organ's account opaque, exactly as it
carries `fault`. The counts on an elision are this crate's to shape because
the coordinator loop holds them as plain values on the way through. A refusal's case
set is four seam vocabularies wide and grows with the seams, and declaring
it here would make this crate depend on what it must not depend on and
version what it does not own.

**`StopReason` gains `Unload`, and the tool outcome's `by` gains `unload` and `fault`**,
with the lifecycle act (2026-10-09), `fault` closing a call the gate's death left
unanswered, which the coordinator loop synthesizes and which reads outcome
indeterminate, never re-run automatically, unlike an unload's (`weaver-admin-Spec`
section 3, the organ-death table, and Codex on #109, round 38), so the record names an
unload's interruption and not only that something stopped the turn. **A turn that
finished closes `Clean`** during a graceful unload as at any other time
(`weaver-admin-Spec` section 3, S4 x turn closes), and **only a turn the unload ended
closes `Stopped { reason: unload, cause }`** with the leave's cause: a forced leave's
cancelled turn (the forced unload), and a graceful leave's turn that closed without a
tool return the drain blocked (S4 x tool return). That call completes interrupted,
`by: unload` in the `tool.call.completed` outcome per `weaver-types-Spec` section 4.1,
the gate's answer to the coordinator loop's `ToolInterrupt`, as does a call the
wind-down asked for, which is never sent and which the coordinator loop completes in its
own word (S5 x tool return), so the call reads as never finished and re-runnable after
the reload. A result that crossed the interrupt stands as the call's outcome, completed
and never re-runnable: the first outcome wins, and only a call the interrupt actually
ended reads `by: unload`. Two values on members that stand, `reason` on the close and
`by` on the outcome, rather than a new member, because each already says what ended its
thing. The value is `unload` rather than the stop's `directive`, because a re-run after
the reload is owed to an unload's interruption and not to an operator's stop.
**`StopReason` gains `Refused`**, per the charter's same-act edit. It is a satellite by
section 12 and its variants are not enumerated here, but the addition is the charter's
rather than a naming choice: a close that cannot say a refusal ended the turn says
something else instead. **`StopReason` gains `Loop`**, on the operator's answer of
2026-12-02 to the survey's first choice: the loop refused its pass
(`weaver-coordinator-loop-contract` section 4), or the pass broke, in which case a
`fault` of the case `loop_broken`, carrying the break's reason line, stands directly
before the close (`weaver-types-Spec` section 4, `FaultCase::LoopBroken`), which is
`Stopped { reason: loop }`, or the halt's close where the pass had halted. Both keep
service, and the fault before the close is what tells them apart. **The run goes on
after `loop_broken`**, on the operator's approval of 2026-12-28: a fresh copy of the
loop is started, with no second `load` and no `unload`. Under a held leave none is
started, and the leave's own events follow. The same case stands turnless where the loop
is found broken between two turns, and a fresh copy that did not start is the turnless
`loop_not_started`, after which the run stands without a loop until a later message
starts one. A loop that does not start at a load is the same fault, before the load's
`refusal`. **`StopReason` gains `Held`**, on the loop contract's version 7
(`weaver-coordinator-loop-contract` section 2.5): a pass a hold ended without a release
closes `Stopped { reason: held }`, and the `turn.path` `refused` before it names the
cause. **Specified, not yet built:** no build closes a turn `held`; it arrives with the
code act of the loop contract's version 7 (the same section 2.5). **`StopReason` gains
`Capped`**, on the planning seat's answer of 2026-12-28: the loop asked past its decode
cap and gave the pass no reply (`weaver-coordinator-loop-contract` section 2.2), so the
turn closes `Stopped { reason: capped }`. The `loop.ask` whose value is `{"capped": n}`,
before the close, names the cap, and no `fault` stands: the loop broke nothing. **A
decode naming an adapter by string halts `refused`** until the SPU holds a declared
adapter set and switches per generation, on the planning seat's decision of 2026-12-03:
the coordinator loop turns the name away without asking the SPU, so the halt stands in
that decode's `loop.ask` and in the close `Stopped { reason: refused }`, and no
`refusal` event is authored, no seam having refused an ask.

**A clean close names its reply**, on the operator's answer of 2026-12-02 to the
survey's third choice: `reply` is `null` where the loop ended its pass with no reply
(the world's `ended` close), `{"decode": n}` where it named the pass's nth decode, whose
text is on the record already as that decode's `message.assistant`, and
`{"text_sha256": "<hex>"}` where it named its own text, the digest over the text's UTF-8
bytes. **The loop's own text stands beside its digest as `reply_text`**, on the
operator's ruling of 2026-12-28, which takes the place of that answer's digest alone: a
reader of the record holds no copy of what the dialer received, so without the text a
conversation could not be read back whole. The member is a string beside `reply`, and
stands only where `reply` is a `text_sha256`. A decode's text stands already as its
message. **It is written whole or not at all:** where its JSON spelling, quotes
included, passes `REPLY_TEXT_BOUND`, 61440 bytes, a `state.write` value's bound for that
value's reason, the member is absent and the digest alone stands. A reader that finds a
`text_sha256` and no `reply_text` therefore holds a longer text's close, or one of a
record written before the member, which stays valid. The dialer receives the text whole
in every case. Loop 0's wind-down turn closes
`Clean` with `reply` `null`.

**`consult.request` and `consult.output` are the record of one consult**
(`weaver-coordinator-loop-contract` row 19), authored by the coordinator loop under
`spu_decoder` inside the pass's turn, both when the generation closes, request first.
`consult.request` is `{"name", "request"}`: the further model's name, and its SPU's own
request block spliced verbatim as `model.request`'s payload is, so it holds the rendered
messages, the sampling and the seed. `consult.output` is `{"name", "emission", "finish",
"resident", "capacity", "measurement"}`, with `invalid_utf8` as `model.output` has it
and `measurement` spliced verbatim. A consult the SPU refuses, or that is lost, has
neither: `refusal` or `fault` stands, and the `loop.ask` names the ask. **Neither is a
message**, so nothing of a consult reaches the context, the loop's recall or a rule that
reads messages.

**`loop.ask` is the record of one answered ask**, authored by the coordinator loop
inside the pass's turn after the ask's port authored its own events and before the
`return` is sent (`weaver-coordinator-loop-contract` section 2.2). `ask` is the ask's
name, `tag` the loop's tag, `arguments` the ask's arguments as the relay parsed them,
rendered canonically, and the value is one of two forms: `value`, the value returned
rendered canonically, where the event's line stays within the recorder's line bound,
else `value_sha256` and `value_bytes`, the digest and byte length of that rendering, so
a large recall or a long generation is named and not copied (the generation's text
stands whole on its `message.assistant`). Exactly one form is present. **The arguments
take the same two forms** (CodeRabbit on #716): `arguments`, rendered canonically, where
the line stays within the bound with the value already in whichever form it takes, else
`arguments_sha256` and `arguments_bytes`, so a `decode` whose delta is near its 8 MiB
bound is named and not copied. Where that decode ran a generation, the delta stands
whole on its `model.request`. A decode answered from a halt runs none and authors no
`model.request`, so its digested arguments are then all the record keeps of that delta:
the digest and the length, not the text. The value gives way first: the arguments take
the digest form only where the line still passes the bound with the value digested.
Exactly one form of each is present. **A `translate` ask's record carries
`translate_ns`**, the adapter decode's time, and **a `script` ask's carries
`script_ns`**, the script's own time (`weaver-coordinator-loop-contract` section 2.5). Both
are absent on every other `loop.ask`, never cross to the loop, and a replay sets them
aside (that contract's section 6, step 1). **Specified, not yet built:** no build writes
`translate_ns` or `script_ns`; they arrive with the `translate` and `script` asks, in
the code act of the loop contract's version 7 (its section 2.5). **The line bound is
`LOOP_ASK_LINE_BOUND`, 1 MiB (1048576 bytes)**, a constant of this crate beside the
kind, over the whole rendered `loop.ask` line with its newline, on the planning seat's
word of 2026-12-03: it matches the state member's 1 MiB answer line, keeps a turn's text
and an ordinary generation whole, and stays far under the tee's 8 MiB frame, though a
line past the tee socket's send buffer, 212,992 bytes by default, loses the tee where an
election carries its paths (`weaver-coordinator-loop-contract` section 2.2). It bounds
`loop.ask` alone, and the recorder refuses a `loop.ask` line past it before the line
takes a sequence. `end` and `refuse` author none. The event requires a turn: the
recorder refuses one without. **It crosses the state tee by the election, as any kind
does, and has no floor** (section 11): a deployment that elects no `loop.ask` paths tees
its envelope alone, so no ask's value reaches state through this kind. A state write's
value reaches state on a record of its own, `state.write`, below.

**`state.write` is the record of one value a loop wrote into state**, on the planning
seat's acceptance of 2026-12-03 of act 4's plan (`weaver-coordinator-loop-contract` version
3, section 2.2). The coordinator loop authors it from the write port, inside the pass's
turn and before the write's `loop.ask`. `key` is the loop's key, a string of 1 to 255
bytes, and `value` is the written value spliced as its spelling, the loop contract's
compact form, never `null`. **Its bound is `STATE_WRITE_VALUE_BOUND`, 61440 bytes of the
value's spelling**, a constant of this crate beside `LOOP_ASK_LINE_BOUND`, set so the
value crosses every line on its path whole, the tee's nonblocking socket the tightest,
its distillate kept under a third of the default send buffer (the loop contract's
arithmetic, section 2.2). The recorder refuses a `state.write` whose value passes the
bound, or whose key is empty or past 255 bytes, before the line takes a sequence, so the
record holds no write the member could not hold whole. **It has no digest form.** The
event requires a turn, and the recorder refuses one without, **save in a `Seeding`
run**, on the operator's ruling of 2026-12-10, whose pick on the hub reads "Admin's seed
writes each entry as a write event in its one run and publishes the save point": there
the coordinator loop authors one turnless `state.write` for each of the install's named
entries, after the run's turnless `message.system` (`weaver-coordinator-Spec` section
6.1), and the recorder admits it turnless in that run alone: the coordinator loop
receives the run's recorder with `TurnlessWrites::Admitted` under the `Seeding`
binding's prompt and state forms, `TurnlessWrites::Tables` under its tables form, and
`TurnlessWrites::Refused` under every other (section 5), and the turn rule reads that
and nothing in the event. **An install in a series authors the same event**, on the
operator's approval of 2026-12-24 (`weaver-admin-Spec` section 4.1): one turnless
`state.write` for each of at most 8192 entries, each carrying its value whole, with no
kind, no member and no digest form added for it. What an install of that size asks of
the queue and of the feed is stated there. **An
install's writes are marked by where they stand**, with no kind or member of their own:
a turnless `state.write` stands only in a `Seeding` run, and a loop's always stands in a
turn beside its `loop.ask`. **A prompt-form or state-form `Seeding` run's `load` carries
no `lineage`**, since such an install restores no save point, and a rebuild follows the
lineage the record names (`weaver-state-Spec` section 3), so an install's replacement of
all of state stands on the record with no kind of its own. **A tables-form `Seeding`
run's `load` names the save point it restored as `lineage`**, spelled as a serving
load's, since that install restores the save point the next load would seat and keeps
everything in it but the tables of `state-management-spec-15` section 8
(`weaver-admin-operator-contract` section 8.18). So a rebuild through it holds that save
point's holdings, then the run's `state.clear` and its writes, and keeps every other
row, entry and event, and the prompt, as the install does.

**A `state.write` crosses the state tee whole under every election**
(section 11): it is the one kind a loop's ask authors whose payload reaches state
whatever the operator elected, so a loop's write reaches the store wherever a tee
stands and takes it, and no other ask's value does. The write's `loop.ask` names the
same key and value in its arguments, whole by the same bound, and its value is the
port's `true` or `false`.

**A `state.write` names the origin of what it holds**, as `origin`, on the operator's
ruling of 2026-12-14 that the coordinator loop sets the origin on every state row
(`state-management-spec-15` VB-ORIGIN). The spellings are TRACE-ENVELOPE's six
(`weaver-trace-Spec-amendment`): `operator`, `external`, `model`, `loop`, `tool` and
`runtime`. A seventh mark, `filter`, is a trace filter rule's row's alone
(`state-management-spec-16` TF-ROW): the state member fills it on the rows a rule
copies, and no record carries it, so the spellings a record carries stay these six.
Before the foundation cutover the envelope carries no origin, so the payload
carries it. Every `state.write` the coordinator loop authors from the act that builds
`state-management-spec-15` on carries it. **Specified, not yet built:** no build writes
`origin` or `derived_from` on a `state.write`, and the recorder refuses none for lacking
`origin`; they arrive with the code child that builds VB-ORIGIN
(`state-management-spec-15` section 11). **A write's origin is what produced its
content, by the lineage rule** of the operator's ruling of 2026-12-16
(`state-management-spec-15` VB-ORIGIN). A gate input is `external` or `operator` and
keeps that mark wherever it is stored. An item a process made from another is marked by
that process (`model` for the STE translator's rendering, `loop`, `tool` or `runtime`),
and only a verbatim copy keeps its source's mark. An install's turnless write carries
`operator`. The coordinator loop computes every mark, and the loop names none. **A
derived item or a copy names its sources as `derived_from`**: the records that carried
them, one or more, each a `SourceRef` of its run and its sequence, so a source in an
earlier run (a write of an earlier load, an install's turnless write) is named the same
way. A declared table's row carries no record sequence, so an item made from a row names
the record that handed the row to the process, and the row's own link is its stored
`origin`. It is absent on an original, which has no source, and on every record written
before the act that builds `state-management-spec-15`. The recorder holds its own run
alone, so its check is within the run: it refuses a `SourceRef` naming the line's own
run at a sequence at or above the line's own, or the line's own run's references out of
record order, before the line takes a sequence. `state.append` carries `origin` and
`derived_from` by the same rule. Whether a loop's write or a script's output is a copy
or derived is judged by comparing bytes with what the coordinator loop handed the
process (VB-ORIGIN). From that act on, the recorder refuses a `state.write` without
`origin` before the line takes a sequence, from the code child that makes the
coordinator loop write it (`state-management-spec-15` section 11). `origin` is absent on
every record written before that act, and the absence means only that the origin was not
recorded. A reader that needs an origin for such a write takes the least trusted,
`external`, as VB-ORIGIN takes the least trusted part. **Both cross the tee as the
write's other members do**, as pairs of the floor below (section 11). The member keeps
both with the write's event row, so a save point holds them and a restore brings them
back (`weaver-state-Spec` section 4, in that act). At the cutover the envelope's
`origin` carries the same value, `derived_from` stays in the payload, and the payload's
`origin` stays beside the envelope's, since a member is never retired (section 3's
growth by addition). The cutover's whole envelope copy (TRACE-COPY's `source_envelope`)
carries its `channel` too.

**A read's `loop.ask` names the write it answered**, on the operator's ruling of
2026-12-09 that state records the order it admits writes in, "and replay reads it back
instead of rerunning the race." Where the member answered a write, the event carries
`written`, beside the value: the chosen write's `run` and `sequence`, which name its
`state.write` on the record, and `landed`, its place in the landing order of the
holdings the member read it from (`weaver-coordinator-state-contract` section 2). **A
`change_state` ask carries `written` too**, wherever a record of its change stands,
landed, refused at its landing or not known: the `run` and `sequence` of that
`state.append`, `state.change` or `state.remove`, and no `landed`, which only a read's
holds. So a reader pairs each change with what came of it. It is absent on every other
`loop.ask`, a change refused before its record, a read that found nothing or that the
member did not answer included, and absent on every read recorded before this act, which
carries no landing ordinal. `written` stays whole in either form of the value, and the
line bound counts it (`weaver-coordinator-loop-contract` section 2.2).

**A query's `loop.ask` carries its answer whole**, on the operator's ruling of
2026-12-02 that each ask writes an event with its name and what it returned, so a replay
answers the query from the record and runs nothing (`weaver-coordinator-loop-contract`
version 5, section 2.2). `arguments` are `name` and `params` as the relay parsed them,
and the value is the one the relay answered the loop: `null`, the member's refusal, or
the columns, the rows, `more` and any `frame`, a halted pass's query recording `null`.
**Where the member named the answer's mark** (`weaver-state-Spec` section 4, a query
that reads a table taking appends or rules, or the store's `part`), the payload carries
it as `origin`, so a replay gives the answer the same origin without running the query.
**An answer marked `filter` is recorded `external`**, the next mark toward the least
trusted, since no record carries `filter` (`state.write` above): both follow the query's
`translate_returns` switch (`state-management-spec-15` VB-ORIGIN), so a replay treats
the answer as the run did, and the rows' own `origin` column, which such a query must
select, still reads `filter` in the value. The `loop.ask` is authored before the return
is sent, as for every ask, so the record holds the answer as the relay answered it and
never says the loop read it. Where the pass breaks after it, the `fault` of the case
`loop_broken` before the close (`StopReason::Loop` above) says that it broke, with the
reason line the relay met. The answer's spelling is at most `QUERY_ANSWER_BOUND`, 65280
bytes, and the spelling of `params` at most `QUERY_PARAMS_BOUND`, 4096 bytes, so the
payload is at most 69,544 bytes with `origin` and the value stays whole: the line bound
is checked as for every `loop.ask`, and the loop contract's table states the room it
leaves the envelope. A query authors no other event, and its `loop.ask` carries no
`written`.

**`admin.act` records one act admin ran on the agent, the twenty-ninth kind**, on the
operator's word of 2026-12-11 that every admin act on an agent writes a timed record to
that agent's trace, so an operator sees how long each act took. **Admin composes it and
the coordinator loop authors it.** Admin ends each act by queuing its record in the
agent's territory, and each serving or `Seeding` enter hands the oldest queued records,
at most 256 that pass the floor's judgment, to the worker in a sealed memfd
(`weaver-admin-Spec` section 8, `weaver-admin-coordinator-contract` section 3). The
coordinator loop authors one `admin.act` per record, in the queue's order, directly
after the run's `load`, each turnless, `subsystem` `admin` and `causal_parent` the
`load`'s sequence. **The coordinator loop stays the single writer**
(`weaver-coordinator-PRD` section 2): admin hands these records as it hands the `cause`
of every load and unload, writes no line of the record, and links no crate of this one.
**An act lands on the record at a later load**, never within its own act: an act's end
falls outside every run's bracket for every verb that ends a run, and most acts stand no
run at all, so the next `load` is the first place a record can stand without a second
writer. That is usually the next load, and a later one where more than 256 records wait
ahead of it. A record is handed at least once and never dropped unwritten, so it can
stand twice where a load wrote it and did not answer `Ready`
(`weaver-admin-coordinator-contract` section 3). A queued line that fails the floor's
judgment is never handed: admin logs it `unhandled` and drops it. The service's answer
and the act's `admin.log` line carry the time at once (`weaver-admin-operator-contract`
section 8.15, `weaver-admin-Spec` section 8). **The event stands only in a run that
authors `load`**, the serving and `Seeding` bindings. A diagnostic run authors no `load`
and is handed no queue, so the records wait for the next serving or seeding load.

**One event per act, never an opened and a closed pair.** A pair would put the opening
in one run and the close in another for every act that stands or ends a run, and a crash
between them would leave an opening with no close. One record carries the whole act,
written once the act has ended, so a reader holds the act's two ends together or holds
neither. An act whose admin dies before its end queues nothing, as it writes no final
`admin.log` line.

**Its members** are the floor's `AdminActRecord`'s (`weaver-types-Spec` section 4.2),
which admin composes and the coordinator loop judges, both linking the floor, each the
act's as admin saw it:

- `act`, 16 lowercase hexadecimal characters admin draws from the operating system's
  randomness at the act's start, the same on the act's `admin.log` line, so the two
  records of one act join. A record that stands twice is told by its `act`.
- `verb`, the verb as admin's command line names it, and `command`, the fixed command
  line the grant names, `weaver-admin <verb> <agent>`, as `admin.log` spells it.
- `uid`, the uid sudo reported, or 0 at a root shell: the act's cause, as the `cause` of
  `load` and `unload` names it. **No principal**: which person asked is the service's
  and Weaver Web's record and never the agent's (`weaver-admin-operator-contract`
  section 8.4).
- `inputs`, what the act read that decided it, each by `name`, `sha256` and `bytes` and
  never by value: `stdin` for a frame the verb read on standard input (an
  `install-loop`'s wire file, an `install-state`'s prompt or state form, a
  `lay-schema`'s schema file, a `gate-adopt`'s config, a `restore`'s name), or for an
  `install-state`'s series the sha256 of its frames' bytes in their order and their sum,
  named only where every frame agreed with its line and the frames with the series'
  first line (`weaver-admin-Spec` section 4.1), `declaration` for `agent.toml` as the
  inventory read it. Absent where the act read neither. A record older than the
  operator's approval of 2026-12-17 may name `boundary`, the retired boundary file
  `roles.toml`. A further name is an amendment of this clause.
- `answer`, the lifecycle answer's `kind` where the act answered (`loaded`,
  `state_seeded`, ...), or `refused`, the lifecycle refusal's word where it refused,
  exactly one of the two.
- `run`, the run reference the act stood (a `load`'s or an `install-state`'s run) or
  directed (an `unload`'s, a `force-unload`'s, a `stop`'s or a `save-point`'s), absent
  where it touched none. This is how the act relates to the run it started: the record names
  that run, while the envelope's `causal_parent` names the `load` of the run that
  carried it.
- `save_point`, the name of the save point the act published or named, an
  `install-state`'s, an `unload`'s, a `save-point`'s or a `restore`'s, absent where it
  touched none.
- `started_wall_ms` and `ended_wall_ms`, the act's start and end on the wall clock in
  milliseconds since the epoch, and `started_monotonic_ns` and `ended_monotonic_ns`, the
  same two on the kernel's monotonic clock in nanoseconds, as decimal strings by this
  section's rule for large integers. **The monotonic pair is the kernel's own reading,
  not the run's origin**: it compares only with readings of the same boot, so `boot`
  carries the kernel's boot identifier as the kernel spells it, and a reader takes the
  act's duration as the difference of the monotonic pair, which a wall-clock step cannot
  move.

**Its bound is 4096 bytes of the record's compact spelling**, so 256 handed records fit
the enter's memfd bound of 1,048,832 bytes (`weaver-admin-coordinator-contract` section 3)
and no record is ever digested. The coordinator loop judges each record against the
floor's shape before it submits it (`weaver-coordinator-Spec` section 6.1), and the
recorder refuses an `admin.act` past the bound or carrying a turn before the line takes
a sequence. **The envelope's two stamps are the authoring's, never the act's**: they say
when the coordinator loop authored the record at a later load, and the payload's four
say when the act ran.

**Readers meet it as any added kind** (section 3's growth by addition). WeaverAnalysis's
semantic readers skip a kind they do not know and its reconstruction keeps it raw
(`weaver-analysis-Spec` section 2, this tree's copy), and no `admin.act` precedes `load`,
so its first-event rule still finds `load` first. **It never crosses the tee into
state, whatever the election**, as `save_point` does not, and `distill` refuses the kind
before the election is consulted: it is admin's record of the agent, which the agent's
loop must never read back through a holding, a `shape` or a `recall`, since the agent
cannot reach its own record (`weaver-coordinator-state-contract` section 3). **It stays outside replay
equality whole**: it records admin's acts around a run, which differ between any two
runs as the clocks do, so the replay identity sets every `admin.act` event aside
(`weaver-coordinator-loop-contract` section 6, step 1).

**The turn's path and its matches take four kinds**, on the operator's approval of
2026-12-15 of `state-management-spec-15` and its rulings of 2026-12-16. That Spec's
VB-LOOP and VB-MATCH say what each state means, and this section says how the record
spells it. All four are the coordinator loop's, `subsystem` `coordinator`, as
`state.write` is. `state.clear`, `state.append` and `state.filtered` (below) are state
records, as `state.write` is. None is in the
diagnostic vocabulary until `weaver-diagnostic-Spec` section 3.2 names it, as
`model.context` is not. `state.clear`, `state.append` and every `turn.path` are written
into the record before the act they name takes effect. A `match` is written when the
match has ended, since it records how it ended.

**`turn.path` records one state of a turn's path, the thirty-first kind.**
**Specified, not yet built:** no build writes this kind; it arrives with the code act
of the loop contract's version 7 (`weaver-coordinator-loop-contract` section 2.5). Its
payload is `TurnPath`, tagged by `state`. One kind carries every state, because a reader
follows a turn by its turn and its sequence and needs no second key. Each state but one
is turned:

- `untranslated`: the adapter could not put the text of a loop's `translate` ask into
  STE, or reached its token bound. It carries `tag`, the ask's tag, and its `loop.ask`
  follows it. A loop that asks the person to rephrase does so in its reply. The record
  is what an application counts (VB-LOOP).
- `held`: a loop's `tripwire` or `hold` ask holds the turn (VB-TRIPWIRE). It carries
  `by`, `tripwire` or `hold`, and `risky`, each `risky_words` row that fired, as `word`
  and `risky_verb`, in the table's key order, empty for a `hold`. For a `tripwire` it
  carries `english`, the text the tripwire read, and `ste` where it read that text
  beside a translation. A `hold` carries neither. It also carries `hold_ms`, the setting
  it ran under. It carries the deadline twice. `deadline_ns` is the coordinator loop's
  monotonic clock reading at which the hold ends unanswered: the envelope's
  `monotonic_ns` plus `hold_ms` times 1000000, both in nanoseconds, on the coordinator
  loop's clock (`state-management-spec-09` CLOCK). It is the deadline the coordinator
  loop keeps. `deadline_wall_ms` is the envelope's `wall_ms` plus `hold_ms`, a wall time
  in milliseconds and approximate, since the wall clock may step. It is the time a
  caller shows (`weaver-admin-operator-contract` section 8.17), and it ends nothing.
- `released`: a person's release, so the held ask returns to the loop. It carries
  `line`, the root line the answer came by (`release-turn`), and `uid`, the uid sudo
  reported for it (`weaver-admin-operator-contract` section 2).
- `refused`: the hold's end with no release. It carries `cause`: `person`, `hold_ms`,
  `unload`, `stop` or `fault`. `line` (`refuse-turn`) and `uid` stand only for
  `person`. It is written before the turn's close for `stop` and `fault`, and before
  the leave goes on for `unload` (`weaver-admin-operator-contract` section 8.17).
- `withheld`: a `stop` withheld the answer, so the gate released nothing at the pass's
  end. It carries `by`, the row that stopped it: a behaviour row as `side`, `verb` and
  `noun_kind`, or a supervisory rule as `id`. Its `causal_parent` is that row's `match`.
  Where two stop rows fire in one turn, `by` names the first, the `acted` match of the
  lower sequence, and every other stands as its own `acted` match whose `action_kind` is
  `stop`.
- `answer_dropped`: a late answer an unload dropped before any pass's `carried` took
  it (VB-LOOP). It is the one **turnless** state, since no turn stands when an unload
  drops it. It names the answer's turn as `of_turn` and its `match` as `of_sequence`,
  and it stands before the run's `save_point` and `unload`.

**Between a turn's `held` and the hold's end, the turn authors nothing of its own**,
since nothing runs while it is held. Three run-level records may stand there: a `fault`
the hold's `refused` then names by `causal_parent`, the recorder's own pressure `fault`,
and `conversation.set` where admin's `set-conversation` reaches the worker during the
hold (`weaver-admin-coordinator-contract` section 3). That one is turnless and carries no
turn, since a channel's setting is not the held turn's and holds from that channel's
next `turn.started`. The operator's stop is not a record of its own. The `refused` that
names `stop` is its record, and admin's `admin.act` for it comes at the next load. So a
reader finds every held turn's end as its next `turn.path`, or finds no end where the
worker died. A reader of the trace alone then has the next run's `load`, whose `reset`
names the died run as `prior_run` (above). A caller of the service has as well a `show`
that answers `Unloaded` (`weaver-admin-operator-contract` section 8.17).

**`match` records one match, once, at its end, the thirty-second kind.**
**Specified, not yet built:** no build writes this kind; it arrives with the `lookup`
ask, in the code act of the loop contract's version 7 (`weaver-coordinator-loop-contract`
section 2.5). Its payload is `Match`. `state` says how the match ended: `no_match`,
`failed`, `stopped` or `acted`.
These are VB-MATCH's NoMatch, Failed and Stopped, and an Acted match whose action ended.
**An `acted` match is recorded when its action ends, before the lookup on the action's
answer**, so the children's `parent` and a `state_output` pass's `answer_of` name a
record that already stands. A match never ends in two records, because its states before
the end leave nothing a reader needs that the end does not hold. It is turned. Its
members:

- **The pass:** `side` (`gate_input`, `model_output`, `state_output` or `supervisory`),
  and for a `state_output` pass, `answer_of`, the sequence of the `acted` match whose
  answer the pass read. A `state_output` pass is always a chained one, so `answer_of`
  equals `parent`. It stands apart so a reader keys on the pass without reading the
  chain, and the recorder refuses a `state_output` match without `answer_of` or where
  the two differ.
- **The pass's text, once per pass:** `text`, on the pass's first `match` record and on
  no other. It is at most `STATE_WRITE_VALUE_BOUND`, 61440 bytes. The coordinator loop
  cuts a longer text at the last character boundary within the bound and writes the
  whole text's length as `text_bytes`, absent where nothing was cut. The recorder
  refuses a `text` past the bound before the line takes a sequence, as a second wall. It
  is the text the pass read: for `gate_input` and `model_output`, the `text` its
  `lookup` ask handed it; the action's answer for `state_output`; and the text the
  rule read for `supervisory`. **An answer whose external tool or named query translates
  returns** (a named query's where the answer is marked `external`) keeps the answer
  as it was returned in `text`, and the lookup reads its `translation`, on the same
  record: the STE (`{"ste": ...}`, under the same bound and cut as `text`), or
  `"untranslated"`, with `translate_ns`, the adapter decode's time
  (`state-management-spec-15` VB-TOOLS). Both are absent on every other record. Every
  pass writes at least one record, a `no_match` with no `pair` where the text held none,
  so a reader can show why a pair matched or why a pass found none. A `held` record's
  `ste`, where the tripwire read one, is the STE of the `translate` ask its `tripwire`
  ask named.
- **The pair's place:** `at`, the pair's place in its text's queue, from 0 (VB-QUEUE),
  and `pair` (`verb`, the `noun` as found, and its `noun_kind`), absent where the text
  held no pair, whose one `no_match` record has `at` 0. A supervisory match has no pair
  and `at` 0: each rule that fires is one match, and a supervisory pass where no rule
  fires writes one `no_match` with no `row`.
- **The chain:** `hop`, 0 for a side's own pass and the parent's hop plus 1 for a
  chained one, and `parent`, the parent match's sequence, absent at hop 0.
- **The row:** `row` as in `withheld`, then `action_kind` and `action` as the row
  names them. All three are absent for `no_match`. An `acted` match whose action was a
  save names its `state.write` by `causal_parent`, and one whose action was an append
  its `state.append`, as the `save_refused` and `append_refused` matches do, so a reader
  tells a landed save or append by its match.
- **A Stopped match's bound:** `bound`, its `name` (`hop_budget`, `turn_actions`,
  `turn_bytes`, `turn_internal_ms` or `repeat`) and the `value` it would have passed.
  For `turn_internal_ms` the value is an elapsed time, and a replay sets it aside
  (`weaver-coordinator-loop-contract` section 6, step 1).
  For `repeat`, `earlier` names the match that already ran the action with the same
  arguments (VB-BUDGET).
- **A Failed match's cause:** `cause`: `timeout`, `digest`, `statement_bound`,
  `save_refused`, `append_refused`, `append_unanswered`, `value_bound` or `unresolved`
  (VB-MATCH's Failed row). The member's three refusals of an append (`landing-refused`,
  `unknown-append` and `no-record`, `weaver-coordinator-state-contract` section 2) are each
  `append_refused`, since none of them leaves the row standing. **`append_unanswered`**
  is an append whose outcome the member did not answer inside two seconds, or whose
  seam was dead: the row may stand, so the record does not say it was refused.
  `value_bound` is a save or an append whose spelled value or values pass 61440 bytes,
  refused by the coordinator loop before any record of it, so it names no
  `causal_parent`. A `save_refused` match's `causal_parent` is its `state.write`, and an
  `append_refused` or `append_unanswered` match's is its `state.append`. So the record
  ties a refused landing to the match it failed by `causal_parent`, and the member's
  `LandingRefused` answer is not a record of
  its own.
- **The time:** `started_ns`, the coordinator loop's monotonic reading when the match's
  lookup began, or, for a translated pass's first record, when the pass began, before
  the adapter's decode; `script_ns`, a script's own time where one ran; and
  `translate_ns`. So VB-TIME's figure for one match is the envelope's `monotonic_ns`,
  less `started_ns`, less `script_ns` and `translate_ns` where present, all from the
  record.

**`turn.path` and `match` cross the state tee by the election, as envelopes only**
(section 11). The election decides whether the envelope crosses, as for every kind:
under `all_kinds` true it crosses, and under `all_kinds` false it crosses only where
`keys` names the kind or a rule does, by the election's `carried` (section 11), so an
election that names neither carries neither, the turnless
`answer_dropped` included. No election carries a member of their payloads, paths named
for the kind included. A payload holds the world's text (a `held` record's English) and
facts of the run with no origin, and state takes the world's text only through an
action's save or append, under VB-ORIGIN, or through an operator's rule marked
`filter`, which may name no payload path of these two kinds
(`state-management-spec-16` TF-RULE). Weaver Web and WeaverAnalysis read these
records from the trace, not from state.

**`state.clear` records the clearing of the tables of `state-management-spec-15` section
8, the thirty-third kind**, before a tables-form install lands their rows
(`weaver-admin-operator-contract` section 8.18). Its payload is `StateClear`, whose
`tables` names the tables of that section the laid schema declares, in its order: the
nine, `vocabulary`, `gate_input`, `state_output`, `model_output`, `supervisory`,
`risky_words`, `tools`, `settings` and `routes`, or `routes` alone where the schema
declares none of the eight vocabulary tables, and either followed by `queries` where the
schema declares that table (VB-QUERIES). It is turnless, and only a tables-form
`Seeding` run authors it: the recorder admits it under `TurnlessWrites::Tables` alone
(section 5). It stands once in that run, directly after the `admin.act` records, before
the run's first `state.write`. The member deletes every row of those tables in one
transaction with the record's event row, and refuses a `state.clear` whose `tables` is
not exactly those its schema declares, in that order. So the record never names a clear
the member did other than as named. **It crosses the tee whole under every election**
(section 11), as `state.write` does. A tables-form run is told from the other two
`Seeding` forms on the record by its `load`'s `lineage` and by this record. A
prompt-form or state-form run names neither.

**`state.append` records one row an action or a loop appended, the thirty-fourth kind**,
on the operator's approval of 2026-12-16 at 01:06 UTC (`state-management-spec-15`
VB-APPEND). A loop's `change_state` writes it for an add (`weaver-coordinator-loop-contract`
section 2.2). **An action's is specified, not yet built**: it arrives with the behaviour
rows' actions, in the code act that builds `state-management-spec-15` (its section 11).
Its payload is `StateAppend`: `table`, the declared table; `append`, the named append,
or the prepared write that adds; `values`, the values the append binds, spliced as one
object of column to value; `origin`, the origin the coordinator loop bound; and
`derived_from`, the records of its sources, as for `state.write`. It is turned. The
coordinator loop authors it before it asks the member to run the append, so the record
holds an append the member then refused. **A reader tells a loop's landed append by its
ask**: the `change_state` `loop.ask` whose `written` names it answers `{"landed":true}`,
a refusal, or `null` where it is not known. **A reader tells an action's by its match**:
an `acted` match whose action was the append names its `state.append` by
`causal_parent`, as an `append_refused` match does. An append with neither, its worker
having died between the two, is held only where a `save_point` of its run taken after it
stands, since a save point holds what the member held. A run whose worker died takes
none after it, and the rebuild follows save points, so such an append is in no later
holding. The spelling of `values` is at most `STATE_WRITE_VALUE_BOUND`, 61440 bytes. The
coordinator loop measures that spelling before it authors the record, and a longer one
is a Failed match, `value_bound`, with no `state.append`. The recorder refuses one past
it before the line takes a sequence, as a second wall, and refuses `values` that are not
one object the same way. **It crosses the tee whole under every election** (section 11),
so the store's event rows hold it. The rebuild of a declared table from these records is
written in `weaver-state-Spec` section 3, the rebuild's own section, when it lands, and
`weaver-coordinator-state-contract` section 2 cites it then.

**`state.change` and `state.remove` record a loop's change and removal of one row of a
declared table, the thirty-seventh and thirty-eighth kinds**, on the operator's approval
of 2026-12-28 that each is recorded first, with the old value. The payload of both is
`RowWrite`:

- `table`, the declared table, and `write`, the prepared write the loop named;
- `values`, one object of column to value: the columns the write takes, and in a change
  the three the coordinator loop fills. A remove's are the row's key;
- `before`, the whole old row as the state member spelled it (`weaver-state-Spec`
  section 4);
- `origin`, the mark the coordinator loop computed for the values, and `derived_from`,
  the records of what the pass was handed, as for `state.write`
  (`state-management-spec-15` VB-ORIGIN).

Each is the coordinator loop's, `subsystem` `coordinator`, a state record as
`state.append` is, turned, and in no diagnostic vocabulary. The coordinator loop authors
it after the state member said the change can run and before the member runs it
(`weaver-coordinator-state-contract` section 2), so no row changes without a record of
it, and a change that names no row leaves none. **What came of it is on its
`change_state` ask**, as for a loop's append. `values` and `before` are at most
`STATE_WRITE_VALUE_BOUND` of spelling each, and the recorder refuses one past it, or one
that is not one object, before the line takes a sequence. No filter rule names either
(`weaver-types-Spec` section 2.1). **Both cross the tee whole under every election**
(section 11).

**`state.filtered` records what the operator's rules landed, the thirty-sixth kind**,
on the operator's approval of 2026-12-17 (`state-management-spec-16` TF-RECORD).
Its payload is `StateFiltered`:

- `through`, the highest sequence the state member had landed when it answered;
- `outcomes`, each rule's outcome on one event, by its number `n`, the event's
  `sequence` and the `rule`'s name, with the `row`'s key or the reason it was
  `refused`;
- `gap`, where the member could hold no more outcomes between asks: the numbers and
  sequences of the first and last it did not hold, and how many landed and were refused;
- `unanswered`, true where the member did not answer inside two seconds or the seam was
  dead;
- `tee_lost_at`, the first sequence the tee did not carry, once the tee has detached.

It is the coordinator loop's, `subsystem` `coordinator`, a state record as `state.write`
is, and in no diagnostic vocabulary. **The coordinator loop authors it after the member
answers the `filtered` ask** (`weaver-coordinator-state-contract` section 2), after each
serving turn's close and once in a leave, carrying only outcomes it has not recorded
before, and never where nothing is new or no filter rule is laid. It is turnless
(section 5), since a turn's bracket closes before it, and each entry names its event by
sequence. Every event it names precedes it in the record. Its spelling is at most 1024
outcomes and one gap, far inside the line bound. A rule never names it, so no rule
records its own outcomes. A reader marks each event of a kind some rule names from these
records: an outcome names what each rule did, a gap names events whose outcomes were not
held, a sequence at or below `through` with neither matched no rule on what its frame
held, and a sequence above the last `through` or at `tee_lost_at` or past it was seen by
no rule. **A rule whose condition's member the tee left out for size reads as one that
did not match** (section 11), and nothing on the record tells the two apart
(`state-management-spec-16` TF-CARRY names the frames where that can be).

**`exchange` names the crossing of the gate that a line tells of**, on the operator's
approval of 2026-12-29 of the gate table. It is the channel's own exchange ID
(`weaver-types-Spec` section 4), spelled as an envelope spells it,
`{"opener":"gate","ordinal":5}`, and it is unique within its run. **The coordinator
loop writes it, and nothing mints a second one.** Two lines with one ID tell of one
exchange, so no reader pairs a request with a reply by their order.

| Kind | It names | Absent |
|---|---|---|
| `turn.started` | the request that opened the turn | on Loop 0's own turn, which nobody asked |
| `turn.closed` | the same request, clean or stopped | the same |
| `refusal` | the line that was refused before a turn opened | on every refusal that answers no line of the gate's |
| `tool.call.started` | the execution that carries the call | on a call that is never sent |
| `tool.call.completed` | the same execution | the same |
| `tool.files` | the same execution | - |
| `reply.ended` | the request whose reply it tells of | never |

**So the ID itself says whether a call was sent.** The coordinator loop judges a call
before it writes `tool.call.started` (`weaver-coordinator-Spec` section 6). A member
added to a standing kind, it names no new kind, and a record written before it carries
it nowhere.

**`reply.ended` records what became of a reply, the thirty-ninth kind**, on the same
approval. Its payload is `ReplyEnded`:

- `exchange`, the request whose reply it was, and `turn`, the turn that the reply
  closed. The turn stands in the payload, since its bracket is closed by then and the
  event is turnless (section 5);
- `end`, `delivered` where the world reported that it holds the reply, and `failed`
  where the coordinator loop could not hand the reply to the gate;
- `report`, the exchange of the line that said `delivered`, which crossed the gate too.
  A failed send has none.

It is the coordinator loop's, `subsystem` `coordinator`, a serving record, and in no
diagnostic vocabulary. A reply has at most one. **A reply without one is not known to
have arrived**, and that is all its absence says: the world may not report, or the
agent may have stopped first. **`delivered` is the world's word**: the caller that holds
the reply says so, and no part of the agent saw it arrive.

**`replay.fed` and `replay.changed` say what a run that plays on stands on, the fortieth
and forty-first kinds**, on the operator's word of 2026-12-30
(`weaver-admin-operator-contract` section 8.21.1). Before such a run takes its first
message, the model is fed an earlier run's tokens again, up to a cut. **Those turns are
not written as turns of this run**, since the model did no new work in them.

`replay.fed` is one line for all of them, written when the feeding has ended. Its
payload is `ReplayFed`:

- `run` and `through`, the earlier run and its last turn that was fed;
- `turns`, how many were fed whole, and `tokens`, how many tokens went through the model
  in them, each generation's input and output;
- `sha256`, of the stream that they came in;
- `outcome`, `certified`, `diverged` or `abandoned` with its account, as the diagnostic
  record's `replay.closed` spells it (`weaver-diagnostic-Spec` section 3);
- `tools`, `off`, whether the run has tools. With tools the model might have answered
  otherwise.

**A feeding that an unload, a stop or a fault ended before its end has no such line**,
as a replay has no `replay.closed`. After any outcome but `certified` the gate does not
open, so the run has no turn.

`replay.changed` follows the `turn.started` of the run's first turn. Its payload is
`ReplayChanged`: `at`, that turn's number, `what`, `message`, `from_sha256`, the digest
of the earlier run's own message at that turn, and `to_sha256`, the digest of the one
that came. Both are of the line as typed. **Two equal digests say that nothing was
changed.** It is absent where the earlier run had no such turn, or where that turn was
Loop 0's own, since no person's message stands to compare with.

Both are the coordinator loop's, `subsystem` `coordinator`, serving records, and in no
diagnostic vocabulary: a replay alone has its own `replay.closed`.

**`conversation.set` records a channel's current conversation, the thirty-fifth
kind**, on the operator's rulings of 2026-12-16 at 18:42 and 18:43 UTC: only the
operator sets it, through admin from Weaver Web, one conversation at a time per channel,
and no loop names it. **Specified, not yet built:** no build writes this kind; it
arrives with the loop's code act D4b, and until then the coordinator loop takes no
setting (`weaver-coordinator-Spec` section 2.5). Its payload is `ConversationSet`:
`channel`, the `position` of the
`routes` row it names, a `u64` as `source.route` is, at most 9007199254740991 as admin
judges it, `conversation`, the name the operator gave, or `null` where the
operator cleared it, and `uid`, the uid admin's act that set it ran for. It is turnless,
`subsystem` `admin`. **The coordinator loop authors it in two places, and admin writes
no line.** Where admin's `set-conversation` reaches a serving worker, the coordinator
loop authors one when it takes the change (`weaver-admin-coordinator-contract` section
3), and the change holds from the next `turn.started` of that channel: a turn in flight
keeps the conversation it started under. At each serving load, the coordinator loop
authors one for each channel the enter names with a conversation, directly after the
`admin.act` records, so every run's record opens with the current conversation of each
channel. **So the current conversation is on the record**: a reader finds it from the
run's opening and the changes after it, and a rebuild needs no restore to find it. A
`Seeding` run serves no turn and authors none. **It crosses the tee whole under every
election** (section 11).

**`flush` and `recall` carry a turn inside a pass.** A loop's flush or recall, asked in
a pass, is authored with the pass's turn, since from version 2 of the loop seam on every
ask falls inside the turn's bracket. Loop 0's own flushes before the wind-down and the
enter's `identity` recall stay turnless. The recorder takes either form for these two
kinds. **A turned `recall` is refused unless its verb is the relay port's `recall`**,
so the turnless form keeps its meaning; a flush's payload names no port, so a turned
`flush` is the coordinator loop's to author from the relay's port alone, and the
recorder cannot tell the two apart.

**The identity prefix's events carry no turn, and `message.system`
becomes turn-optional to admit them.** A prefix is seated at open and
precedes every turn of the run, so the turn member is absent rather than
filled with the turn that happens to come first, on the precedent the
classify pair set for an exchange belonging to no turn. **The kind moves
sides in the recorder's turn rule**, which held every message kind to a
turn and refused a turnless one as a malformed submission. The rule above
is unchanged in what it means: the turn is present exactly when the event
belongs to one, and `message.system` is the first kind for which that is
sometimes and not always. The other three message kinds do not move, a
user, assistant, or tool-result message with no turn being malformed as it
ever was. **The door is a second one rather than the message
door widened.** `author_message` takes a turn key by value and the licensing
rule it applies is the turn's, so widening it to an optional turn would put
a turnless path inside the door every turn message goes through. The prefix
gets its own door, stated in `weaver-coordinator-Spec` section 6 in this act,
and the record shows the same kind from both.

**Nothing re-reads the prefix into a later prompt.** The assembled structure
sweeps the three turn-bearing message kinds, `message.user`,
`message.assistant`, and `message.tool_result`, and takes the identity from
the declaration, so `message.system` entering the record adds no message to
any assembly. That exclusion predates this act and is what makes recording
the prefix a record change rather than a behavior change, which is the
property an elected diagnostic is held to and the one this act holds itself
to as well.

**A restored conversation is recorded under `message.restored`, the twenty-third
kind**, on the operator's ruling of 2026-09-26 under epic #690 item C2.7. No load
authors it since the operator's rulings of 2026-10-02 on #58, which retire the record
restore, and it stays in the vocabulary so the records that carry it stay readable. The
clause below is the history of why it was shaped as it was and binds no new load. A
restoring load under the retired record restore seated the parent's conversation at the
open beside the identity. Until this kind the coordinator loop authored each restored
message turnless under its turned kind, which the writer refused as it refuses any
turnless user message, so a branch's record did not hold the conversation its model
was opened with. **One kind serves every role, and the message carries the role and
content**: the payload is the message the coordinator loop rendered, spliced as the
identity's is, so the kind says where the message came from and the payload says what it
was. **The kind forbids a turn**, a restored message being seated ahead of every turn of
the run, before any turn opens. **The operator weighed three readings and elected
this one.** Moving the turned kinds to turn-optional would loosen the turn bracket for
every message a loop authors. Carrying each message's source turn would make a
branch's record depend on its parent's, against section 6.1's rule that a branch's
record stands without it. A kind of its own keeps both, and it keeps the turnless
`message.system` meaning the identity alone, a restored system message otherwise
reading as a second identity to every later reader of the prefix. **Nothing re-reads
it into a later prompt either**, the assembled structure sweeping the three turned
kinds alone. **A restored message the recorder will not take is a fault**,
`identity_prefix_unrecorded` with `restored-prefix-unrecorded` as the miss, the
accounting the identity and the recall already run on, so the diagnostic replay's
identity step refuses that record rather than certifying it.

```graph
node: trace-restored-message-is-turnless-and-whole
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-restored-message-is-turnless-and-whole
```

**`score` records a task's verdict on its run, the twenty-fourth kind**, on the
operator's rulings of 2026-09-09 and 2026-09-26 on issue #523. A verdict on a run, the
task's predicate answered and the ratio over the task's denominator where one exists, is
a fact about a run that happened, so the record carries it rather than a reader
computing it later. **The task is the loop's**, the program holding the mechanic and no
motive, so the loop hands the verdict to the seat's score port and the coordinator loop
authors it, per `weaver-coordinator-Spec` section 6. **The payload is `TaskScore`**: the
predicate's name, whether it held, and `ratio` where the task supplies a denominator.
**The ratio is carried as its two terms**, what the run measured and the task's
denominator, both integers, and never as a quotient: a float would enter the record
rounded, and two readers dividing one recorded pair agree to the bit where two recorded
quotients need not, so the record holds what was counted and a reader computes the
quotient. **Absent is absent**: a task that supplies no denominator records no ratio,
never a zero or a one standing for it. **The kind forbids a turn**, the verdict being
the run's close and asked between turns, outside any bracket. **One run carries one
verdict**: the port refuses a second, a verdict inside a standing turn, an empty
predicate, one term without the other, and a zero denominator, and it authors nothing
for any of them, those being the loop's malformed calls rather than a seam's refusal. It
is authored before the port answers, on the announce-after-record rule. The diagnostic
record carries no score, a replay scoring nothing.

```graph
node: trace-score-records-the-verdict-and-its-terms
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-score-records-the-verdict-and-its-terms
```

**`save_point` records a save point taken, the twenty-fifth kind**, on the operator's
ruling of 2026-10-02 on #58's fourth question that where state came from is a fact on
the record, landed by the save-point act of 2026-10-05 with its emitter. The coordinator
loop authors it from the state seam's `finished` answer, the fourth leg of the
`snapshot` exchange, so the record names only a file that has its finished name, at
every serving leave before `unload` and on the operator's demand through admin's
`save-point` verb, as of A3.2 on the operator's rulings of 2026-10-06 on #1, per
`weaver-coordinator-Spec` section 6. **The payload is `SavePointTaken`**, with seven
members. `save_point` is the digest of the save point's bytes, which is its identity in
the territory's `save-points/` and the `save_point` a later load's lineage names. `run`
and `sequence` are the trace position of the last distillate it holds. `turn` is the
last turn that run holds in it, zero where it holds none. `name` is the file name the
member wrote it under in its own room, so the operator can find the file the digest
names, never its path. `cause` is the uid admin's directive carried, the leave's cause
at a leave and the `save-point` verb's on demand, as `unload` carries its own, so a save
point is attributed to the account that asked for it, absent only where no directive
asked. `files` is the SHA-256 of the list of the agent's files that the save point
names, its format in `weaver-shell-con-Spec` section 11, absent where it names none.
**The kind forbids a turn**, the save point being taken at the leave or between turns,
outside any bracket. **It never crosses the tee into state, whatever the election**, per
the charter's section 3: it is provenance about the holdings, authored after the
holdings it names were taken, so a save point could never hold its own event and a
rebuild that landed it would hold what no restore holds, and `distill` refuses the kind
before the election is consulted. The diagnostic record carries no save point, a
diagnostic binding taking none. A restore at a load rides the `load` event's lineage,
marked `named_at_restore`, and a forced unload rides the `unload` event's `forced` and,
where a force joined, its `forced_by`, no kind being named ahead of its emitter. The
live restore's own event is the loop act's (A5), and the reset rides the `load` event's
`reset` member above.

**`model.unrecovered_call` records a call the emission attempted and the family parse
could not recover, the twenty-sixth kind**, on the operator's ruling of 2026-10-13 on
#31. Until it the parse's report reached the SPU's standard error and no record, and
the message kinds held an empty assistant turn where the model had written a call, so
a reader could tell neither that a call was attempted nor whether the parse or the
model was at fault. **The payload is `UnrecoveredCall`, spliced**: the coordinator loop
renders it from the decode answer's `unrecovered` entry, `weaver-types-Spec` section
4.4's shape, which carries `fragment`, the span as written from the family's opening
marker through its closing marker or to the end of the emission, `reason`, the scan
kernel's closed set of `unclosed` and `unparsed` with the family's `detail` beside the
second, and `grammar`, the family's name and the markers it scanned with, per
`weaver-spu-Spec` section 5. It splices rather than shapes for the reason `refusal`
does: the shape is the floor's and this crate links no floor type. **One event per
unrecovered call**, in emission order, so a generation that attempted two and recovered
neither carries two, each reading alone. **The kind carries a turn**, an emission
belonging to the turn that drew it, and its subsystem is `spu_decoder`. **The
coordinator loop authors it at the decode answer, after `model.output` and before the
turn's `message.assistant`**, per `weaver-coordinator-Spec` section 6.1, so a reader
meets the verbatim emission, then what the parse refused in it, then the conversation's
view of the turn, whose `UnrecoveredCall` block holds the same fragment, per
`weaver-traits-Spec` section 3. **It is a fact and never a fault**: what the loop does
about it is a loop operation, designed under state management (#1) on the operator's
ruling of 2026-10-13, and the record carries the fact whichever remediation a loop
elects, a regenerated turn carrying each generation's events in turn. **It crosses the
tee as every turned kind does**, its envelope under the default election and its
payload's paths where a deployment's election names them, per section 11, no rule of its
own standing there. The diagnostic record carries it where a re-feed's answer reports an
unrecovered call, the parse running over the recorded path as over a drawn one, as that
record's twentieth kind, per `weaver-diagnostic-Spec` section 3.2.

```graph
node: trace-unrecovered-call-is-its-own-fact
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-unrecovered-call-is-its-own-fact
```

**The run's record order is `weaver-admin-Spec` section 3, I9**, the lifecycle state
table's, and this crate's kinds carry it without a kind of their own. Within a run,
`load` is first, then the `admin.act` records the enter handed, in the queue's order.
Under a serving binding the `conversation.set` records the enter names come directly
after them, in `position` order. Under the `Seeding` binding the run's one turnless
`message.system` comes directly after them, then a state-form install's turnless
`state.write` events, one
per entry in the entries' order, and the run opens no turn (`weaver-coordinator-Spec` section
6.1). A tables-form run has no `message.system`: its `state.clear` comes directly after
the `admin.act` records, then one turnless `state.write` per table entry in the
entries' order. `save_point` comes before `unload`. A `fault` met in
the SPU's release, and a recorder-pressure `fault`, come before `unload`, the release
coming first. `unload` is last, the terminal event, carrying the release outcome,
nothing authored after it, the coordinator loop reading the queue depth before `unload`
and not after. **An unload's own account rides standing kinds** (`weaver-admin-Spec`
section 3, the graceful unload and the forced unload): a request the drain refuses
through the gate is a `refusal` of the leave, one per request, carrying the lifecycle
refusal `unloading` that answered it, per `weaver-types-Spec` section 4.2 (S4 and S5 x
dialer request, and I5), as is a frame a forced leave's lower meets (S6 x dialer
request). A turn the unload ended closes `Stopped { reason: unload }` and its
interrupted call completes `by: unload`, per the clause on `StopReason` above. The
wind-down turn is a turn of the run, its bracket and its request and summary under the
message kinds `weaver-coordinator-Spec` section 6 names, before `save_point`, its own
calls completing `by: unload` (S5). A forced leave whose save point could not be taken
records the miss as a `refusal` of the leave carrying `save_point_not_taken` and its leg
before `unload`. **A run with no `unload` event never answered `Left`** (I2), the
coordinator loop answering `Left` only after the writer's queue has drained `unload` to
the sink, per `weaver-admin-coordinator-contract` section 4, so a reader keys a run's
close on `unload` and its `forced` and never infers one from the record's end. **A
record that ends with a turn started and never closed, and no `unload`, is a worker's
death**: the worker is the trace's author and cannot record its own death, so the
unclosed final turn is the account that its request was not completed, and the next load
records the reset (`weaver-admin-Spec` section 3, S8b and I5). The converse does not
hold: a worker that dies in S7 after `unload` and before `Left` leaves an `unload` with
no answer, which admin meets as S8b with the marker `Open` (S7 x the worker dies). A
member that dies while the worker lives ends nothing on the record: in S4 to S6 the
leave's save point misses `MemberDead`, recorded as a `refusal` of the leave where the
leave is forced, and in S7 a seam found dead at the release reads `Unconfirmed` in
`release.member`, no `fault` authored there (S4 to S10 x the member dies, the worker
alive). What does stand is one `fault` of the case `state_lost`, at the first turn's
close that finds the state gone, or in the leave before its save point's refusal
(`weaver-coordinator-Spec` section 4).

**`score` and the classify pair are the precedents for every loop judgment**, per the
charter's section 3.1 on the operator's ruling of 2026-10-02: a judgment the loop makes,
a model-made one included, is authored by the coordinator loop before the loop acts on
it, carries what was judged and the verdict, and lands turnless where it was made
between turns. A ranking is the first judgment with no kind, and the loop act that makes
one names its kind and shapes its payload in full on these precedents, the closed set
and `Kind` moving in that act and in no earlier one.

**The surprisal's election is a plain boolean and is present rather than
skipped when false**, which is the opposite election from the field's
`Option` beside it. The field's absence means no field was asked for and
its presence carries the depth, so `None` is the whole of what an absent
election has to say. The surprisal's `false` is a fact worth writing: it
distinguishes a record whose operator declined the vector from a record
written before the election existed, where the member is absent altogether.
**Absent, false, and true are three states and the shape keeps them three.**

**The tee's election is written whole and read as an `Option`.** It is named
`tee` rather than `election` because the payload is already `Elections` and a
member differing from its container by one letter is the collision the Working
Rules ask us to avoid, and because `tee` says whose rule it is. The type is this
crate's own `Election`, which the tee already holds, so the record carries the
rule in the shape the tee applied it in and no reader reconstructs it from a
neighbour's spelling.

**The record spells it as the seam spells it, and that is not the schema file's
spelling.** `weaver-types-Spec` section 2.1 renames the declared type's fields to
kebab-case for the schema file, so the file reads `all-kinds` and this member renders
`all_kinds`. **The difference stands rather than being reconciled, because this type is
the state seam's opener wire format** and not only the record's: `opener` renders it and
the custodian parses it by those names. A rename here would move a live seam to spell a
record more prettily, and the custodian's parse would fall back to the default election
with nothing reported. **Two spellings of one fact is a cost this section names rather
than pays to avoid**, and the reader that meets both is told which is which here.

**A replay reads the rule off the record, which is a deserialization, and this
crate performs none of that read.** The reader is `weaver-analysis`, whose Spec
is owed, and **the shape it parses is this section's** rather than a spelling it
invents.

**One fact, four representations, and this act is what names their authorities.** The
schema file declares it as `weaver-types`' `StateElection`, admin resolves it from the
laid file into the enter payload, this crate holds it as `Election` for the tee, and the
record now carries that same form, the tee's. **The duplication between the two types is
forced rather than sloppy**: this crate depends on nothing, not even the floor, so it
cannot spell the floor's type, and that no-dependency property is load bearing for its
own reasons. **Authority splits by what is being asked.** What the term means on the
state seam is `weaver-coordinator-state-contract`'s, which defines it there as that seam's
vocabulary. What its declared shape is, which fields it has and what they mean, is
`weaver-types-Spec` section 2's, and a divergence in this crate's fields is a defect
against it, per G5. **Field spellings are not in that authority's reach**, the schema
file renaming for its writers and this crate rendering for a seam that already parses
it, per the paragraph above. What this crate is authoritative for is the record's
rendering of it, which is this section. Unifying the types is not owed and would cost
the no-dependency property to buy a name.

**It is an `Option` at the read and never absent from a record this crate
writes.** Every load has an election, a schema file with no `[election]` still
running under the default per charter section 11, so this crate emits the member
on every `load` event from this act forward. The `Option` is for the reader, and
it is what section 3's compatibility rule requires of any added member: **absence
means the record predates the member**, never that the election was the default.
A record carrying no `tee` parses whole and replays its token path, and cannot be
certified for state because the rule that built the state is unrecoverable from
it. Reading absence as the default would be the silent-wrong this member exists
to prevent, arriving by the other door.

**What this member buys is that a reader stops guessing what the state held.**
The tee selects which events cross and projects which payload paths ride, so a
replay under a different rule preloads a different session and nothing marks it,
which is the failure charter section 3.1 argues the whole `load` bracket exists to
prevent.

**The instrument is perturbation.** The test renders a `load` payload under a
non-default election and reads the member back off the canonical form, watched
to fail when the member is dropped from the shape, on the same ground the counts
beside it are perturbed rather than reviewed: a member that serializes is easy
to lose and losing it is silent.

```graph
node: trace-load-carries-the-tee-election
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-load-carries-the-tee-election
```

**The counts reaching the record is a perturbation, not a review read.** A
member that serializes is easy to add and easy to lose, and losing it is
silent: the record still renders, every consumer still parses, and only an
analysis run months later finds the field absent where it needed it. The
test renders a `model.output` payload and reads both counts back off the
canonical form, watched to fail with either member dropped from the shape.

```graph
node: trace-output-carries-the-counts
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-output-carries-the-counts
```

**`model.request`'s splice holds the sampling values and `model.measurement`'s
does not, which is the charter's corrected row rather than this Spec's choice.**
Apex section 8's five re-feed inputs therefore span the pair, four in the
measurement and the fifth in the request, joined by the turn both carry, per
charter section 3.1, and each rides inside its own spliced content rather than
a member this crate names. **The request's splice also names the adapter each generation
ran under**, the base included, on the operator's ruling 29 of the design v0.5 that
choosing the adapter for a decode joins fix 1 (`weaver-coordinator-loop-contract` section
2.2): the SPU renders it in the request's splice
(`weaver-spu-adapter-scale-Spec-amendment` SCL-4, and `weaver-spu-Spec` section 6
renders it in the generation's measurement), so this crate names no member for it, and a
replay re-feeds it. **So does the seed's
rule and key**, on the operator's ruling of 2026-12-09 that the seed is keyed to the
loop's ask: the block carries `seed_rule`, `tag` and `round` (`weaver-spu-Spec` section
8.5), and a block without them was drawn under the first rule.
**Specified, not yet built:** no build renders the three, and every generation draws
under the first rule; they arrive with the act that lands the second rule (the same
section 8.5).

**The request's `adapter` carries the generation's scale**, on the operator's approval
of 2026-12-15 (`weaver-spu-adapter-scale-Spec-amendment`, SCL-4): `null` for a
base-only load, or `artifact`, `sha256` and `scale`, where `scale` is the scale that
generation ran at. **`model.measurement` keeps its `adapter` member, and its `scale` is
the generation's**, not the load's. The Open answer's `adapter` keeps the declared
scale. Both are inside the SPU's splices, so this crate names no member for them. The
scale is written as the f32 itself, `0` for the base model, never `-0`.

**Two names in the request's splice are reserved for batching, `sequence` and
`batch`** (SCL-4). Neither is rendered today, and a request without them records a
generation decoded alone on sequence 0, as every forward pass is today
(`weaver-spu-Spec` section 4.1, SCL-5). They are the SPU's, inside its splice, so this
crate names no member for them either.

**`model.context` records each context the session makes**, the load's included, on
the same approval (SCL-3 and SCL-4). A KV cache holds tokens computed at one scale, so
the SPU holds one context for each scale the session uses, and the record says which
contexts stood and at what scale. `ModelContext` carries `scale`, the scale the context
was attached at, the f32 itself, `0` for the base model, `null` for a base-only load,
and `adapter`, `artifact` and `sha256`, or `null` for a base-only load. A context other
than the load's also carries `prefix`, the identity prefix's token identifiers, and
`placement`, the capture window's records for that context, recorded and never
compared. **It is shaped, and `placement` spliced**: the scale, the identity and the
identifiers are plain values the coordinator loop holds typed, on `model.field`'s
ground, and the placement records are the SPU's own account, spliced on `refusal`'s.

- **The load's context** opens before any recorder stands, so the coordinator loop keeps
  the Open answer it validated and writes that context's `model.context` once the open
  stands, after the run's opening event: after `load` and admin's acts, `load` staying
  the run's first event and starting its clock and the acts following it directly
  (`weaver-coordinator-Spec` section 6.1). It carries the scale and the
  adapter's identity alone, not the prefix or the placement, so it records the declared
  scale without carrying the Open measurement's evidence into the record, which stays
  the tuple survey's Flag C, the operator's ruling (ADP-5).
- **A context a generation makes** is reported by the SPU's `context` intermediate,
  sent before the generation's stream, and the coordinator loop writes its
  `model.context` before that generation's own events or its refusal's.
- **A recreation writes none.** Where a later cache operation recreates a context, it is
  the same scale's context carried on, not a new one.
- **A diagnostic run writes none yet**, for the load's context or any other: the
  diagnostic record's vocabulary holds no `model.context` until `weaver-diagnostic-Spec`
  section 3.2 names it, which is owed, and the conversion refuses the kind
  (`OutsideDiagnosticVocabulary`), so the coordinator loop does not author it there.

`loop.ask` records what the loop asked. `model.context`, `model.request`,
`model.measurement` and the cuts record what ran.

**The measurement's optional members are absent rather than zero, and the
absence is now the SPU's to produce rather than this crate's to serialize.**
The measurement splices, so this crate names none of its members and elects no
`skip_serializing_if` over them: the unproduced reading emits no member because
the SPU rendered it absent, per `weaver-spu-Spec` section 6's
`spu-absent-not-empty-vector`, and the trace carries what the SPU rendered
without a serde election of its own. The property the retired
`trace-measurement-absent-not-zero` asserted is the SPU's now, a relocation the
custody model forces rather than a property dropped.

**Untagged with many variants is a serialization device, and the deserializing
consumer keys on `kind`.** Serde resolves an untagged enum by trying variants in
order, which is unambiguous while writing and ambiguous while reading once more
than one variant is struct-shaped. No payload is ever read back through
this crate's types: the working structure holds rendered lines, per section 4,
no resume path survived the cut of 2026-08-01, and the one reader it does hold,
the tee of section 11, takes a canonical line's envelope by name and its payload
as raw text, through no `Payload`. A consumer that decodes does so kind-first,
which the flatten election of this section already put at the top level of every
line for exactly this reason, so the discriminant a reader needs is available
before the payload is reached. **`Payload` therefore derives `Serialize` and not
`Deserialize`,** which makes the asymmetry a compile property rather than a
convention, and admission's kind-to-shape check remains what enforces the
pairing on the writing side. **The instrument is a compile-fail doctest,** the
missing half being an absence and an absence being what a runtime test
structurally cannot demonstrate, the same reading `weaver-types-Spec` section 3
gives the missing `Deserialize` on `PeerIdentity`.

```graph
node: trace-payload-serialize-only
kind: assertion
tag: compile-fail

edge: asserts
from: weaver-trace
to: trace-payload-serialize-only
```

**`Deferred` holds the tool bracket's two payloads and `tool.files`'**, spliced as raw
bytes. Their shape is
chartered at section 3.2 of the charter and is the floor's:
`tool.call.started` carries `{"name", "arguments"}`, `arguments` a string, and
`tool.call.completed` carries `weaver-types`' `ToolOutcome` whole, tagged by `outcome`:

| `outcome` | Members |
|---|---|
| `result` | `content` |
| `refused` | `reason` |
| `errored` | `detail` |
| `killed` | `partial`, a string or `null`, and `by`: `clock`, `cancel`, `unload`, `flow_failure`, `fault` or `memory` |

Both carry `exchange` beside these where the call was sent (above, `exchange`), once a
build writes it.

**`tool.files` is the list of the files that a call changed, the forty-second kind**
(`weaver-gate-shell-con-contract` section 3). It stands before the call's
`tool.call.completed` with the same `exchange`, under the subsystem `gate`, inside the
turn, and it opens no pair of its own. Its payload is shell-con's object as the gate
handed it on, `id`, `count`, `digest`, `files`, `left_out` and `unread`
(`weaver-gate-shell-con-contract` section 3), and `exchange` beside them. **It is on the
channel `tool`, of the origin `tool`**, and a serving record holds no content of it.
**It crosses the tee under no election**, and no filter rule names it
(`weaver-types-Spec` section 2.1), so no state holds it. The model is given none of it.

The coordinator loop renders both. A typed variant in this one's place would change no
byte of the record, and section 12 holds it.

**What admission may judge is bounded by that split**, per the contract's refusal
case: the envelope binds, the required fields are present, the kind is known, and
the payload is well-formed as octets. The interior of a message is the coordinator
loop's, and a recorder that parsed one would have taken a judgment the charter denies
it.

**A fork's lines, and `beside` on a `load`**, on the operator's approval of
2026-12-31 (`weaver-admin-operator-contract` section 8.23), the forty-fifth and
forty-sixth kinds.

- **`fork.opened`**, on the real run's trace, under no turn: `run`, the side run's name,
  and `source` with `session`, `run` and `through`.
- **`fork.closed`**, on the real run's trace, under no turn: `run`; `outcome`; and
  `lost`, how many of the side run's lines were not written. `outcome` is spelled as
  `replay.fed`'s and has two words more: `stopped`, where the feeding did not end, and
  **`context_kept`, where the fork failed before the real run's old context was dropped.
  It stands in no other case.**
- **A `flush` between the two, once the real run's new context stands.** It is the line
  that every reader goes by when it asks what the context holds. `keep` is 0,
  `resident_before` the old context's count, as its last answer gave it,
  `resident_after` the prompt's, as the new one's making answered it, and `scale` the
  load's. The rules of a `flush` above hold for it, and no cut was asked of the SPU.
- **Where that `flush` is absent:** beside `context_kept`; where no turn of the run had
  asked the model since the load, since no line then says what the context held; and
  where the run ends with the fork, since no new context is made. **So in every other
  record a turn that follows `fork.closed` has the `flush` before it.**
- **No `model.context` tells of the new context**, which is the load's own at the same
  scale. One at another scale is gone too, and is told when an ask opens it again.
- **`load` gains `beside`**, optional: the run whose model a side run uses. A record
  without it is no side run's. `lineage` stands beside it always and whole, with
  `built_from` in it, and `changes` as at a run that plays on: the run and the sequence
  of the last line landed over the save point, and how many landed.

- **Two refusals of a line that opened no turn** (`weaver-types-Spec` section 4.2), each
  a `refusal` with the exchange that it answers. **`other_run`**: the line names a `run`
  that is not the one that would take it, in a fork or out of one. It stands in the
  record of the run that turned the line away, which is the side run's while a fork
  stands. **`in_fork`**: the line came while the fork's turns were fed, or where the
  feeding was not certified, so that no turn may open. It stands in the side run's
  record alone.

**A side run is written by a recorder of its own**, on its own sink, with its own
numbers from 1. The two share nothing.

## 4. The working structure

**An append-only log of rendered lines, with an index over the envelope fields a
reader selects on.** Per the ruling of 2026-08-01 the structure holds the same
canonical NDJSON the stream carries, so the stored value is the rendered line
itself and not a second representation of it.

```graph
node: trace-structure-holds-rendered-lines
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-structure-holds-rendered-lines
```

```rust
pub struct WorkingStructure { /* private */ }

impl WorkingStructure {
    pub fn new(run: RunRef) -> Self
    pub fn len(&self) -> usize
    pub fn iter(&self) -> impl Iterator<Item = &Record>
    pub fn by_kind(&self, kind: Kind) -> impl Iterator<Item = &Record>
    pub fn in_turn(&self, turn: &TurnRef) -> impl Iterator<Item = &Record>
}

pub struct Record {
    pub sequence: Sequence,
    pub kind: Kind,
    pub turn: Option<TurnRef>,
    pub line: Arc<str>,
}
```

**Append-only is structural and the type system is where it lives.** There is no
`remove`, no `truncate`, no `get_mut`, no `IndexMut`, and no method returning `&mut
Record`. The append itself is not public: only this crate's emit path of section 5
can extend the structure, so a caller holding a `&WorkingStructure` has no
expressible way to alter what landed. Charter section 2.2 rests this on the agent
running as its own uid with a shell, and a mutation surface reachable from that uid is
a surface the agent could reach, so the guarantee has to be architectural rather
than a discipline. **Two instruments hold this and they hold different halves.**
Every public accessor yields a shared reference and the append is crate-private,
which a compiling test pins over the signatures, and that is what makes alteration
after landing unrepresentable rather than merely absent. **The named methods are
pinned by the compile-fail doctests of section 10,** a finite set reaching
`remove`, `truncate`, and `get_mut` and not the open set of all the mutators
someone could write. The two are two records for that reason, per section 10.

```graph
node: trace-structure-no-mutation-surface
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-trace
to: trace-structure-no-mutation-surface

node: trace-structure-mutators-pinned-by-doctest
kind: assertion
tag: compile-fail

edge: asserts
from: weaver-trace
to: trace-structure-mutators-pinned-by-doctest
```

**The index is the envelope fields and never the payload.** `sequence`, `kind`, and
`turn` are lifted out of the line so a reader selects without parsing, which is what
keeps the coordinator loop's per-turn reads from scanning the whole run. Nothing else is
lifted, because every further field would be a second copy of data the line already
holds.

```graph
node: trace-index-envelope-fields-only
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-index-envelope-fields-only
```

**Reads are sequential and the cost is stated rather than hidden.** The coordinator loop
assembles a prompt by taking the message-kind records in sequence order and
decoding their payloads, which is one JSON parse per message per assembly. That is a
real cost and it grows with the conversation. It is elected over caching decoded
messages because a decoded cache is the second representation the working-structure
ruling retired, and the parse is small against a decode that pays network-class
latency. **Entry condition to reopen: a measurement showing prompt assembly on the
turn path costing more than a stated fraction of the decode it precedes.**

**`Arc<str>` rather than `String` for the line**, because the same rendering goes to
the structure and to the writer's queue in one act and the two must not be two
copies of one line. This is the mechanical form of one rendering, held and handed.

```graph
node: trace-one-rendering-two-holders
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-one-rendering-two-holders
```

## 5. The emit path

The four steps of charter section 4.2, in order, always, with admission ahead of
the fan-out.

```rust
pub struct Recorder { /* private */ }

impl Recorder {
    /// The crate's one constructor and its one receive site.
    pub fn receive(
        sink: OwnedFd,
        run: RunRef,
        session: SessionRef,
        turnless_writes: TurnlessWrites,
    ) -> Result<Self, Failure>

    pub fn submit(&mut self, event: Event) -> Result<Sequence, Failure>
    pub fn structure(&self) -> &WorkingStructure
    pub fn boundary(&self) -> Boundary
    pub fn drain(&mut self) -> Result<(), Failure>
    pub fn drain_by(&mut self, deadline: Instant) -> Result<Drained, Failure>
    pub fn abandon(&mut self)
}

pub enum Drained { Emptied, Expired { queued: usize } }

/// Whether the run's turn rule admits a turnless `state.write`: `Admitted`
/// for a prompt-form or state-form `Seeding` run, `Tables` for a tables-form
/// one, which alone also admits one turnless `state.clear` (section 3).
pub enum TurnlessWrites { Refused, Admitted, Tables }
```

**`state.filtered` forbids a turn** (section 3): the coordinator loop authors it after a
turn's close or in a leave, so it is turnless under every `TurnlessWrites` and never
breaks a turn's bracket, and its entries name their events by sequence.

**`reply.ended` forbids a turn** (section 3), for the reason `state.filtered` does: the
turn it tells of is closed, and its payload names it. **`replay.fed` forbids one too**,
since the turns it tells of are another run's. `replay.changed` requires one.
**`fork.opened` and `fork.closed` forbid one**, since a run is set aside at rest and
goes on at rest.

**`tool.files` requires a turn** (section 3), as the tool bracket that it stands in
does.

**The turn rule for the four kinds of `state-management-spec-15`** (section 3):
`turn.path` requires a turn, save its `answer_dropped`, which forbids one; `match` and
`state.append` require a turn, as `state.change` and `state.remove` do; `state.clear`
forbids a turn and is refused outside `TurnlessWrites::Tables`, and a second one in the
run is refused. Under `TurnlessWrites::Tables` the recorder also refuses a turnless
`state.write` before the run's `state.clear`, and a `state.clear` whose `tables` is
neither the nine of section 3 nor `routes` alone, in their order, either with or without
`queries` last, so the record never names a write the clear then deletes, or a clear the
member refuses. The recorder reads the `turn.path` state from the payload's `state`
member, the one place the rule reads a payload, since one kind spans a turned state and
a turnless one.

**`Recorder` is the crate's principal type and owns both sinks.** The emit path
fans out to the working structure and the writer's queue in one act, so one item
holds both, and that item is this one. Nothing else in the crate can append to the
structure or enqueue to the writer, which is what makes the fan-out's atomicity a
property of the type rather than of a caller's discipline.

1. **Admit or refuse.** The envelope binds, required fields are present for the
   kind, and the payload is well-formed octets. A refusal returns `Failure` and has
   no effect on either sink.
2. **Assign the sequence.** Run-scoped, strictly increasing, gapless over admitted
   events, starting at zero for the run's first admitted event, which is always its
   `load`. The sequence is the order and the monotonic reading is the instrument,
   and the two are never read for each other's job.
3. **Render once,** per section 2, producing the line both sinks receive.
4. **Fan out,** appending to the working structure and handing the same `Arc<str>`
   to the writer's queue in the same act, then returning the assigned sequence to
   the coordinator loop.

```graph
node: trace-sequence-gapless
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-sequence-gapless
```

**The structure lands first and the return is the acknowledgment.** The turn
proceeds on the return, with the stream write still in flight, which is the trade
charter section 4.2 makes deliberately. A submission that cannot append is a failure
before anything is queued, so the two sinks cannot disagree about what was admitted.

```graph
node: trace-admission-precedes-fan-out
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-admission-precedes-fan-out
```

**`submit` takes `&mut self` and there is one `Recorder`.** It is not shared
across threads and the coordinator loop is its one caller, per charter section 1, so
ordering needs no lock and the sequence cannot interleave. A `Send` handle to the
writer's queue is the only part that crosses a thread.

## 6. The writer and the commit boundary

**A bounded queue and one writer, draining to the descriptor the coordinator loop was
handed.**

```rust
pub struct Writer { /* private */ }

pub struct Boundary {
    pub committed: Option<Sequence>,
    pub admitted: Option<Sequence>,
    pub queued: usize,
    pub last_error: Option<WriteError>,
}

impl Writer {
    pub fn boundary(&self) -> Boundary
    pub fn drain(&mut self) -> Result<(), Failure>
}
```

**The queue's depth is a construction parameter and not a configuration field.**
Charter section 4.2 makes the loss bound a property of the deployment and gives
this crate no policy field to tune it, so the depth is supplied by the worker's
composition root at construction rather than read from the agent config. That keeps
it a deployment fact without making it an operator election, which is the
distinction the charter draws. **The depth less the `unload` reserve exceeds 257**, so a
run's `load` and the at most 256 `admin.act` records authored directly after it are
admitted without a submit's wait however the sink stalls (`weaver-coordinator-Spec` section
6.1).

```graph
node: trace-queue-depth-not-config
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-queue-depth-not-config
```

**The three boundary states are derived rather than stored.** Committed is the
highest sequence handed to the sink, admitted is the highest assigned, queued is
the difference, and a failed write is the last error. A reader interrogates the
boundary while the process lives, and nothing about it survives the process, per
charter section 6.

```graph
node: trace-boundary-derived-not-stored
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-boundary-derived-not-stored
```

**Whole events only.** The sink is a connected socket into the weaver-admin service's
intake (`weaver-admin-Spec` section 5). The writer hands it one complete line plus its
terminator at a time and never a partial line, so a consumer's account truncates at an
event boundary. The writer's own framing carries that, a short write being retried to
completion rather than reported as success. The writer only writes the socket: the two
flow lines the service sends the worker on it, `hold` and `go`, are the coordinator
loop's (`weaver-admin-coordinator-contract` section 5, `weaver-coordinator-Spec` section
4), and this crate reads nothing from it.

```graph
node: trace-whole-events-only
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-whole-events-only
```

**Pressure is reported to the coordinator loop and never authored by this crate.** When
the queue exceeds its high-water mark while the sink remains writable, the recorder
surfaces the queue's depth to its caller. The coordinator loop authors a `fault` event
in response, per the fault-carrier ruling of 2026-08-01, which is the only way a
pressure condition reaches the record: this crate authors no event and holds no
event kind, per charter section 2, and a recorder that emitted its own pressure
event would have ended the sole-writer property in the act of reporting on it.
**The run's peak depth is kept beside the current depth** (#120): the pressure reading
carries the highest number of records the queue held in the run, a record the queue
did not take never counting, so the coordinator loop reports it at the leave, outside
the record, as the evidence for the queue's capacity, and it reaches no event.

**Pressure is not a failure and stopped being carried as one 2026-08-22.** It was
`Failure::CommitPressure`, returned from `submit` **after** the event was pushed to
the working structure and enqueued to the writer. The event had landed. A caller
reading that `Err` was told its event did not, which is the opposite of what
happened, and every caller that discarded the result treated a recorded event as a
lost one. **The record was right and the caller was wrong about it**, which is a
corruption the diagnostic posture cannot catch: reading the trace finds no lie
because the trace holds none.

**So the depth rides the success path and the failure vocabulary loses the
variant.** A submission that landed answers that it landed. What the depth is at
that moment is a property of the recorder rather than of the submission, so it is
read from the recorder rather than widened into every caller's `Ok`: a caller with
no interest in pressure is correct without saying so, and a caller that wants to
throttle asks. **The mistake becomes unavailable rather than corrected**, which is
what the ten discard sites could not achieve by being patched, the type having
stayed able to produce the same bug at the next port anyone adds.

```graph
node: trace-pressure-reported-not-authored
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-pressure-reported-not-authored

edge: grounds
from: trace-pressure-reported-not-authored
to: axiom-join-key-travels-with-the-work
```

**A write that fails against a live process is named and surfaced, never
swallowed**, per charter section 4.2. A service that stops or dies ends the run's sink,
and the next write fails so (`weaver-coordinator-Spec` section 4). A tail lost to process
death is the different failure the charter separates, and this crate reports the first
and cannot report the second. **Past the sink, loss is the service's**: every line the
worker has written and Weaver Web has not yet taken is lost where the service stops or
dies or the machine loses power (`weaver-admin-operator-contract` section 8.5.5), and
nothing in this crate can see or report it.

## 7. Open and drain

**Open takes descriptors and offers no path-taking constructor.** There is no
`open<P: AsRef<Path>>` in this crate, not behind a feature, not for tests. Charter
section 4.1 makes the absence the custody model's API consequence, and the previous
tree's trace-root resolver with zero production callers is the failure it names.
**The three named shapes are pinned by the compile-fail doctests of section 10,**
because an absence is what a runtime test structurally cannot demonstrate, **and
the prohibition itself is review's,** a finite set of doctests reaching `&str`,
`String`, and `PathBuf` and not the open set of every type a path could arrive as.
The two are two records for that reason, per section 10.

```graph
node: trace-no-path-taking-constructor
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-no-path-taking-constructor
```

**The receive site is `Recorder::receive`, declared in section 5, and it takes no
flag argument.** It accepts an `OwnedFd` and nothing that could name a path.
Close-on-exec is supplied by the coordinator loop at its own receive, per
`weaver-admin-coordinator-contract` section 5. The sink is a connected socket, which has
no seek to forbid, so no append-only flag is owed. The flag is not a type property of
this crate, so it is not pinned here: what the pin reaches is the shape, one
constructor returning a `Recorder` the rest of the crate cannot build another way.
**That shape takes its pin in section 10, and the flag prohibition itself stays
review's,** a call with the four declared arguments compiling being mechanical
where the absence of every argument a flag could arrive as is not. The two are
two records for that reason, per the split this document already makes for the
path shapes, and the pin's record sits with the bullet that argues it.

```graph
node: trace-receive-site-takes-no-flag
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-receive-site-takes-no-flag
```

**Drain empties the queue and returns.** At unload the coordinator loop calls `drain`
before answering left, so a left answer means everything admitted reached the sink, per
the coordination contract's ordering. At process death nothing drains and the tail is
forfeited, which this crate cannot report because the process reporting it is the
one that died. **`drain_by` bounds the wait**: it answers as `drain` does where the
queue empties by the deadline, and otherwise `Expired` naming how many records were
still queued, the wait given up on them while the writer goes on. The coordinator loop's
leave drains so under its shared deadline (`weaver-coordinator-Spec` section 6) and
names the forfeit itself. **The queue's last slot is the run's `unload`'s**
(`UNLOAD_RESERVE`, one): every other record's submit waits once the queue holds the
depth less the reserve, so "the queue is full" means that depth for every record but
`unload`, and the terminal event is admitted however the sink stalls. Only `unload`
takes the reserve, and a run authors one. **`abandon` gives the writer up** after the
caller's last bounded drain expired: the records still queued are forfeited, as at
process death (`weaver-trace-PRD` section 4.2), the writer begins no further record, and
dropping the recorder detaches its thread rather than wait on a sink that stopped taking
writes, so the process can exit. A record already in its write lands whole if the sink
unblocks before the exit. The coordinator loop abandons after its leave's final drain
expires (`weaver-coordinator-Spec` section 6, the shared deadline), answering no `Left`.

## 8. Instrumentation

**This crate holds no recording level, because none exists.** The ruling of
2026-08-02 retired them: what an operator elects at load governs what the agent
produces, and everything produced is recorded, per `weaver-trace-PRD` section 5.
The coordinator loop submits every event it authors and this crate records every event
it admits, so neither party holds a level and neither drops an event for being one.

```graph
node: trace-holds-no-recording-level
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-holds-no-recording-level
```

**No drawn vocabulary crosses this seam into this crate as a type**, which is what keeps the
no-internal-dependency rule of section 1 free of an H4 question.
`weaver-coordinator-trace-contract`'s `weaver-types` clause names five shapes, and each reaches
this crate as bytes the coordinator loop rendered, spliced and never read. The recorder
receives events and never reads the operator's declaration. An earlier draft of
this Spec reported the contract's owed-policy sentence as a residue needing its own
act, and the ruling dissolved the subject instead.

## 9. The failure vocabulary

```rust
pub enum Failure {
    RefusedOnSubmit { reason: SubmitRefusal },
    CommitFailed { sequence: Sequence, source: WriteError },
    AppendFailed { sequence: Sequence },
    WriteTargetUnusable { source: WriteError },
}

pub enum SubmitRefusal {
    UnknownKind,
    PayloadMalformed,
    RequiredFieldAbsent { field: FieldName },
}
```

Four cases, matching `weaver-coordinator-trace-contract` section 5 one to one.
**Both counts moved together on 2026-08-22**, when pressure stopped being a
failure and left each enumeration in the same act. Nothing returns a partial
result with a success status, and every refusal names its case rather than
carrying a string, so a caller branches on a value.
`Failure` is exhaustive, so a fifth case reaches every caller at compile time in
the act that adds it.

```graph
node: trace-failure-enum-exhaustive
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-trace
to: trace-failure-enum-exhaustive

edge: grounds
from: trace-failure-enum-exhaustive
to: axiom-contract-is-a-complete-interface
```

**`AppendFailed` fails loudly and does not attempt recovery.** The contract gives
the recorder the resolution and there is no record to rebuild from since the cut of
2026-08-01, so the only honest response is to fail rather than continue against a
structure that is missing what the stream holds.

```graph
node: trace-append-failed-no-recovery
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-append-failed-no-recovery
```

## 10. What is enforced, and by which instrument

**Enforced by the compiler.**

- The kind enum is exhaustive, so a further kind breaks every consumer's match.
- `WorkingStructure` exposes no mutation surface: every public accessor yields a
  shared reference and the append is crate-private, so alteration after landing is
  unrepresentable rather than merely forbidden. This is the signature half of the
  claim, the named mutators being the compile-fail bullet below, per the split
  section 4 states.
- The failure enum is exhaustive, so a new case reaches every caller.
- The receive shape of section 5 is read by a doctest: a call passing an
  `OwnedFd`, a `RunRef`, a `SessionRef` and a `TurnlessWrites` and binding a
  `Recorder` compiles, so an argument added to the one constructor stops the build loudly.
  This is the pinned half of section 7's no-flag claim, the prohibition itself
  staying review's per the split stated there, an absence being what a positive
  doctest structurally cannot demonstrate.

**Enforced by compile-fail tests, because the property is an absence.**

- No path-taking write surface: doctests attempting to construct a writer from a
  `&str`, a `String`, and a `PathBuf` each fail to compile. Three named shapes
  rather than a claim about all possible shapes, with the general prohibition
  staying review's, per the split `weaver-traits-Spec` section 7 makes. **The
  split is two assertions rather than one,** the pinned shapes here and the
  prohibition itself at the section 7 clause that argues it: a single record
  tagged for the mechanical half would claim the instrument for the whole, which
  is the overclaim this corpus refuses in prose and has no reason to admit in a
  graph.
- No `remove`, `truncate`, or `get_mut` on the working structure. **These are the
  named half of the mutation-surface claim,** its signature half being the
  compiler bullet above, and the two are two records for the same reason the
  path-taking pair are.
- No `Deserialize` on `Payload`, per section 3: no payload is read back through
  this crate's types, the tee of section 11 taking the envelope by name and the
  payload as raw text.

**Enforced by the manifest.** No `weaver-*` dependency, read against the graph
under gate H2. No async runtime and no socket crate in the resolved tree, by the
build-time `cargo tree` assertion the floor Specs share. The `serde_json`
`raw_value` feature of section 1 is the same instrument read the other way, a
feature the manifest must carry rather than one it must not, and its record sits
at the dependency clause with the rest of that election.

**Where the records sit.** The assertion records are at the clauses that argue
the claims, across sections 1 through 9 and section 11, rather than gathered
here, per Document Format section 6: this section sorts by instrument and the
arguments are elsewhere, so a block here would sit apart from the prose that
earns it. Three sit at the end of this section, being the claims argued only
here.

**Fifty records in all, and the split is where they are declared, which a
reader can count.** Three in section 1, three in section 2, twenty-one in section
3, five in section 4, two in section 5, four in section 6, two in section 7, one
in section 8, two in section 9, this section's three, and four in section 11. The
instruments divide them four to the compiler, three to compile-fail, three to the
manifest, seventeen to a perturbation-verified test, and twenty-three to review.
**The split is stated as a count of declarations because that is a count the next
act can take**, where a split by provenance is a reading and two readers of one
section need not reach it alike. The rule that sorted a divided claim's two
halves by provenance goes with the count it served: a record counts in the
section that declares it, once, and nothing above needs a second column.

**Two claims another document declares.** **The close-on-exec test below is
declared by `weaver-coordinator`,** whose Spec section 8 carries it as the first of
its threat walks and has discharged the owing, because an assertion belongs where
its test lives. **The tagging test section 3 applies is declared by
`weaver-types-Spec` section 4.3,** node and both edges, as the test the two floor
Specs share, and what this document records is the election that test yields for
`TurnClose`. Those two are tests this Spec would otherwise owe, and
`trace-tee-selects-never-computes` is not a third: section 11 declares it and it
counts with the fifty. The threat walk closing this section
takes no node of its own, per Document Format section 5, and it names no test of
its own either, its instrument being the compile-fail set already recorded.

**No bullet here claims the absent-not-zero property, because no record of this
Spec asserts it.** The property is `weaver-spu-Spec`'s
`spu-absent-not-empty-vector`, where the rendering happens, and section 3 argues
why: the measurement splices, so this crate names none of its members and elects
no `skip_serializing_if` over them. A bullet here would sort an instrument under
a claim this document does not make. **The crate ran a test named for that
property and now runs one named for what it watches**, the exchange landing
2026-09-16 on issue #606. `tests/recorder.rs`'s
`absent_measurement_members_emit_nothing` stated a perturbation that removed a
skip election, `event.rs` carries the measurement as
`Payload::ModelMeasurement(Box<RawValue>)` with no such election to remove, and
its three assertions passed because the blob the test built never held those
members rather than because an election of this crate's kept them out. A watch
that cannot fail is what apex section 11's third device calls worse than no
test. **The other two courses were shut before the choice was made.** Electing a
skip here would open the organ's content this Spec's section 3 carries opaque,
retiring the splice rule in the same breath that invoked it, and buying an
instrument for `trace-splice-or-shape` would claim a doctrine over six payloads
on one payload's reading.

**What that test held besides its three vacuous assertions was a pairing
watch, and deleting it opened a hole rather than restoring a consistency.** The
`submit` above those assertions licensed `model.measurement` against
`Payload::ModelMeasurement`, and it was the only construction of that pair
anywhere in this crate. Measured on 2026-09-16 rather than reasoned: with that
arm cut from `pairing_licensed` and nothing else touched, the whole crate gate
`cargo test -p weaver-trace` answered green, so a later act in this crate could
have broken the mapping, passed the per-crate gate Working Process section 6
sets, and merged a recorder refusing every `model.measurement` event as
malformed. The surviving catch sat in `weaver-coordinator`'s own suite, which is a
workspace-run catch and not one the acting crate's gate takes. **The earlier
reading of this cost, that the removal left one construction unbuilt and
restored a consistency with `model.request` and `flush`, is withdrawn as
wrong**, and the watch is restored under a name for the property it can hold,
`the_measurement_is_a_licensed_pair_and_splices_verbatim`: the measurement is a
licensed pair, no other kind takes that payload, and the organ's octets reach
the line unaltered. It fails under each of three cuts taken one at a time, the
arm dropped, the arm widened to any kind, and the render re-encoded through a
`Value`.

**The restored test answers to no record of this Spec, and that is the right
sort rather than an owing.** What it watches is one row of
`trace-kind-payload-mapping-total` and one payload's reading of
`trace-splice-or-shape`, both review-tagged claims made over the whole set of
kinds and of every spliced payload. A `perturbation` tag on either
would claim an instrument for a claim the instrument does not reach, a tag
naming the mechanism its own clause names rather than the nearest test that
touches it, and a node declared for the single row would be a second authority
on a fact `pairing_licensed` already holds, which gate G5 refuses. **The file's
tests do not all name a perturbation**, so its header claims no such coverage.
The remaining mutation documentation is owed under issue #606, rather than
supplied by the three rendering removals named in section 3.

**Which invariant each claim serves, and why most serve none.** Five of the
fifty carry a `grounds` edge, three to `axiom-join-key-travels-with-the-work`
and two to `axiom-contract-is-a-complete-interface`. The other two axioms take
nothing from this crate. `axiom-floor-is-vocabulary-behavior-is-socket` reaches
none of it because this crate is not floor, so the vocabulary clause governs none
of its manifest, and its one seam does not cross a process line, so the socket
clause governs none of its elections. The tee writes on a seam that does cross
one, and that crossing is the coordinator loop's under
`weaver-coordinator-state-contract`, this crate supplying mechanism to a channel it
neither opens nor names, so the clause binds that contract's parties and reaches no
election here. `axiom-organ-and-submodule` reaches none of it because a submodule's
channel with its own organ is that organ's business by the invariant's own words, which
leaves this document nothing to claim under it.
**The test applied is whether the axiom is the reason the claim exists.** Remove
the join-key invariant and this crate has no reason to refuse to infer a turn, no
reason to report pressure rather than author it, and no reason to hold the
envelope out of the tee's election, so those three ground in it.
Remove it and the kind renames are still dotted, the subsystem set is still six
cases, and the payload is still untagged, so those ground in nothing.
**Forty-five claims grounding in no invariant is the expected result and not a
gap**, per Document Format section 4: twenty-one of the fifty are section 3's
event schema and nineteen of those twenty-one ground in nothing, a schema being
representation and representation being what the invariants are not about.

**Two calls are worth stating rather than leaving to be read.** The two contract
edges are the closure of drawn vocabulary. `weaver-coordinator-trace-contract` draws
the event-kind set and the failure vocabulary, and an enum that let a consumer
absorb a new case into a wildcard would leave the drawn set complete in prose and
open in code, which is that invariant's completeness enforced at the type level.
The kind-to-payload mapping's totality reads like the same claim and is not: it is
this document's bookkeeping over its own schema, and no contract is less complete
for it. The second call is section 1's manifest claim. `weaver-types-Spec` grounds
its look-alike no-socket-no-runtime claim in the floor invariant, and the
resemblance does not carry, because that edge runs through the floor-is-vocabulary
clause and this crate is not floor. The apex names this crate's independence where
it classifies it, which is the apex citing a fact rather than supplying the reason
the fact exists.

**Requiring a perturbation-verified test.**

- The envelope flattens: removing `serde(flatten)` fails the recorder's
  no-envelope-member assertion, per section 3.
- A payload-free event omits its payload: removing `skip_serializing_if` fails
  the recorder's no-payload-member assertion, per section 3.
- The turn close is internally tagged: removing the `close` tag fails the
  recorder's clean-close payload assertion, per section 3.
- Canonical form: a monotonic reading beyond the double-safe range round-trips
  exactly, confirmed by watching a consumer parsing it as a double return a
  different number when the decimal-string rule is removed.
- One line per event: an event whose payload carries an embedded newline renders to
  one line, confirmed by watching the stream gain a spurious record when the
  escaping is bypassed.
- Admission precedes the fan-out: a refused submission leaves no record in the
  structure and no line on the stream, confirmed by watching a row appear when the
  refusal is moved after the append.
- One rendering, two holders: the bytes in the structure are the bytes handed to
  the writer, confirmed by comparing them and by watching the comparison fail when
  the writer re-renders from the event.
- Gapless run-scoped sequence under the run's whole traffic, confirmed by watching
  a gap appear when a refused submission consumes a sequence.
- The tee's election on the `load` event: a payload rendered under a
  non-default election carries the rule back off the canonical form, watched to
  fail when the member is dropped from the shape.
- The schema on the `load` event: a load authored through an enter carrying a
  schema names its `sha256`, `version` and `origin`, watched to fail when the
  member is dropped from the shape.
- The envelope is not electable: a distillate carries the five as the canonical
  form spelled them, confirmed by watching the read fail when an envelope member
  is dropped from the frame's shape.
- The projection splices and never re-renders: an elected value whose
  re-rendering would differ from its spelling crosses byte-identical, confirmed
  by watching the comparison fail when the walk re-renders the value.
- The `load` event names its loop and its member: a payload rendered with a
  file-backed composer and a standing member reads both back off the canonical
  form, the digest and the path included, watched to fail when either member's
  serialization is skipped.
- The output carries the session's position: a turn's record carries both counts
  from `ModelOutput`, watched to fail when either count is dropped.
- An answered recall is recorded with its ask and the returned identities, per section
  3, turnless at the enter and carrying the pass's turn from a loop: the recorder
  refuses another kind's payload and a turned recall not from the relay's port,
  watched to fail when the pairing row or the port check is dropped, and the coordinator
  loop authors one at the enter's asks and one per loop recall, watched to fail when the
  authoring is removed at either site.
- Every answered ask of a pass authors one `loop.ask` inside its turn, after the port's
  events and before the return, per section 3: watched to fail when the event is
  dropped, authored before the port's events, or authored for `end` or `refuse`, and a
  value past the line bound is named by digest and length, watched to fail when the
  value is copied whole; arguments past it are named the same way, after the value,
  watched to fail when they are copied whole or digested while the line would fit.
- A loop's `write` authors one `state.write` before its `loop.ask`, per section 3: the
  recorder refuses a value past `STATE_WRITE_VALUE_BOUND`, an empty key, a key past 255
  bytes and a turnless write, watched to fail when any of the four checks is dropped,
  and the coordinator loop authors the event before the `loop.ask`, watched to fail when
  the order is reversed or the event is dropped.
- A found read's `loop.ask` carries `written` and no other `loop.ask` does, per section
  3: watched to fail when the relay drops it, when it copies `written` onto the
  `return` the loop reads, and when the value's digest form drops it.
- A loop's change authors one `state.append`, `state.change` or `state.remove` before
  its `loop.ask`, per section 3: the recorder refuses one with no turn, a source that
  does not precede it, and `values` or a `before` that is not one object inside the
  bound, each watched to fail when its check is dropped; the ask's `written` names the
  record wherever one stands and never on the `return`; and the widest one crosses the
  tee in one piece.
- A query's `loop.ask` carries `name` and `params` as its arguments and the value the
  loop received whole, per section 3: watched to fail when the relay drops `params` from
  the arguments, when it records the member's answer frame in place of the value
  returned, and when it digests the value of a line that fits the bound.
- A loop's own text stands in the close's `reply_text` up to 61440 bytes of its
  spelling, and past it the digest alone, per section 3, watched to fail when the text
  is dropped, when the bound is, and when it measures the text and not its spelling.
- A clean close names its reply and a loop's refusal closes `Stopped { reason: loop }`,
  a break preceded by `loop_broken`, per section 3: watched to fail when the reply is
  dropped and when a break's fault is not authored.
- The identity ask's recall names what the load seated, per section 3. Against the
  member double, two enters whose members answer different prompts record different
  `seated` lists beside identical `load` members, a one-block prompt's entry is the
  sha256 of its text, an empty answer records no recall, and an answer that does not
  parse records its recall without `seated`, watched to fail when the member is dropped
  and when it is taken from anything but the parsed messages' text. With a stand-in SPU
  recording the Open, each entry is the sha256 of one message the Open carried, in the
  Open's order, watched to fail when the open seats anything but the messages digested.
- A restored message is recorded turnless under `message.restored` with the message
  whole, per section 3: the recorder refuses one carrying a turn or another kind's
  payload, watched to fail when the kind leaves `turn_forbidden` or the message
  pairing row.
- A save point taken is recorded turnless under `save_point` with its digest, position,
  name and cause, per section 3, authored by the coordinator loop before `unload` from
  the member's finished answer, watched to fail when `unload` is authored before the
  ask, and never distilled by the tee, watched to fail when `distill` stops refusing the
  kind.
- An admin act is recorded turnless under `admin.act`, directly after `load`, per section
  3, and never distilled by the tee under any election, `all_kinds` included, watched to
  fail when `distill` stops refusing the kind.
- The `unload` event names a joining force apart, per section 3, owed by the lifecycle
  act's code: `forced_by` is absent from a payload no force joined, watched to fail when
  its `skip_serializing_if` is removed, and a joined leave's `unload` carries the
  leave's own `cause` and the force's `forced_by`, watched to fail when the coordinator
  loop writes the joining cause into `cause`. Where a declared bound turns the leave
  forced and a force joins after it, `forced_by` is absent, the bound having been first,
  watched to fail when the coordinator loop records the join.
- A score is recorded turnless with the verdict and the ratio's two terms, per section
  3: the recorder refuses one carrying a turn or another kind's payload, watched to fail
  when the kind leaves `turn_forbidden` or its pairing row, and the port records one per
  run and refuses a verdict inside a turn or with one term alone, watched to fail when
  each of those three checks is removed.
- An unrecovered call is recorded as its own fact, per section 3, owed by the code act
  that answers #31: the coordinator loop authors one `model.unrecovered_call` per entry
  of the answer's `unrecovered` report, in emission order, after `model.output` and
  before the turn's `message.assistant`, its payload carrying the fragment, the reason
  and the grammar, and the recorder refuses one carrying no turn or another kind's
  payload. Watched to fail when the event is omitted, when it is authored after
  `message.assistant`, when the payload's fragment is dropped or differs from the
  `UnrecoveredCall` block's, and when the kind leaves its pairing row.
- Close-on-exec on the descriptors the worker receives, **owed to
  `weaver-coordinator-Spec`** rather than run here, the flag being supplied at the
  coordinator loop's receive site per `weaver-admin-coordinator-contract` section 5. The
  test spawns a child and confirms it does not inherit the handle, watched to fail when
  the flag is removed. This crate runs no part of it, and the reason is
  the corpus's own rule rather than a dependency budget: `weaver-admin-coordinator-
  contract` section 2 makes close-on-exec **a set and not a check**, because a step
  that finds the flag clear and reports rather than repairs leaves the descriptor
  inheritable anyway. A recorder that validated on receive would be that step. An
  earlier draft promised the validation, which would also have required `fcntl`
  through a third dependency this crate's manifest does not carry, so the promise
  and the dependency set contradicted each other before the doctrine settled it.

**This crate's threat walk.** The adversary is the agent reaching its own account
through a tool it elected, and the mechanism is that this crate offers no way to
name the sink: no path-taking constructor, no path stored, nothing to disclose and
nothing to reopen. The perturbation test is the compile-fail set above, and the
attack it defeats is a tool that has read `/proc/self/fd` and wants a second handle,
which fails because there is no call that takes what it learned.

```graph
node: trace-no-async-runtime-no-socket-crate
kind: assertion
tag: manifest

edge: asserts
from: weaver-trace
to: trace-no-async-runtime-no-socket-crate

node: trace-path-shapes-pinned-by-doctest
kind: assertion
tag: compile-fail

edge: asserts
from: weaver-trace
to: trace-path-shapes-pinned-by-doctest

node: trace-receive-shape-pinned-by-doctest
kind: assertion
tag: compile-pin

edge: asserts
from: weaver-trace
to: trace-receive-shape-pinned-by-doctest
```

## 11. The tee

**The distillation surface is a sixth module, `src/tee.rs`, and this section
authorizes it.** The mechanism is this crate's because what is tee'd is its own
rendering, the coordinator loop applies it as the one party that writes, and the tee
selects and never computes, per charter section 11. What the charter and
`weaver-coordinator-state-contract` settle, this section only represents: the types
the rule is held in, the two functions that apply it, and the conduct the applied
tee owes the seam. **This document declares the record for the selection claim**,
per Document Format section 4, which gives an assertion node to the Spec: a
charter says what is needed and why, and a Spec states its subject crate's
records. The instrument is review.

```graph
node: trace-tee-selects-never-computes
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-tee-selects-never-computes
```

**The election is two types, and the rule is held in the shape it is applied
in.**

    pub struct Election {
        pub all_kinds: bool,
        pub keys: Vec<ElectedKind>,
        pub carried: Vec<ElectedKind>,
    }

    pub struct ElectedKind {
        pub kind: String,
        pub paths: Vec<String>,
    }

`Election` is the rule fixed at load, as the contract defines the term, and it is the
agent's schema's, on the operator's ruling of 2026-12-11 that the tee's filter is part
of the schema: `weaver-types-Spec` section 2.1's schema file declares it as its
`[election]`, admin resolves it from the laid file at the inventory and hands it on the
enter, and a changed election is a new agent. Where the rule is written moves none of
the floors below, each kind that crosses whole or never crosses doing so whatever the
election. With `all_kinds` true every kind crosses with its envelope, with it false only
the kinds named in `keys` cross at all, beside the kinds `carried` names (below), and
each `ElectedKind` names one kind as the canonical form spells it beside the payload key
paths elected for it, each path dotted from the payload root. An entry with no paths is
a meaningful election, presence itself being state. `Default` is the charter's default
election, `all_kinds` true and `keys` empty: the envelope of every kind and nothing
more, and the meaning of a schema file with no `[election]`. **`turn.closed` crosses
under every election**, on the operator's approval of 2026-12-29, as its envelope at
least: where `all_kinds` is false and `keys` does not name it, the coordinator loop adds
it with no path. A load after a crash lands the changes of finished turns alone
(`weaver-state-Spec` section 3.1), so the end of a turn must reach state. It is added in
the election itself, so the `load` event's `tee` names it and each record says by itself
what reached state. **`carried` holds what the operator's rules read**
(`state-management-spec-16` TF-CARRY): each rule's kind with every payload path its
conditions and copies name, resolved by admin beside `keys`, which it leaves as the
operator elected. **A line of a carried kind crosses whatever `all_kinds` and `keys`
say**, since a rule runs on every line of its kind the recorder accepted
(`state-management-spec-16` section 1 and TF-LOSS): where the election names the kind
its pairs are the election's, and where it does not the frame holds the envelope and no
pair but those this section has cross under every election, the members `distill` adds
to a `turn.started` line and the kinds it distills whole (below). The floors below hold:
`save_point` and `admin.act` never cross, and `turn.path` and `match` cross as their
envelopes only, a carried path included. A line of a carried kind crosses with its
carried paths' pairs in the frame's own `carried` member, beside `pairs`, under a bound
this crate holds: no carried pair whose raw spelling passes 61,440 bytes, none whose
addition would take the frame's carried pairs past `CARRY_FRAME_BOUND`, 131,072 bytes,
and none whose addition would take the whole frame, with its newline and every name it
may leave out, past `CARRYING_FRAME_BOUND`, 204,800 bytes, each path left out for size
named in the frame's `elided`. A carried pair is measured as the frame renders it: its
key's JSON spelling, the colon, the value's raw spelling and one comma. **The whole
frame's bound is three numbers together**: the carried pairs' 131,072, the names'
`CARRY_NAMES_BOUND`, 8,192, which is the election's own rendering bound
(`SCHEMA_ELECTION_BOUND`, `weaver-types-Spec` section 2.1), and 65,536 of envelope and
elected pairs, up to which a rule loses none of its room. **A frame whose envelope and
elected pairs alone pass `CARRYING_ELECTED_BOUND`, 196,608 bytes with the newline, gains
nothing and names nothing**: it is the election's own to the byte, and the member tells
it by its length (`weaver-state-Spec` section 4). A compile-time check holds each sum,
and the coordinator loop, which links both crates, holds the floor's numbers equal to
these. The paths are judged in the order `carried` names them, and a path left out stops
none after it. A path the line's payload does not hold is in neither member, and each
member is absent from a frame where it would be empty, so a frame no rule reads is the
frame it was. A path `keys` already names crosses in `pairs` alone. **So no one frame
detaches the tee by a rule's addition**: a frame the rules add to is at most 204,800
bytes, which one nonblocking write puts whole into the socket's default send buffer of
212,992 where nothing large is unread there. **A burst is not bounded, and a rule's
copies make it likelier**: the buffer is shared with every frame the member has not yet
read, and a write that does not fit detaches the tee, as before. Measured on 2026-12-25
on Linux 7.3 over a socket pair of the default buffer, one nonblocking write takes at
most 219,264 bytes with nothing or twenty 600-byte frames unread, 182,720 with fifty
such, 146,176 with 65,536 bytes unread, 109,632 with 131,072 and 36,544 with 196,608. So
two frames of the largest size sent before the member reads the first detach it. The tee
measures sizes and selects, and the rules run in the member, never here. The authority
split of section 3 governs these fields, the declared shape being `weaver-types-Spec`
section 2's and the term's meaning the contract's, and what this section owns is their
spelling here, snake_case, because this type is the opener's wire form and the custodian
parses it by these names.

**`opener` renders the seam's first frame.** One function, over the session, the
election and, where the enter carried one, the laid schema, its bytes and their sha256
as the enter named it, rendering an object holding them and the newline that
terminates it: `session`, `election` and, where a schema rides, `schema`, an object
holding exactly `sha256` and `bytes`. The schema's bytes ride as one JSON string, the file being UTF-8
(`weaver-types-Spec` section 2.1), escaped as the canonical form escapes a string, so
the opener grows by up to 65536 bytes plus their escapes. It is the first traffic on
every standing of the channel, sent whole and never per event, per the contract's
ingest clause: the custodian stands the schema and builds its indexes from the election
before the first distillate, and the session rides beside the rule per the ruling of
2026-08-20, all three being load-declared facts standing for the channel's life.

**`distill` applies the rule to one canonical line, and it is selection only.** The
function takes the line and the election and returns the distillate frame or `None`, and
`None` means the election did not match, the event costing nothing and the trace
remaining complete regardless, because the tee reads the stream and never thins it. The
frame is the contract's distillate shape, the envelope whole and the elected pairs
beside it, with, for a carried kind, the `carried` pairs and any `elided` paths (below).
**A turnless `message.system` line distills whole under every election**, per charter
section 11: `distill` matches it before the election is consulted and carries one pair
per top-level payload member, the value that member's canonical JSON, so the seated
prefix reaches the store as the record rendered it whatever the operator elected, and
the election's paths for the kind add nothing to it. A line this crate rendered always
parses, so a parse failure here is unreachable in custody and answered by not
distilling, the guard standing against a caller outside custody rather than a case
inside it. **A `message.restored` line distills whole too**, as of 2026-09-26 (#697): it
is the conversation a branch's run opened under, and a restore from that branch rebuilds
it from what custody holds, so no election may thin it. **A `state.write` line distills
whole too**, as of the loop contract's version 3 (`weaver-coordinator-loop-contract`
section 2.2): it is a value a loop put into state, and reaching the store is its whole
point, so `distill` matches it before the election is consulted, as it matches the
turnless `message.system`, and carries one pair per top-level payload member, `key`,
`value` and, where they stand, `origin` and `derived_from`, each that member's canonical
JSON. The instrument is perturbation: a write under an election that names no kind,
`all_kinds` false and `keys` empty, distills with every pair, watched to fail when the
floor is removed. **A `state.clear` line, a `state.append` line, a `state.change` line
and a `state.remove` line distill whole too**, by the same match before the election and
one pair per top-level payload member (section 3): the clear's `tables`; the append's
`table`, `append`, `values`, `origin` and, where it stands, `derived_from`; and the
other two's `table`, `write`, `values`, `before`, `origin` and, where it stands,
`derived_from`. Were a remove left out, a rebuild from what the store holds would bring
the row back, and a changed one as it was. Each is a change of state, and the store's
event rows must hold it whatever the operator elected, as they hold a write. **A
`conversation.set` line distills whole too**, by the same match, `channel`,
`conversation` and `uid`. **A `turn.started` line carries its `source`, `loop` and
`conversation` under every election**, on the planning seat's note of 2026-12-16 that
the store lands a turn's keys whatever the operator elected: `distill` adds the three as
pairs before the election is consulted, wherever they stand, and the election adds any
other pair it names, so the store's `turn` table and a rebuild of it never depend on the
election (`weaver-state-Spec` section 3). **`exchange` and `person` are no such
members**: they cross as any member does, by the election or because one of the
operator's rules reads them (`state-management-spec-16` TF-CARRY). **A `turn.path` line
and a `match` line cross by the election as their envelopes only** (section 3): the
election decides whether the envelope crosses, as for every kind, and no election
carries a member of their payloads. The instrument is perturbation: a run whose election
names `all_kinds` true distills each with no pair, watched to fail when the rule is
removed. **A `save_point` line never crosses**, whatever the election, per section 3 and
the charter's section 3: `distill` refuses the kind before the election is consulted,
`all_kinds` and an election naming it included. **An `admin.act` line never crosses
either**, by the same refusal and per section 3: it is admin's record of the agent,
which the agent's loop must never read back through a holding. **A
`model.unrecovered_call` line takes the election like every turned kind**, its envelope
crossing under the default and its payload's paths where an election names them, no rule
of its own standing here, per section 3, and the fragment reaches state in the
conversation's view too, as the `UnrecoveredCall` block of the turn's
`message.assistant`, wherever the election carries that kind's content. Two properties
of the read carry assertions.

**The envelope is not electable, and no election can produce an unattributable
row.** Every distilled event carries session, run, turn, kind, and sequence as
the canonical form spelled them, the turn absent exactly where the record held
none, and the election ranges over payload key paths alone, per charter
section 11. The instrument is perturbation: a distillate is read back for the
five, watched to fail when an envelope member is dropped from the frame's
shape.

```graph
node: trace-tee-envelope-not-electable
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-tee-envelope-not-electable

edge: grounds
from: trace-tee-envelope-not-electable
to: axiom-join-key-travels-with-the-work
```

**A distillate's pairs are written in the byte order of their keys**, whatever the
order of the payload's members or of the election's paths: `distill` gathers them into
an ordered map keyed by the member name or the dotted path, so the same line under the
same election always distills to the same bytes, and a reader that sorts by key reads
them in the order written.

**What crosses is the canonical bytes, never a re-rendering.** The line is read
with its payload held as raw text and each elected path walked by reparsing one
object's keys at a time, so the value that crosses is byte-identical to the
canonical form's spelling and a number the renderer spelled one way cannot
come out another, which is section 2's decimal-string rule surviving the seam.
A path the payload does not hold is absent from the pairs, a miss costing
nothing. The instrument is perturbation: an elected value whose re-rendering
would differ from its spelling crosses and is compared as bytes, watched to
fail when the walk re-renders instead of splicing.

```graph
node: trace-tee-projection-verbatim
kind: assertion
tag: perturbation

edge: asserts
from: weaver-trace
to: trace-tee-projection-verbatim
```

**`Tee` is the applied rule: the session, the election, and the seam's end,
held together from the coordinator loop's attach at load.** `open` takes the channel,
the session, the election and the laid schema where the enter carried one, sends the
opener as the channel's first traffic, and fails where the seam refuses it. **The
opener is sent blocking, under a send timeout (`SO_SNDTIMEO`) of ten seconds, before
the channel turns nonblocking**, so
an opener grown by the schema to up to 65536 bytes plus their escapes is never a single
nonblocking write, which a socket buffer smaller than the opener would answer in part
and the tee would read as a broken peer before the member had read a byte. `open` runs
at the attach, before any turn, so the wait costs no turn, and a timeout that passes
fails `open` as a refusal does. **The timeout bounds each wait for room in the member's
buffer, not the whole send**: a member that reads nothing fails the send ten seconds
after its buffer fills. Room frees only as the member reads whole a buffer the send
queued, since the socket keeps a partly read buffer until it is read whole, so a member
that reads in small pieces can also meet the timeout while it is still reading, and the
send fails as any other. **A send that fails, times out or returns short shuts the
channel down for both directions** (`shutdown(2)`) before `open` fails, so every clone
of the descriptor, the state seam's included, meets the end: the member never waits on
half an opener, and refuses what reached it as a malformed opener. The whole send is
spent inside the load bound admin holds for `Ready` (`weaver-admin-Spec` section 2,
`load-bound-seconds`, 900 by default), which bounds a slow member's send, and a load
bound below the opener's timeout is the operator's to avoid. `feed` takes one canonical line
and answers `false` where the seam is broken and the tee is done. The holder is
the recorder: section 6's writer carries the applied tee beside the stream,
feeds it each admitted line at the fan-out, and detaches it on `false`, so the
conduct this section binds is the writer module's as much as this one's.

**The tee never blocks the turn path.** The channel is set nonblocking at
`open`, once the opener is sent, a peer whose buffer is full is treated as the same
breakage a closed peer is, and under either the distillate is lost and never the turn:
no buffering, no retry, and no distilling until the next load, per the contract's
dead-peer clause. A partial write followed by `false` is safe because the
caller detaches the tee and the drop closes the channel, so the reader meets
end-of-stream and discards the truncated tail as an unfinished line. The
instrument is review, the claim prohibiting every form of waiting and a named
test reaching only the forms it names.

```graph
node: trace-tee-no-turn-backpressure
kind: assertion
tag: review

edge: asserts
from: weaver-trace
to: trace-tee-no-turn-backpressure
```

## 12. Open elections

- **Whether apex section 5.1 reaches this crate at all.** Section 10 argues it
  reaches nothing here, on two grounds: this crate is not floor, so the vocabulary
  clause governs none of its manifest, and its one seam does not cross a process
  line, so the socket clause governs none of its elections. **Four other Specs
  ground in that invariant one or other of the two manifest claims this crate
  states bare**, the no-internal-dependency claim at `weaver-traits-Spec` section 1
  and `weaver-analysis-Spec` section 1, and the no-runtime-no-socket-crate claim at
  `weaver-types-Spec` section 1 and `weaver-diagnostic-Spec` section 1. The last of
  those is this record's mirror, with the same `link` seam and the same
  crossing-no-process-line fact read to the opposite conclusion. **So either this
  section's argument is wrong or those four edges are**, and the question is not a
  count. Note that the first ground reads against the apex's own words, 5.1 saying
  in terms what a crate outside the floor links and takes from it. Opened
  2026-09-14 by the parity act of issue #569, which drew the two edges here and
  withdrew them on the rule at Document Format section 4 that a reason covering a
  whole document is a stated reason. Nothing in that issue owns the answer:
  `act-15`'s remit is a recount.
- **The in-RAM read cost.** Section 4 elects rendered lines plus an envelope index,
  which costs one parse per message per prompt assembly. Reopened by a measurement
  showing that cost material against the decode it precedes, which is the charter's
  staged entry condition read forward.
- **The queue's high-water mark**, the depth at which pressure is reported rather than
  the depth of the queue itself. Settled by a measurement against the service's intake
  at a real rate, which is the same measurement that sets the default of the service's
  `--trace-buffer` ceiling (`weaver-admin-operator-contract` section 8.5.2), and the two
  settle together.
- **The satellite types.** `Sequence`, `MonotonicNs`, `Subsystem`'s Rust
  spelling, `FieldName`, `WriteError`, `StopReason`, `OwnedFd`'s wrapper if
  one is taken, and from the trace act, `TemplateId`, `ModelId`,
  `WeightsHash`, `TokenId`, `Bits`, `Finish`, `PromptBlock`, and
  `DecodeTimings`. The last two carry shape rather than only a name:
  a block names the span of the token sequence it covers, and the timings
  carry what the charter's row enumerates. Identifier and newtype choices with
  no cross-crate consequence,
  listed so what this Spec leaves to a builder is complete rather than implied.
  `Sequence` and `MonotonicNs` carry the decimal-string rendering of section 2,
  which is a constraint on their serde implementation rather than on their Rust
  shape.
- **A typed variant for the tool bracket's two payloads**, which cross as `Deferred`.
  Their shape is stated in section 3, and a variant changes no byte of the record.
- **The weight this crate carries at all.** The charter stages the question of how
  much durability machinery survives its obligations. This Spec's answer is the
  six modules of section 1 and nothing further, and the entry condition is the
  Spec pass, which is now, so the item closes here rather than being carried:
  canonical rendering, an append-only structure, a bounded queue with an
  interrogable boundary, and a typed failure set are what the obligations demand,
  and anything beyond them would be weight this program did not ask for.
