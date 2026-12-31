use serde::Serialize;

pub const REGISTRY_ID: &str = "state-copy/1";

macro_rules! vocabulary {
    ($name:ident { $($variant:ident => $wire:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
        pub enum $name {
            $(#[serde(rename = $wire)] $variant),+
        }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $wire),+ }
            }

            pub fn from_name(name: &str) -> Option<Self> {
                match name { $($wire => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

vocabulary!(Channel {
    Input => "input", Output => "output", Internal => "internal",
    Tool => "tool", Measurement => "measurement",
});

vocabulary!(Origin {
    Operator => "operator", External => "external", Model => "model",
    Loop => "loop", Tool => "tool", Runtime => "runtime",
});

// Keep this serving vocabulary separate until cutover. Legacy and diagnostic
// authoring still use crate::Kind, unchanged.
vocabulary!(Kind {
    Load => "load", Unload => "unload", SessionClosed => "session.closed",
    TurnStarted => "turn.started", TurnClosed => "turn.closed",
    MessageSystem => "message.system", MessageUser => "message.user",
    MessageAssistant => "message.assistant", MessageToolResult => "message.tool_result",
    ToolCallStarted => "tool.call.started", ToolCallCompleted => "tool.call.completed",
    Fault => "fault", Elision => "elision", Refusal => "refusal", Flush => "flush",
    ModelRequest => "model.request", ModelOutput => "model.output",
    ModelMeasurement => "model.measurement", ModelField => "model.field",
    ClassifyRequest => "classify.request", ClassifyOutput => "classify.output",
    Recall => "recall", MessageRestored => "message.restored", Score => "score",
    SavePoint => "save_point", ModelUnrecoveredCall => "model.unrecovered_call",
    ToolReturnRejected => "tool.return_rejected", LoopInstruction => "loop.instruction",
    SortDecision => "sort.decision", StateSortMeasurement => "state.sort.measurement",
    StepOutcome => "step.outcome", PlanEvent => "plan.event", PlanBreak => "plan.break",
    StatePlanMeasurement => "state.plan.measurement", StateMark => "state.mark",
    StateMarkPosition => "state.mark.position", StatePlacement => "state.placement",
    InputOffered => "input.offered", StateFlow => "state.flow",
    StateStoreMeasurement => "state.store.measurement", Ste100Result => "ste100.result",
    LoopAsk => "loop.ask", StateWrite => "state.write",
    // The legacy record's twenty-ninth kind, carried by name until the
    // cutover merges the two vocabularies; no serving payload licenses it yet.
    AdminAct => "admin.act",
    // The legacy record's thirtieth kind (the adapter scale amendment, SCL-4),
    // carried by name as `admin.act` is; no serving payload licenses it yet.
    ModelContext => "model.context",
    // The legacy record's thirty-first to thirty-fifth kinds
    // (`state-management-spec-15`), carried by name as `admin.act` is.
    TurnPath => "turn.path", Match => "match", StateClear => "state.clear",
    StateAppend => "state.append", ConversationSet => "conversation.set",
    // The legacy record's thirty-sixth kind (`state-management-spec-16`),
    // carried by name as `admin.act` is.
    StateFiltered => "state.filtered",
    // The legacy record's thirty-seventh and thirty-eighth kinds, a prepared
    // write's, carried by name as `admin.act` is.
    StateChange => "state.change", StateRemove => "state.remove",
    // The legacy record's thirty-ninth kind, carried by name as `admin.act` is.
    ReplyEnded => "reply.ended",
    // The legacy record's fortieth and forty-first kinds, carried by name as
    // `admin.act` is.
    ReplayFed => "replay.fed", ReplayChanged => "replay.changed",
    // The legacy record's forty-second kind, the files a call changed, which
    // stands inside the call's pair.
    ToolFiles => "tool.files",
    // The legacy record's forty-third and forty-fourth kinds, carried by name
    // as `admin.act` is.
    ConsultRequest => "consult.request", ConsultOutput => "consult.output",
    // The forty-fifth and forty-sixth, on the run a fork stands beside.
    ForkOpened => "fork.opened", ForkClosed => "fork.closed",
});

/// The finite selectable shape, not a decoder for event-specific metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentSchema {
    Head,
    None,
    Message,
    Pair,
    OneText { context: bool },
    Plan,
}

/// Total over the serving vocabulary. No fallback licenses a new kind.
pub fn content_schema(kind: Kind) -> ContentSchema {
    use ContentSchema as S;
    use Kind as K;
    match kind {
        K::Load => S::Head,
        K::MessageUser | K::MessageAssistant => S::Message,
        K::ToolCallStarted | K::ToolCallCompleted => S::Pair,
        K::LoopInstruction | K::SortDecision => S::OneText { context: false },
        K::StepOutcome | K::StateMark => S::OneText { context: true },
        K::PlanEvent => S::Plan,
        K::Unload
        | K::SessionClosed
        | K::TurnStarted
        | K::TurnClosed
        | K::MessageSystem
        | K::MessageToolResult
        | K::Fault
        | K::Elision
        | K::Refusal
        | K::Flush
        | K::ModelRequest
        | K::ModelOutput
        | K::ModelMeasurement
        | K::ModelField
        | K::ClassifyRequest
        | K::ClassifyOutput
        | K::Recall
        | K::MessageRestored
        | K::Score
        | K::SavePoint
        | K::ModelUnrecoveredCall
        | K::ToolReturnRejected
        | K::StateSortMeasurement
        | K::PlanBreak
        | K::StatePlanMeasurement
        | K::StateMarkPosition
        | K::StatePlacement
        | K::InputOffered
        | K::StateFlow
        | K::StateStoreMeasurement
        | K::Ste100Result
        | K::LoopAsk
        | K::StateWrite
        | K::AdminAct
        | K::ModelContext
        | K::TurnPath
        | K::Match
        | K::StateClear
        | K::StateAppend
        | K::ConversationSet
        | K::StateFiltered
        | K::StateChange
        | K::StateRemove
        | K::ReplyEnded
        | K::ReplayFed
        | K::ReplayChanged
        | K::ToolFiles
        | K::ConsultRequest
        | K::ConsultOutput => S::None,
        K::ForkOpened | K::ForkClosed => S::None,
    }
}

/// Conditional rules require the later typed authoring codec. The tap never
/// reads purpose, pair fate or a plan effect to decide admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnRule {
    Required,
    Forbidden,
    Optional,
    PayloadDependent,
}

pub fn turn_rule(kind: Kind) -> TurnRule {
    use Kind as K;
    use TurnRule as T;
    match kind {
        K::TurnStarted
        | K::TurnClosed
        | K::MessageUser
        | K::MessageAssistant
        | K::MessageToolResult
        | K::ToolCallStarted
        | K::ToolFiles
        | K::ModelRequest
        | K::ModelOutput
        | K::ModelMeasurement
        | K::ModelField
        | K::ModelUnrecoveredCall
        | K::StepOutcome
        | K::StateMark
        | K::LoopAsk
        | K::StateWrite
        | K::Match
        | K::StateAppend
        | K::StateChange
        | K::StateRemove
        | K::ReplayChanged
        | K::ConsultRequest
        | K::ConsultOutput => T::Required,
        K::Load
        | K::Unload
        | K::SessionClosed
        | K::Elision
        | K::Flush
        | K::Recall
        | K::MessageRestored
        | K::Score
        | K::SavePoint
        | K::AdminAct
        | K::StateClear
        | K::ConversationSet
        | K::StateFiltered
        | K::ReplyEnded
        | K::ReplayFed
        | K::ForkOpened
        | K::ForkClosed
        | K::InputOffered => T::Forbidden,
        K::MessageSystem
        | K::Fault
        | K::Refusal
        | K::ClassifyRequest
        | K::ClassifyOutput
        | K::ToolReturnRejected
        | K::SortDecision
        | K::StateSortMeasurement
        | K::PlanBreak
        | K::StateMarkPosition
        | K::StatePlacement
        | K::StateFlow
        | K::StateStoreMeasurement
        | K::Ste100Result
        | K::ModelContext => T::Optional,
        // `turn.path` is turned in every state but `answer_dropped`.
        K::ToolCallCompleted
        | K::LoopInstruction
        | K::PlanEvent
        | K::StatePlanMeasurement
        | K::TurnPath => T::PayloadDependent,
    }
}
