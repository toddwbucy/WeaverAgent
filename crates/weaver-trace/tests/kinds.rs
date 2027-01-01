//! conforms: trace-kind-payload-mapping-total
//!
//! **The kind set's count, read by the compiler rather than by a reader.**
//! `weaver-trace-Spec` section 3 states the mapping is total over forty-four
//! kinds and thirty-one dispositions, and records that the recount has gone wrong
//! twice, the second time silently, both halves standing at eighteen kinds
//! against a crate compiling thirteen. Until this file the count stood in prose
//! and in no instrument, and a mapping that is stale reads exactly like a
//! mapping that is total.
//!
//! **What this reaches is the kind set and not the mapping.** The array's
//! declared length fixes the number, and `ordinal`'s match, exhaustive and
//! wildcard-free, is what a kind added to the enum has to be written into.
//! The array is written out rather than derived, so the two assertions below
//! are what close the distance between the two.
//!
//! **What a grown kind set stops on here is `ordinal`, and nothing else.** An
//! act that adds a kind and answers the lib's own matches stops at this file,
//! whose match no longer covers the enum. **An act that also writes the new
//! arm here and leaves `ALL` alone passes**, whatever that arm returns, both
//! assertions walking `ALL` and so never reaching a kind the array does not
//! name. The number can still drift by one act. Closing that wants the array
//! written against the match rather than beside it, which is a representation
//! election and issue #633's rather than this file's.
//!
//! Neither the disposition count nor the mapping's totality is reached, both
//! being properties of `pairing_licensed`, which is crate-private and which
//! this file cannot see from outside the crate. **That is this act's placement
//! and not a property of the crate**: `writer.rs` carries no test module today
//! and a unit test there would see the function and reach all three claims. The
//! cited record keeps its tag because this file reaches one of the three, and
//! the split that would let the tag move is issue #633 rather than an
//! assumption left in prose.

use weaver_trace::Kind;

const ALL: [Kind; 44] = [
    Kind::Load,
    Kind::Unload,
    Kind::SessionClosed,
    Kind::TurnStarted,
    Kind::TurnClosed,
    Kind::MessageSystem,
    Kind::MessageUser,
    Kind::MessageAssistant,
    Kind::MessageToolResult,
    Kind::ToolCallStarted,
    Kind::ToolCallCompleted,
    Kind::Fault,
    Kind::Elision,
    Kind::Refusal,
    Kind::Flush,
    Kind::ModelRequest,
    Kind::ModelOutput,
    Kind::ModelMeasurement,
    Kind::ModelField,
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
    Kind::ModelContext,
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
];

/// Each kind's ordinal, matched exhaustively and with no wildcard arm, so a
/// kind added to the enum leaves this match non-exhaustive and a kind dropped
/// leaves an arm naming nothing. Either stops the build.
fn ordinal(kind: Kind) -> usize {
    match kind {
        Kind::Load => 0,
        Kind::Unload => 1,
        Kind::SessionClosed => 2,
        Kind::TurnStarted => 3,
        Kind::TurnClosed => 4,
        Kind::MessageSystem => 5,
        Kind::MessageUser => 6,
        Kind::MessageAssistant => 7,
        Kind::MessageToolResult => 8,
        Kind::ToolCallStarted => 9,
        Kind::ToolCallCompleted => 10,
        Kind::Fault => 11,
        Kind::Elision => 12,
        Kind::Refusal => 13,
        Kind::Flush => 14,
        Kind::ModelRequest => 15,
        Kind::ModelOutput => 16,
        Kind::ModelMeasurement => 17,
        Kind::ModelField => 18,
        Kind::ClassifyRequest => 19,
        Kind::ClassifyOutput => 20,
        Kind::Recall => 21,
        Kind::MessageRestored => 22,
        Kind::Score => 23,
        Kind::SavePoint => 24,
        Kind::ModelUnrecoveredCall => 25,
        Kind::LoopAsk => 26,
        Kind::StateWrite => 27,
        Kind::AdminAct => 28,
        Kind::ModelContext => 29,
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
    }
}

/// **The kind set is forty-four, and each of the forty-four stands in it
/// once**, per `weaver-trace-Spec` section 3.
///
/// The array's declared length is the count and the compiler checks it. The
/// two assertions read different objects, which is why each can fail with the
/// other passing.
///
/// The first is about `ALL` alone and reaches no match: no kind is named
/// twice. Perturbation: name `Kind::ClassifyRequest` in place of
/// `Kind::ClassifyOutput` and it fails, the forty-four entries no longer
/// naming forty-four kinds.
///
/// The second is about `ordinal` against `ALL`: every ordinal the exhaustive
/// match produces is reached. **Marking happens without asserting**, so a
/// collision leaves a slot unset for this assertion to find rather than
/// stopping the walk where the pigeonhole would make the second unreachable.
/// Perturbation: return 19 from the `Kind::ClassifyOutput` arm of `ordinal`
/// and it fails while the first passes, `ALL` being untouched and its
/// forty-four kinds still distinct.
#[test]
fn the_kind_set_is_forty_four() {
    for (at, kind) in ALL.iter().enumerate() {
        assert!(
            !ALL[..at].contains(kind),
            "the forty-four entries name one kind twice: {kind:?}"
        );
    }

    let mut reached = [false; ALL.len()];
    for kind in ALL {
        reached[ordinal(kind)] = true;
    }
    assert!(
        reached.iter().all(|seen| *seen),
        "every kind the enum declares stands in the set: {reached:?}"
    );
}

/// **Every kind keeps its wire name.** A record is read by these words for as
/// long as it is kept, so a changed spelling is a changed record. The list is
/// written out, and `ALL`'s order is its own.
///
/// Perturbation: change one kind's `rename`, and its row fails.
#[test]
fn every_kind_keeps_its_wire_name() {
    const NAMES: [&str; ALL.len()] = [
        "load",
        "unload",
        "session.closed",
        "turn.started",
        "turn.closed",
        "message.system",
        "message.user",
        "message.assistant",
        "message.tool_result",
        "tool.call.started",
        "tool.call.completed",
        "fault",
        "elision",
        "refusal",
        "flush",
        "model.request",
        "model.output",
        "model.measurement",
        "model.field",
        "classify.request",
        "classify.output",
        "recall",
        "message.restored",
        "score",
        "save_point",
        "model.unrecovered_call",
        "loop.ask",
        "state.write",
        "admin.act",
        "model.context",
        "turn.path",
        "match",
        "state.clear",
        "state.append",
        "conversation.set",
        "state.filtered",
        "state.change",
        "state.remove",
        "reply.ended",
        "replay.fed",
        "replay.changed",
        "tool.files",
        "consult.request",
        "consult.output",
    ];
    for (kind, name) in ALL.into_iter().zip(NAMES) {
        assert_eq!(serde_json::to_value(kind).unwrap(), name, "{kind:?}");
    }
}

/// **`Kind::named` reads each kind by its canonical spelling and nothing
/// else** (`weaver-trace-Spec` section 3): every kind's rendered name reads
/// back as itself, and a variant's Rust name, another case, a part of a name
/// and the empty name read as none. It is what the harness judges a trace
/// filter rule's kind by at the enter.
///
/// Perturbation: drop one kind's `rename`, and its Rust name reads.
#[test]
fn a_kind_is_named_by_its_canonical_spelling_alone() {
    for kind in ALL {
        let rendered = serde_json::to_value(kind).expect("a kind renders");
        let name = rendered.as_str().expect("as one string");
        assert_eq!(Kind::named(name), Some(kind), "{name}");
        assert_eq!(Kind::named(&name.to_uppercase()), None, "{name}");
        assert_eq!(Kind::named(&format!("{kind:?}")), None, "{kind:?}");
    }
    for name in ["", "turn", "turn.start", " turn.started"] {
        assert_eq!(Kind::named(name), None, "{name:?}");
    }
}
