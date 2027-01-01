//! conforms: state-custody-without-policy
//!
//! The custodian, per `weaver-state-PRD`: stores what it is handed,
//! organizes what it stores, serves what it is asked for, and does nothing
//! else. The management of state as it concerns context for the decoder
//! belongs to the harness and its control loops, and nothing in this crate
//! holds an opinion about why it was asked.
//!
//! Both halves stand: the ingest of 2026-08-18, and the serve of
//! 2026-08-19, shaped by its first asker per the charter's cell - the
//! context-injection loop, whose one ask is the session's shape.

pub mod changes;
pub mod engine;
mod filter;
pub mod save_point;
pub mod serving_bytes;
pub mod serving_clock;
mod serving_store;
mod store;
pub mod typed;

pub use serving_store::{FileCommit, FileFault, ObservedFiling, ReadFault, ServingStore};

pub use filter::{
    FILTER_OUTCOME_BOUND, RULE_ROW_BOUND, RULE_TABLES_BOUND, RuleHolding, RuleLanding, RuleRefusal,
};
pub use store::{
    AppendOutcome, Ask, CustodyFault, Distillate, Election, FillInput, HeldWrite, ImageFacts,
    ORIGINS, PrepareAnswer, PreparedChange, ProvenAppend, ProvenCopy, ProvenQuery, ProvenRule,
    ProvenWrite, QUERY_ANSWER_BOUND, QUERY_LENGTH_BOUND, QUERY_TIME_BOUND, QueryAnswer,
    RecalledEvent, Restored, RowIdentity, RowQueries, RowRefused, RunShape, SavePointAnswer,
    SchemaRefusal, Store, TABLES_ANSWER_BOUND, is_shape_ask, origin_rank, parse_ask,
    parse_distillate, render_finished_answer, render_grants_answer, render_identity_answer,
    render_read_answer, render_recall_answer, render_replay_answer, render_restored_answer,
    render_shape_answer, render_snapshot_answer,
};
pub use store::{render_past_bound, render_recall_within};
