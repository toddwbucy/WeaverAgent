//! conforms: types-one-floor-link
//! conforms: types-peer-identity-no-deserialize
//! conforms: types-wire-enums-exhaustive
//!
//! The floor's data definitions: the agent config the operator writes, the
//! identity pair the two external boundaries judge, and the loop 0 wire
//! vocabulary every organ channel carries. This crate defines what crosses a
//! boundary, and crossing it is somebody else's crate.
//!
//! The doctests below are compile-time instruments of `weaver-types-Spec`
//! section 5.
//!
//! `PeerIdentity` implements no `Deserialize`
//! (`types-peer-identity-no-deserialize`): the kernel supplies it and the peer
//! never asserts it, so the machinery for constructing one from socket bytes
//! must not exist.
//!
//! ```compile_fail
//! fn de<T: for<'de> serde::Deserialize<'de>>() {}
//! de::<weaver_types::PeerIdentity>();
//! ```
//!
//! The three wire enums are exhaustive (`types-wire-enums-exhaustive`): a
//! consumer's match with no wildcard arm compiles, so a case added to loop 0
//! breaks every consumer loudly, in the act that edits the floor. The matches
//! below carry no wildcard, and the day the attribute arrives they stop
//! compiling, which is this pin firing.
//!
//! ```
//! use weaver_types::{LifecycleAnswer, LifecycleDirective, LifecycleRefusal};
//! fn directive_name(d: &LifecycleDirective) -> &'static str {
//!     match d {
//!         LifecycleDirective::PlanUpdate { .. } => "plan_update",
//!         LifecycleDirective::Enter { .. } => "enter",
//!         LifecycleDirective::Leave { .. } => "leave",
//!         LifecycleDirective::Stop { .. } => "stop",
//!         LifecycleDirective::HeldTurn { .. } => "held_turn",
//!         LifecycleDirective::SetConversation { .. } => "set_conversation",
//!         LifecycleDirective::Admit { .. } => "admit",
//!         LifecycleDirective::Release => "release",
//!         LifecycleDirective::Raise { .. } => "raise",
//!         LifecycleDirective::Lower => "lower",
//!         LifecycleDirective::Load { .. } => "load",
//!         LifecycleDirective::Unload { .. } => "unload",
//!         LifecycleDirective::Validate { .. } => "validate",
//!         LifecycleDirective::Show { .. } => "show",
//!         LifecycleDirective::Observe => "observe",
//!         LifecycleDirective::SavePoint { .. } => "save_point",
//!         LifecycleDirective::SavePointVerb { .. } => "save_point_verb",
//!         LifecycleDirective::Restore { .. } => "restore",
//!         LifecycleDirective::ForceUnload { .. } => "force_unload",
//!         LifecycleDirective::JoinLeave { .. } => "join_leave",
//!         LifecycleDirective::Fork { .. } => "fork",
//!         LifecycleDirective::EndFork => "end_fork",
//!         LifecycleDirective::Quiesce => "quiesce",
//!     }
//! }
//! fn answer_name(a: &LifecycleAnswer) -> &'static str {
//!     match a {
//!         LifecycleAnswer::PlanUpdated { .. } => "plan_updated",
//!         LifecycleAnswer::Ready => "ready",
//!         LifecycleAnswer::Left { .. } => "left",
//!         LifecycleAnswer::SavePointTaken { .. } => "save_point_taken",
//!         LifecycleAnswer::RestoreNamed { .. } => "restore_named",
//!         LifecycleAnswer::TurnAborted { .. } => "turn_aborted",
//!         LifecycleAnswer::AtRest => "at_rest",
//!         LifecycleAnswer::Admitted => "admitted",
//!         LifecycleAnswer::Released => "released",
//!         LifecycleAnswer::GateReady => "gate_ready",
//!         LifecycleAnswer::GateStopped => "gate_stopped",
//!         LifecycleAnswer::GateQuiesced => "gate_quiesced",
//!         LifecycleAnswer::Validated { .. } => "validated",
//!         LifecycleAnswer::InTransition { .. } => "in_transition",
//!         LifecycleAnswer::State { .. } => "state",
//!         LifecycleAnswer::LoopInstalled { .. } => "loop_installed",
//!         LifecycleAnswer::LoopLaid { .. } => "loop_laid",
//!         LifecycleAnswer::LoopsListed { .. } => "loops_listed",
//!         LifecycleAnswer::LoopRemoved { .. } => "loop_removed",
//!         LifecycleAnswer::NoLoop => "no_loop",
//!         LifecycleAnswer::GateRequest { .. } => "gate_request",
//!         LifecycleAnswer::GateAdopted { .. } => "gate_adopted",
//!         LifecycleAnswer::PromptSeeded { .. } => "prompt_seeded",
//!         LifecycleAnswer::StateSeeded { .. } => "state_seeded",
//!         LifecycleAnswer::TablesInstalled { .. } => "tables_installed",
//!         LifecycleAnswer::TurnReleased { .. } => "turn_released",
//!         LifecycleAnswer::TurnRefused { .. } => "turn_refused",
//!         LifecycleAnswer::ConversationTaken { .. } => "conversation_taken",
//!         LifecycleAnswer::ConversationKept { .. } => "conversation_kept",
//!         LifecycleAnswer::SavePointsKept { .. } => "save_points_kept",
//!         LifecycleAnswer::SavePointNotHere { .. } => "save_point_not_here",
//!         LifecycleAnswer::PromptHeld { .. } => "prompt_held",
//!         LifecycleAnswer::NoPrompt => "no_prompt",
//!         LifecycleAnswer::PromptUnkept { .. } => "prompt_unkept",
//!         LifecycleAnswer::PromptUnknown { .. } => "prompt_unknown",
//!         LifecycleAnswer::SavePoints { .. } => "save_points",
//!         LifecycleAnswer::ModelChecked { .. } => "model_checked",
//!         LifecycleAnswer::SchemaLaid { .. } => "schema_laid",
//!         LifecycleAnswer::Replaying { .. } => "replaying",
//!         LifecycleAnswer::Forking { .. } => "forking",
//!         LifecycleAnswer::ForkEnded { .. } => "fork_ended",
//!     }
//! }
//! fn refusal_name(r: &LifecycleRefusal) -> &'static str {
//!     match r {
//!         LifecycleRefusal::StateManagementInvalid { .. } => "state_management_invalid",
//!         LifecycleRefusal::StatePersistenceInvalid { .. } => "state_persistence_invalid",
//!         LifecycleRefusal::PlanUpdateRefused { .. } => "plan_update_refused",
//!         LifecycleRefusal::Unauthorized => "unauthorized",
//!         LifecycleRefusal::Malformed => "malformed",
//!         LifecycleRefusal::NoSuchAgent => "no_such_agent",
//!         LifecycleRefusal::CarriedWork => "carried_work",
//!         LifecycleRefusal::OutOfOrder => "out_of_order",
//!         LifecycleRefusal::DescriptorsUnusable => "descriptors_unusable",
//!         LifecycleRefusal::BoundaryUnverified => "boundary_unverified",
//!         LifecycleRefusal::ConfigInvalid { .. } => "config_invalid",
//!         LifecycleRefusal::ArtifactUnresolvable => "artifact_unresolvable",
//!         LifecycleRefusal::ArtifactUnreadable => "artifact_unreadable",
//!         LifecycleRefusal::DeviceCannotAdmit => "device_cannot_admit",
//!         LifecycleRefusal::NoResidency => "no_residency",
//!         LifecycleRefusal::BindFailed => "bind_failed",
//!         LifecycleRefusal::AgentRunning => "agent_running",
//!         LifecycleRefusal::InvocationInFlight => "invocation_in_flight",
//!         LifecycleRefusal::LockHolderUnknown => "lock_holder_unknown",
//!         LifecycleRefusal::WorkerWouldNotExit => "worker_would_not_exit",
//!         LifecycleRefusal::Unanswered => "unanswered",
//!         LifecycleRefusal::OrganRefused { .. } => "organ_refused",
//!         LifecycleRefusal::ConsultRefused { .. } => "consult_refused",
//!         LifecycleRefusal::ActivityNotAtRest => "activity_not_at_rest",
//!         LifecycleRefusal::SavePointNotTaken { .. } => "save_point_not_taken",
//!         LifecycleRefusal::Unloading => "unloading",
//!         LifecycleRefusal::LoopRefused { .. } => "loop_refused",
//!         LifecycleRefusal::PromptRefused { .. } => "prompt_refused",
//!         LifecycleRefusal::ReplayRefused { .. } => "replay_refused",
//!         LifecycleRefusal::ForkRefused { .. } => "fork_refused",
//!         LifecycleRefusal::NotReady { .. } => "not_ready",
//!         LifecycleRefusal::SchemaRefused { .. } => "schema_refused",
//!         LifecycleRefusal::TablesRefused { .. } => "tables_refused",
//!         LifecycleRefusal::RestoreUnnamed => "restore_unnamed",
//!         LifecycleRefusal::NoSavePoint => "no_save_point",
//!         LifecycleRefusal::NotHeld { .. } => "not_held",
//!         LifecycleRefusal::HoldAnswerRefused { .. } => "hold_answer_refused",
//!         LifecycleRefusal::ConversationRefused { .. } => "conversation_refused",
//!         LifecycleRefusal::KeepRefused { .. } => "keep_refused",
//!         LifecycleRefusal::GateEnrolled => "gate_enrolled",
//!         LifecycleRefusal::GateNotRequested => "gate_not_requested",
//!         LifecycleRefusal::GateRefused { .. } => "gate_refused",
//!         LifecycleRefusal::ModelMismatch { .. } => "model_mismatch",
//!         LifecycleRefusal::ChatFormUntested { .. } => "chat_form_untested",
//!         LifecycleRefusal::ModelUnread { .. } => "model_unread",
//!     }
//! }
//! ```

pub mod admin_act;
pub mod chat_forms;
mod config;
pub mod conversation;
pub mod domain;
mod identity;
pub mod kept;
pub mod laid_loop;
pub mod replay_stream;
pub mod state_flow;
mod tool_text;
mod wire;
pub mod write_grammar;

pub use config::{
    AdapterBinding, AgentConfig, ArtifactRef, BaseDigest, BindingKind, CONSULTS_BOUND,
    ClassifyInstruction, ConfigError, ConfigErrorKind, ConsultInstruction, DecoderInstruction,
    DeviceOrdinal, ElectedKindConfig, FieldElection, FieldName, FileType, GateInstruction,
    Lifecycle, ModelBinding, PythonBounds, PythonGrant, REGISTERED_TOOLS, RUN_PYTHON_TOOL,
    ResolvedPythonBounds, ResolvedShellConBounds, SAMPLING_DEFAULT_NAMES, SHELL_CON_BOUNDS,
    SHELL_CON_MEMORY_ROOM, SHELL_CON_PYTHON_BOUNDS, SHELL_CON_TOOLS, SHELL_TOOL, ShellConBounds,
    ShellConGrant, ShellGrant, SpuInstruction, StateElection, StateStore, StoreEngine,
    TOOL_ANSWER_BYTES, TURN_TOOL_SECONDS, ToolName, TurnContext, WRITE_FILE_TOOL, shell_con_bound,
};
pub use config::{
    AppendBinding, AppendInput, ColumnType, DeclaredColumn, DeclaredTable, FIXED_TABLES,
    FixedColumn, FixedTable, LOOPS_LAID, MAX_DECODES, MAX_DECODES_DEFAULT, NamedAppend, NamedQuery,
    NamedWrite, ParameterType, PartSpelling, QUERIES_BOUND, QUERIES_TABLE, QUERY_FRAME_BOUND,
    QueryParameter, RESERVED_TABLE_NAMES, RESERVED_TABLE_PREFIXES, RULE_MATCH_BOUND, RuleCondition,
    RuleCopy, RuleValue, SCHEMA_APPEND_BOUND, SCHEMA_COLUMN_BOUND, SCHEMA_ELECTION_BOUND,
    SCHEMA_FILE_BOUND, SCHEMA_QUERY_BOUND, SCHEMA_RULE_BOUND, SCHEMA_SQL_BOUND, SCHEMA_TABLE_BOUND,
    SCHEMA_WRITE_BOUND, SEARCH_RESERVED_NAMES, SEARCH_SHADOW_SUFFIXES, SchemaFile, SearchTokenizer,
    StateSchema, TRACE_KINDS, TableAccess, TableKey, TablePart, TableSearch, TraceRule,
    WRITE_FILLED_COLUMNS, WriteAction, WriteFault, approved_at_admitted, approved_by_admitted,
    fixed_table, is_identifier, loop_name_admitted, origin_admitted, part_spelling,
    schema_version_admitted, sha256_admitted, table_name_admitted, table_part, vocabulary_tables,
};
pub use config::{
    BEHAVIOUR_SIDES, Occasion, RowQuery, SETTING_NAMES, TableRow, TablesCheck, TablesRefused,
    TablesUnderCheck, check_tables, row_queries,
};
#[cfg(feature = "config")]
pub use config::{
    DraftStateManagement, ServingDeclaration, ServingDraft, check_identity_roles,
    fixed_tables_refusal, parse, parse_schema, parse_serving_declaration, parse_serving_draft,
};
pub use identity::{
    AccessRule, Cause, GROUP_ROUTES_BOUND, PeerIdentity, authorized, dialer_groups,
};
pub use tool_text::{GrantedTools, SHELL_CLOCK_MS};
pub use wire::ChangesWaiting;
pub use wire::absent_or_null;
pub use wire::{
    AgentName, AgentState, Branch, CallGrammar, Candidate, Composer, ContextOpened, ConversationAt,
    ConversationInput, DECODE_MESSAGE_BOUND, DIAGNOSTIC_CANCEL_BOUND_MS, DeliveryReport,
    DifferenceText, ECHO_BOUND, EnterBinding, EnterPayload, EnterSchema, ExchangeId,
    FILES_BOUND_MS, FILES_LINE_BOUND, FORM_ABSENT, FORM_CONFLICT, FaultCase, FaultReport,
    FilesOutcome, FilesWord, Finish, ForkInput, GateCause, Generation, HandedActs, HeldPrompt,
    HoldAnswer, HoldInput, InputRefusal, InvalidUtf8, KeepInput, KillCause, LINE_RUN_BOUND,
    LOOP_EXIT_BOUND_MS, LOOP_PASS_ASKS, LOOP_PASS_BOUND_MS, LOOP_STOP_BOUND_MS, LOWER_BOUND_MS,
    LOWER_SETTLE_MARGIN_MS, LabelAnswer, LabelDirective, LabelRefusal, LifecycleAnswer,
    LifecycleAsk, LifecycleDirective, LifecycleRefusal, Lineage, LoadFacts, Loadable, LoopInput,
    MAX_ENVELOPE_BYTES, ModelCheck, NotReadyPart, Opened, Opener, OrganEnvelope,
    PROMPT_ESCAPED_BOUND, Payload, Position, PromptInput, RefusalRecord, RefusingOrgan,
    ReplayInput, Reset, ResetReason, RunId, SAMPLING_COUNT_CEILING, SIDE_DRAIN_BOUND_MS, Sampling,
    SamplingMember, SavePointHow, SavePointLeg, SavePointLine, SavePointReport, ScaleStage,
    SchemaInput, ScoredLabel, SeedEntries, SeededEntry, SegmentPreamble, SessionId,
    TOOL_ANSWER_LEAD, TablesInput, TokenAnswer, TokenAsk, TokenDirective, TokenRefusal,
    ToolExecution, ToolOutcome, TurnFrame, TurnKey, TurnRequest, UnrecoveredCall,
    UnrecoveredReason, WiresElection, WorldLine, WorldRefusal, echoed, field_below_cutoff,
    is_sha256_hex, leave_bound_ms, normalized_scale, prompt_admits, prompt_escaped_length,
    scale_admitted, scale_key, scale_member,
};

/// **The containment bound**, `weaver-admin-Spec` section 6.1's election,
/// provisional and measured: how long a waiter waits for `populated 0` after
/// a `cgroup.kill`, each waiter from its own first kill. Defined here once, the
/// floor, so admin, the coordinator and the gate wait the same bound.
pub const CONTAINMENT_BOUND_MS: u64 = 30_000;
