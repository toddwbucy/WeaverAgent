//! **The floor's `TRACE_KINDS` is the trace's kind set**, per
//! `state-management-spec-16` TF-RULE, `weaver-types-Spec` section 2.1 and
//! `weaver-coordinator-Spec` section 6.1. The floor links no trace crate, so the
//! schema's parse judges a rule's `kind` against a list of its own, and this
//! crate, which links both, is where the two lists are held together.

use weaver_trace::Kind;
use weaver_types::TRACE_KINDS;

/// Every kind the trace holds, in the order `weaver-trace-Spec` section 3
/// declares them.
const ALL: [Kind; 46] = [
    Kind::Load,
    Kind::Unload,
    Kind::SessionClosed,
    Kind::TurnStarted,
    Kind::TurnClosed,
    Kind::Flush,
    Kind::Elision,
    Kind::Refusal,
    Kind::MessageSystem,
    Kind::MessageUser,
    Kind::MessageAssistant,
    Kind::MessageToolResult,
    Kind::ToolCallStarted,
    Kind::ToolCallCompleted,
    Kind::Fault,
    Kind::ModelRequest,
    Kind::ModelOutput,
    Kind::ModelField,
    Kind::ModelMeasurement,
    Kind::ModelContext,
    Kind::ClassifyRequest,
    Kind::ClassifyOutput,
    Kind::Recall,
    Kind::MessageRestored,
    Kind::Score,
    Kind::SavePoint,
    Kind::ModelUnrecoveredCall,
    Kind::LoopAsk,
    Kind::StateWrite,
    Kind::AdminAct,
    Kind::TurnPath,
    Kind::Match,
    Kind::StateClear,
    Kind::StateAppend,
    Kind::ConversationSet,
    Kind::StateFiltered,
    Kind::StateChange,
    Kind::StateRemove,
    Kind::ReplyEnded,
    Kind::ReplayFed,
    Kind::ReplayChanged,
    Kind::ToolFiles,
    Kind::ConsultRequest,
    Kind::ConsultOutput,
    Kind::ForkOpened,
    Kind::ForkClosed,
];

/// The kind's place in `ALL`. **The match is exhaustive and holds no
/// wildcard**, so a kind added to the trace does not compile here until it is
/// given a place, and the test below then asks the floor's list for it.
fn place(kind: Kind) -> usize {
    match kind {
        Kind::Load => 0,
        Kind::Unload => 1,
        Kind::SessionClosed => 2,
        Kind::TurnStarted => 3,
        Kind::TurnClosed => 4,
        Kind::Flush => 5,
        Kind::Elision => 6,
        Kind::Refusal => 7,
        Kind::MessageSystem => 8,
        Kind::MessageUser => 9,
        Kind::MessageAssistant => 10,
        Kind::MessageToolResult => 11,
        Kind::ToolCallStarted => 12,
        Kind::ToolCallCompleted => 13,
        Kind::Fault => 14,
        Kind::ModelRequest => 15,
        Kind::ModelOutput => 16,
        Kind::ModelField => 17,
        Kind::ModelMeasurement => 18,
        Kind::ModelContext => 19,
        Kind::ClassifyRequest => 20,
        Kind::ClassifyOutput => 21,
        Kind::Recall => 22,
        Kind::MessageRestored => 23,
        Kind::Score => 24,
        Kind::SavePoint => 25,
        Kind::ModelUnrecoveredCall => 26,
        Kind::LoopAsk => 27,
        Kind::StateWrite => 28,
        Kind::AdminAct => 29,
        Kind::TurnPath => 30,
        Kind::Match => 31,
        Kind::StateClear => 32,
        Kind::StateAppend => 33,
        Kind::ConversationSet => 34,
        Kind::StateFiltered => 35,
        Kind::StateChange => 36,
        Kind::StateRemove => 37,
        Kind::ReplyEnded => 38,
        Kind::ReplayFed => 39,
        Kind::ReplayChanged => 40,
        Kind::ToolFiles => 41,
        Kind::ConsultRequest => 42,
        Kind::ConsultOutput => 43,
        Kind::ForkOpened => 44,
        Kind::ForkClosed => 45,
    }
}

/// The kind as the canonical form spells it.
fn spelled(kind: Kind) -> String {
    let quoted = serde_json::to_string(&kind).expect("a kind serializes");
    quoted.trim_matches('"').to_string()
}

/// **`TRACE_KINDS` names every kind of the trace, as the trace spells it, and
/// nothing more**: the two hold the same spellings in the same order, so a
/// kind added to one side alone, or respelled on one, fails here and a rule
/// can name no kind the recorder never writes.
///
/// Perturbations: respell one entry of `TRACE_KINDS` and the comparison
/// fails; add a kind to the trace alone and `place` does not compile; add a
/// spelling to the floor alone and the two lengths differ at compile time.
#[test]
fn the_floors_trace_kinds_are_the_traces_kinds() {
    for (at, kind) in ALL.iter().enumerate() {
        assert_eq!(place(*kind), at, "{kind:?} stands at its own place");
    }
    let trace: Vec<String> = ALL.iter().map(|kind| spelled(*kind)).collect();
    let floor: [&str; ALL.len()] = TRACE_KINDS;
    assert_eq!(trace, floor, "the floor's list is the trace's kind set");
}
