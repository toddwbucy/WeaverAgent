//! conforms: types-loop0-encoding-json
//! conforms: types-tagging-test
//! conforms: types-envelope-bound-64k
//! conforms: types-socket-seqpacket
//! conforms: types-frame-survives-arbitrary-octets
//! conforms: types-enter-binding-disagreement-unrepresentable
//!
//! The loop 0 wire vocabulary, per `weaver-types-Spec` section 4: the envelope
//! every organ channel carries and loop 0's trio, named for the loop whose
//! traffic it carries. Loop 0's traffic is JSON, one envelope to one message,
//! low in volume and diagnostic in audience. The tagging follows the mechanical
//! test the two floor Specs share: a fieldless enum is a plain renamed string,
//! an enum whose every variant is struct-shaped or wraps a struct is internally
//! tagged, an enum with any variant wrapping a primitive, a sequence, or
//! another tagged enum is adjacently tagged, and the same arm takes a variant
//! wrapping a struct that carries a spliced member, internal tagging buffering
//! the read side into a shape that cannot represent pre-serialized JSON.
//!
//! The socket type election (`SOCK_SEQPACKET`) and the boundary obligations bind
//! the pair-creating crates, per the Spec; this crate opens no socket and the
//! one number a builder needs is [`MAX_ENVELOPE_BYTES`].

use serde::{Deserialize, Serialize};

mod plan;

use crate::config::{FieldName, GateInstruction, SpuInstruction, ToolName};

/// The receiver's buffer bound: a message exceeding it sets the truncation flag
/// and is treated as a channel fault rather than a message, because a silently
/// shortened directive is the failure mode the boundary property was elected to
/// prevent. Generous against loop 0's traffic, whose largest case is an enter
/// payload of identifiers.
pub const MAX_ENVELOPE_BYTES: usize = 64 * 1024;

/// The decode seam's total message bound, per `weaver-types-Spec` section
/// 4.4's segment series: a frame past the envelope crosses as a preamble
/// and counted slices, reassembled under this bound. Eight mebibytes,
/// elected against the close's growth - a four-thousand-token turn's close
/// measures in the hundreds of kibibytes, so the bound covers a sixteenfold
/// cap without renegotiation.
pub const DECODE_MESSAGE_BOUND: usize = 8 * 1024 * 1024;

/// **The lower bound**, per `weaver-coordinator-Spec` section 6 on the operator's
/// ruling of 2026-10-09 on #1: a draining gate answers `GateStopped` within
/// it, its owed writes done or their deliveries lost, and the harness waits
/// on the answer no longer before it closes the gate's channel and reaps.
/// Defined here once, the floor, so the gate and the harness read one value.
pub const LOWER_BOUND_MS: u64 = 10_000;

/// **The loop's pass bound**, per `weaver-coordinator-loop-contract` section 5 on
/// the Planner's ruling of 2026-11-25: the loop relay's waits on the loop's
/// socket in one pass, reads and sends together and the slices of a segment
/// series included, are summed, and the pass breaks when the sum passes this.
/// The harness's time inside a port call is not counted. The loop's `hello`
/// has a bound of its own of the same length. Defined here once, the floor,
/// beside the lower bound.
pub const LOOP_PASS_BOUND_MS: u64 = 10_000;

/// **What a loop has left once the operator stopped its pass**, per
/// `weaver-coordinator-loop-contract` section 5 on the operator's approval of
/// 2026-12-28: the loop's own time to end the pass, counted as the pass's bound
/// is and never past what that bound left. Past it the pass breaks, so a stop
/// ends a loop that does not answer.
pub const LOOP_STOP_BOUND_MS: u64 = 250;

/// **What the loop has to exit in a leave**, per `weaver-coordinator-Spec`
/// section 2.5 on the Planner's ruling of 2026-12-30 on #170: its socket is
/// closed, and past this it is killed, so a loop that does not read its end
/// of file never holds the save point back, and admin's window outlasts it.
pub const LOOP_EXIT_BOUND_MS: u64 = 2_000;

/// **The asks one pass may make**, per `weaver-coordinator-loop-contract` section
/// 3: the relay counts the asks of the open pass, and the next past this is a
/// break, so a loop that asks without end cannot hold its pass open.
pub const LOOP_PASS_ASKS: u64 = 64;

/// **The leave bound**, per `weaver-admin-Spec` section 3 (I3): admin waits
/// this long on a harness's `Left` from the moment a force can act, and the
/// harness's legs from the lower on sum inside it, the trace's drain, the
/// SPU's `Release` and the reaps sharing what the lower and the save point's
/// legs leave (`weaver-coordinator-Spec` section 6, the shared deadline).
/// [`leave_bound_ms`] is the bound a reader takes.
const LEAVE_BASE_MS: u64 = 150_000;

/// **The bound of one save or lay of the agent's files**, per
/// `weaver-shell-con-Spec` section 11: the gate sends it to shell-con as
/// the request's `timeout_ms`, and every wait around that request grows by it.
pub const FILES_BOUND_MS: u64 = 120_000;

/// **The most bytes the `files` line of one tool call takes as the gate's
/// message carries it**, escaped as one JSON string
/// (`weaver-gate-shell-con-contract` section 3). It is for the trace and no
/// model, so it is not held to `tool-answer-bytes`. shell-con, which links no
/// floor crate, holds a copy.
pub const FILES_LINE_BOUND: u64 = 60_000;

/// **What the last lines of a side run's trace have to be written** once its
/// fork ends or is cut (`weaver-coordinator-Spec` section 6.3). A leave that
/// cuts a fork spends it before its own legs, so admin's wait grows by it.
pub const SIDE_DRAIN_BOUND_MS: u64 = 10_000;

/// The leave bound of one agent. `files` says the agent is granted shell-con,
/// whose save at the leave then stands inside the bound. The two numbers are
/// stated here alone, so admin and the coordinator loop read one value.
pub const fn leave_bound_ms(files: bool) -> u64 {
    if files {
        LEAVE_BASE_MS + FILES_BOUND_MS
    } else {
        LEAVE_BASE_MS
    }
}

/// The entered Diagnostic replay's cancellation interval, starting at the
/// first accepted interruption and capped by earlier enclosing deadlines.
/// The harness owns that interval under its Spec section 6.2. It changes
/// neither the optional graceful-drain bound nor admin's Stop deadline.
pub const DIAGNOSTIC_CANCEL_BOUND_MS: u64 = 60_000;

/// **The gate's settle margin**, per `weaver-gate-Spec` section 4: a draining
/// gate answers `GateStopped` at most this far inside the lower bound, timed
/// from hearing the `Lower`, so its answer reaches a harness still waiting the
/// full bound (the operator's ruling of 2026-10-09 on #1, the mechanism of the
/// 10-second bound and not a further leg).
pub const LOWER_SETTLE_MARGIN_MS: u64 = 1_000;

/// The segment series' preamble, per `weaver-types-Spec` section 4.4:
/// exactly two members, both unsigned, and nothing else - the
/// unknown-field refusal is what makes a three-member kindless frame a
/// fault rather than a guess. The floor holds the shape and no logic:
/// each side of the seam owns its own segmentation and reassembly, per
/// the charter's one-rule carve-out.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SegmentPreamble {
    pub segments: u64,
    pub bytes: u64,
}

/// One message on an organ channel.
///
/// Three members of one object, nothing flattened, so no two layers can
/// contribute one key:
///
/// ```text
/// {"exchange":{"opener":"admin","ordinal":7},
///  "position":"open",
///  "payload":{"kind":"directive","body":{"kind":"load","agent":"alpha"}}}
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrganEnvelope {
    pub exchange: ExchangeId,
    pub position: Position,
    pub payload: Payload,
}

/// The opening party and an ordinal, per `weaver-organ-channel` section 1.
/// Naming the party rather than carrying a bare bit is what lets a capture read
/// as itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExchangeId {
    pub opener: Opener,
    pub ordinal: u64,
}

/// The four parties that hold an organ channel. The enum grows when an organ
/// does, which is a floor edit in the act that charters the organ.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Opener {
    Admin,
    /// A stored terminal pair written before 2026-12-30 spells this
    /// `harness`, and the member parses it again, so both words are read.
    #[serde(alias = "harness")]
    Coordinator,
    Spu,
    Gate,
}

/// A message's position in its exchange: open, continue, or close, per
/// `weaver-organ-channel` section 1. Three rather than two because the channel
/// layer permits an intermediate message between a directive and its answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    Open,
    Continue,
    Close,
}

/// What an envelope carries: a typed enum rather than octets, which is what
/// makes the encoding legible. Adjacently tagged, because its variants wrap
/// enums that carry a tag of their own.
///
/// A later loop's vocabulary enters this enum in the act that charters that
/// loop. `Fault` enters on different grounds: a fault report is what any organ
/// hands the harness across whatever channel it holds, and the gate has no
/// second socket to carry it.
// The size skew is the admit's instruction, loop 0's low-volume diagnostic
// traffic: twice per run and once per stop, so a box would trade wire-shape
// churn for nothing measurable. The lint crossed its threshold when the
// instruction gained the classify role, not when the shape changed kind.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "body", rename_all = "snake_case")]
pub enum Payload {
    Directive(LifecycleDirective),
    Answer(LifecycleAnswer),
    Refusal(LifecycleRefusal),
    Frame(TurnFrame),
    Fault(FaultReport),
    /// The execution exchange's ask, harness-opened per recovered call, as of
    /// the tool workflow's opening act: the enum's own rule, a later loop's
    /// vocabulary entering in the act that charters that loop.
    Tool(ToolExecution),
    /// The execution exchange's answer, closing it, one of the four contents
    /// `weaver-coordinator-gate-contract` section 2 names.
    ToolAnswer(ToolOutcome),
    /// **The list of the files a call changed**, gate to coordinator loop, of
    /// the open execution at the continue position and before the answer
    /// closes it (`weaver-gate-shell-con-contract` section 3). It is the object of
    /// shell-con's `files` line, which the gate hands on unread. No model is
    /// given it.
    ToolFiles(String),
    /// Cancel the open execution at the continue position.
    ToolCancel,
    /// Interrupt the open execution for unload or a failed state flow. The
    /// gate accepts only those two causes and answers after containment.
    ToolInterrupt {
        by: KillCause,
    },
    /// Save the agent's files, coordinator loop to gate, outside any open
    /// execution (`weaver-shell-con-Spec` section 12.2). It carries
    /// nothing: shell-con saves the folder it holds.
    FilesSave,
    /// The save's answer, closing it.
    FilesSaved(FilesOutcome),
}

/// What a save of the agent's files came to, told apart by tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum FilesOutcome {
    /// The files are in the store, `list` naming them: its count of files and
    /// bytes, and the names left out for being no file, folder or link.
    Saved {
        list: String,
        files: u64,
        bytes: u64,
        skipped: u64,
    },
    /// No list was made. `detail` is for a reader and is judged by nothing.
    Failed { word: FilesWord, detail: String },
}

/// Why the agent's files were not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilesWord {
    StoreFull,
    StoreFailed,
    TimeOut,
    /// shell-con is gone, or answered out of its contract.
    ShellConLost,
}

/// One tool call as it crosses the gate seam: the name and arguments exactly
/// as the family parse recovered them from the emission, uninterpreted by
/// the harness that carries them, and the caller's clock, per
/// `weaver-coordinator-gate-contract` section 2 as amended by the tool boundary
/// ruling: one clock, the caller's, validated against the tool's declared
/// maximum at the refusal layer and adopted as the kill clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolExecution {
    pub name: ToolName,
    pub arguments: String,
    /// The caller's clock in milliseconds. The unit is this definition's
    /// election, the contract fixing the rule and not the representation.
    pub clock_ms: u64,
}

/// The four contents an execution's answer carries, told apart by tag
/// alone, every one of them content rather than a channel fault, because
/// each is a fact the model must learn. The rule beneath the four is who
/// speaks in the return: a result is the tool's own words, a refusal is the
/// gate's voice with nothing run, an error is the machinery's, and a kill
/// carries no tool voice by construction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ToolOutcome {
    /// The invocation ran and the tool answers in its own words. For the
    /// shell a nonzero exit is a result, accounted in content, not an
    /// error.
    Result { content: String },
    /// Nothing ran, and the gate speaks in its own voice: a name it does
    /// not hold - never a nearest match, the family registry's discipline
    /// one organ over - malformed arguments, or a clock beyond the
    /// declared maximum. No side effect exists.
    Refused { reason: String },
    /// The invocation machinery failed - the fork, a pipe, the supervisor -
    /// and the account's speaker is the infrastructure, never the tool.
    Errored { detail: String },
    /// The caller's clock expired or the caller cancelled, and the gate killed the invocation's
    /// whole process group. No account from the tool exists by
    /// construction - the absence of the tool's words is the fact - and
    /// output drained before the kill rides as an attachment, never a
    /// result.
    Killed {
        partial: Option<String>,
        by: KillCause,
    },
}

/// What ended a killed execution, per the gate contract's one-clock rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KillCause {
    Clock,
    Cancel,
    /// The agent's unload interrupted the call (`ToolInterrupt`): never
    /// finished, and re-runnable after the reload.
    Unload,
    /// The state flow failed. The gate contained the call, but the failed run
    /// cannot publish a save point or treat this as an operator unload.
    FlowFailure,
    /// The gate died with the call open and the harness closed it: its outcome
    /// indeterminate, never re-run automatically.
    Fault,
    /// A process of the program was killed for passing the limit on its
    /// memory. shell-con's answer alone says it
    /// (`weaver-gate-shell-con-contract` section 3): no cancel or interrupt
    /// names it.
    Memory,
}

/// The organs that refuse inside a fan-out: only the SPU and the gate. Admin
/// does not refuse to itself and the harness returns the aggregate rather than
/// appearing inside it, so reusing the four-case `Opener` would let a
/// well-typed aggregate claim that admin refused as an organ.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusingOrgan {
    Spu,
    Gate,
}

/// One directive type for loop 0, carrying every case that crosses any of its
/// four seams; each contract's vocabulary clause names the subset that crosses
/// its own. Internally tagged, which is why every case carrying a value takes a
/// struct variant. Exhaustive: a case added later breaks every consumer's match
/// at compile time, in the same act that edits the floor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LifecycleDirective {
    /// Root's exact fixed-file proposal; interpretation belongs to the worker.
    #[serde(deserialize_with = "plan::directive")]
    PlanUpdate {
        cause: crate::Cause,
        document_sha256: crate::state_flow::Digest,
        document: String,
    },
    /// Boxed, per `weaver-types-Spec` section 4.2 as of 2026-09-06 and issue
    /// #475: the payload carried the enum's whole size onto every unit
    /// variant, and a boxed field crosses the seam as the field does.
    Enter {
        payload: Box<EnterPayload>,
    },
    /// The cause rides each change, per `weaver-types-Spec` section 3.1, and
    /// the harness records it on the unload event. **`forced` is admin's
    /// `force-unload`**, as of A3.2 on the operator's ruling of 2026-10-06 on
    /// #1, **and a load's rollback** (the #94 survey's S10), which undoes a
    /// run that never served: the harness then leaves without its leave save
    /// point and records on the `unload` event that it was not taken; false,
    /// the leave does not complete without one.
    Leave {
        cause: crate::Cause,
        forced: bool,
        /// **True only on a load's rollback**, required on the wire with no
        /// default (the lifecycle act, 2026-10-09): the harness tells a
        /// rollback by the directive and never by its own position.
        rollback: bool,
    },
    /// **A `force-unload` joining an `unload`'s pending leave** without the
    /// invocation lock, per `weaver-admin-Spec` section 3, the forced unload,
    /// joining: the leave turns forced from where it stands.
    JoinLeave {
        cause: crate::Cause,
    },
    /// **A save point on demand**, admin's `save-point` verb, as of A3.2: the
    /// harness, at rest, takes one through the state seam's four legs,
    /// authors the `save_point` event and answers `SavePointTaken`.
    SavePoint {
        cause: crate::Cause,
    },
    /// The harness records the cause on a stopped turn's close.
    Stop {
        cause: crate::Cause,
    },
    /// **Answer the held turn** (`weaver-admin-coordinator-contract` section 3,
    /// the seventh exchange): `release-turn`'s or `refuse-turn`'s answer, the
    /// run and the turn as the `held` record's envelope names them, and the
    /// uid sudo reports. The person's principal never crosses.
    HeldTurn {
        answer: HoldAnswer,
        run: String,
        turn: String,
        uid: u32,
    },
    /// **Set a channel's conversation** (`weaver-admin-coordinator-contract`
    /// section 3, the eighth exchange): the route's `position`, the
    /// conversation or `None` to clear it, and the uid sudo reports.
    SetConversation {
        channel: u64,
        conversation: Option<String>,
        uid: u32,
    },
    /// **Set the run aside and play on from a cut beside it**, on the same
    /// model (`weaver-admin-coordinator-contract` section 3): the side run's
    /// name, what its memfd holds as an enter that plays on names it, and the
    /// lineage of the save point with `built_from` in it. `replay`'s `go_on`
    /// holds no state's stream where the state member makes the tables from
    /// its own file. The cause is the side run's own, on its `load` and its
    /// `unload`.
    Fork {
        cause: crate::Cause,
        run: RunId,
        replay: Box<crate::replay_stream::EnterReplay>,
        lineage: Lineage,
    },
    /// **End the fork that stands**, and serve the run again.
    EndFork,
    /// **Observe the run**, per `weaver-admin-coordinator-contract` section 3 as
    /// of 2026-09-04: admin asks what stands and carries nothing, and the
    /// harness answers `State` from whichever position it holds, the load's
    /// facts beside the state where a run stands. Authors nothing.
    Observe,
    Admit {
        instruction: SpuInstruction,
    },
    Release,
    /// **The graceful unload's first act at the gate**, a `ToolInterrupt`
    /// preceding it where a tool call is out: the gate stops admitting and
    /// answers `GateQuiesced` once every frame it admitted is flushed.
    Quiesce,
    /// **Two fields because two authors.** The instruction is the operator's
    /// election carried uninterpreted, and the socket is the program's
    /// deployment fact, supplied by the harness inside the unit's runtime
    /// directory so the manager's create-and-destroy makes a stale pathname
    /// unreachable, per `weaver-gate-PRD` section 2. A single field would put
    /// the operator's name on a value they do not choose.
    /// The shell's grant rides beside them where the declaration elects the
    /// shell (#29), its own field for the same reason: admin authors its
    /// paths. Absent, the gate holds no shell.
    /// shell-con's grant rides beside the shell's where the declaration elects
    /// `run_python` or `write_file` (`weaver-types-Spec` section 2), for the
    /// same reason, and absent rather than null where it elects neither.
    /// `files` is the list of the agent's files shell-con lays before the gate
    /// binds its socket, a sha256, absent where the run names none.
    Raise {
        instruction: GateInstruction,
        socket: std::path::PathBuf,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shell: Option<crate::config::ShellGrant>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shell_con: Option<crate::config::ShellConGrant>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        files: Option<String>,
    },
    Lower,
    Load {
        agent: AgentName,
    },
    Unload {
        agent: AgentName,
    },
    Validate {
        agent: AgentName,
    },
    Show {
        agent: AgentName,
    },
    /// The three verbs of A3.2 as the command line mirrors them, the first
    /// named apart from the directive the worker receives.
    SavePointVerb {
        agent: AgentName,
    },
    Restore {
        agent: AgentName,
    },
    ForceUnload {
        agent: AgentName,
    },
}

/// What the harness reports of a finished save point, as of A3.2 on the
/// operator's rulings of 2026-10-06 on #1: its digest, the finished name the
/// member gave it, the position it covers (`run`, `sequence`, `turn`, the
/// stamp's), and the trace position of the `save_point` event, its own run
/// and sequence (`event_run`, `position`), so admin's manifest records the
/// event's position without reading the record. **The two runs differ**
/// after a restore under an election that keeps the load out of state: the
/// covered position is the prior run's until a distillate lands, the event
/// is the standing run's (Codex on #94, round 6). **No member but these**
/// (#99, K9): admin writes the report into a root-owned manifest, so a
/// report carrying any other field is refused rather than read past.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavePointReport {
    pub save_point: String,
    pub name: String,
    pub run: RunId,
    pub sequence: u64,
    pub turn: u64,
    pub event_run: RunId,
    pub position: u64,
    /// The sha256 of the list of the agent's files that the save point names
    /// (`weaver-shell-con-Spec` section 11), absent where it names none.
    /// Admin writes the manifest's from the file it reads and never from
    /// here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<String>,
    /// **The prompt the save point holds**, per `weaver-admin-coordinator-contract`
    /// section 3 and the act's one exception (the planning seat's decision of
    /// 2026-12-04): the sha256 of the one turnless message the next load
    /// would seat from it, `null` where it would seat none, and absent where
    /// it would seat several, so admin writes no `prompt` member on the
    /// manifest line and `read-prompt` answers `PromptUnknown`.
    #[serde(
        default = "HeldPrompt::several",
        skip_serializing_if = "HeldPrompt::is_several"
    )]
    pub prompt: HeldPrompt,
    /// **The entries a state-form seed's `Seeding` run wrote and read back**,
    /// per `weaver-types-Spec` section 4 on the operator's ruling of
    /// 2026-12-10: their canonical form's sha256 and their count, present
    /// wherever the enter named entries, a count of zero included, and absent
    /// on every other report, so a prompt-form seed's report keeps its earlier
    /// bytes. Admin writes it on that run's manifest line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entries: Option<SeedEntries>,
    /// **The save point the run loaded, where it then served nothing**, by its
    /// sha256 (`weaver-admin-coordinator-contract` section 3): between its load
    /// and its leave the run authored nothing, and no change of a crash landed
    /// at the load. The leave's own closing turn is not counted. Absent
    /// wherever the run did anything, loaded none, or cannot say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_since: Option<String>,
}

/// **A state-form seed's entries, named by digest and count**
/// (`weaver-types-Spec` section 4): the sha256 of their canonical form, the
/// `entries` array spelled compactly (`weaver-admin-Spec` section 4), and the
/// array's length. The enter names the memfd it carries by these two, and the
/// harness's report names the entries it wrote by the same two.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeedEntries {
    pub sha256: String,
    pub count: u64,
}

/// **One entry `StateSeeded` names** (`weaver-types-Spec` section 4): its
/// key, the sha256 of its value's spelling as the record holds it, and that
/// spelling's byte count. No value crosses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeededEntry {
    pub key: String,
    pub sha256: String,
    pub bytes: u64,
}

/// **What a save point holds of a prompt**: the sha256 of its one turnless
/// `message.system`, the prompt a `Seeding` run entered or a load seated,
/// none, or several (an agent seeded by more than one seeding turn before
/// the prompt went through admin). On the wire, a 64-hex string, `null`, or
/// the member absent. **`Several` has no value of its own**: serializing it
/// alone is an error, so a member of this type carries
/// `skip_serializing_if = "HeldPrompt::is_several"`, as `SavePointReport`'s does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeldPrompt {
    None,
    One(String),
    Several,
}

impl HeldPrompt {
    /// The held prompt of a prefix, from the digest of each of its messages
    /// in seating order.
    pub fn of(digests: &[String]) -> Self {
        match digests {
            [] => Self::None,
            [one] => Self::One(one.clone()),
            _ => Self::Several,
        }
    }

    /// The member's absence on the wire.
    pub fn several() -> Self {
        Self::Several
    }

    /// Whether the wire leaves the member out.
    pub fn is_several(&self) -> bool {
        matches!(self, Self::Several)
    }
}

/// **A sha256 as the floor spells one**: 64 lowercase hex digits.
pub fn is_sha256_hex(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl Serialize for HeldPrompt {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::None => serializer.serialize_none(),
            Self::One(digest) => serializer.serialize_str(digest),
            Self::Several => Err(serde::ser::Error::custom(
                "several prompts are written by leaving the member out",
            )),
        }
    }
}

impl<'de> Deserialize<'de> for HeldPrompt {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Option::<String>::deserialize(deserializer)? {
            None => Ok(Self::None),
            Some(digest) if is_sha256_hex(&digest) => Ok(Self::One(digest)),
            Some(_) => Err(serde::de::Error::custom(
                "a held prompt is a sha256 of 64 lowercase hex digits, or null",
            )),
        }
    }
}

/// Which leg of the state seam's four-leg save point missed, per
/// `weaver-coordinator-state-contract` section 2: the answer, the `finished`
/// answer to the harness's acknowledgement, or the member being dead before
/// the ask. The save of the agent's files comes before the four. **A member
/// that fails its write answers nothing**, so that miss arrives as `Answer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SavePointLeg {
    Answer,
    Finished,
    MemberDead,
    /// Admin's own leg, at the unload (Codex on #94, round 9): the leave's
    /// save point finished and was reported, and its publication into the
    /// territory's `save-points/` did not land, so the unload does not
    /// complete, publication being part of taking the save point.
    Published,
    /// The agent's files were not saved, so the state member was not asked
    /// (`weaver-shell-con-Spec` section 12.2).
    Files {
        word: FilesWord,
    },
}

/// Every directive receives exactly one answer: `Enter` answers `Ready`,
/// `Leave` answers `Left`, `SavePoint` and the `save-point` verb
/// (`SavePointVerb`) answer `SavePointTaken`, `Stop` answers `TurnAborted` or
/// `AtRest` by what it interrupted, `Observe` answers `State`, `Admit`
/// answers `Admitted`, `Release` answers `Released`, `Raise` answers
/// `GateReady`, `Lower` answers `GateStopped`, `Validate` answers
/// `Validated`, `Restore` answers `RestoreNamed`, `Load`, `Unload` and
/// `ForceUnload` answer `State`, and `Show` answers `State` or, where another
/// invocation holds the agent's lock, `InTransition`. Any directive may
/// answer a [`LifecycleRefusal`] instead, which is the second half of what
/// one answer per request means.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LifecycleAnswer {
    /// A committed root plan update, including its exact content position.
    #[serde(deserialize_with = "plan::answer")]
    PlanUpdated {
        plan: crate::state_flow::PlanRef,
        source: crate::state_flow::SourcePosition,
    },
    Ready,
    /// **`Left` names the leave's save point**, as of A3.2, so admin publishes
    /// it with its trace position; none where the leave was forced, the
    /// binding diagnostic, or the serving run has no member seam.
    Left {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        save_point: Option<SavePointReport>,
        /// **The leave's state at its end**, per `weaver-admin-Spec` section
        /// 3's definition of `forced`; required, with no default.
        forced: bool,
        /// **The run had no state to keep** (every diagnostic binding, and a
        /// serving run with no member seam); required, with no default.
        no_state: bool,
        /// **The fork that the leave cut**, absent where none stood.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fork_cut: Option<crate::replay_stream::ForkCut>,
    },
    /// **`fork`'s answer** (`weaver-admin-operator-contract` section 8.23): the
    /// side run's context stands and the feeding goes on. `beside` is the run
    /// set aside.
    Forking {
        run: String,
        beside: String,
        source: crate::replay_stream::ReplaySource,
        turns: u64,
    },
    /// **`end-fork`'s answer**: the run serves again. `outcome` is the
    /// feeding's, and `lost` counts the side run's lines that were not written.
    ForkEnded {
        run: String,
        outcome: crate::replay_stream::ReplayEnd,
        lost: u64,
    },
    /// The `SavePoint` directive's answer.
    SavePointTaken {
        report: SavePointReport,
    },
    /// The `restore` verb's answer: the save point it judged loadable now
    /// and, where no line named it, entered in the manifest as named at a
    /// restore.
    RestoreNamed {
        save_point: String,
        name: String,
    },
    TurnAborted {
        turn: TurnKey,
    },
    AtRest,
    Admitted,
    Released,
    GateReady,
    GateStopped,
    /// The gate's answer to `Quiesce`, once every frame it admitted is flushed.
    GateQuiesced,
    /// **`validate`'s answer**, and with it the text that tells a model of the
    /// elected tools (`weaver-types-Spec` section 2.2, the operator's ruling of
    /// 2026-12-25): the exact bytes a system prompt seats, once JSON's escapes
    /// are undone. Absent where the declaration elects no tool, so that answer
    /// is the unit answer's bytes.
    Validated {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tool_text: Option<String>,
    },
    /// **An answer, not a state**, per `weaver-types-Spec` section 3.1:
    /// `show` meets another invocation holding the agent's invocation lock,
    /// a load or an unload in flight, and claims no `AgentState`, the
    /// harness being busy with that very invocation. **It may name the
    /// run's constituents** (on the Planner's ruling of 2026-10-12, B3):
    /// `show` fills them from the run lock's holders on its rungs (i) and
    /// (iii), a run never entered or one ending; the harness and `show`'s
    /// rung (0) send it empty, which the wire leaves out, so the empty
    /// answer is the unit answer's bytes.
    InTransition {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        constituents: Vec<u32>,
    },
    /// The agent's state and, where a run stands, the load's facts, per
    /// `weaver-types-Spec` section 4 as of 2026-09-04. `load` is present only
    /// where an observation of a standing run answered it: it is absent where
    /// the state is `Absent` or `Unloaded`, and the `load` verb's own answer,
    /// `Idle` from a ready aggregate, carries none.
    State {
        state: AgentState,
        /// Boxed on the same ground as the enter's payload, per the same
        /// section and issue.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        load: Option<Box<LoadFacts>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plan: Option<crate::state_flow::PlanSummary>,
        /// **The run's constituent processes**, every pid holding the run
        /// lock's description, the worker, the state member and the relay,
        /// which `show` adds from the holder scan the escalation already runs,
        /// per toddwbucy/WeaverWeb#15, so a caller can check that each sits
        /// in its own containment. Admin's fact and never the harness's: the
        /// harness answers the observation without it, and it is absent where
        /// no run holds the lock.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        constituents: Vec<u32>,
        /// **Where a replay from a page stands**, while its run does
        /// (`weaver-admin-operator-contract` section 8.21). Absent otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replay: Option<Box<crate::replay_stream::ReplayStanding>>,
        /// **Where a fork beside the run stands**
        /// (`weaver-admin-operator-contract` section 8.23). Absent otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fork: Option<Box<crate::replay_stream::ForkStanding>>,
        /// **How far behind the drive is in writing state's changes**
        /// (`weaver-state-Spec` section 3.1). Present only where no turn runs
        /// and the state member that keeps a changes file answered. Absent, it
        /// says nothing of the drive.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        changes: Option<Box<ChangesWaiting>>,
    },
    /// **`replay`'s answer** (`weaver-admin-operator-contract` section 8.21):
    /// the model is loaded and the worker holds the stream. `run` and
    /// `session` are the second trace's, `source` the run replayed and `turns`
    /// the number to feed. It says nothing of how the replay ends.
    Replaying {
        run: String,
        session: String,
        source: crate::replay_stream::ReplaySource,
        turns: u64,
    },
    /// **`install-loop`'s answer**, per `weaver-types-Spec` section 4.2: the
    /// sha256 and the byte count of the wire file laid, the loop's name and
    /// the decode cap laid beside it (`weaver-admin-Spec` section 4, several
    /// loops, by name).
    LoopInstalled {
        sha256: String,
        bytes: u64,
        name: String,
        max_decodes: u8,
    },
    /// **`read-loop`'s answer where the loop asked for is laid**: the sha256
    /// and the byte count of the bytes read, `laid`, the file's modification
    /// time in UTC, RFC 3339 to the second, and the loop's name and decode
    /// cap. The one answer followed on standard output by more than itself:
    /// exactly `bytes` raw bytes after its line.
    LoopLaid {
        sha256: String,
        bytes: u64,
        laid: String,
        name: String,
        max_decodes: u8,
    },
    /// **`read-loop`'s answer to the list**: every laid loop in name order,
    /// no bytes, `[]` where none is laid.
    LoopsListed {
        loops: Vec<crate::laid_loop::ListedLoop>,
    },
    /// **`remove-loop`'s answer**: the name of the loop removed, its wire
    /// file and its cap gone (`weaver-admin-Spec` section 4, `remove-loop`).
    LoopRemoved {
        name: String,
    },
    /// `read-loop`'s and `remove-loop`'s answer where the agent's folder or
    /// `loop/` does not stand, or no loop of the name asked for is laid.
    NoLoop,
    /// **`gate-request`'s answer**, per `weaver-types-Spec` section 4.2: the
    /// PKCS #10 certificate request in PEM, as `gate-con request` printed it.
    GateRequest {
        request: String,
    },
    /// **`gate-adopt`'s answer**: the `agent` and `agent_id` gate-con's
    /// `adopted` line named, and the sha256 of the config laid.
    GateAdopted {
        agent: String,
        agent_id: String,
        sha256: String,
    },
    /// **`seed`'s answer**, per `weaver-types-Spec` section 4 (the prompt act
    /// of 2026-12-02): the prompt's sha256 and byte count, and the save point
    /// its `Seeding` run published.
    PromptSeeded {
        sha256: String,
        bytes: u64,
        save_point: String,
    },
    /// **`seed`'s answer to the state form**, per `weaver-types-Spec` section
    /// 4 on the operator's ruling of 2026-12-10: the prompt's sha256 and byte
    /// count and the save point, as `PromptSeeded` names them, and one
    /// [`SeededEntry`] per entry in write order. At most 32 entries keep the
    /// answer within the 64 KiB a verb's answer carries.
    StateSeeded {
        sha256: String,
        bytes: u64,
        save_point: String,
        entries: Vec<SeededEntry>,
    },
    /// **`install-tables`' answer**, per `weaver-admin-operator-contract`
    /// section 8.18: the frame's sha256 and byte count, and the save point its
    /// tables-form `Seeding` run published, which the next load seats.
    TablesInstalled {
        sha256: String,
        bytes: u64,
        save_point: String,
    },
    /// **A held turn released**, the harness's answer to [`LifecycleDirective::HeldTurn`]
    /// naming `release` once it has recorded `turn.path` `released`, and
    /// `release-turn`'s (`weaver-admin-operator-contract` section 8.17): the
    /// run and the turn, as the `held` record's envelope names them.
    TurnReleased {
        run: String,
        turn: String,
    },
    /// **A held turn refused by a person**, as [`LifecycleAnswer::TurnReleased`]
    /// for `refuse`, once `turn.path` `refused` naming `person` is recorded.
    TurnRefused {
        run: String,
        turn: String,
    },
    /// **The harness took a channel's conversation**
    /// (`weaver-admin-coordinator-contract` section 3, set a channel's
    /// conversation): it holds the change from that channel's next
    /// `turn.started` and has recorded `conversation.set`.
    ConversationTaken {
        channel: u64,
    },
    /// **`set-conversation`'s answer** (`weaver-admin-operator-contract`
    /// section 8.19): the channel, its conversation, `null` where cleared, and
    /// from when it holds, the setting kept in either case.
    ConversationKept {
        channel: u64,
        conversation: Option<String>,
        at: ConversationAt,
    },
    /// **`read-prompt`'s answer where the manifest's latest line holds a
    /// prompt whose copy is kept**: followed on standard output by exactly
    /// `bytes` raw bytes after its line, as `LoopLaid` is.
    PromptHeld {
        sha256: String,
        bytes: u64,
        save_point: String,
    },
    /// `read-prompt`'s answer where no manifest stands or its latest line
    /// holds no prompt.
    NoPrompt,
    /// `read-prompt`'s answer where the latest line names a prompt whose copy
    /// is not kept.
    PromptUnkept {
        sha256: String,
        save_point: String,
    },
    /// **`read-prompt`'s answer where admin holds no digest of the latest
    /// line's prompt**: the line was written before its `prompt` member
    /// existed, or its save point holds several prompt messages, and its state
    /// may hold a prompt the next load seats.
    PromptUnknown {
        save_point: String,
    },
    /// **`list-save-points`' answer**: the manifest's lines in ordinal order,
    /// newest last, and `cut`, the count of the oldest lines left out to keep
    /// the object within the 64 KiB a verb's answer carries, absent where
    /// none is. A marked save point's newest line is never left out. `keep` is
    /// how many save points the agent keeps, absent from an admin that keeps
    /// every one.
    SavePoints {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        keep: Option<u64>,
        lines: Vec<SavePointLine>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cut: Option<u64>,
    },
    /// **`keep-save-points`' answer where what was asked stands**
    /// (`weaver-admin-operator-contract` section 8.22): the number kept and
    /// every mark, after it.
    SavePointsKept {
        keep: u64,
        marks: Vec<crate::kept::SavePointMark>,
    },
    /// **`keep-save-points`' answer to a mark on a save point the agent does
    /// not hold**: no line lists it, or its file does not stand or is not the
    /// one its line names. Nothing is written.
    SavePointNotHere {
        save_point: String,
    },
    /// **`check-model`'s answer**, on the operator's ruling of 2026-12-09
    /// (`weaver-types-Spec` section 4): the serving decode binding's
    /// `file-type` the artifact was confirmed against, the count of files
    /// whose SHA-256 matched the binding's `sha256`, and the artifact as the
    /// declaration names it. It carries no digest, so it stays inside the root
    /// program's 64 KiB bound however many files the artifact holds.
    ModelChecked {
        file_type: crate::FileType,
        files: u64,
        artifact: String,
    },
    /// **`lay-schema`'s answer**, per `weaver-types-Spec` section 4.2: the
    /// `sha256` and byte count of the file as laid, the `version` and `origin`
    /// the frame named, which the declaration's `[state-schema]` names beside
    /// the `sha256`, and `again`, true where the file and the table both stood
    /// already with these values and nothing was written.
    SchemaLaid {
        sha256: String,
        bytes: u64,
        version: u64,
        origin: String,
        again: bool,
    },
}

/// **One line of `list-save-points`**, per `weaver-types-Spec` section 4.
/// `taken` is UTC, RFC 3339 to the second. `prompt` is the sha256 of the
/// prompt the save point holds, or `null` where it holds none or its line
/// carries no `prompt` member, which `read-prompt` tells apart for the latest
/// line alone. **`prompt` is always on the wire**, `null` and never absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavePointLine {
    pub name: String,
    pub sha256: String,
    pub ordinal: u64,
    pub taken: String,
    pub how: SavePointHow,
    #[serde(deserialize_with = "line_prompt")]
    pub prompt: Option<String>,
    pub loadable: Loadable,
    /// Who has marked the save point to stay, none where nobody has.
    #[serde(default)]
    pub marks: Vec<String>,
}

/// A listing line's `prompt`: required, a sha256 or `null`. A
/// `deserialize_with` makes serde refuse the key's absence, which it fills
/// with `None` for a bare `Option`.
fn line_prompt<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    match Option::<String>::deserialize(deserializer)? {
        Some(digest) if !is_sha256_hex(&digest) => Err(serde::de::Error::custom(
            "a line's prompt is a sha256 of 64 lowercase hex digits, or null",
        )),
        prompt => Ok(prompt),
    }
}

/// How a manifest line arrived: published at a save point, or named at a
/// restore.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SavePointHow {
    Published,
    Named,
}

/// **Whether a load could restore the line's save point now**: on the wire
/// `true`, or the reason it could not, a string (`weaver-admin-operator-contract`
/// section 8.12, "`true` [...] else the reason it does not").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loadable {
    Yes,
    No { reason: String },
}

impl Serialize for Loadable {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Yes => serializer.serialize_bool(true),
            Self::No { reason } => serializer.serialize_str(reason),
        }
    }
}

impl<'de> Deserialize<'de> for Loadable {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Wire {
            Flag(bool),
            Reason(String),
        }
        match Wire::deserialize(deserializer)? {
            Wire::Flag(true) => Ok(Self::Yes),
            Wire::Flag(false) => Err(serde::de::Error::custom(
                "a save point that is not loadable names its reason",
            )),
            Wire::Reason(reason) if reason.is_empty() => Err(serde::de::Error::custom(
                "a save point that is not loadable names its reason",
            )),
            Wire::Reason(reason) => Ok(Self::No { reason }),
        }
    }
}

/// **The changes that landed in state's memory and are not on the drive yet**
/// (`weaver-state-Spec` section 3.1). `oldest_ms` is the age of the oldest that
/// waits, and `stopped` is why nothing more is written before the next save
/// point. Each is left out where there is none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangesWaiting {
    pub bytes: u64,
    pub count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oldest_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<String>,
}

/// **What a standing run was built from**, per `weaver-types-Spec` section
/// 4.2, answered to the observation exchange from the run and never read from
/// the record. It overlaps what the `load` event names without being its shape:
/// it carries the session, run and artifact, and lacks the event's stack,
/// lineage and reset, and neither carries a prompt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadFacts {
    pub session: SessionId,
    pub run: RunId,
    /// The declaration file's digest as admin read it at the inventory.
    pub declaration: String,
    pub artifact: crate::ArtifactRef,
    pub residual_readout: bool,
    /// The field election's depth where one stands, as the load event's
    /// `field` member carries it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<u32>,
    pub surprisal: bool,
    pub state_election: crate::config::StateElection,
    pub state_store: crate::config::StateStore,
    pub state_member: bool,
    pub composer: Composer,
    /// **The declared drain bound the run holds**, in seconds, as the enter
    /// carried it (`EnterPayload.drain_bound`); absent where the declaration
    /// is silent, so a run that declared none answers as before. Admin reads
    /// it at the observation before every leave, so its deadline and the
    /// harness's timing agree by construction (`weaver-admin-Spec` 3.0, the
    /// bounds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drain_bound: Option<u64>,
    /// The declared wind-down bound the run holds, as `drain_bound`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wind_down_bound: Option<u64>,
}

/// The composing loop, this crate's spelling: the record's own is
/// `weaver-trace`'s and the floor links downward only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Composer {
    pub binary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<std::path::PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

/// The refusal cases, drawn from the merged contracts, the set closed at this
/// crate. A receiving party matches its own cases and refuses the rest as
/// `OutOfOrder`, which is a real obligation rather than a formality.
///
/// `OrganRefused` boxes an inner refusal because the aggregate carries it
/// unchanged: a refusing organ's reason reaches admin without translation, so
/// the harness wraps rather than re-encodes, and the box keeps the enum's size
/// from being set by its deepest case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LifecycleRefusal {
    #[serde(deserialize_with = "plan::refusal")]
    PlanUpdateRefused {
        case: crate::state_flow::PlanUpdateCase,
        detail: String,
        rejected_blocks: Vec<crate::state_flow::DecimalU64>,
        read_code: Option<crate::state_flow::ReadRefusalCode>,
    },
    #[serde(deserialize_with = "deserialize_state_management_refusal")]
    StateManagementInvalid {
        stage: crate::state_flow::StateManagementStage,
        code: crate::state_flow::StateManagementCode,
        #[serde(skip_serializing_if = "Option::is_none")]
        rule_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        path: Option<String>,
        detail: String,
    },
    #[serde(deserialize_with = "deserialize_persistence_refusal")]
    StatePersistenceInvalid {
        stage: crate::state_flow::PersistenceStage,
        case: crate::state_flow::PersistenceCase,
        #[serde(skip_serializing_if = "Option::is_none")]
        artifact_id: Option<String>,
        detail: String,
    },
    Unauthorized,
    Malformed,
    NoSuchAgent,
    CarriedWork,
    OutOfOrder,
    DescriptorsUnusable,
    BoundaryUnverified,
    ConfigInvalid {
        field: Option<FieldName>,
    },
    ArtifactUnresolvable,
    ArtifactUnreadable,
    DeviceCannotAdmit,
    NoResidency,
    BindFailed,
    /// A run of this agent holds the run lock now, and the load touched
    /// nothing, a load never ending an existing run, per `weaver-types-Spec`
    /// section 3.1. It does not say the run is serving, healthy or ever
    /// entered, which `show` answers, and ending it is `unload`'s.
    AgentRunning,
    /// Another invocation holds this agent's invocation lock, so this one
    /// touched nothing.
    InvocationInFlight,
    /// The run lock was held and no process of the agent's scope holds it, so
    /// no signal was sent.
    LockHolderUnknown,
    /// A constituent of the run still held the run lock after the unload's
    /// escalation, so the agent was not reported unloaded.
    WorkerWouldNotExit,
    /// A stop's or an observation's answer did not arrive within its bound,
    /// at `stop`, at `show`, or at a `load` meeting a silent run, which never
    /// ends it: the run was left as it stands. At `plan-update` this is not a
    /// negative commit receipt; a lost answer never authorizes a replay.
    Unanswered,
    OrganRefused {
        organ: RefusingOrgan,
        reason: Box<LifecycleRefusal>,
    },
    /// **A further model that the declaration names did not stand**, so the
    /// load refuses whole: `name` is its entry under `consults`, and `reason`
    /// what the same failure of the decoder gives.
    ConsultRefused {
        name: String,
        reason: Box<LifecycleRefusal>,
    },
    ActivityNotAtRest,
    /// **The leave or the save point on demand did not finish its save
    /// point**, as of A3.2 on the operator's ruling of 2026-10-06 on #1 (A3.0
    /// item 6): the leg that missed is named, and the run stays open for
    /// every leg but `published` at an unload, where the run has ended and
    /// the save point stands in the member's room unpublished. The
    /// `save-point` verb answers it with `published` too, when its
    /// publication does not land, the run still open.
    SavePointNotTaken {
        missed: SavePointLeg,
    },
    /// **A request the graceful unload's drain meets**, refused through the
    /// gate with its connection standing (`weaver-admin-Spec` section 3, S4 x
    /// dialer request).
    Unloading,
    /// **An install's input refused before a byte is laid**, per
    /// `weaver-types-Spec` section 4.2: `cause` names which part failed.
    LoopRefused {
        cause: LoopInput,
    },
    /// **`seed`'s input refused before any lock**, per `weaver-types-Spec`
    /// section 4 (the prompt act of 2026-12-02): `cause` names which part
    /// failed.
    PromptRefused {
        cause: PromptInput,
    },
    /// **`replay` refused** (`weaver-admin-operator-contract` section 8.21),
    /// no run started: `cause` names which part failed. Beside `model` and
    /// `context` stand what the record names and what the declaration does.
    ReplayRefused {
        cause: ReplayInput,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        recorded: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        declared: Option<String>,
    },
    /// **`fork` refused** (`weaver-admin-operator-contract` section 8.23), the
    /// run as it was: `cause` names which part failed. `recorded` and
    /// `declared` are `ReplayRefused`'s, and `needed` and `free` stand beside
    /// `memory` alone, in bytes.
    ForkRefused {
        cause: ForkInput,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        recorded: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        declared: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        needed: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        free: Option<u64>,
    },
    /// **Something the start needs is not there yet**, nothing started:
    /// `missing` names it. A machine may be up before its disks or its card
    /// are, and without this a reader takes that for a broken agent, a lost
    /// model or a card too small. `needed` and `found` count cards, and stand
    /// only beside `card`.
    NotReady {
        missing: NotReadyPart,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        needed: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        found: Option<u32>,
    },
    /// **`lay-schema` refused, nothing written**, per `weaver-types-Spec`
    /// section 4.2: `cause` names which part failed, and `field`, a sibling
    /// present only beside `grammar`, the member the schema grammar names,
    /// absent where it names none.
    SchemaRefused {
        cause: SchemaInput,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        field: Option<crate::FieldName>,
    },
    /// **An install's rows of the nine tables or `queries` refused**, per
    /// `weaver-types-Spec` section 4.2 and `weaver-admin-operator-contract`
    /// section 8.16: `cause` names which part failed, and beside `check` the
    /// table, the row's place among that table's rows across its parts
    /// (absent where the check judges the table whole), the check's wire name
    /// and, for a check of one column, the column. Each is absent where it
    /// does not apply.
    TablesRefused {
        cause: TablesInput,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        table: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        row: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        check: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        column: Option<String>,
    },
    /// **A `restore` whose standard input names no save point**, or is out of
    /// its one-line shape.
    RestoreUnnamed,
    /// **No save point stands to restore**: `install-tables` keeps the rest
    /// of the agent's state, so it needs a save point to keep it from, and
    /// the first laying of the tables is `install-state`'s
    /// (`weaver-admin-operator-contract` section 8.18).
    NoSavePoint,
    /// **No turn of that identity is held** (`weaver-admin-operator-contract`
    /// section 8.17): the harness's answer where its run holds none by that
    /// run and turn, and `release-turn`'s and `refuse-turn`'s for that answer
    /// and for every `OutOfOrder`. The hold ended already, was never there,
    /// or its run is not the one standing.
    NotHeld {
        run: String,
        turn: String,
    },
    /// **`release-turn`'s or `refuse-turn`'s standard input out of its one
    /// line**, `cause` naming what failed. Only a root shell meets it: the
    /// service writes the line from an ask it judged.
    HoldAnswerRefused {
        cause: HoldInput,
    },
    /// **`set-conversation` refused** (`weaver-admin-operator-contract` section
    /// 8.19): its standard input out of its one line, or a 65th channel with a
    /// conversation. Nothing is kept.
    ConversationRefused {
        cause: ConversationInput,
    },
    /// **`keep-save-points` refused** (`weaver-admin-operator-contract` section
    /// 8.22): its standard input out of its one line, or one mark more than
    /// may stand. Nothing is written.
    KeepRefused {
        cause: KeepInput,
    },
    /// **Gate-con's config already stands**, per `weaver-types-Spec` section
    /// 4.2: a second enrollment is not opened.
    GateEnrolled,
    /// **No request stands for an adopt to check its answer against.**
    GateNotRequested,
    /// **An enrollment's step failed**, per `weaver-types-Spec` section 4.2:
    /// `cause` names which. `exit` is gate-con's exit status where its
    /// command ended with one, and `reason` gate-con's own words, its
    /// `refused` line's reason or the last line of its standard error.
    GateRefused {
        cause: GateCause,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exit: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// **`check-model` found the artifact other than the binding declares**,
    /// per `weaver-types-Spec` section 4: `check` names which, `declared` and
    /// `found` are the two values as text, and `path` is the file judged.
    ModelMismatch {
        check: ModelCheck,
        declared: String,
        found: String,
        path: String,
    },
    /// **The model's chat form is not one this agent was tested with**, per
    /// `weaver-types-Spec` section 4 and [`crate::chat_forms`]: the load's
    /// refusal and `check-model`'s. `architecture` is the kind the file names,
    /// as it spells it, and `form` the SHA-256 of the form's text, or
    /// [`FORM_ABSENT`] or [`FORM_CONFLICT`] where the file carries none or
    /// two that differ.
    ChatFormUntested {
        architecture: String,
        form: String,
    },
    /// **`check-model` could not read a file of the artifact as root**, per
    /// `weaver-types-Spec` section 4: `path` is the file, or the directory
    /// whose containers are ambiguous, and `reason` one word of the closed
    /// list `weaver-admin-operator-contract` section 8.13 names. Admin's own
    /// refusal, apart from the SPU's `ArtifactUnresolvable` and
    /// `ArtifactUnreadable`, which judge under the agent's identity.
    ModelUnread {
        path: String,
        reason: String,
    },
}

/// `form` where the model carries no chat form.
pub const FORM_ABSENT: &str = "absent";

/// `form` where the model carries two chat forms that differ.
pub const FORM_CONFLICT: &str = "conflict";

/// **Which of `check-model`'s two comparisons failed**, per
/// `weaver-types-Spec` section 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelCheck {
    /// The precision the header states against the binding's `file-type`.
    #[serde(rename = "file-type")]
    FileType,
    /// A file's SHA-256 against the binding's `sha256`, or the digest's shape
    /// against the artifact's count of files.
    #[serde(rename = "base-sha256")]
    BaseSha256,
}

/// **What in an enrollment failed**, per `weaver-admin-Spec` section 4,
/// gate-con's enrollment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateCause {
    /// Gate-con's command did not end within its bound, or wrote past it.
    Command,
    /// `gate-con request` ended otherwise than with its `request` line, or a
    /// key it would replace could not be removed, or its line not kept.
    Request,
    /// The adopt's frame: the line, the count, or the input's deadline.
    Frame,
    /// The bytes' sha256 against the line's.
    Digest,
    /// Bytes that are not UTF-8, that hold a NUL, or that are not one JSON
    /// object.
    Encoding,
    /// `gate-con adopt` refused the answer, with its reason.
    Answer,
    /// `gate-con adopt` ended otherwise than `adopted` or `refused`, or could
    /// not be run.
    Adopt,
    /// The config `gate-con adopt` wrote is out of its shape.
    Config,
    /// The config could not be laid before its rename landed.
    Laying,
}

/// **What a refused replay failed on** (`weaver-admin-operator-contract`
/// section 8.21).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplayInput {
    /// The first line, out of its shape or its ranges.
    Input,
    /// A frame's line, a frame missing, the whole's count, or an input cut or
    /// late.
    Frame,
    /// A frame's bytes, or the whole's, against their sha256.
    Digest,
    /// Bytes that are not UTF-8.
    Encoding,
    /// Not such a stream.
    Stream,
    /// The record names another model than the declaration.
    Model,
    /// The record names another size of the context.
    Context,
    /// `go_on`, out of its shape or asking what is not built.
    GoOn,
}

/// **What a refused fork failed on** (`weaver-admin-operator-contract` section
/// 8.23): what fails a replay, or one of three of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForkInput {
    /// Its input or its streams, as a replay's.
    Replay(ReplayInput),
    /// The run's changes file is not being written.
    Changes,
    /// The state member's own file does not reach the cut.
    Cut,
    /// The machine clearly has no room for a second set of the tables.
    Memory,
}

impl ForkInput {
    const OWN: [(&'static str, ForkInput); 3] = [
        ("changes", ForkInput::Changes),
        ("cut", ForkInput::Cut),
        ("memory", ForkInput::Memory),
    ];
}

impl Serialize for ForkInput {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if let ForkInput::Replay(cause) = self {
            return cause.serialize(serializer);
        }
        let own = Self::OWN.iter().find(|(_, cause)| cause == self);
        serializer.serialize_str(own.expect("every cause of its own has a word").0)
    }
}

impl<'de> Deserialize<'de> for ForkInput {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::IntoDeserializer;
        let word = String::deserialize(deserializer)?;
        match Self::OWN.iter().find(|(own, _)| *own == word) {
            Some((_, cause)) => Ok(*cause),
            None => ReplayInput::deserialize(word.into_deserializer()).map(ForkInput::Replay),
        }
    }
}

/// **What a start found missing**, per `weaver-admin-Spec-vm-environment`
/// section 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotReadyPart {
    /// Nothing is mounted where the agent's models are.
    ModelsDisk,
    /// Nothing is mounted where the agent's territory is.
    StateDisk,
    /// The card's driver is not loaded.
    Driver,
    /// Fewer cards than the declaration names.
    Card,
}

/// **What in an install's input failed**, per `weaver-admin-Spec` section 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoopInput {
    /// The frame's line, or the count of the bytes after it.
    Frame,
    /// The bytes' sha256 against the line's.
    Digest,
    /// Bytes that are not UTF-8, or that hold a NUL.
    Encoding,
    /// `read-loop`'s line, out of its form or past its bound.
    Input,
    /// A loop's name outside `[a-z0-9-]{1,64}`.
    Name,
    /// A decode cap outside 1 to 63.
    Cap,
    /// A name not laid where `LOOPS_LAID` loops already are.
    Count,
}

/// **What in a lay of the schema failed**, per `weaver-types-Spec` section
/// 4.2. A changed schema is a new agent, so no verb replaces a laid one, and
/// `Laid` names a schema already laid or named with other values than the
/// frame's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SchemaInput {
    /// The frame's line, the count of the bytes after it, or a `version` or
    /// an `origin` outside `weaver-types-Spec` section 2.1's rules.
    Frame,
    /// The bytes' sha256 against the line's.
    Digest,
    /// Bytes past the file's bound or that are not UTF-8.
    Encoding,
    /// Bytes the schema grammar refuses, the member the parse names carried
    /// beside the cause as `SchemaRefused`'s `field`.
    Grammar,
    /// The file or the declaration's `[state-schema]` already holding other
    /// values than the frame's, both left as they stood.
    Laid,
    /// The bytes declare no `routes` table (`state-management-spec-15`
    /// VB-ROUTE), refused from the operator contract's version 9 on the
    /// operator's ruling of 2026-12-17: an agent with no route admits no one.
    Routes,
}

/// **Which part of an install's tables refused**, per `weaver-types-Spec`
/// section 4.2: `Check` names a check of `state-management-spec-15` sections
/// 1, 2, 3, 4 and 7 that a row of the nine tables fails, the table, the row
/// and the check carried beside it. The other four are `install-tables`'
/// input (`weaver-admin-operator-contract` section 8.18).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TablesInput {
    /// A row, or a table's rows together, fails a check.
    Check,
    /// The frame's line out of its one form, or its bytes short or long.
    Frame,
    /// The bytes' digest is not the frame's `sha256`.
    Digest,
    /// The bytes are not UTF-8, or hold a NUL.
    Encoding,
    /// The object is not exactly one `entries`, or an entry is out of the
    /// rules for a table's rows and parts, a declared table of the nine
    /// missing, or a key that names none of them; `table` names the table
    /// where it is one of the nine.
    Entries,
}

/// **Which part of a held turn's answer failed**
/// (`weaver-admin-Spec` section 4, the held turn).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldInput {
    /// The input empty, past its bound, unread within 30 seconds, or not one
    /// line of `{"run":"<run>","turn":"<turn>"}`.
    Input,
    /// The run empty, past 256 bytes, or holding a control character.
    Run,
    /// The turn empty, past 256 bytes, or holding a control character.
    Turn,
}

/// **Which part of `set-conversation` failed** (`weaver-admin-Spec` section 4,
/// a channel's conversation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationInput {
    /// The input out of its one line, the channel out of range, or the
    /// conversation out of its grammar.
    Input,
    /// The setting would give a 65th channel a conversation.
    Count,
}

/// **Which part of `keep-save-points` failed** (`weaver-admin-Spec` section 4,
/// the save points kept).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeepInput {
    /// The input out of its one line, or a value of it out of its shape.
    Input,
    /// 100 marks stand already.
    Count,
}

/// **From when a kept conversation holds** (`weaver-admin-operator-contract`
/// section 8.19).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationAt {
    /// The serving worker took it: from that channel's next turn.
    NextTurn,
    /// No serving worker took it: from the next serving load at the latest.
    NextLoad,
}

/// **The answer a person gave a held turn** (`weaver-admin-operator-contract`
/// section 8.17), the root line of its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldAnswer {
    Release,
    Refuse,
}

/// **Reads a member whose absence and whose `null` are two values**, per
/// `weaver-types-Spec` section 4.3 and `weaver-trace-Spec` section 3: on a
/// member under `#[serde(default, deserialize_with = "absent_or_null")]`,
/// absent reads `None` (the default), `null` reads `Some(None)` and a value
/// reads `Some(Some(value))`. serde's plain `Option` reads absent and `null`
/// alike, and `turn.started`'s `conversation` tells a turn written before the
/// store's `turn` table (absent) from one whose channel has none set (`null`).
pub fn absent_or_null<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    <Option<T> as serde::Deserialize>::deserialize(deserializer).map(Some)
}

/// **The prompt's bound, on the form the enter carries it in**, per
/// `weaver-admin-operator-contract` section 8.12 and `weaver-admin-Spec`
/// section 4 (#743): at most 32768 bytes of [`prompt_escaped_length`], so a
/// prompt and the declaration beside it fit one coordination envelope
/// ([`MAX_ENVELOPE_BYTES`]). The raw bytes are then at most 32768 too.
pub const PROMPT_ESCAPED_BOUND: usize = 32_768;

/// **Whether a prompt may hold `c`**, per `weaver-admin-operator-contract`
/// section 8.12 (#743): every character but a control character (Unicode
/// category Cc, U+0000 to U+001F and U+007F to U+009F), tab, line feed and
/// carriage return excepted. A system prompt has no use for the rest, and
/// refusing them keeps the escaped form to five two-byte escapes.
pub fn prompt_admits(c: char) -> bool {
    !c.is_control() || matches!(c, '\t' | '\n' | '\r')
}

/// **A prompt's escaped length**, per `weaver-admin-operator-contract`
/// section 8.12 (#743): the bytes of its JSON string form as the enter
/// carries it, the quotes excluded. A quote, a backslash, tab, line feed and
/// carriage return count two bytes each and every other character its UTF-8
/// bytes. The characters [`prompt_admits`] refuses are counted as
/// `serde_json` writes them too (backspace and form feed two bytes, the rest
/// below U+0020 six), so the count equals the rendering for every string.
pub fn prompt_escaped_length(text: &str) -> usize {
    text.chars()
        .map(|c| match c {
            '"' | '\\' | '\t' | '\n' | '\r' | '\u{8}' | '\u{c}' => 2,
            c if (c as u32) < 0x20 => 6,
            c => c.len_utf8(),
        })
        .sum()
}

/// **What in `seed`'s input failed**, per `weaver-admin-Spec` section 4, the
/// prompt and the save points: `frame` (the frame's shape, a prompt whose
/// escaped form passes [`PROMPT_ESCAPED_BOUND`], or an enter that would not
/// fit one envelope), `digest`, `encoding` (bytes that are not UTF-8, or hold
/// a character [`prompt_admits`] refuses), `identity`, a prompt whose
/// `identity` answer would pass the state seam's answer bound, and `entries`,
/// a state-form entry outside the write's grammar or bounds, a key named
/// twice, or more than 32 entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptInput {
    Frame,
    Digest,
    Encoding,
    Identity,
    Entries,
}

type StateManagementRefusalFields = (
    crate::state_flow::StateManagementStage,
    crate::state_flow::StateManagementCode,
    Option<String>,
    Option<String>,
    String,
);

// The same validated variant decoder runs inside recursive OrganRefused and
// every Payload/OrganEnvelope, rather than relying on callers to revalidate.
fn deserialize_state_management_refusal<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<StateManagementRefusalFields, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fields {
        #[serde(deserialize_with = "string_code")]
        stage: crate::state_flow::StateManagementStage,
        #[serde(deserialize_with = "string_code")]
        code: crate::state_flow::StateManagementCode,
        rule_id: Option<String>,
        path: Option<String>,
        detail: String,
    }
    fn string_code<'de, D, T>(deserializer: D) -> Result<T, D::Error>
    where
        D: serde::Deserializer<'de>,
        T: Deserialize<'de>,
    {
        let code = String::deserialize(deserializer)?;
        T::deserialize(serde::de::value::StringDeserializer::<D::Error>::new(code))
    }
    struct Object;
    impl<'de> serde::de::Visitor<'de> for Object {
        type Value = Fields;
        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("a state-management refusal object")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Fields, A::Error> {
            Fields::deserialize(serde::de::value::MapAccessDeserializer::new(map))
        }
    }
    let fields = deserializer.deserialize_map(Object)?;
    if !fields.code.permits_stage(fields.stage) {
        return Err(serde::de::Error::custom(
            "state-management code is invalid at this stage",
        ));
    }
    Ok((
        fields.stage,
        fields.code,
        fields.rule_id,
        fields.path,
        fields.detail,
    ))
}

// The custom decoder belongs to this variant. It also runs when OrganRefused
// carries it, without exposing a second public decoder that skips validation.
fn deserialize_persistence_refusal<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<
    (
        crate::state_flow::PersistenceStage,
        crate::state_flow::PersistenceCase,
        Option<String>,
        String,
    ),
    D::Error,
> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fields {
        #[serde(deserialize_with = "string_code")]
        stage: crate::state_flow::PersistenceStage,
        #[serde(deserialize_with = "string_code")]
        case: crate::state_flow::PersistenceCase,
        artifact_id: Option<String>,
        detail: String,
    }
    // A derived fieldless enum also accepts an externally tagged object. These
    // closed lifecycle codes are strings, including inside OrganRefused.
    fn string_code<'de, D, T>(deserializer: D) -> Result<T, D::Error>
    where
        D: serde::Deserializer<'de>,
        T: Deserialize<'de>,
    {
        let code = String::deserialize(deserializer)?;
        T::deserialize(serde::de::value::StringDeserializer::<D::Error>::new(code))
    }
    struct Object;
    impl<'de> serde::de::Visitor<'de> for Object {
        type Value = Fields;
        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("a persistence refusal object")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Fields, A::Error> {
            Fields::deserialize(serde::de::value::MapAccessDeserializer::new(map))
        }
    }
    let fields = deserializer.deserialize_map(Object)?;
    if !fields.case.permits_stage(fields.stage) {
        return Err(serde::de::Error::custom(
            "persistence case is invalid at this stage",
        ));
    }
    Ok((fields.stage, fields.case, fields.artifact_id, fields.detail))
}

/// What admin supplies in the enter directive, per
/// `weaver-admin-coordinator-contract` sections 3 and 5.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct EnterPayload {
    pub session: SessionId,
    pub run: RunId,
    /// **Absent under the `Seeding` binding alone** (`weaver-types-Spec`
    /// section 4.2): that run stands no SPU. [`EnterPayload::well_formed`]
    /// says whether the pairing holds, and an enter where it does not is
    /// refused `Malformed` before anything is authored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spu_instruction: Option<SpuInstruction>,
    /// The kind resolved, with what the kind requires riding inside it.
    pub binding: EnterBinding,
    /// The tee's election, resolved: admin fills the ruled default where
    /// the declaration is silent, per `weaver-admin-coordinator-contract`
    /// section 5, so what crosses is always the election whole.
    pub state_election: crate::config::StateElection,
    /// The store the member stands on, resolved the same way: the embedded
    /// engine where the declaration is silent, per `weaver-types-Spec`
    /// section 4, with no database or role, which the inventory refuses for
    /// every engine. The harness names its engine on the load event.
    pub state_store: crate::config::StateStore,
    /// The declaration file's digest as admin read it at the inventory, per
    /// `weaver-types-Spec` section 4 as of 2026-09-04, so the run and the
    /// record both name what they were built from and the harness holds no
    /// file.
    pub declaration: String,
    /// The lineage of the save point the load restores, resolved by admin
    /// from the save point's stamp and never its path, per `weaver-types-Spec`
    /// section 4 on the operator's rulings of 2026-10-02 on #58: the harness
    /// names it on the load event, compares it with what the member answers
    /// to the `restored` ask, and numbers the run's turns from one whatever
    /// it carries. Absent where the load stands from nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore: Option<Lineage>,
    /// The reset the load records, present where the agent's last run did
    /// not end in a clean unload, whether or not a save point stands, per the
    /// same section: admin resolves it from its clean-unload marker and the
    /// harness copies it onto the load event. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset: Option<Reset>,
    /// The digests of the organ binaries admin started, keyed by the
    /// binary's name, so the load event names the stack that ran it, per the
    /// same section. Admin's fact, authored by the harness as it authors the
    /// store's.
    pub stack: std::collections::BTreeMap<String, String>,
    /// Who asked for this load, section 3.1's `Cause`, recorded on the load
    /// event.
    pub cause: crate::Cause,
    /// The operator's uid, the value the agent root's `operator` key names,
    /// per `weaver-types-Spec` section 4 on the operator's ruling of
    /// 2026-10-06: admin's fact, copied from the root, which the harness
    /// compares with a turn's `dialer` for one thing, the mark of the turn's
    /// line where a loop's change of a row copies it (`weaver-coordinator-Spec`
    /// section 6). It admits no line by it: every `system` line is refused
    /// from every dialer (the operator's ruling of 2026-12-02).
    pub operator: u32,
    /// The engine libraries' directory where the agent's root names one,
    /// judged by admin and recorded on the load event beside the stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library_path: Option<String>,
    /// **The graceful unload's drain bound, in seconds**, as admin parsed the
    /// declaration's `[lifecycle]` table, the harness's only source for timing
    /// S4; absent where the declaration is silent, meaning unbounded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drain_bound: Option<u64>,
    /// The wind-down's bound, in seconds, the same way, for S5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wind_down_bound: Option<u64>,
    /// **The turn-context election, resolved** (#423, `weaver-types-Spec`
    /// section 2): admin fills `continuous` where the declaration is silent,
    /// so what crosses is always the election and the harness, which holds no
    /// declaration, never re-derives an absence. Required on the wire for the
    /// same reason. The harness lends it to loop 1's seat and names it on the
    /// load event.
    pub turn_context: crate::config::TurnContext,
    /// **The loop admin found standing**, per `weaver-admin-coordinator-contract`
    /// sections 3 and 5 and `weaver-admin-Spec` section 4: the wire file's
    /// path as admin read it and the sha256 of the bytes it read, which the
    /// relay compares with the runner's `hello`. Absent under a diagnostic
    /// binding alone: a serving binding with no loop folder is refused before
    /// the enter (`weaver-types-Spec` section 4), and the worker refuses a
    /// serving enter without it. The interpreter and the grant stay out of it: the
    /// launcher reads them from the grant file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wires: Option<WiresElection>,
    /// **Every loop admin found laid**, in name order, at most
    /// [`LOOPS_LAID`](crate::laid_loop::LOOPS_LAID) (`weaver-coordinator-Spec`
    /// section 2.5, `weaver-admin-Spec` section 4, several loops, by name):
    /// `wires` names the one of them the run composes with until the loop's
    /// routing lands, `default` where it is laid and the first by name
    /// otherwise. Empty, and absent on the wire, under a diagnostic binding.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loops: Vec<crate::laid_loop::LaidLoop>,
    /// **The laid schema the enter carries** (`weaver-types-Spec` section 4.2,
    /// on the operator's rulings of 2026-12-11): the sha256 and byte count of
    /// the bytes admin read from the laid file and judged against the
    /// declaration's digest, and the declaration's `version` and `origin`,
    /// which the `load` event names. The bytes cross in the sealed memfd after
    /// the entries' and before the act records'. Present at every enter whose
    /// declaration names a schema and whose member stands, absent otherwise
    /// and on the wire where `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<EnterSchema>,
    /// **The act records the enter hands** (`weaver-admin-coordinator-contract`
    /// section 3, on the operator's word of 2026-12-11): the sha256 and count
    /// of the records in the sealed memfd the enter carries as its last
    /// descriptor. Absent where admin's queue is empty and always under the
    /// diagnostic binding, and absent on the wire where `None`, so an enter
    /// that hands none keeps its earlier bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acts: Option<HandedActs>,
    /// **Every channel's current conversation as admin keeps it**
    /// (`weaver-admin-coordinator-contract` section 3, `weaver-admin-Spec` section
    /// 4, a channel's conversation): in `channel` order, at most
    /// [`CONVERSATIONS_HELD`](crate::conversation::CONVERSATIONS_HELD), `[]`
    /// where none is set. Required on the wire with no default, as every
    /// member the enter always carries is.
    pub conversations: Vec<crate::conversation::ConversationLine>,
    /// **Whether the load lands what the last run did not save**
    /// (`weaver-admin-coordinator-contract` section 3, `weaver-admin-Spec`
    /// section 4): true where a changes file stands in the member's room that
    /// no `restore` gave up. Required on the wire with no default, so turns
    /// are never lost behind an absence.
    pub land_changes: bool,
    /// **The stream of a replay from a page** (`weaver-types-Spec` section 4.2,
    /// `weaver-admin-operator-contract` section 8.21): the sealed memfd the
    /// enter carries as its last descriptor, by its source, size and digest.
    /// A replay alone runs under a diagnostic binding and stands no state
    /// member. One that plays on (section 8.21.1) runs under a serving binding,
    /// over a save point and no changes file. Absent on the wire where `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay: Option<crate::replay_stream::EnterReplay>,
}

/// **The laid schema an enter carries** (`weaver-types-Spec` section 4.2): the
/// sha256 hex and byte count of the file's bytes as admin read them, and the
/// declaration's `version` and `origin`. An unknown member refuses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnterSchema {
    pub sha256: String,
    pub bytes: u64,
    pub version: u64,
    pub origin: String,
}

/// **The act records an enter hands, by digest and count**
/// (`weaver-types-Spec` section 4.2): the sha256 of their canonical form, each
/// record's compact spelling followed by one line feed in the queue's order,
/// and their count, from 1 to [`HANDED_ACTS_MAX`](crate::admin_act::HANDED_ACTS_MAX).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandedActs {
    pub sha256: String,
    pub count: u64,
}

/// The loop admin found standing, per `weaver-types-Spec` section 4: the wire
/// file's path and admin's digest of the bytes it read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct WiresElection {
    /// The wire file's path as admin read it, `/etc/weaver/<agent>/loop/<name>.py`.
    pub file: String,
    /// The sha256 hex of the bytes admin read, lowercase.
    pub sha256: String,
}

/// A save point's lineage as admin resolved it from the stamp, per
/// `weaver-types-Spec` section 4 on the operator's rulings of 2026-10-02 on
/// #58: the save point's digest, the run and sequence of the last distillate
/// it holds, the last turn that run holds in it, whether the operator
/// supplied it, and, where the load plays on from a replay, the source's
/// session and the cut.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lineage {
    pub save_point: String,
    pub run: RunId,
    pub sequence: u64,
    pub turn: u64,
    /// Whether the operator named it through admin's `restore` verb rather
    /// than the inventory selecting the latest published, as of A3.2 on the
    /// operator's ruling of 2026-10-06 on #1 that there is no
    /// operator-supplied save point, which `operator_supplied` named.
    pub named_at_restore: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built_from: Option<Branch>,
}

/// Where a play-on cut its source: the source's session, the run the cut
/// falls in, and the last turn that was fed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Branch {
    pub parent: SessionId,
    pub run: RunId,
    pub through: u64,
}

/// The reset a load records after an unclean stop, per `weaver-types-Spec`
/// section 4: the run that never unloaded cleanly and the reason admin
/// resolved from its marker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reset {
    pub prior_run: RunId,
    pub reason: ResetReason,
}

/// Why a load resets: the marker says the prior run never unloaded cleanly,
/// or that admin's `force-unload` ended it. Rendered kebab-case, which is
/// how the record writes it too. `UnitFailed` retired with the unit on
/// 2026-10-03 (#50).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResetReason {
    NoCleanUnload,
    /// Admin's `force-unload` ended the prior run without its leave save
    /// point, as of A3.2.
    ForcedUnload,
}

/// The binding kind as admin resolved it, per `weaver-types-Spec` section 4:
/// the config holds the kind as the operator may state it and this enum holds
/// it decided, so the resolution point is visible in the types.
///
/// **A directive disagreeing with its kind is unrepresentable rather than
/// refused, for the gate.** The gate instruction rides inside the serving
/// case, so a diagnostic enter has no field for it and a serving enter cannot
/// omit it - the wrong pairing is a struct that does not exist. The SPU
/// instruction sits beside the binding, absent under `Seeding` alone, and
/// there the wrong pairing is refused (`EnterPayload::well_formed`). The grouping is
/// representation rather than a term of its own: the vocabulary node stays
/// `binding-kind` alone.
///
/// The serving case is the large one because it carries both tools' grants.
/// One is built per load and none is held in number, so it is not boxed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[allow(clippy::large_enum_variant)]
pub enum EnterBinding {
    Serving {
        gate_instruction: crate::config::GateInstruction,
        /// The shell's grant, present exactly where `tool-set` elects `sh`
        /// (#29, `weaver-types-Spec` section 2), absent rather than null
        /// where it does not.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shell: Option<crate::config::ShellGrant>,
        /// shell-con's grant, present exactly where `tool-set` elects
        /// `run_python` or `write_file` (`weaver-types-Spec` section 2),
        /// absent rather than null where it elects neither.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shell_con: Option<crate::config::ShellConGrant>,
        /// The most seconds one turn's tool calls may take together, the
        /// declaration's `turn-tool-seconds` as admin resolves it
        /// (`weaver-types-Spec` section 2). The harness alone reads it, so
        /// it rides here and on neither grant, and it is present whatever
        /// tools are elected. Required, and within the key's range.
        #[serde(deserialize_with = "crate::config::bound_turn_tool_seconds")]
        turn_tool_seconds: u64,
    },
    Diagnostic,
    /// **The run `seed` stands to enter a prompt**, on the operator's ruling
    /// of 2026-12-02 (`weaver-admin-coordinator-contract` section 3): it carries
    /// the prompt's text, the bytes `seed` judged, and stands no gate, no SPU
    /// and no loop. It is never a kind a declaration states. **Under the
    /// state form it names its entries** (the operator's ruling of
    /// 2026-12-10): the digest and count of the sealed memfd the enter carries
    /// as its third descriptor, absent under the prompt form, so a prompt-form
    /// enter keeps its earlier bytes. **The tables form carries no prompt**
    /// (`install-tables`, the operator's ruling of 2026-12-16): `prompt` is
    /// absent, `entries` names the nine tables' rows, and the payload's
    /// `restore` names the lineage the run restores, so the restored prompt
    /// stays. A prompt-form or state-form enter's bytes are as they were.
    Seeding {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prompt: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        entries: Option<SeedEntries>,
    },
}

impl EnterPayload {
    /// **The SPU instruction agrees with the binding** (`weaver-types-Spec`
    /// section 4.2): absent under `Seeding`, present under `Serving` and
    /// `Diagnostic`. **The laid loops are of their shape and ride a serving
    /// enter alone** (section 4, the enter's `loops`): judged by
    /// [`crate::laid_loop::loops_admitted`], and none under `Seeding` or
    /// `Diagnostic`.
    pub fn well_formed(&self) -> bool {
        matches!(self.binding, EnterBinding::Seeding { .. }) == self.spu_instruction.is_none()
            && crate::laid_loop::loops_admitted(&self.loops)
            && (self.loops.is_empty() || matches!(self.binding, EnterBinding::Serving { .. }))
            && self
                .replay
                .as_ref()
                .is_none_or(|replay| match replay.go_on {
                    None => matches!(self.binding, EnterBinding::Diagnostic),
                    Some(_) => {
                        matches!(self.binding, EnterBinding::Serving { .. })
                            && self.restore.is_some()
                            && !self.land_changes
                    }
                })
    }
}

/// A session's identifier. An identifier choice with no cross-crate
/// consequence, shaped in this crate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionId(pub String);

/// A run's identifier, minted by admin at the load and distinct within its
/// session, per `weaver-admin-PRD` section 10.
///
/// **Not an ordinal.** Nothing program-side counts runs, because nothing
/// program-side is alive between two of them, and the requirement the record
/// carries is distinctness rather than position. What makes one distinct is
/// argued where it is minted: this crate fixes only that it is an identifier
/// rather than a number, which is what lets the mint answer without anything
/// being remembered between invocations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunId(pub String);

/// The join key that names a turn. An identifier choice with no cross-crate
/// consequence, shaped in this crate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurnKey(pub String);

/// An agent's name, as the operator provisioned it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentName(pub String);

/// What an operator can be told about an agent's place in the lifecycle. The
/// four states are the apex section 6 diagram's, the floor of the set; whether
/// it carries more is settled with the operator surface's own design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    /// No provisioned identity exists.
    Absent,
    /// Provisioned and unloaded: identity exists, nothing resident.
    Unloaded,
    /// Loaded and idle: resident and interruptible, ready for the next run.
    Idle,
    /// Work in flight.
    Active,
}

/// The most octets of client content a refusal reason quotes, per
/// `weaver-types-Spec` section 4 (#504). A refused turn's close carries its
/// reason back through the organ envelope base64-encoded, so a reason that
/// quoted a line whole could render past `MAX_ENVELOPE_BYTES` on the return
/// leg, and the harness's send would fault rather than answer.
pub const ECHO_BOUND: usize = 256;

/// **The most a tool answer gains before the model reads it**, in the bytes
/// a JSON string spells it in: the harness sets its own words before a
/// refusal, an error and a kill's partial (`weaver-coordinator-Spec` section 6),
/// and none before a result. The gate leaves this room out of the answer
/// bound for those three (`weaver-gate-Spec` section 8), so the bound holds
/// what the model is given and not only what the gate sent. The harness's
/// suite holds the number to the words.
pub const TOOL_ANSWER_LEAD: usize = 100;

/// Client content as a refusal reason quotes it: whole when it is at most
/// [`ECHO_BOUND`] octets, and otherwise its longest prefix within the bound
/// that ends on a character boundary, followed by a marker naming the
/// quoted text's full length, so a reader knows the quote was cut and by how
/// much. The cut knows characters and not JSON, so a quote of a rendering
/// may end inside an escape; the marker says it was cut.
pub fn echoed(content: &str) -> std::borrow::Cow<'_, str> {
    if content.len() <= ECHO_BOUND {
        return std::borrow::Cow::Borrowed(content);
    }
    let mut end = ECHO_BOUND;
    while !content.is_char_boundary(end) {
        end -= 1;
    }
    std::borrow::Cow::Owned(format!(
        "{}... [cut at {end} of {} octets]",
        &content[..end],
        content.len()
    ))
}

/// A request line as the harness parses it, per `weaver-gate-world-contract`
/// section 2 and `weaver-gate-Spec` section 4: one JSON object carrying `text`,
/// a string, and at most `role`, `conversation`, `person` and `run` beside it,
/// each member once. **Typed rather than read as a value**, because a value's map
/// collapses a repeated member to its last spelling; the typed decode refuses a repeated member, an
/// unknown member and a missing `text` by name. `role` is carried as whatever
/// the line wrote, `null` included, so the harness refuses every value of it,
/// naming it, per `weaver-coordinator-Spec` section 6.1: every `system` line is
/// refused, the system prompt entering state through admin's `seed` alone.
/// `conversation` and `person` are names by one rule
/// (`weaver-gate-world-contract` section 2), and only [`TurnRequest::parse`]
/// makes one of these from a line, so none holds a name outside it. `run` is
/// the run the line is meant for, by the same section.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnRequest {
    pub text: String,
    pub role: Option<serde_json::Value>,
    pub conversation: Option<String>,
    pub person: Option<String>,
    /// The run the line is meant for, where it names one.
    pub run: Option<RunId>,
}

/// **The longest name of a run that a line may carry**, in bytes
/// (`weaver-gate-world-contract` section 2).
pub const LINE_RUN_BOUND: usize = 128;

impl TurnRequest {
    /// The one parse of a request line: **an object and nothing else**, then
    /// the typed decode. serde reads a struct from a JSON array as well as
    /// from an object, by position, so `["x","system"]` would otherwise read
    /// as a request; the line's first byte past whitespace must open an
    /// object. The error is the refused turn's reason, as text, and serde's
    /// part of it, which quotes an unknown member's name whole, is
    /// [`echoed`] within [`ECHO_BOUND`] (#504).
    pub fn parse(octets: &[u8]) -> Result<TurnRequest, String> {
        match octets.iter().find(|byte| !byte.is_ascii_whitespace()) {
            Some(b'{') => {}
            _ => return Err("a request is one JSON object".into()),
        }
        // The line as written, before the names are judged.
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Written {
            text: String,
            #[serde(default, deserialize_with = "present_as_written")]
            role: Option<serde_json::Value>,
            #[serde(default, deserialize_with = "present_as_written")]
            conversation: Option<serde_json::Value>,
            #[serde(default, deserialize_with = "present_as_written")]
            person: Option<serde_json::Value>,
            #[serde(default, deserialize_with = "present_as_written")]
            run: Option<serde_json::Value>,
        }
        let written = serde_json::from_slice::<Written>(octets).map_err(|error| {
            format!(
                "a request is one JSON object carrying the text member, a string, and at most the role, conversation, person and run members beside it, each once: {}",
                echoed(&error.to_string())
            )
        })?;
        Ok(TurnRequest {
            text: written.text,
            role: written.role,
            conversation: line_name("conversation", written.conversation)?,
            person: line_name("person", written.person)?,
            run: line_run(written.run)?,
        })
    }
}

/// A request's `run`, absent or a string within [`LINE_RUN_BOUND`]. Which run
/// it is, is judged where the line's turn would open.
fn line_run(written: Option<serde_json::Value>) -> Result<Option<RunId>, String> {
    match written {
        None => Ok(None),
        Some(serde_json::Value::String(run)) if (1..=LINE_RUN_BOUND).contains(&run.len()) => {
            Ok(Some(RunId(run)))
        }
        Some(_) => Err(format!(
            "a request's run member is a string of 1 to {LINE_RUN_BOUND} bytes"
        )),
    }
}

/// A request's `conversation` or `person`, absent or a name by the rule of
/// `set_conversation`'s (`weaver-gate-world-contract` section 2). Any other
/// value refuses the line by the member's name. The value is not quoted: it
/// is a client's key for a person, and the reason has no need of it.
fn line_name(member: &str, written: Option<serde_json::Value>) -> Result<Option<String>, String> {
    match written {
        None => Ok(None),
        Some(serde_json::Value::String(name)) if crate::conversation::name_admitted(&name) => {
            Ok(Some(name))
        }
        Some(_) => Err(format!(
            "a request's {member} member is a string of 1 to {} bytes of ASCII letters, digits, '.', '_' and '-'",
            crate::conversation::NAME_BOUND
        )),
    }
}

/// **The world's word that it holds a reply** (`weaver-gate-world-contract`
/// section 2): the run and the exchange that the reply's close carried.
#[derive(Debug, Clone, PartialEq)]
pub struct DeliveryReport {
    pub run: RunId,
    pub exchange: ExchangeId,
}

/// A line of the world's in either of its two forms.
#[derive(Debug, Clone, PartialEq)]
pub enum WorldLine {
    Request(TurnRequest),
    Report(DeliveryReport),
}

impl WorldLine {
    /// The one parse of a line: **an object that holds a `delivered` member is
    /// a report**, decoded typed and strictly, so a line that mixes the two
    /// forms, or repeats a member, refuses; every other line is read as a
    /// request.
    pub fn parse(octets: &[u8]) -> Result<WorldLine, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Line {
            delivered: Delivered,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Delivered {
            run: String,
            exchange: Crossing,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Crossing {
            opener: Opener,
            ordinal: u64,
        }
        let reports = serde_json::from_slice::<
            std::collections::BTreeMap<String, serde::de::IgnoredAny>,
        >(octets)
        .is_ok_and(|members| members.contains_key("delivered"));
        if !reports {
            return TurnRequest::parse(octets).map(WorldLine::Request);
        }
        serde_json::from_slice::<Line>(octets)
            .map(|line| {
                WorldLine::Report(DeliveryReport {
                    run: RunId(line.delivered.run),
                    exchange: ExchangeId {
                        opener: line.delivered.exchange.opener,
                        ordinal: line.delivered.exchange.ordinal,
                    },
                })
            })
            .map_err(|error| {
                format!(
                    "a report is one JSON object carrying the delivered member alone, with the reply's run and exchange: {}",
                    echoed(&error.to_string())
                )
            })
    }
}

/// A member that is present reads as `Some` of whatever it wrote, `null`
/// included: serde's own `Option` reads a written `null` as absent, and the
/// harness is owed the difference between a line that named no role and one
/// that named `null`.
fn present_as_written<'de, D>(deserializer: D) -> Result<Option<serde_json::Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    serde_json::Value::deserialize(deserializer).map(Some)
}

/// A turn frame, opaque to the gate: whatever the client sent, and the
/// answer going back, one definition for both directions per the charter.
///
/// The member is the line's octets encoded base64, per the election of
/// `weaver-types-Spec` section 4.1 and the ruling of 2026-08-12: RFC 4648
/// section 4's standard alphabet, padded, no line breaks and no interior
/// whitespace, so one octet sequence has exactly one carried form. The
/// encoding rides here with the type, one implementation holding the
/// canonical form for every party, and [`TurnFrame::octets`] refuses what
/// [`TurnFrame::carry`] would not produce.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurnFrame {
    pub octets: String,
    /// The dialer's peer uid, the kernel credential the gate judged at
    /// accept, on every inbound frame and absent on a response, per
    /// `weaver-coordinator-gate-contract` section 2 on the operator's ruling of
    /// 2026-10-06, which the harness refuses no line by and marks the turn's line by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dialer: Option<u32>,
    /// The dialer's groups that the gate's access rule names, its primary
    /// gid among them, each once and ascending, on every inbound frame and
    /// absent on a response, per `weaver-coordinator-gate-contract` section 2:
    /// the facts the harness picks the turn's route by, the same the gate
    /// admitted on. Bounded by the rule's gids, whatever the peer holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dialer_groups: Option<Vec<u32>>,
}

impl TurnFrame {
    /// Carries octets as a frame, encoded to the one canonical form, naming
    /// no dialer: a response, or a frame a test carries inward.
    pub fn carry(octets: &[u8]) -> TurnFrame {
        TurnFrame {
            octets: encode_base64(octets),
            dialer: None,
            dialer_groups: None,
        }
    }

    /// Carries a client's line inward with the dialer the gate read and the
    /// dialer's groups its rule names ([`crate::dialer_groups`]), empty where
    /// the rule names none of them.
    pub fn carry_from(octets: &[u8], dialer: u32, dialer_groups: Vec<u32>) -> TurnFrame {
        TurnFrame {
            octets: encode_base64(octets),
            dialer: Some(dialer),
            dialer_groups: Some(dialer_groups),
        }
    }

    /// The carried octets, decoded, or `None` where the member is not the
    /// form the encode produces: a length off the four-boundary, a byte
    /// outside the alphabet, padding anywhere but the tail, or trailing
    /// bits the encode would have zeroed.
    pub fn octets(&self) -> Option<Vec<u8>> {
        decode_base64(&self.octets)
    }
}

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn encode_base64(octets: &[u8]) -> String {
    let mut out = String::with_capacity(octets.len().div_ceil(3) * 4);
    for chunk in octets.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(chunk.get(1).copied().unwrap_or(0));
        let b2 = u32::from(chunk.get(2).copied().unwrap_or(0));
        let word = (b0 << 16) | (b1 << 8) | b2;
        out.push(char::from(BASE64_ALPHABET[(word >> 18) as usize & 0x3f]));
        out.push(char::from(BASE64_ALPHABET[(word >> 12) as usize & 0x3f]));
        out.push(if chunk.len() > 1 {
            char::from(BASE64_ALPHABET[(word >> 6) as usize & 0x3f])
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            char::from(BASE64_ALPHABET[word as usize & 0x3f])
        } else {
            '='
        });
    }
    out
}

fn base64_value(byte: u8) -> Option<u32> {
    match byte {
        b'A'..=b'Z' => Some(u32::from(byte - b'A')),
        b'a'..=b'z' => Some(u32::from(byte - b'a') + 26),
        b'0'..=b'9' => Some(u32::from(byte - b'0') + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Some(Vec::new());
    }
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let groups = bytes.len() / 4;
    let mut out = Vec::with_capacity(groups * 3);
    for g in 0..groups {
        let group = &bytes[g * 4..g * 4 + 4];
        let is_last = g + 1 == groups;
        let pad = group.iter().filter(|b| **b == b'=').count();
        let pad_at_tail = match pad {
            0 => true,
            1 => group[3] == b'=',
            2 => group[2] == b'=' && group[3] == b'=',
            _ => false,
        };
        if !pad_at_tail || (pad > 0 && !is_last) {
            return None;
        }
        let v0 = base64_value(group[0])?;
        let v1 = base64_value(group[1])?;
        let v2 = if pad >= 2 { 0 } else { base64_value(group[2])? };
        let v3 = if pad >= 1 { 0 } else { base64_value(group[3])? };
        // The encode zeroes the bits no octet fills, so a set bit there is
        // a second spelling of the same octets and is refused.
        if pad == 2 && v1 & 0x0f != 0 {
            return None;
        }
        if pad == 1 && v2 & 0x03 != 0 {
            return None;
        }
        let word = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push((word >> 16) as u8);
        if pad < 2 {
            out.push((word >> 8) as u8);
        }
        if pad < 1 {
            out.push(word as u8);
        }
    }
    Some(out)
}

/// The decode seam's asks, per `weaver-types-Spec` section 4.4 and
/// TYPES-DECODE. The harness supplies these values under the existing
/// decode contract. The SPU's emitted fault report travels in TokenAnswer
/// and answers no ask. This crate defines the values, not their dispatch.
/// Messages are `weaver-traits`' [`weaver_traits::Message`], drawn rather
/// than restated.
///
/// **Every generation carries the values it samples with**, per
/// `weaver-spu-Spec` section 8 and the operator's ruling of 2026-11-11:
/// `AppendAndGenerate` carries [`Sampling`] and its token bound, and `ReFeed`
/// carries the recorded generation's [`Sampling`]. Both engines build the
/// whole sampler from them at each generation. The declaration supplies the
/// harness loop's defaults, and no sampling value reaches the SPU at admit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TokenDirective {
    Open {
        session: SessionId,
        messages: Vec<weaver_traits::Message>,
        /// The column ask, per `weaver-spu-PRD` section 13.7's cadence
        /// election: it crosses once, at session open, and the one answer
        /// runs for the residency. A serving harness never asks, the
        /// discipline watched on the harness, and an ask against any arm
        /// of that clause's registry refuses typed at the open. The field
        /// is always on the wire, false where nothing is asked, and a
        /// directive without it refuses.
        column_ask: bool,
    },
    /// **Open the session again on the weights that stand**, per
    /// `weaver-coordinator-spu-decode-contract` section 2: what [`Open`]
    /// carries, answered as it is. The old context is gone before the new one
    /// is made.
    ///
    /// [`Open`]: TokenDirective::Open
    Reopen {
        session: SessionId,
        messages: Vec<weaver_traits::Message>,
        column_ask: bool,
    },
    AppendAndGenerate {
        turn: TurnKey,
        delta: Vec<weaver_traits::Message>,
        /// Exact granted schemas in assembly order. An empty grant is an
        /// explicit empty list, never an absent member or a legacy default.
        tool_schemas: Vec<String>,
        /// The values this generation samples with, every member required.
        sampling: Sampling,
        /// This generation's token bound, at most the session's ceiling
        /// (`Opened.generation_limit`), refused above it rather than served
        /// short, per `weaver-spu-Spec` section 8.
        max_tokens: u64,
        /// The adapter's scale this directive names, per the adapter scale
        /// amendment SCL-2: `null` for the declared scale where an adapter is
        /// resident and base-only where none is, or a number naming the
        /// context at that scale. Always present.
        #[serde(with = "scale_member")]
        scale: Option<f32>,
    },
    /// Read-only sizing through the same whole rendering and tokenizer as
    /// append, under TYPES-DECODE and SPU-MEASURE. The returned keep is
    /// clamped to the open session's prefix and resident count. Neither the
    /// request nor its answer grants a cut or an append.
    MeasureDelta {
        keep: u64,
        delta: Vec<weaver_traits::Message>,
        tool_schemas: Vec<String>,
        /// The adapter's scale this directive names, per the adapter scale
        /// amendment SCL-2: `null` for the declared scale where an adapter is
        /// resident and base-only where none is, or a number naming the
        /// context at that scale. Always present.
        #[serde(with = "scale_member")]
        scale: Option<f32>,
    },
    /// The re-feed drive, per `weaver-spu-PRD` section 13.14 and the decode
    /// contract's sixth exchange: the recorded generation's rendered
    /// contribution - the string `model.request` recorded, tokenized and
    /// appended with no family rendering on the way, per the ruling of
    /// 2026-08-12 - and the recorded token path the forward passes run
    /// along. The drive draws no token of its own.
    ReFeed {
        turn: TurnKey,
        rendered: String,
        /// The identifiers `model.measurement` recorded for `rendered`, per
        /// the operator's approval of 2026-12-24. They tell the SPU which
        /// markers spelled in the string were plain text, and it appends only
        /// identifiers its own tokenizer gives (`weaver-spu-Spec` section
        /// 4.6). Always present, and empty where the record's list is.
        input_tokens: Vec<u32>,
        path: Vec<u32>,
        /// The six members the recorded `model.request`'s `sampling` block
        /// holds, never the declaration's defaults of the day. A re-feed
        /// carries no bound: it runs the length of its recorded path.
        sampling: Sampling,
        /// The adapter's scale this directive names, per the adapter scale
        /// amendment SCL-2: `null` for the declared scale where an adapter is
        /// resident and base-only where none is, or a number naming the
        /// context at that scale. Always present.
        #[serde(with = "scale_member")]
        scale: Option<f32>,
    },
    Cancel {
        turn: TurnKey,
    },
    /// The flush names its cut, per the decode contract as amended
    /// 2026-08-19: `keep` is the resident length the session returns to,
    /// bounded by the seam below at the identity prefix and above at the
    /// resident count, zero being the prefix-only state the flush has
    /// always meant.
    Flush {
        keep: u64,
        /// The adapter's scale this directive names, per the adapter scale
        /// amendment SCL-2: `null` for the declared scale where an adapter is
        /// resident and base-only where none is, or a number naming the
        /// context at that scale. Always present.
        #[serde(with = "scale_member")]
        scale: Option<f32>,
    },
    /// The elision names a half-open span of resident positions, per the
    /// decode contract as amended 2026-08-22 and `weaver-spu-PRD` section
    /// 13.13: `from` inclusive, `to` exclusive, and what the span covers
    /// leaves the resident sequence while everything else keeps its order.
    ///
    /// **The pair says what leaves where the flush's `keep` says what
    /// stays.** They also take opposite rules at their edges: an
    /// over-large `keep` bounds, and a span describing no removable region
    /// refuses, there being a smaller true version of the first and none of
    /// the second.
    ///
    /// **These positions index the resident sequence and never a trace.**
    Elide {
        from: u64,
        to: u64,
        /// The adapter's scale this directive names, per the adapter scale
        /// amendment SCL-2: `null` for the declared scale where an adapter is
        /// resident and base-only where none is, or a number naming the
        /// context at that scale. Always present.
        #[serde(with = "scale_member")]
        scale: Option<f32>,
    },
    /// **The replay opens a scale's context where the record does**, per the
    /// adapter scale amendment SCL-2: the context at `scale`, a scale other
    /// than the declared one, made as a generation would make it. Only the
    /// replay sends it.
    OpenScale {
        scale: f32,
    },
    /// **The replay closes a scale's context where the record does**: where
    /// a cut was refused `ScaleCacheFailed`, which closed that context. Only
    /// the replay sends it. It is not [`LifecycleDirective::Release`], which
    /// ends the residency.
    CloseScale {
        scale: f32,
    },
}

/// **The scale member's spelling**, per the adapter scale amendment SCL-2:
/// `null` or the f32 itself, and the scale 0 written `0`, never `-0`. A
/// member that is absent is refused, so a writer that forgot it never reads
/// as one that asked for the declared scale. **A scale that is not finite is
/// refused here, before it is written**, since JSON spells no infinity and
/// `serde_json` would write it as `null`, which means the declared scale. A
/// negative finite scale is written as it is, so a refusal can echo it.
pub mod scale_member {
    use serde::{Deserialize, Deserializer, Serializer, ser::Error};

    pub fn serialize<S: Serializer>(scale: &Option<f32>, serializer: S) -> Result<S::Ok, S::Error> {
        match scale {
            None => serializer.serialize_none(),
            Some(scale) if !scale.is_finite() => Err(S::Error::custom(format!(
                "a scale that is not finite ({scale}) has no JSON spelling"
            ))),
            Some(scale) => serializer.serialize_some(&super::normalized_scale(*scale)),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<f32>, D::Error> {
        Option::<f32>::deserialize(deserializer)
    }
}

/// **The scale with `-0` read as `0`**, per SCL-2: two numbers that narrow to
/// the same f32 name the same scale, and `0.0` and `-0.0` compare equal and
/// name one context.
pub fn normalized_scale(scale: f32) -> f32 {
    if scale == 0.0 { 0.0 } else { scale }
}

/// **A scale as a key**: the bits of its normalized f32, so `0.0` and `-0.0`
/// key one context and every other value keys by its exact f32.
pub fn scale_key(scale: f32) -> u32 {
    normalized_scale(scale).to_bits()
}

/// **Whether a scale may be named at all**, per SCL-1 and SCL-2: finite and
/// at least 0. A writer refuses one that is not before it writes it.
pub fn scale_admitted(scale: f32) -> bool {
    scale.is_finite() && scale >= 0.0
}

/// The values a generation samples with, per `weaver-spu-Spec` section 8.
///
/// **Every member is required and none defaults.** The names and the types
/// are the ones the request's `sampling` block renders, so what a generation
/// carried and what its request records compare member for member. `seed` is
/// the declared seed, from which each generation's stream is derived
/// (`weaver-spu-Spec` section 8.5).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sampling {
    pub temperature: f32,
    pub top_k: u32,
    pub top_p: f32,
    pub repetition_penalty: f32,
    pub repetition_window: u32,
    pub seed: u64,
}

/// The exclusive bound on the two counts the GGUF engine takes as a signed
/// 32-bit integer, `top_k` and `repetition_window`.
pub const SAMPLING_COUNT_CEILING: u32 = 1 << 31;

impl Sampling {
    /// The first member outside its range, in declaration order, per
    /// `weaver-spu-Spec` section 8's table. The seed has no range, and the
    /// bound is judged against the session's ceiling by the caller.
    ///
    /// **One rule for both readers.** The harness judges the declaration's
    /// defaults with it at load and the SPU judges every carried set with it,
    /// so the early refusal and the binding one cannot drift apart.
    pub fn out_of_range(&self) -> Option<SamplingMember> {
        if !Self::temperature_in_range(f64::from(self.temperature)) {
            return Some(SamplingMember::Temperature);
        }
        if self.top_k >= SAMPLING_COUNT_CEILING {
            return Some(SamplingMember::TopK);
        }
        if !Self::top_p_in_range(f64::from(self.top_p)) {
            return Some(SamplingMember::TopP);
        }
        if !Self::repetition_penalty_in_range(f64::from(self.repetition_penalty)) {
            return Some(SamplingMember::RepetitionPenalty);
        }
        if self.repetition_window >= SAMPLING_COUNT_CEILING {
            return Some(SamplingMember::RepetitionWindow);
        }
        None
    }

    // **The three real ranges, stated once.** Each takes an `f64`, so the
    // declaration's reader judges a value as written before it is narrowed,
    // and this rule judges a carried `f32` widened, which is exact. The same
    // predicate answers both, so the two refusals cannot drift apart.
    pub(crate) fn temperature_in_range(value: f64) -> bool {
        value.is_finite() && value >= 0.0
    }

    pub(crate) fn top_p_in_range(value: f64) -> bool {
        value.is_finite() && value > 0.0 && value <= 1.0
    }

    pub(crate) fn repetition_penalty_in_range(value: f64) -> bool {
        value.is_finite() && value > 0.0
    }
}

/// Whether an elected field of `depth` cannot report past a `top_k` cutoff,
/// per `weaver-spu-Spec` section 7.5. A `top_k` of zero keeps every candidate,
/// so its cutoff is the whole vocabulary and no depth reports past it.
pub fn field_below_cutoff(depth: u32, top_k: u32) -> bool {
    top_k == 0 || depth < top_k
}

/// The decode seam's answers and intermediates, per `weaver-types-Spec`
/// section 4.4 and TYPES-DECODE. A cancel with nothing in flight answers
/// `AtRest` rather than refusing. `Fault` carries the SPU's emitted report
/// under the ruling of 2026-08-12. It answers nothing and closes no exchange.
///
/// Adjacently tagged under the spliced-member arm of section 4.3's test:
/// `Generated` wraps the one struct in the vocabulary carrying a `RawValue`,
/// and internal tagging was measured failing the round trip at
/// deserialization, an invalid-type error at the splice, because the tagged
/// content is buffered on the read side and the buffer cannot represent
/// pre-serialized JSON. A wire type one party can write and the other cannot
/// read is not a wire type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    remote = "Self",
    tag = "kind",
    content = "body",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum TokenAnswer {
    /// Actual facts from the one open residency, under TYPES-DECODE. The
    /// generation limit is resolved by the SPU, including tunable values.
    /// This required body replaces the former unit answer at cutover.
    Opened(Opened),
    /// Count-only result for the exact measured proposal. Numeric facts do
    /// not carry a rendered prefix, a placement grant or a saved proposal.
    DeltaMeasured {
        resident: u64,
        prefix_tokens: u64,
        keep: u64,
        input_tokens: u64,
        capacity: u64,
        /// The scale measured, resolved: the number, or `null` for a
        /// base-only load (SCL-2).
        #[serde(with = "scale_member")]
        scale: Option<f32>,
    },
    /// The stream's intermediate, per the contract's section 2 as of the
    /// streaming ruling: any number cross before the close and none closes
    /// the exchange, which stays `Generated`'s alone. The identifier is a
    /// bare `u32` because the wire's numbers are, and the piece is the
    /// family's rendering that became emittable at this token, which is the
    /// same text a consumer accumulating pieces holds as the emission grows.
    Token {
        token: u32,
        piece: String,
    },
    /// The probability field at one decode position, per
    /// `weaver-coordinator-spu-decode-contract` section 2 as of 2026-08-21 and
    /// `weaver-spu-PRD` section 13.11: the ranked candidates with their
    /// probabilities and the rank the draw landed on. An intermediate like
    /// [`TokenAnswer::Token`], closing nothing.
    ///
    /// **Its own message rather than a member of the token's**, and the
    /// reason is mechanical: a token message crosses once per renderable
    /// piece and a piece may span several tokens, so a field carried inside
    /// one would be paired with a position it does not name. It carries its
    /// position and a consumer joins on that.
    ///
    /// **Absent where the election is absent**, the message simply not
    /// sent, so a consumer counts what was produced rather than filtering
    /// what was not.
    Field {
        position: u64,
        ranked: Vec<Candidate>,
        realized: u32,
    },
    /// The decode seam's third intermediate, per `weaver-spu-PRD` section
    /// 13.7 and the decode contract as amended 2026-08-31: one sampled
    /// position's residual columns, the tap's own copy per layer at the
    /// width the artifact sets, crossing where the column ask stands and
    /// never otherwise. Carries its position like `Field` and closes
    /// nothing. The layers ride layer-major in section 4.4's provisional
    /// bare JSON, the efficient framing staying `weaver-spu-Spec` section
    /// 12's open election.
    Column {
        position: u64,
        layers: Vec<Vec<f32>>,
    },
    Generated(Generation),
    /// The re-feed's own answer, per `weaver-spu-PRD` section 13.14: the
    /// generation's payload under its own arm, the recomputed draw
    /// identifiers sitting where sampled identifiers would, so a supplied
    /// path can never wear a sampled path's clothes - the variant and not
    /// the payload is what the type buys, and the protoautonomic collapse
    /// is unrepresentable rather than discouraged.
    ReFed(Generation),
    /// A cancelled ReFeed's retained prefix, never a completed Generation.
    /// The consumer checks the original turn, consumed < supplied path length
    /// and checked consumed + 1 <= resident <= capacity, then retains this
    /// terminal until the matching Cancel's AtRest. Counts include the input
    /// and terminator in resident, but only appended path tokens in consumed.
    RefeedInterrupted {
        turn: TurnKey,
        consumed: u64,
        resident: u64,
        capacity: u64,
    },
    AtRest,
    /// The flush confirmed, carrying both resident counts: the SPU is the
    /// one authority on either number, and the harness authors the
    /// record's flush event from exactly them, per the decode contract.
    Flushed {
        resident_before: u64,
        resident_after: u64,
        /// The scale of the context cut, resolved (SCL-2). The harness
        /// authors the `flush` event's `scale` from it.
        #[serde(with = "scale_member")]
        scale: Option<f32>,
    },
    /// The elision confirmed, carrying both resident counts and echoing no
    /// span: the harness named the span and needs no confirmation of its
    /// own ask, the SPU is the one authority on either count, and each
    /// party writes what it is the authority on, per the decode contract.
    Elided {
        resident_before: u64,
        resident_after: u64,
        /// The scale of the context cut, resolved (SCL-2).
        #[serde(with = "scale_member")]
        scale: Option<f32>,
    },
    /// **A context opened**, per the adapter scale amendment SCL-3: sent
    /// before a generation's stream where the generation made the context
    /// at its scale, so the harness writes the context's `model.context`
    /// before that generation's events or its refusal's. An intermediate
    /// like [`TokenAnswer::Token`]: it closes nothing.
    Context(ContextOpened),
    /// `OpenScale` answered: the context it opened.
    ScaleOpened(ContextOpened),
    /// `CloseScale` answered: the scale whose context closed.
    ScaleClosed {
        scale: f32,
    },
    /// The seam's one SPU-originated emission, per the decode contract's
    /// second ruling of 2026-08-12: a case of the answer because the
    /// SPU-to-harness traffic is one enum, and the prose fact the type cannot
    /// carry is the Spec's - **it closes no exchange and answers nothing**,
    /// the trace entry being the acknowledgment. A fault arising inside a
    /// generation is that exchange's typed answer instead, so one fact never
    /// travels twice.
    Fault(FaultReport),
}

impl Serialize for TokenAnswer {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Self::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for TokenAnswer {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Serde's adjacent-tag decoder buffers a body encountered before its
        // kind as generic Content, which loses RawValue's original bytes. The
        // normal kind-first stream can use its typed decoder directly. Only a
        // body-first answer needs raw outer buffers to replay kind first.
        #[derive(Deserialize)]
        #[serde(field_identifier, rename_all = "snake_case")]
        enum Field {
            Kind,
            Body,
        }
        struct KindFirst<A> {
            map: A,
            first: bool,
        }
        impl<'de, A: serde::de::MapAccess<'de>> serde::de::MapAccess<'de> for KindFirst<A> {
            type Error = A::Error;
            fn next_key_seed<K: serde::de::DeserializeSeed<'de>>(
                &mut self,
                seed: K,
            ) -> Result<Option<K::Value>, A::Error> {
                if std::mem::take(&mut self.first) {
                    seed.deserialize(serde::de::value::BorrowedStrDeserializer::<A::Error>::new(
                        "kind",
                    ))
                    .map(Some)
                } else {
                    self.map.next_key_seed(seed)
                }
            }
            fn next_value_seed<V: serde::de::DeserializeSeed<'de>>(
                &mut self,
                seed: V,
            ) -> Result<V::Value, A::Error> {
                self.map.next_value_seed(seed)
            }
        }
        struct Envelope;
        impl<'de> serde::de::Visitor<'de> for Envelope {
            type Value = TokenAnswer;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a decode answer object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<TokenAnswer, A::Error> {
                use serde::de::Error;
                let first = map
                    .next_key::<Field>()?
                    .ok_or_else(|| A::Error::missing_field("kind"))?;
                if matches!(first, Field::Kind) {
                    return TokenAnswer::deserialize(serde::de::value::MapAccessDeserializer::new(
                        KindFirst { map, first: true },
                    ));
                }
                let mut kind = None;
                let mut body = Some(buffer_decode_answer_value(&mut map)?);
                while let Some(key) = map.next_key::<Field>()? {
                    let (slot, name) = match key {
                        Field::Kind => (&mut kind, "kind"),
                        Field::Body => (&mut body, "body"),
                    };
                    if slot.is_some() {
                        return Err(A::Error::custom(format!("duplicate field {name}")));
                    }
                    *slot = Some(buffer_decode_answer_value(&mut map)?);
                }
                let kind = kind.ok_or_else(|| A::Error::missing_field("kind"))?;
                let fields = std::iter::once(("kind", kind.as_ref()))
                    .chain(body.as_deref().map(|body| ("body", body)));
                TokenAnswer::deserialize(serde::de::value::MapDeserializer::new(fields))
                    .map_err(A::Error::custom)
            }
        }
        deserializer.deserialize_map(Envelope)
    }
}

fn buffer_decode_answer_value<'de, A: serde::de::MapAccess<'de>>(
    map: &mut A,
) -> Result<Box<serde_json::value::RawValue>, A::Error> {
    let raw = map.next_value::<Box<serde_json::value::RawValue>>()?;
    #[cfg(test)]
    DECODE_ANSWER_BUFFERED.with(|counts| {
        let (values, bytes) = counts.get();
        counts.set((values + 1, bytes + raw.get().len()));
    });
    Ok(raw)
}

#[cfg(test)]
thread_local! {
    // Counts actual owned raw envelope buffers, not payload Strings or raw boxes.
    static DECODE_ANSWER_BUFFERED: std::cell::Cell<(usize, usize)> = const {
        std::cell::Cell::new((0, 0))
    };
}

// One field list supplies both the public carrier and its private decoder. A
// public remote derive would expose an inherent decoder bypassing the map gate.
macro_rules! define_opened {
    ($(#[$doc:meta])* $($field:ident : $kind:ty),* $(,)?) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Serialize)]
        pub struct Opened {
            $(pub $field: $kind,)*
        }
        impl<'de> Deserialize<'de> for Opened {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Fields { $($field: $kind,)* }
                struct Object;
                impl<'de> serde::de::Visitor<'de> for Object {
                    type Value = Opened;
                    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        f.write_str("an Opened object")
                    }
                    fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Opened, A::Error> {
                        let Fields { $($field,)* } = Fields::deserialize(
                            serde::de::value::MapAccessDeserializer::new(map),
                        )?;
                        Ok(Opened { $($field,)* })
                    }
                }
                deserializer.deserialize_map(Object)
            }
        }
    };
}

define_opened! {
    /// Evidence of the successful identity prefill under TYPES-DECODE. The SPU owns
    /// each raw box's contents; the harness validates them before use. The floor
    /// preserves the bytes and deliberately grants no rendering or placement proof.
    /// There is no public inherent decoder bypassing the Deserialize trait gate.
    ///
    /// ```compile_fail
    /// let _ = weaver_types::Opened::deserialize(
    ///     &mut serde_json::Deserializer::from_str("{}"),
    /// );
    /// ```
    session: SessionId,
    prefix_tokens: u64,
    capacity: u64,
    generation_limit: u64,
    terminal_tokens: u64,
    request: Box<serde_json::value::RawValue>,
    measurement: Box<serde_json::value::RawValue>,
}

impl PartialEq for Opened {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            session,
            prefix_tokens,
            capacity,
            generation_limit,
            terminal_tokens,
            request,
            measurement,
        } = self;
        let Self {
            session: other_session,
            prefix_tokens: other_prefix_tokens,
            capacity: other_capacity,
            generation_limit: other_generation_limit,
            terminal_tokens: other_terminal_tokens,
            request: other_request,
            measurement: other_measurement,
        } = other;
        session == other_session
            && prefix_tokens == other_prefix_tokens
            && capacity == other_capacity
            && generation_limit == other_generation_limit
            && terminal_tokens == other_terminal_tokens
            && request.get() == other_request.get()
            && measurement.get() == other_measurement.get()
    }
}

/// One refused input, attributed to the run-local offer under TYPES-INPUT.
/// This record grants neither filing nor a component halt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputRefusal {
    pub input_id: crate::state_flow::DecimalU64,
    pub case: crate::state_flow::InputRefusalCase,
    pub detail: String,
}

/// What a seam turned away, as the record carries it, per
/// `weaver-types-Spec` section 4 and `weaver-trace-PRD` section 3.1's
/// twenty-first kind.
///
/// **The seam is named and the case is the seam's own**, so a consumer
/// dispatches on the variant. That is what typing this here buys over a
/// reason field the trace would carry as prose, and it is defined in this
/// crate because `weaver-trace` depends on no crate of this program and a
/// refusal typed there would make it hold and version four seam
/// vocabularies.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "seam", rename_all = "snake_case", deny_unknown_fields)]
pub enum RefusalRecord {
    Decode {
        asked: TokenAsk,
        refusal: TokenRefusal,
    },
    /// A further model's refusal of an ask made for one consult, under the
    /// name the declaration gives it, apart from the decoder's so a reader
    /// of decode refusals never takes it for one.
    Consult {
        name: String,
        asked: TokenAsk,
        refusal: TokenRefusal,
    },
    /// An attributed placement refusal under TYPES-DECODE. This is an
    /// operation outcome and carries no decoder mutation or halt authority.
    Placement {
        assembly_id: crate::state_flow::DecimalU64,
        code: crate::state_flow::PlacementCode,
        detail: String,
    },
    Lifecycle {
        asked: LifecycleAsk,
        refusal: LifecycleRefusal,
        /// The line of the world's that the refusal answered, a request that
        /// waited when an unload began. Absent on every other refusal.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exchange: Option<ExchangeId>,
    },
    /// **A line of the world's that opened no turn**: the exchange it
    /// crossed the gate under and the case, never the line's own text.
    World {
        case: WorldRefusal,
        exchange: ExchangeId,
    },
    /// An admitted internal plan operation, separate from a root management ask.
    #[serde(deserialize_with = "plan::operation_refusal")]
    PlanOperation {
        operation: crate::state_flow::PlanPortOperation,
        expected: crate::state_flow::PlanRef,
        step_id: Option<crate::state_flow::StepId>,
        refusal: crate::state_flow::PlanOperationRefused,
    },
    /// **Classify carries no ask**, its content standing in the
    /// `classify.request` event the harness authored before the exchange.
    Classify { refusal: LabelRefusal },
    /// The pre-turn input check's attributed operation refusal.
    Input(InputRefusal),
    /// A checked recall binding with no single unconditional noun operation.
    RecallRequest(crate::state_flow::RecallRequestRefusal),
    /// A model pass cannot supply a usable tool statement, attempts a call
    /// during restatement, or returns an empty correction. This is no component halt.
    ProtocolRepair {
        source_id: crate::state_flow::SourceBlockId,
        case: crate::state_flow::ProtocolRepairCase,
        detail: String,
    },
    /// Structural refusal of a compiled instruction's template or provenance.
    Instruction {
        template_id: String,
        case: crate::state_flow::InstructionRefusal,
        detail: String,
    },
}

/// Why a line of the world's was refused before any turn opened, per
/// `weaver-types-Spec` section 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorldRefusal {
    /// The line is not a request.
    Unreadable,
    /// The load was refused and is being rolled back.
    LoadRefused,
    NoModel,
    NoLoop,
    /// The prompt holds a hole, which the fault beside this names.
    PromptHole,
    /// A report of a reply that another run gave.
    ReportOtherRun,
    /// A report of no reply that this account may report now.
    ReportUnknown,
    /// The line names a run that is not the one that serves.
    OtherRun,
    /// The line would open a turn while a fork feeds, or stands shut.
    InFork,
    /// The run has recorded as many of these as it keeps. This line, and
    /// each after it that opens no turn, was answered and is not recorded.
    More,
}

/// Which decode ask a refusal answered.
///
/// **A value rides the ask when no other event carries it, and is named and
/// left alone when one does**, per `weaver-types-Spec` section 4. The open's
/// messages reach `message.system`, the append's delta is authored as the
/// turn's message kinds before the exchange, and the cancel's turn is the
/// envelope's field on every event. A refused flush's cut and a refused
/// elision's span reach no event at all, the `elision` kind recording only
/// removals that happened, so those two carry. A refused append's sampling set
/// and bound carry too: a refused generation writes no request. A re-feed's
/// inputs are its recorded generation's, inside the span the replay's recall
/// names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum TokenAsk {
    Open,
    AppendAndGenerate {
        sampling: Sampling,
        max_tokens: u64,
        /// The directive's scale, echoed as sent (SCL-2). A record written
        /// before the amendment holds none and reads as `null`.
        #[serde(default, with = "scale_member")]
        scale: Option<f32>,
    },
    /// A refused measurement names its requested keep, not a token guess
    /// derived from the proposal's message bytes.
    MeasureDelta {
        keep: u64,
        #[serde(default, with = "scale_member")]
        scale: Option<f32>,
    },
    /// The re-feed drive, per the decode contract's sixth exchange.
    ReFeed {
        #[serde(default, with = "scale_member")]
        scale: Option<f32>,
    },
    Cancel,
    Flush {
        keep: u64,
        #[serde(default, with = "scale_member")]
        scale: Option<f32>,
    },
    Elide {
        from: u64,
        to: u64,
        #[serde(default, with = "scale_member")]
        scale: Option<f32>,
    },
    OpenScale {
        scale: f32,
    },
    CloseScale {
        scale: f32,
    },
}

/// Which lifecycle ask a refusal answered, named without reproducing the
/// declaration, which the load event's own posture carries.
///
/// **An enter refused before its bracket is established has no run record**,
/// the load event being what opens the run, so such a refusal reaches the
/// operator's answer and nothing else. That hole is named in
/// `weaver-types-Spec` section 4 rather than closed by this type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum LifecycleAsk {
    #[serde(deserialize_with = "plan::ask")]
    PlanUpdate,
    Enter,
    Leave,
    Stop,
    Observe,
    Admit,
    Release,
    /// A world request refused before a turn under INPUT-NO-RESIDENCY.
    /// This names trace evidence and is not a lifecycle directive.
    WorldRequest,
}

/// The decode seam's refusal, per `weaver-types-Spec` section 4.4 and the
/// decode contract's section 5.
/// `OutOfOrder` is the same word loop 0's refusal carries and is not the same
/// case, the states it is judged against being the decode seam's, which is why
/// this trio carries its own rather than drawing loop 0's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TokenRefusal {
    NotOpen,
    OutOfOrder,
    Overflow {
        resident: u64,
        requested: u64,
        capacity: u64,
    },
    MalformedDelta,
    /// The re-feed registry's one arm, per `weaver-spu-PRD` section
    /// 13.14: the drive arrived against an instruction carrying no admitted
    /// permission. A unit variant: the fact refused carries no value the
    /// record holds nowhere else.
    RefeedPermissionAbsent,
    /// The open's column registry, per `weaver-spu-PRD` section 13.7: three
    /// arms and no others, each a unit variant because the fact refused
    /// carries no value the record holds nowhere else. The instruction
    /// carries no admitted column permission.
    ColumnPermissionAbsent,
    /// The readout was not elected at admit: no election means no tap runs
    /// and no column exists to continue.
    ColumnReadoutUnelected,
    /// The family's declaration holds no column, per `weaver-spu-Spec`
    /// section 7: judged at the open rather than at admit because admission
    /// cannot know an ask will come, and norms-alone against an untapped
    /// column is a working configuration.
    ColumnUndeclared,
    /// The elision's span describes no removable region, per the decode
    /// contract as amended 2026-08-22: it overlaps the identity prefix,
    /// runs past the resident count, ends before it starts, or is empty.
    ///
    /// **It carries the span it refused and the bounds it was judged
    /// against**, because the loop reads a refusal to learn which edge it
    /// crossed. A refusal saying only that the ask was wrong sends the loop
    /// back to guess between four cases it could have distinguished.
    UnremovableSpan {
        from: u64,
        to: u64,
        prefix: u64,
        resident: u64,
    },
    /// A carried sampling value or bound outside its range, per
    /// `weaver-spu-Spec` section 8, refused before any append. The ask the
    /// harness records carries the whole set, so the value is in the record.
    SamplingOutOfRange {
        member: SamplingMember,
    },
    /// An elected field's depth below the generation's `top_k`, or a `top_k`
    /// of zero, whose cutoff is the whole vocabulary, per `weaver-spu-Spec`
    /// section 7.5. Both numbers ride, because the charter's floor names both.
    FieldBelowCutoff {
        depth: u32,
        top_k: u32,
    },
    /// A scale named where no adapter is resident, `0` included, per the
    /// adapter scale amendment SCL-2.
    ScaleWithoutAdapter,
    /// A scale that needs a context beyond the bound of two (SCL-3).
    ScaleCacheBound {
        scale: f32,
    },
    /// A context the engine could not make or re-fill at `scale`, at
    /// `stage` (SCL-3). The context is closed and the session stands.
    ScaleCacheFailed {
        scale: f32,
        stage: ScaleStage,
    },
    /// A cut, a re-feed in the replay or a `CloseScale` at a scale with no
    /// context (SCL-2).
    NoScaleContext {
        scale: f32,
    },
}

/// **Where a context at another scale failed**, per SCL-3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleStage {
    /// `new_context` failed.
    Create,
    /// The adapter's attachment failed. It cannot at either pin, and a
    /// later pin that can is typed here.
    Attach,
    /// The identity prefix's decode into the new context failed.
    Prefix,
    /// A cut's re-fill of the kept tokens failed, which closed the context.
    Refill,
}

/// The carried member a `SamplingOutOfRange` names. `seed` has no arm,
/// because no seed is out of range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SamplingMember {
    Temperature,
    TopK,
    TopP,
    RepetitionPenalty,
    RepetitionWindow,
    MaxTokens,
    /// The adapter's scale, below 0 or not finite on the SPU's read (SCL-2).
    Scale,
}

/// The label seam's ask, per `weaver-types-Spec` section 4.5: the content to
/// classify and the turn identity where one stands, optional because apex
/// invariant 5.3 is conditional on an existing turn and the loop that
/// classifies between turns belongs to none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LabelDirective {
    Classify {
        turn: Option<TurnKey>,
        content: String,
    },
}

/// The label seam's answer, per `weaver-types-Spec` section 4.5. `Ready` is
/// the readiness emission, the seam's first message and the fan-out arm's
/// confirmation. `Scored` carries every label of the artifact's head, none
/// elided and none beyond, the turn identity echoed exactly as it arrived.
///
/// Adjacently tagged under the spliced-member arm of section 4.3's test:
/// `Fault` wraps `FaultReport`, whose account is a spliced `RawValue`, the
/// same fact that shaped `TokenAnswer`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "body", rename_all = "snake_case")]
pub enum LabelAnswer {
    Ready,
    Scored {
        turn: Option<TurnKey>,
        labels: Vec<ScoredLabel>,
    },
    Fault(FaultReport),
}

/// One label of the artifact's head with its score, the head's softmax: a
/// finite JSON number by construction over finite logits, per
/// `weaver-types-Spec` section 4.5, a scorer producing otherwise having
/// faulted rather than answered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoredLabel {
    pub label: String,
    pub score: f64,
}

/// The label seam's typed refusals, per `weaver-types-Spec` section 4.5.
/// `NotAdmitted` is the readiness edge's failure, traveling in the enter
/// aggregate. `Oversized` counts in the artifact's own tokens, the
/// tokenizer's count of the content against the bound of this load: the
/// declaration's `max-tokens`, or else the artifact's own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LabelRefusal {
    NotAdmitted { reason: String },
    NotReady,
    Oversized { requested: u64, bound: u64 },
    MalformedContent,
}

/// One ranked candidate of the probability field: the token and the
/// probability the distribution gave it at that position, per
/// `weaver-types-Spec` section 4.4.
///
/// The probability rather than the logit, because the consumer's axis is
/// probability and a consumer re-normalising per position would repeat
/// arithmetic the SPU already did over the whole vocabulary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub token: u32,
    pub probability: f32,
}

/// What a generation answers with: shaped where the harness consumes and
/// spliced where it forwards, per `weaver-types-Spec` section 4.4. The
/// emission enters the working structure and the finish closes the turn, so
/// both are shaped here. The measurement is pre-serialized JSON written in
/// place, consumed by nothing on the way to the trace's model events, and its
/// conformance to what those events accept is the harness's to enforce at the
/// submit call, the splice being opaque to the compiler.
/// **A context's opening**, per the adapter scale amendment SCL-3 and SCL-4:
/// the scale it was attached at, `0` the base model with no adapter attached,
/// the identity prefix's token identifiers decoded into it, and the capture
/// window's records of its making, recorded and never compared.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContextOpened {
    pub scale: f32,
    pub prefix: Vec<u32>,
    pub placement: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Generation {
    pub emission: String,
    pub finish: Finish,
    /// The canonical parse of the emission, the family module's bridge from
    /// the verbatim to the conversation's blocks, as of the tool workflow's
    /// opening act: text as text, every recovered call as a `ToolCall`
    /// block, and every call the parse could not recover as an
    /// `UnrecoveredCall` block, in emission order, per `weaver-types-Spec`
    /// section 4.4 on the operator's ruling of 2026-10-13 (#31). Family
    /// knowledge stays in the family module and the canonical form is what
    /// crosses, so the harness dispatches calls it never parsed for. A
    /// failed call arrives neither as prose nor as nothing.
    pub content: Vec<weaver_traits::ContentBlock>,
    /// The parse's report on each `UnrecoveredCall` block in `content`, one
    /// entry per block and in the same order, absent where the parse
    /// recovered every call it met: the content of the record's
    /// `model.unrecovered_call` events, per `weaver-types-Spec` section 4.4.
    /// Defaulted at the read, so an answer written before the member existed
    /// parses with it empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unrecovered: Vec<UnrecoveredCall>,
    /// The model.request content the SPU rendered whole, the rendered prompt
    /// with its template and effective sampling, spliced into the request
    /// event's box, per `weaver-types-Spec` section 4.4 as of the custody act.
    /// Named `request` and not `rendered` because it carries the whole request
    /// and not the prompt alone.
    pub request: Box<serde_json::value::RawValue>,
    pub measurement: Box<serde_json::value::RawValue>,
    /// The session's token count as this generation closed, terminator
    /// included, and the ceiling the load resolved: the same two numbers
    /// the overflow refusal carries after the wall, carried here so the
    /// asking loop sees pressure before it, per `weaver-types-Spec`
    /// section 4.4. Plain counts with no judgment.
    pub resident: u64,
    pub capacity: u64,
    /// The scale this generation ran at, resolved: the number, or `null`
    /// for a base-only load (SCL-2).
    #[serde(with = "scale_member")]
    pub scale: Option<f32>,
    /// Each sequence of the emission's bytes that was not UTF-8, in emission
    /// order, per `weaver-spu-Spec` section 6 on the operator's ruling of
    /// 2026-11-08 (#493): the emission is the replaced decode and this says
    /// where. Absent where the bytes were UTF-8 as the SPU saw them (on the
    /// Native container the tokenizer replaces first and no mark is made),
    /// and defaulted at the read so an answer written before the member
    /// parses with it empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invalid_utf8: Vec<InvalidUtf8>,
    /// **The text of the first tokens that differ**, on a re-feed's answer
    /// alone and only where one does (`weaver-types-Spec` section 4.4): the
    /// organ that holds the tokenizer spells them for `replay.closed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difference: Option<DifferenceText>,
}

/// The text of the recorded token and of the recomputed one at the first
/// difference, each absent where there is no token on that side or where its
/// bytes alone are not UTF-8.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DifferenceText {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recorded: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recomputed: Option<String>,
}

/// One replaced sequence of an emission, per `weaver-spu-Spec` section 6:
/// `at` is the byte offset of its U+FFFD in the emission text, and `bytes`
/// the sequence it replaced, in lowercase hexadecimal. Putting each entry's
/// bytes back at its offset restores the model's bytes exactly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvalidUtf8 {
    pub at: u64,
    pub bytes: String,
}

/// A call the emission attempted and the family parse could not recover,
/// per `weaver-types-Spec` section 4.4: the fragment as written, from the
/// family's opening marker through its closing marker or to the end of the
/// emission, the scan kernel's reason, and the grammar that judged it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnrecoveredCall {
    pub fragment: String,
    pub reason: UnrecoveredReason,
    pub grammar: CallGrammar,
}

/// The scan kernel's closed reason set, internally tagged on `case` as the
/// shared tagging test's second case elects: `unclosed`, the opening marker
/// met and the closing one never, and `unparsed`, the family's recovery
/// refusing the fragment with its parser's detail.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "case", rename_all = "snake_case")]
pub enum UnrecoveredReason {
    Unclosed,
    Unparsed { detail: String },
}

/// The family grammar that judged a fragment: the family's name and the
/// markers the kernel scanned with, `close` absent for a family whose calls
/// run to the end of the emission.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallGrammar {
    pub family: String,
    pub open: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub close: Option<String>,
}

/// **Every member compares**, the raw blocks by their text and the scale by
/// its key, so a generation at another scale, or carrying another account of
/// its bytes, is never equal, and 0 and -0 name one scale (SCL-2).
impl PartialEq for Generation {
    fn eq(&self, other: &Self) -> bool {
        self.emission == other.emission
            && self.content == other.content
            && self.unrecovered == other.unrecovered
            && self.finish == other.finish
            && self.request.get() == other.request.get()
            && self.measurement.get() == other.measurement.get()
            && self.resident == other.resident
            && self.capacity == other.capacity
            && self.scale.map(scale_key) == other.scale.map(scale_key)
            && self.invalid_utf8 == other.invalid_utf8
            && self.difference == other.difference
    }
}

/// How the generation ended, per `weaver-types-Spec` section 4.4.
/// `weaver-trace` shapes its own `Finish` and the harness converts at one call
/// site, the arrangement `SessionId` and `SessionRef` already take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Finish {
    Completed,
    Stopped,
    /// The turn's token limit reached, and that limit alone, per
    /// `weaver-types-Spec` section 4.4: a cap that exited as `Completed`
    /// left a reader unable to distinguish a finished answer from a cut
    /// one, per issue #218.
    Length,
}

/// A fault report: what any organ hands the harness across whatever channel it
/// holds.
///
/// **The shape is the closed election of `weaver-types-Spec` section 6**,
/// decided by apex section 5.2's custody rule: the `case` is what the harness
/// itself consumes, typed and closed, because the judgment of what a fault
/// means for the turn and the residency is the harness's to make. The
/// `account` is the reporting organ's own rendering of what happened, spliced
/// verbatim, so the floor carries no organ's descriptive vocabulary and a
/// later organ's richer account grows no shared type.
///
/// **The reporting organ names its own case and the harness classifies
/// nothing.** A report arrives whole, per the contracts, so a case exists
/// before any `fault` event is authored and no raw account reaches the
/// record unclassified.
///
/// No member names the raiser and no member names the turn: the envelope's
/// field and the seam's context respectively, per the Spec's section 4.2.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FaultReport {
    pub case: FaultCase,
    pub account: Box<serde_json::value::RawValue>,
}

/// The spliced member compares by its octets, the pattern `Generation` set:
/// `RawValue` carries no `PartialEq` of its own and the derive would be lost
/// with it, so the comparison every test wants is written once here.
impl PartialEq for FaultReport {
    fn eq(&self, other: &Self) -> bool {
        self.case == other.case && self.account.get() == other.account.get()
    }
}

/// The closed fault vocabulary from the organ charters and TYPES-FAULT.
/// New cases require a charter act. Harness faults use the same carrier even
/// when they cross no socket, with their account owned by the reporting member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaultCase {
    DeviceFaultDuringGeneration,
    ResidencyDegraded,
    ReadoutFaultWhileElected,
    ListenerLost,
    ClientConnectionFailedMidTurn,
    AdmissionFailingSystematically,
    RecorderCommitPressure,
    StreamWriteFailed,
    OrganDeathObserved,
    MessageRecordUndecodable,
    /// The record cannot account for a seated identity prefix, per
    /// `weaver-coordinator-PRD` section 5. The prefix is seated at the session's
    /// open whether the record took the `recall` of the identity ask or not,
    /// so without this case the record reads as an agent that seated nothing.
    /// Since the operator's ruling of 2026-10-06 (later, #1) a load authors
    /// no prefix, so the recall the recorder would not take is the case's one
    /// cause; which it was is the account's to carry, that being the
    /// reporting organ's own rendering by construction, and the load stands
    /// either way.
    IdentityPrefixUnrecorded,
    /// The unwind's sweep of the agent's `tools/` cgroup delivered no kill,
    /// per `weaver-coordinator-PRD` section 5 and `weaver-admin-Spec` section
    /// 6.1: the gate lowered cleanly, and the harness's write of
    /// `cgroup.kill` and its pidfd-pinned pass both failed, so what `tools/`
    /// holds is left unsignalled for the run end's kill of the agent's
    /// cgroup (C2). `Left` is answered all the same.
    ToolsContainmentUndelivered,
    /// A pass of the loop broke, per `weaver-types-Spec` section 4 and
    /// `weaver-coordinator-loop-contract` section 4 (the operator's ruling of
    /// 2026-12-02): the relay authors it with the break's reason line as its
    /// account, directly before the turn's close, `Stopped { reason: loop }`
    /// or the halt's close where the pass had halted. A refusal authors none,
    /// which is how a reader tells the two apart.
    LoopBroken,
    /// A loop did not start, per `weaver-types-Spec` section 4: turnless, its
    /// account naming the reason. For the fresh copy of a loop that broke (the
    /// operator's approval of 2026-12-28) the agent stays loaded and the next
    /// message tries once more. For the loop of a load, the load is refused.
    LoopNotStarted,
    /// Component failure of the one serving flow. The harness owns its account.
    StateFlowFailed,
    /// A correct conformance result exposed an invalid template certificate.
    /// This reports an operation defect and never implies a component halt.
    StateTemplateRejected,
    /// The agent's state no longer takes what happens, or no longer answers,
    /// per `weaver-types-Spec` section 4 (the operator's approval of
    /// 2026-12-28): the tee was lost, or the state seam died. The run serves
    /// on, no later save point is taken, and the harness says so once a run.
    StateLost,
}

#[cfg(test)]
mod tests;
