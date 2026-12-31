//! conforms: web-a-connector-never-acts-on-the-agent
//! conforms: web-the-schema-is-laid-and-the-state-installed-at-version-8
//! conforms: web-a-held-turns-answer-and-the-tables-are-carried-at-version-9
//! conforms: web-admin-con-drains-the-feed-to-its-idle-before-a-verb
//!
//! admin-con, the management plane's connector (Spec sections 7.2 and 8):
//! beside the agent as its own unprivileged service user, a client of the
//! server's listener over the link with the admin credential the register
//! verb minted. It reads the agent's trace through the weaver-admin
//! service's socket: at the operator contract's version 11 as the feed
//! (`link::feed_door`), and below it through the relay (`link::relay`),
//! relaying every event with its position, replaying from the acknowledged
//! position at every opening of the door and marking every discontinuity.
//! It declares its ceiling in the hello, exactly what
//! its invoker's `grants` answers, and says no hello until it has that
//! answer; and it answers verb asks through that
//! invoker, one at a time, each answer placed in the stream at its
//! invocation.
//!
//! **There is no privileged code here.** The verbs reach admin behind the
//! [`Invoker`] trait, whose service implementation is
//! `link::service_invoker`, the client of the weaver-admin service's
//! socket, which runs the fixed lines itself and reads the grant on every
//! verb (`weaver-admin-operator-contract` section 8). This module owns the
//! order around it: the process-wide invocation slot, the verb bound, and
//! the orderly stop, which invokes nothing (Spec 7.2, 8, 2.14). No file is
//! read: the record reaches admin-con through the service's socket alone.
//!
//! **One task owns the door and the connection's outbound stream**, so
//! everything admin-con sends, trace events and verb answers alike, is one
//! ordered stream (Spec 7.2): an answer is emitted after a drain (to the
//! feed's `idle`, or the relay's heartbeat) and before anything read after
//! the invocation, and only one verb runs at a time.

use crate::link::admin_log;
use crate::link::admin_service::{self, HeldAnswer, OnFull};
use crate::link::client::{
    self, Backoff, Connection, Ended, Incoming, Link, LinkConfig, LinkStatus,
};
use crate::link::entries::Entries;
use crate::link::feed_door::{FeedDoor, FeedSource, Feeds};
use crate::link::frames::{
    FromClient, KeptPrompt, LINE_BOUND, LaidLoop, Plane, Position, Principal, ToClient,
    TraceFullRefused, UnkeptPrompt, UnknownPrompt, VerbFault, VerbOutcome, WireBytes, capability,
};
pub use crate::link::frames::{TRACE_FULL_BOUND, VERB_QUEUE};
use crate::link::relay::{self, Dial, Read};
use crate::link::replay;
use crate::link::replay_parts::{Collecting, Held, Taken};
use crate::link::schema_lay::SchemaLay;
use crate::link::service_invoker;
use crate::traceview::{TraceEvent, parse_line};
use futures::StreamExt;
use serde::Deserialize;
use std::collections::{BTreeSet, VecDeque};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;

/// The tail relayed after a server restart, when the config names none
/// (Spec 7.2).
pub const DEFAULT_BACKFILL_BYTES: u64 = 1024 * 1024;
/// The most a config may name, so a backfill stays bounded.
pub const MAX_BACKFILL_BYTES: u64 = 256 * 1024 * 1024;
pub use crate::link::relay::RECORD_BOUND;
/// **The floor under an opening's boundary** (Spec 7.2), covering the
/// opening whole, its dials and its verification included, the last
/// `VERIFY_RESERVE` of it kept for the verification: where the read has
/// not reached its measure this long, less that reserve, after the
/// opening's start, the boundary is taken at the position read so far, and
/// a dial that reaches no header by then leaves the door closed, retried on
/// the backoff. The measure is the header's length where the header names
/// one and the relay's heartbeat where it does not; this floor stands under
/// both, for a relay that stalls mid-read and for a header naming no length
/// under a writer that never idles.
pub const BOUNDARY_BOUND: Duration = Duration::from_secs(30);
/// **The last part of an opening's bound, kept for verifying the server's
/// position** past the boundary: the opening's read takes its fallback
/// boundary this much before the bound, so the verification always has
/// time. A quarter of the bound where the bound is shorter than four of
/// these. The server's position is unknown when the read starts, so the
/// reserve is always kept.
pub const VERIFY_RESERVE: Duration = Duration::from_secs(5);
/// **The floor under the drain before a verb** (Spec 7.2): where no
/// heartbeat dated at or after the drain's start comes this long after it,
/// the verb is invoked anyway, so a writer that never idles cannot hold an
/// `unload` back.
pub const DRAIN_BOUND: Duration = Duration::from_secs(10);
/// The bound on one invocation when the config names none (Spec 7.2): it
/// must exceed the box's own load bound, 900 seconds unless the agent's
/// root names another, so a load that answers in time is never answered
/// `unknown`.
pub const VERB_BOUND: Duration = Duration::from_secs(960);
/// **The bound on the model's check when the config names none** (Spec
/// 7.2; the contract's section 8.13): two hours. The check is one full
/// read of the base, about 58.6 GB for a 30B model at 16 bits, ten minutes
/// at 100 MB/s, and the service bounds no run's length, so admin-con's own
/// bound allows the slowest disk an appliance is laid on. Past it the
/// answer is `unknown` and the check runs on, holding the slot, as any verb
/// past its bound does.
pub const CHECK_BOUND: Duration = Duration::from_secs(7200);
/// **The most `check_bound_secs` may name**, a day: a bound past it would
/// hold an `unknown` answer longer than any read of a base takes.
pub const CHECK_BOUND_MAX: Duration = Duration::from_secs(86_400);
/// Verbs running at once on one connection (Spec 7.2): one, so invocation
/// spans never overlap and an older answer can never follow a newer one.
pub const VERBS_IN_FLIGHT: usize = 1;
/// The orderly stop's grace when the config names none (Spec 8): the box's
/// load bound, 900 seconds, plus the unload's 105, plus a margin, so a stop
/// that meets a `load` or an `unload` in flight waits for it.
pub const STOP_GRACE: Duration = Duration::from_secs(1080);

// ---------- the invoker ----------

/// **The `trace_full` asks that wait behind the one running** (Spec 7.11):
/// one more is answered a fault and never asked.
pub const TRACE_FULL_WAITING: usize = 4;

/// **What a `trace_full` came back as** (Spec 7.11): the service's answer
/// or its refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TraceFullBack {
    Answer(admin_service::TraceFull),
    Refused(TraceFullRefused),
}

/// One `trace_full` the server asked, with the end of its bound.
struct TraceFullAsk {
    id: u64,
    on_full: Option<OnFull>,
    buffer: Option<u64>,
    by: tokio::time::Instant,
}

/// **The `trace_full` asks' own worker** (Spec 7.11): one task per
/// connection whose hello stated `feed`, beside the invocation slot and
/// the drain, taking its asks one at a time in the order received, each
/// on a control connection of its own, its answer sent on the connection's
/// write path. It ends with the connection: the guard aborts it, and an
/// ask it held then has no answer, which the server reads as not
/// confirmed and asks again at the next opening.
fn trace_full_worker<I: Invoker>(
    invoker: Arc<I>,
    tx: client::FrameSender,
) -> (tokio::sync::mpsc::Sender<TraceFullAsk>, TraceFullWorker) {
    let (asks, mut taken) = tokio::sync::mpsc::channel::<TraceFullAsk>(TRACE_FULL_WAITING);
    let worker = tokio::spawn(async move {
        while let Some(ask) = taken.recv().await {
            let back = match tokio::time::timeout_at(
                ask.by,
                invoker.trace_full(ask.on_full, ask.buffer),
            )
            .await
            {
                Ok(back) => back,
                Err(_) => Err(VerbFault {
                    kind: VerbFault::UNKNOWN.into(),
                    message: format!(
                        "no answer to trace_full within {}s of its receipt, so whether it was applied is unknown",
                        TRACE_FULL_BOUND.as_secs()
                    ),
                }),
            };
            let (answer, refused, error) = match back {
                Ok(TraceFullBack::Answer(answer)) => (Some(answer), None, None),
                Ok(TraceFullBack::Refused(refused)) => (None, Some(refused), None),
                Err(fault) => (None, None, Some(fault)),
            };
            let frame = FromClient::TraceFull {
                id: ask.id,
                answer,
                refused,
                error,
            };
            if tx.send(frame).await.is_err() {
                return;
            }
        }
    });
    (asks, TraceFullWorker(worker))
}

/// The worker's guard, aborting it with its connection.
struct TraceFullWorker(tokio::task::JoinHandle<()>);

impl Drop for TraceFullWorker {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// **The verb plane's one reach to admin** (Spec 7.2, 8): `grants` answers
/// which verbs the box grants admin-con on this agent, and `run` invokes
/// one. The service's implementation is
/// [`crate::link::service_invoker::ServiceInvoker`].
pub trait Invoker: Send + Sync + 'static {
    /// The connector's entries, handed over once at the start, where an
    /// invoker raises its own failures (Spec 2.14). Most keep none.
    fn attach(&self, _entries: &Entries) {}
    /// The verbs the box grants on this agent, read-only: the ceiling.
    fn grants(&self) -> impl Future<Output = anyhow::Result<Vec<String>>> + Send;
    /// Run one verb on this agent for a principal, answering admin's object
    /// or a typed fault.
    ///
    /// **A verb runs to completion** (Spec 7.2): the future is driven to its
    /// end by a task of its own, which holds admin-con's invocation slot
    /// until it ends, and admin-con answers `unknown` at its bound without
    /// dropping it. An implementation therefore owns whatever it starts
    /// until that ends, and never kills it.
    fn run(
        &self,
        agent: &str,
        verb: &str,
        principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send;
    /// **Whether the hello states `loop`** (Spec 7.4, 8): read after
    /// [`Invoker::grants`], true only where the service the grants were
    /// read from speaks the operator contract's version 2. An invoker that
    /// carries no loop says no, and is never sent either loop frame.
    fn speaks_loop(&self) -> bool {
        false
    }
    /// **Install the agent's wire file** (Spec 7.4), a verb ask by
    /// `install-loop` in everything, its bytes already checked against
    /// `sha256` by admin-con. An invoker that carries no loop answers
    /// `not_started`.
    fn install_loop(
        &self,
        _agent: &str,
        _sha256: &str,
        _bytes: &[u8],
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no loop; install-loop did not run".into(),
        }))
    }
    /// **Read the agent's wire file back** (Spec 7.4), a read as `show`
    /// is. An invoker that carries no loop answers `not_started`.
    fn read_loop(
        &self,
        _agent: &str,
        _principal: &Principal,
    ) -> impl Future<Output = Result<service_invoker::LoopRead, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no loop; read-loop did not run".into(),
        }))
    }
    /// **Whether the hello states `gate`** (Spec 7.4, 8): read after
    /// [`Invoker::grants`], true only where the service the grants were
    /// read from speaks the operator contract's version 3. An invoker that
    /// carries no enrollment says no, and is never sent either gate frame.
    fn speaks_gate(&self) -> bool {
        false
    }
    /// **Make gate-con's key and request** (Spec 7.4), a verb ask by
    /// `gate-request` in everything. An invoker that carries no enrollment
    /// answers `not_started`.
    fn gate_request(
        &self,
        _agent: &str,
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no enrollment; gate-request did not run".into(),
        }))
    }
    /// **Adopt the console's answer into gate-con's config** (Spec 7.4), a
    /// verb ask by `gate-adopt` in everything, its bytes already checked
    /// against `sha256` by admin-con. An invoker that carries no enrollment
    /// answers `not_started`.
    fn gate_adopt(
        &self,
        _agent: &str,
        _sha256: &str,
        _bytes: &[u8],
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no enrollment; gate-adopt did not run".into(),
        }))
    }
    /// **Whether the hello states `prompt`** (Spec 7.4, 8): read after
    /// [`Invoker::grants`], true only where the service the grants were
    /// read from speaks the operator contract's version 4. An invoker that
    /// carries no prompt says no, and is never sent any of its frames.
    fn speaks_prompt(&self) -> bool {
        false
    }
    /// **Install the agent's system prompt** (Spec 7.4, 7.9), a verb ask by
    /// `seed`, or by `install-state` at version 8, its bytes already checked
    /// against `sha256` by admin-con. `moves` is whether the hello stated
    /// `move`, so that its ceiling judged `install-state`: where it did not,
    /// a connection that opens at 8 runs nothing. An invoker that carries no
    /// prompt answers `not_started`.
    fn install_prompt(
        &self,
        _agent: &str,
        _sha256: &str,
        _bytes: &[u8],
        _moves: bool,
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no prompt; seed did not run".into(),
        }))
    }
    /// **Read the prompt the next load seats** (Spec 7.4), a read as
    /// `read_loop` is. An invoker that carries no prompt answers
    /// `not_started`.
    fn read_prompt(
        &self,
        _agent: &str,
        _principal: &Principal,
    ) -> impl Future<Output = Result<service_invoker::PromptRead, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no prompt; read-prompt did not run".into(),
        }))
    }
    /// **List the save points a load can restore** (Spec 7.4), a read as
    /// `show` is, answered as a verb's outcome. An invoker that carries no
    /// save points answers `not_started`.
    fn save_points(
        &self,
        _agent: &str,
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no save points; list-save-points did not run".into(),
        }))
    }
    /// **Name the save point the next load restores** (Spec 7.4), a verb
    /// ask by `restore` in everything. An invoker that carries no save
    /// points by name answers `not_started`.
    fn restore_named(
        &self,
        _agent: &str,
        _save_point: &str,
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no save points by name; restore did not run".into(),
        }))
    }
    /// **Whether the hello states `check`** (Spec 7.4, 8): read after
    /// [`Invoker::grants`], true only where the service the grants were
    /// read from speaks the operator contract's version 5. An invoker that
    /// carries no model's check says no.
    fn speaks_check(&self) -> bool {
        false
    }
    /// **Check the model at pairing** (Spec 7.4; the contract's section
    /// 8.13), a verb ask by `check-model` in everything. An invoker that
    /// carries no model's check answers `not_started`.
    fn check_model(
        &self,
        _agent: &str,
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no model's check; check-model did not run".into(),
        }))
    }
    /// **Whether the hello states `seed`** (Spec 7.5, 8): read after
    /// [`Invoker::grants`], true only where the service the grants were
    /// read from speaks the operator contract's version 6. An invoker that
    /// carries no state seed says no, and is never sent its frame.
    fn speaks_seed(&self) -> bool {
        false
    }
    /// **Seed the agent's state** (Spec 7.5; the contract's section 8.14),
    /// a verb ask by `seed` in everything, its frame already checked by
    /// admin-con against `sha256` and the frame's rules. An invoker that
    /// carries no state seed answers `not_started`.
    fn seed_state(
        &self,
        _agent: &str,
        _sha256: &str,
        _bytes: &[u8],
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no state seed; seed did not run".into(),
        }))
    }
    /// **Whether the hello states `move`** (Spec 7.5, 8): read after
    /// [`Invoker::grants`], true only where the service the grants were
    /// read from speaks the operator contract's version 8. An invoker that
    /// carries neither the schema's lay nor the state's install says no, and
    /// is never sent their frames; its `install_prompt` runs on `seed`.
    fn speaks_move(&self) -> bool {
        false
    }
    /// **Lay the agent's schema** (Spec 7.5; the contract's section 8.16),
    /// a verb ask by `lay-schema` in everything, its schema already judged
    /// against its digest, the file's grammar and the members' rules. An invoker that carries no lay answers `not_started`.
    fn lay_schema(
        &self,
        _agent: &str,
        _lay: &SchemaLay,
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no schema lay; lay-schema did not run".into(),
        }))
    }
    /// **Install the agent's state** (Spec 7.5; the contract's section
    /// 8.16), a verb ask by `install-state` in everything, its frame already
    /// checked by admin-con as a seed's. An invoker that carries no install
    /// answers `not_started`.
    fn install_state(
        &self,
        _agent: &str,
        _sha256: &str,
        _bytes: &[u8],
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no state install; install-state did not run".into(),
        }))
    }
    /// **Whether the hello states `hold`** (Spec 8): read after
    /// [`Invoker::grants`], true only where the service the grants were
    /// read from speaks the operator contract's version 9. An invoker that
    /// carries neither a held turn's answer nor the tables' install says
    /// no, and is never sent their frames.
    fn speaks_hold(&self) -> bool {
        false
    }
    /// **Release or refuse a held turn** (the contract's section 8.17), a
    /// verb ask by `release-turn` or `refuse-turn`, by the answer, in
    /// everything. An invoker that carries no answer answers `not_started`.
    fn held_turn(
        &self,
        _agent: &str,
        answer: HeldAnswer,
        _run: &str,
        _turn: &str,
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: format!(
                "this invoker carries no held turn's answer; {} did not run",
                answer.line()
            ),
        }))
    }
    /// **Install the fixed tables alone** (the contract's section 8.18), a
    /// verb ask by `install-tables` in everything, its frame already
    /// checked by admin-con. An invoker that carries no install answers
    /// `not_started`.
    fn install_tables(
        &self,
        _agent: &str,
        _sha256: &str,
        _bytes: &[u8],
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no tables' install; install-tables did not run".into(),
        }))
    }
    /// **Whether the hello states `replay`** (`weaver-link-Spec` section 5.1):
    /// read after [`Invoker::grants`], true only where the service the grants
    /// were read from speaks the operator contract's version 13 and the
    /// invoker carries a replay. One that says no is never sent the frames.
    fn speaks_replay(&self) -> bool {
        false
    }
    /// **Replay a finished run** (the contract's section 8.21), a verb ask by
    /// `replay` in everything, its stream whole and judged by admin-con. An
    /// invoker that carries no replay answers `not_started`.
    fn replay(
        &self,
        _agent: &str,
        _named: &replay::Named,
        _bytes: &[u8],
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no replay; replay did not run".into(),
        }))
    }
    /// **Whether the hello states `fork`** (`weaver-link-Spec` section 8):
    /// read after [`Invoker::grants`], true only where the service the grants
    /// were read from speaks the operator contract's version 15. One that says
    /// no is sent neither a `fork`, which [`Invoker::replay`] carries by its
    /// own line, nor an `end_fork`.
    fn speaks_fork(&self) -> bool {
        false
    }
    /// **End the fork** (the contract's section 8.23), a verb ask by
    /// `end-fork` in everything. An invoker that carries none answers
    /// `not_started`.
    fn end_fork(
        &self,
        _agent: &str,
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no fork; end-fork did not run".into(),
        }))
    }
    /// **Whether the hello states `keep`** (`weaver-link-Spec` section 6):
    /// read after [`Invoker::grants`], true only where the service the grants
    /// were read from speaks the operator contract's version 14 and the
    /// invoker carries the ask. One that says no is never sent the frame.
    fn speaks_keep(&self) -> bool {
        false
    }
    /// **Say what save points the agent keeps** (the contract's section
    /// 8.22), a verb ask by `keep-save-points` in everything. An invoker that
    /// carries none answers `not_started`.
    fn keep_save_points(
        &self,
        _agent: &str,
        _asked: &admin_service::KeepAsk,
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker keeps no save points; keep-save-points did not run".into(),
        }))
    }
    /// **Whether the hello states `conversation`** (Spec 7.12): read after
    /// [`Invoker::grants`], true only where the service the grants were
    /// read from speaks the operator contract's version 9 and the invoker
    /// carries a channel's conversation. One that says no is never sent
    /// the frame.
    fn speaks_conversation(&self) -> bool {
        false
    }
    /// **Set or clear a channel's conversation** (the contract's section
    /// 8.19), a verb ask by `set-conversation` in everything. An invoker
    /// that carries none answers `not_started`.
    fn set_conversation(
        &self,
        _agent: &str,
        _channel: u64,
        _conversation: Option<&str>,
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no conversation; set-conversation did not run".into(),
        }))
    }
    /// **Whether the hello states `named`** (Spec 7.12): read after
    /// [`Invoker::grants`], true only where the service the grants were
    /// read from speaks the operator contract's version 10. One that says
    /// no is never sent a loop by name, the list or a removal.
    fn speaks_named(&self) -> bool {
        false
    }
    /// **Whether the trace rides the feed** (Spec 7.11): read after
    /// [`Invoker::grants`], true only where the service the grants were
    /// read from speaks the operator contract's version 11, whose trace
    /// connection is the feed and refuses the relay's.
    fn speaks_feed(&self) -> bool {
        false
    }
    /// **Whether the hello states `side_feed`** (`weaver-link-Spec` section
    /// 7): read as [`Invoker::speaks_feed`] is, true only at the operator
    /// contract's version 15, whose service keeps a feed for the agent's
    /// forks. One that says no opens no side connection.
    fn speaks_side_feed(&self) -> bool {
        false
    }
    /// **The full-buffer setting and the buffer's size, set or read** (the
    /// contract's section 8.5.4, version 11), on a control connection of
    /// the invoker's own, outside the invocation slot: the service's answer
    /// or its refusal, or a fault where neither came. An invoker that
    /// carries no feed answers `not_started`.
    fn trace_full(
        &self,
        _on_full: Option<OnFull>,
        _buffer: Option<u64>,
    ) -> impl Future<Output = Result<TraceFullBack, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no feed; trace_full was not asked".into(),
        }))
    }
    /// **Install a loop by name, with its cap** (the contract's section
    /// 8.9, version 10), as [`Invoker::install_loop`] does `default`'s. An
    /// invoker that carries no names answers `not_started`.
    fn install_named_loop(
        &self,
        _agent: &str,
        _name: &str,
        _max_decodes: Option<u64>,
        _sha256: &str,
        _bytes: &[u8],
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no loop by name; install-loop did not run".into(),
        }))
    }
    /// **Read a loop back by name** (the contract's section 8.9, version
    /// 10). An invoker that carries no names answers `not_started`.
    fn read_named_loop(
        &self,
        _agent: &str,
        _name: &str,
        _principal: &Principal,
    ) -> impl Future<Output = Result<service_invoker::LoopRead, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no loop by name; read-loop did not run".into(),
        }))
    }
    /// **List the laid loops** (the contract's section 8.9, version 10), a
    /// read under `read-loop`'s grant. An invoker that carries no names
    /// answers `not_started`.
    fn list_loops(
        &self,
        _agent: &str,
        _principal: &Principal,
    ) -> impl Future<Output = Result<service_invoker::LoopsRead, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no list of loops; read-loop did not run".into(),
        }))
    }
    /// **Remove one laid loop** (the contract's section 8.9, version 10),
    /// a verb ask by `remove-loop` in everything. An invoker that carries
    /// no names answers `not_started`.
    fn remove_loop(
        &self,
        _agent: &str,
        _name: &str,
        _principal: &Principal,
    ) -> impl Future<Output = Result<VerbOutcome, VerbFault>> + Send {
        std::future::ready(Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: "this invoker carries no removal; remove-loop did not run".into(),
        }))
    }
}

/// **An invoker that grants nothing**: an empty `grants`, so the ceiling is
/// empty and the server asks nothing (Spec 8), and a `run` never reached,
/// since nothing is inside the ceiling. The tests' invoker where no verb is
/// meant to run.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoVerbs;

impl Invoker for NoVerbs {
    async fn grants(&self) -> anyhow::Result<Vec<String>> {
        Ok(Vec::new())
    }

    async fn run(
        &self,
        _agent: &str,
        verb: &str,
        _principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Err(VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: format!("this invoker grants nothing and runs nothing, {verb} included"),
        })
    }
}

// ---------- the config ----------

/// admin-con's config: what `weaver-web register` wrote, plus the box facts
/// filled at install with no default (the weaver-admin service's socket,
/// once an agent is laid), the backfill
/// bound for the first connection after a server restart, and the verb's
/// bound and the stop's grace (Spec 7.2, 8).
#[derive(Debug, Clone, Deserialize)]
pub struct AdminConConfig {
    #[serde(flatten)]
    pub link: LinkConfig,
    /// **The weaver-admin service's socket, absolute** (Spec 7.2;
    /// `weaver-admin-operator-contract` section 8): where admin-con asks
    /// the grants and a verb, and opens the trace and the admin log.
    /// **Absent with no agent laid**: the ceiling is empty, nothing is
    /// asked, the door reads closed for that reason, and no admin log is
    /// read.
    #[serde(default)]
    pub admin_socket: Option<PathBuf>,
    /// **The models place, absolute** (Spec 8.3), a box fact the kit
    /// writes: where the transfer lays the picks' files. Absent, or not a
    /// directory admin-con's own user owns, reached without a link, and no
    /// transfer is offered; admin-con never refuses to start over it.
    #[serde(default)]
    pub models_dir: Option<PathBuf>,
    /// How much of the file's tail is relayed after a server restart, and
    /// how much of what an opening read it holds to replay without reading
    /// again.
    #[serde(default = "default_backfill")]
    pub backfill_bytes: u64,
    /// The bound on one invocation, `verb_bound_secs` in the file
    /// (`VERB_BOUND` by default): it must exceed the box's load bound, so
    /// the install sets it above that (Spec 7.2). Past it admin-con answers
    /// `unknown` and the invocation runs on, holding the slot.
    #[serde(
        rename = "verb_bound_secs",
        default = "default_verb_bound",
        deserialize_with = "seconds"
    )]
    pub verb_bound: Duration,
    /// **The bound on the model's check**, `check_bound_secs` in the file
    /// (`CHECK_BOUND` by default, at most `CHECK_BOUND_MAX`): the check reads
    /// the whole base (Spec 7.2; the contract's section 8.13), so it has a
    /// bound of its own. Past it admin-con answers `unknown` and the check
    /// runs on, holding the slot.
    #[serde(
        rename = "check_bound_secs",
        default = "default_check_bound",
        deserialize_with = "check_seconds"
    )]
    pub check_bound: Duration,
    /// The orderly stop's grace, `stop_grace_secs` in the file
    /// (`STOP_GRACE` by default): it covers a verb in flight, a load or an
    /// unload at its bound (Spec 8).
    #[serde(
        rename = "stop_grace_secs",
        default = "default_stop_grace",
        deserialize_with = "seconds"
    )]
    pub stop_grace: Duration,
    /// The bound on the `grants` ask at each hello. Not a config member:
    /// the hello's own bound, `client::HELLO_SECS`, settable in code so a
    /// test can reach it.
    #[serde(skip, default = "default_grants_bound")]
    pub grants_bound: Duration,
    /// `BOUNDARY_BOUND`. Not a config member: settable in code so a test
    /// can reach it.
    #[serde(skip, default = "default_boundary_bound")]
    pub boundary_bound: Duration,
    /// `DRAIN_BOUND`. Not a config member: settable in code so a test can
    /// reach it.
    #[serde(skip, default = "default_drain_bound")]
    pub drain_bound: Duration,
    /// The transfer's pace (`setup_pull::Pace`'s bounds). Not a config
    /// member: settable in code so a test can reach it.
    #[serde(skip)]
    pub transfer_pace: crate::link::setup_pull::Pace,
    /// How long a replay's parts are waited for (`weaver-link-Spec` section
    /// 5.4). Not a config member: settable in code so a test can reach it.
    #[serde(skip)]
    pub replay_waits: replay::Waits,
}

fn default_backfill() -> u64 {
    DEFAULT_BACKFILL_BYTES
}

fn default_verb_bound() -> Duration {
    VERB_BOUND
}

fn default_stop_grace() -> Duration {
    STOP_GRACE
}

fn default_check_bound() -> Duration {
    CHECK_BOUND
}

/// The check's bound: a whole number of seconds, at least one and at most
/// `CHECK_BOUND_MAX`.
fn check_seconds<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Duration, D::Error> {
    let bound = seconds(d)?;
    if bound > CHECK_BOUND_MAX {
        return Err(serde::de::Error::custom(format!(
            "a check bound past {} seconds",
            CHECK_BOUND_MAX.as_secs()
        )));
    }
    Ok(bound)
}

/// A whole number of seconds, at least one.
fn seconds<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Duration, D::Error> {
    let secs = u64::deserialize(d)?;
    if secs == 0 {
        return Err(serde::de::Error::custom("a bound of zero seconds"));
    }
    Ok(Duration::from_secs(secs))
}

fn default_grants_bound() -> Duration {
    Duration::from_secs(client::HELLO_SECS)
}

fn default_boundary_bound() -> Duration {
    BOUNDARY_BOUND
}

fn default_drain_bound() -> Duration {
    DRAIN_BOUND
}

/// **Members an older admin-con read, now refused by name** (Spec 7.2):
/// a config naming one was laid for the sudo invoker, and starting on it
/// would leave admin-con silently unlaid.
const RETIRED: &[(&str, &str)] = &[
    (
        "weaver_admin",
        "weaver_admin is retired; admin-con asks the service at admin_socket",
    ),
    (
        "trace_socket",
        "trace_socket is retired; admin-con reads the trace through the service at admin_socket",
    ),
    (
        "admin_log",
        "admin_log is retired; admin-con reads the admin log through the service at admin_socket",
    ),
];

/// The members an admin-con config may carry: the only names a parse error
/// may print.
const MEMBERS: &[&str] = &[
    "server",
    "server_name",
    "agent",
    "agent_id",
    "plane",
    "server_certificate",
    "certificate",
    "key_file",
    "local_address",
    "admin_socket",
    "models_dir",
    "backfill_bytes",
    "verb_bound_secs",
    "check_bound_secs",
    "stop_grace_secs",
];

impl AdminConConfig {
    /// Read the config and its key under the connector's trust rule
    /// (`client::read_trusted`, `client::Trust::connector`): the config by
    /// `load_unkeyed`, then the key from `key_file` once the config has
    /// passed (`LinkConfig::load_key`).
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        Self::load_by(path, &client::Trust::connector())
    }

    /// The config and its key, read under `trust`.
    pub fn load_by(path: &Path, trust: &client::Trust) -> anyhow::Result<Self> {
        let mut cfg = Self::load_unkeyed(path, trust)?;
        cfg.link.load_key(path, trust)?;
        Ok(cfg)
    }

    /// **The config alone, its key not read**: under `trust`, refusing one
    /// naming a retired member, one minted for the gate plane, one missing
    /// a member, a backfill past `MAX_BACKFILL_BYTES`, or a box fact that is
    /// not absolute: a box fact is never resolved against admin-con's
    /// working directory. The staging tool checks a composed config by it,
    /// whose key is not yet laid at `key_file`.
    pub fn load_unkeyed(path: &Path, trust: &client::Trust) -> anyhow::Result<Self> {
        let content = client::read_trusted(path, client::Held::Config, trust)?;
        if let Ok(table) = content.parse::<toml::Table>()
            && let Some((_, why)) = RETIRED
                .iter()
                .find(|(member, _)| table.contains_key(*member))
        {
            anyhow::bail!("{}: {why}", path.display());
        }
        let cfg: Self = client::parse_config(path, &content, MEMBERS)?;
        cfg.link
            .expect_plane(Plane::Admin)
            .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        if cfg.backfill_bytes > MAX_BACKFILL_BYTES {
            anyhow::bail!(
                "{}: backfill_bytes is {}, over the {MAX_BACKFILL_BYTES} a backfill may relay",
                path.display(),
                cfg.backfill_bytes
            );
        }
        // **One box fact, `admin_socket`** (Spec 7.2): absent, no agent is
        // laid; present, it is absolute, never resolved against admin-con's
        // working directory.
        if let Some(fact) = &cfg.admin_socket
            && !fact.is_absolute()
        {
            anyhow::bail!(
                "{}: admin_socket {} is not an absolute path",
                path.display(),
                fact.display()
            );
        }
        Ok(cfg)
    }
}

/// **The box fact of a laid agent** (Spec 7.2): the weaver-admin
/// service's socket.
#[derive(Debug, Clone, Copy)]
pub struct Laid<'a> {
    pub admin_socket: &'a Path,
}

impl AdminConConfig {
    /// The laid agent's box facts, or `None` with no agent laid: the one
    /// fact the invoker's choice, the relay, the tail and the start line
    /// each read (Spec 7.2).
    pub fn laid(&self) -> Option<Laid<'_>> {
        Some(Laid {
            admin_socket: self.admin_socket.as_deref()?,
        })
    }
}

/// **The invoker a config chooses** (Spec 7.2): the client of the laid
/// agent's `admin_socket`, or, with no agent laid, none, so the ceiling is
/// empty and nothing is asked.
pub enum Invoking {
    Service(crate::link::service_invoker::ServiceInvoker),
    NoAgentLaid,
}

/// The invoker `cfg` chooses, read from `laid` alone.
pub fn invoking(cfg: &AdminConConfig) -> anyhow::Result<Invoking> {
    Ok(match cfg.laid() {
        Some(laid) => Invoking::Service(crate::link::service_invoker::ServiceInvoker::new(
            laid.admin_socket,
            &cfg.link.agent,
            cfg.verb_bound,
        )),
        None => Invoking::NoAgentLaid,
    })
}

/// **admin-con as its binary runs it** (Spec 7.2): the invoker `cfg`
/// chooses, then the connection.
pub async fn run_as_configured(
    cfg: AdminConConfig,
    source: Option<client::Source>,
    backoff: Backoff,
    shutdown: watch::Receiver<bool>,
    status: &watch::Sender<LinkStatus>,
) -> anyhow::Result<()> {
    match invoking(&cfg)? {
        Invoking::Service(invoker) => {
            run(cfg, Arc::new(invoker), source, backoff, shutdown, status).await
        }
        Invoking::NoAgentLaid => {
            run(cfg, Arc::new(NoVerbs), source, backoff, shutdown, status).await
        }
    }
}

// ---------- the door ----------

/// **Why the door reads closed with no agent laid** (Spec 7.2).
pub const NO_AGENT_LAID: &str = "no agent is laid: the config names no admin_socket";

/// **A close before the header is confirmed only where this much of the
/// deadline remains** (Spec 7.2; the brief's decision 5), and the second
/// opening stops `CONFIRM_MARGIN` short of the deadline, so the caller's
/// own deadline never cuts it; with less, the close is the refusal.
const CONFIRM_ROOM: Duration = Duration::from_secs(2);
const CONFIRM_MARGIN: Duration = Duration::from_secs(1);

/// **Where the trace is opened** (Spec 7.2): the weaver-admin service's
/// socket, the empty path with no agent laid, and the agent the opening
/// names. A refusal of the opening by a word that says admin-con or its
/// config is at fault raises a connector failure entry once per change of
/// word, not at every retry on the backoff.
#[derive(Clone)]
pub struct Reach {
    path: PathBuf,
    agent: String,
    entries: Option<Entries>,
    /// The last word the service refused the trace opening with, cleared
    /// at every opening the relay answered with a header (`Dial::Open`).
    last: Arc<Mutex<Option<String>>>,
}

impl Reach {
    pub fn new(path: PathBuf, agent: &str, entries: Option<Entries>) -> Self {
        Self {
            path,
            agent: agent.to_owned(),
            entries,
            last: Arc::new(Mutex::new(None)),
        }
    }

    async fn dial(&self, from: &Position) -> relay::Dial {
        let dialed = relay::dial(&self.path, &self.agent, from).await;
        match &dialed {
            Dial::Open(_) => *self.last.lock().unwrap() = None,
            Dial::Shut { word, why } => {
                let changed =
                    self.last.lock().unwrap().replace(word.clone()).as_ref() != Some(word);
                if changed && service_invoker::is_defect(word) {
                    tracing::error!("{why}");
                    if let Some(entries) = &self.entries {
                        let (kind, why) = service_invoker::service_failure(word, why.clone());
                        entries.failure(&kind, why);
                    }
                }
            }
            _ => {}
        }
        dialed
    }
}

/// **The trace's opening, or the door closed with no agent laid** (Spec
/// 7.2): the empty path stands for a config naming no `admin_socket`, and
/// is never dialed. **A close before the header is confirmed once** by a
/// second opening at the same position, where `until` leaves
/// `CONFIRM_ROOM` (always, with none): a relay whose window passed admits
/// the second, a relay that died refuses it `relay_unreachable`, and a
/// second close is read as the refusal of the position, which is not proof
/// (`weaver-admin-operator-contract` section 8.5). **A second opening with
/// no header by `CONFIRM_MARGIN` short of the deadline is a closed door**,
/// as a first opening past its deadline is: a timeout is not a close, and
/// it comes just when a late request is the likely cause, so no mark is
/// placed and the position is kept.
pub async fn dial_relay(
    reach: &Reach,
    from: &Position,
    until: Option<tokio::time::Instant>,
) -> relay::Dial {
    if reach.path.as_os_str().is_empty() {
        return relay::Dial::Closed(NO_AGENT_LAID.to_owned());
    }
    let first = reach.dial(from).await;
    if !matches!(first, Dial::Refused) {
        return first;
    }
    let second = match until {
        None => reach.dial(from).await,
        Some(until)
            if until.saturating_duration_since(tokio::time::Instant::now()) >= CONFIRM_ROOM =>
        {
            tokio::time::timeout_at(until - CONFIRM_MARGIN, reach.dial(from))
                .await
                .unwrap_or_else(|_| {
                    Dial::Closed(format!(
                        "the trace closed before its header at offset {}, and a second opening had no header within the deadline: the door is closed and the position kept",
                        from.offset
                    ))
                })
        }
        Some(_) => return Dial::Refused,
    };
    if matches!(second, Dial::Open(_)) {
        tracing::info!(
            "the trace closed before its header at offset {}, and a second opening was admitted: the request had reached the relay after its window",
            from.offset
        );
    }
    second
}

/// What the door hands the connection.
enum Item {
    Record { position: Position, line: Vec<u8> },
    Mark { position: Position, reason: String },
}

impl Item {
    fn position(&self) -> &Position {
        match self {
            Item::Record { position, .. } | Item::Mark { position, .. } => position,
        }
    }
}

/// The mark for a record past `RECORD_BOUND`, at the position after it.
fn oversized(position: Position, len: u64) -> Item {
    let start = position.offset - len;
    Item::Mark {
        reason: format!(
            "a record at offset {start} of {len} bytes passed the {RECORD_BOUND} byte bound and was not relayed"
        ),
        position,
    }
}

/// The mark at the front of a backfill that starts past offset zero.
fn backfill_mark(position: Position) -> Item {
    Item::Mark {
        reason: format!(
            "the server holds no acknowledged position (a first connection, or a server restart): backfill starts {} bytes into the file, and the bytes before it were not relayed",
            position.offset
        ),
        position,
    }
}

/// Milliseconds since the epoch on this box's clock, which is the relay's.
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// **What an opening read behind its boundary, the last `cap` bytes of
/// it**, so a replay whose span it holds is sent without reading the
/// file through the relay a second time. Bounded by the backfill bound,
/// so a long outage costs a second read and never memory.
struct Ring {
    /// The position the first kept item starts at.
    start: Position,
    /// Whether anything before `start` was read and let go.
    dropped: bool,
    items: VecDeque<(Item, u64)>,
    bytes: u64,
    cap: u64,
}

impl Ring {
    fn new(start: Position, cap: u64) -> Self {
        Self {
            start,
            dropped: false,
            items: VecDeque::new(),
            bytes: 0,
            cap,
        }
    }

    /// Keep one item of `len` file bytes, letting the oldest go past `cap`.
    /// **What is kept is exactly the records from the first record boundary
    /// within `cap` bytes of the end**: an item is let go only while the
    /// span from its start to the end passes `cap`, so the first kept
    /// item starts at the boundary a backfill of `cap` bytes starts at.
    fn push(&mut self, item: Item, len: u64) {
        self.items.push_back((item, len));
        self.bytes += len;
        while self.bytes > self.cap
            && let Some((item, len)) = self.items.pop_front()
        {
            self.bytes -= len;
            self.start = item.position().clone();
            self.dropped = true;
        }
    }

    /// The items after `from`, where the ring holds everything after it.
    fn after(self, from: &Position) -> Option<Vec<Item>> {
        if *from == self.start {
            return Some(self.items.into_iter().map(|(item, _)| item).collect());
        }
        let at = self
            .items
            .iter()
            .position(|(item, _)| item.position() == from)?;
        Some(
            self.items
                .into_iter()
                .skip(at + 1)
                .map(|(item, _)| item)
                .collect(),
        )
    }
}

/// An opening's read through the relay to its boundary.
struct Opened {
    /// The stream, standing at the boundary.
    stream: relay::Stream,
    boundary: Position,
    ring: Ring,
    /// **What the read met on its way**, in order: a position the relay
    /// refused, a file other than the one admin-con last read, a truncation
    /// it read through, one mark for each. Sent at the front of the replay
    /// in every case, so the window tells what the file did and nothing is
    /// smoothed.
    marks: Vec<Item>,
    /// **The stream `verify` opened at the server's position past the
    /// boundary**, handed to the door, so the position the door resumes
    /// from and the stream it reads came from one dial.
    resumed: Option<relay::Stream>,
    /// The opening's one deadline, taken before its first dial: its
    /// verification gets only what remains of it.
    until: tokio::time::Instant,
    /// Whether `stream` carried anything after its header during the read.
    /// A stream an opening at the header's length kept unread has not, and
    /// the door takes it as it takes a redialed one (`Door::fresh`).
    carried: bool,
}

/// **An opening's boundary is everything the file held when the relay
/// read its size for the request** (Spec 7.2), measured two ways:
///
/// - **Where the header names a length**, the boundary is the position the
///   read reaches when its offset is at or past it, and the dialed position
///   itself where that is already there, nothing read. The length is a
///   record boundary and a lower bound (`weaver-types-Spec` section 3.1):
///   a record completed after the size read lies past it and is live.
///   A heartbeat before the length is the relay's word that the file ended
///   first; the boundary is taken there, logged.
/// - **Where it names none**, as an older relay's does, the boundary is the
///   position at the first heartbeat: the relay heartbeats only while idle,
///   once everything the file held has been sent.
///
/// A redial after a truncation reads under the new header's length. The
/// read starts at `from`, admin-con's last relayed position, or at offset
/// zero where the relay refuses it or serves another file, and keeps the
/// last `cap` bytes of what it read, so the backfill's start is the first
/// record boundary within `cap` of the boundary. **One deadline, `bound`
/// from the opening's start, covers the opening whole**, its dials and
/// reads alike: a dial that reaches no header by then is a closed door,
/// retried on the backoff, and where the read has not reached its measure
/// by then, as under a relay that stalls mid-read, or a header naming no
/// length under a writer that never idles or over a file that ends inside
/// a record, the boundary is taken at the position read so far: an earlier
/// boundary only makes more of the backlog live, the agent's own record in
/// order, so the row converges to the trace's tail and the opening's `show`
/// re-establishes it.
async fn measure(
    socket: &Reach,
    from: &Position,
    cap: u64,
    bound: Duration,
) -> Result<Opened, String> {
    // The opening's one deadline, and the read's: the read stops short of
    // the deadline by the reserve, so verifying the server's position after
    // it always has time.
    let deadline = tokio::time::Instant::now() + bound;
    let until = deadline - VERIFY_RESERVE.min(bound / 4);
    let mut marks = Vec::new();
    let dial = async |from: &Position, marks: &mut Vec<Item>| match tokio::time::timeout_at(
        until,
        connect(socket, from, until, marks),
    )
    .await
    {
        Ok(connected) => connected,
        Err(_) => Err(format!(
            "the trace relay gave no header within {bound:?} of the opening's start"
        )),
    };
    // The read standing at its boundary, `carried` whether the stream
    // carried anything after its header.
    let finish = |stream, boundary, ring, marks, carried| Opened {
        stream,
        boundary,
        ring,
        marks,
        resumed: None,
        until: deadline,
        carried,
    };
    let (mut stream, mut at) = dial(from, &mut marks).await?;
    let mut ring = Ring::new(at.clone(), cap);
    let mut carried = false;
    loop {
        // **At or past the header's length, everything the file held at the
        // size read is behind the position**: checked after every dial and
        // every record, so a dial already there reads nothing. Past is a
        // well-formed relay's lower bound met by a record that completed
        // later, never refused.
        if stream.length.is_some_and(|length| at.offset >= length) {
            return Ok(finish(stream, at, ring, marks, carried));
        }
        // The stream's read is cancel-safe, so the bound drops nothing.
        let Ok(read) = tokio::time::timeout_at(until, stream.next()).await else {
            let measure = match stream.length {
                Some(length) => format!("the header's length {length}"),
                None => "a heartbeat".to_owned(),
            };
            tracing::warn!(
                "the trace relay's stream did not reach {measure} within {bound:?} of the opening's start; the boundary is taken at {}:{}, read so far",
                at.generation,
                at.offset
            );
            return Ok(finish(stream, at, ring, marks, carried));
        };
        match read {
            Read::Record { line, digest } => {
                carried = true;
                let len = line.len() as u64;
                at.offset += len;
                at.digest = digest;
                ring.push(
                    Item::Record {
                        position: at.clone(),
                        line,
                    },
                    len,
                );
            }
            Read::Oversized { len, digest } => {
                carried = true;
                at.offset += len;
                at.digest = digest;
                ring.push(oversized(at.clone(), len), len);
            }
            Read::Heartbeat { .. } => {
                if let Some(length) = stream.length {
                    tracing::warn!(
                        "the trace relay heartbeat at offset {} of {}, short of the header's length {length}; the boundary is taken there",
                        at.offset,
                        at.generation
                    );
                }
                return Ok(finish(stream, at, ring, marks, true));
            }
            Read::Truncated { size } => {
                let reason = format!(
                    "the file was truncated to {size} bytes, below offset {}, while an opening read it; relayed from its start",
                    at.offset
                );
                tracing::info!("{reason}");
                marks.push(Item::Mark {
                    position: relay::zero(&at.generation),
                    reason,
                });
                (stream, at) = dial(&relay::zero(&at.generation), &mut marks).await?;
                ring = Ring::new(at.clone(), cap);
                // The redial's stream has carried nothing yet.
                carried = false;
            }
            Read::Ended(why) => return Err(why),
        }
    }
}

/// Dial from `from`, or from offset zero where the relay refuses it or
/// serves another file than `from` names, **each marked** at offset zero of
/// the file now served: the stream and its start.
async fn connect(
    socket: &Reach,
    from: &Position,
    until: tokio::time::Instant,
    marks: &mut Vec<Item>,
) -> Result<(relay::Stream, Position), String> {
    let mut at = from.clone();
    loop {
        match dial_relay(socket, &at, Some(until)).await {
            // **Another file than the position names is a replacement at
            // any offset**, zero included: only the empty generation, the
            // position before any header was read, names no file. A request
            // from zero already reads the new file from its start, so its
            // stream is kept; one past zero is dialed again from zero.
            Dial::Open(stream) if !at.generation.is_empty() && stream.identity != at.generation => {
                let reason = format!(
                    "the relay serves {}, not {} where admin-con last read; the new file is relayed from its start",
                    stream.identity, at.generation
                );
                tracing::info!("{reason}");
                let from_zero = at.offset == 0;
                at = relay::zero(&stream.identity);
                marks.push(Item::Mark {
                    position: at.clone(),
                    reason,
                });
                if from_zero {
                    return Ok((*stream, at));
                }
            }
            Dial::Open(stream) => {
                at.generation = stream.identity.clone();
                return Ok((*stream, at));
            }
            Dial::Refused if at.offset > 0 => {
                let reason = format!(
                    "the relay refused offset {} of {}: truncated or rewritten below it while admin-con was not reading; relayed from its start",
                    at.offset, at.generation
                );
                tracing::info!("{reason}");
                at = relay::zero(&at.generation);
                marks.push(Item::Mark {
                    position: at.clone(),
                    reason,
                });
            }
            Dial::Refused => {
                return Err("the trace relay refused a request from offset zero".into());
            }
            Dial::Closed(why) | Dial::Shut { why, .. } => return Err(why),
        }
    }
}

/// Where an opening's replay starts, by the server's word.
#[derive(Debug, Clone)]
enum Resume {
    /// The position the server holds: what it acknowledged, or what this
    /// connection sent since, which it will.
    Ack(Position),
    /// The server holds none: a first connection, or a server restart.
    Backfill,
}

/// **A failed verification still moves the next opening forward**: the
/// cursor, where the next opening's read starts, becomes the boundary this
/// one measured, so each attempt reads onward toward the server's position
/// instead of again from the same start, and once a boundary passes it no
/// verification is needed. The cursor is then a measured position and not
/// a relayed one, which is safe because the relay verifies it at the next
/// dial, refusing it where the file changed below it.
fn progress(shared: &mut Shared, opened: &Opened) {
    shared.cursor = opened.boundary.clone();
}

/// **A position the server holds past the boundary is verified inside the
/// opening, before anything is sent** (Spec 7.2): the relay is dialed at
/// it. Where it answers in the boundary's file, the opening is caught up
/// and the door reads that very stream. Where it refuses, the position names
/// nothing the file still holds: a mark goes at the replay's front and the
/// replay is a backfill to the boundary, so the file's history stays behind
/// the boundary and the opening's `show` re-establishes the row. Anything
/// else fails the opening, the door left closed on the backoff. Every other
/// position is planned as it stands.
async fn verify(socket: &Reach, opened: &mut Opened, resume: &Resume) -> Result<Resume, String> {
    let acked = match resume {
        // An opening whose read already marked a discontinuity replays from
        // zero of its file, per `begin`, and verifies nothing here.
        Resume::Ack(acked)
            if opened.marks.is_empty()
                && acked.generation == opened.boundary.generation
                && acked.offset > opened.boundary.offset =>
        {
            acked
        }
        other => return Ok(other.clone()),
    };
    // **The verification dial gets only what remains of the opening's one
    // deadline**: where nothing remains it fails at once, a closed door on
    // the backoff, as a dial past the deadline does.
    match tokio::time::timeout_at(opened.until, dial_relay(socket, acked, Some(opened.until))).await {
        Ok(Dial::Open(stream)) if stream.identity == opened.boundary.generation => {
            opened.resumed = Some(*stream);
            Ok(resume.clone())
        }
        Ok(Dial::Open(stream)) => Err(format!(
            "the trace relay serves {}, not {}, at the acknowledged position",
            stream.identity, opened.boundary.generation
        )),
        Ok(Dial::Refused) => {
            opened.marks.push(Item::Mark {
                position: relay::zero(&opened.boundary.generation),
                reason: format!(
                    "the relay refused the acknowledged offset {}: truncated or rewritten below it; the file is relayed from its start, replayed to the boundary",
                    acked.offset
                ),
            });
            Ok(Resume::Backfill)
        }
        Ok(Dial::Closed(why) | Dial::Shut { why, .. }) => Err(why),
        Err(_) => Err(
            "the trace relay gave no header at the acknowledged position within the opening's bound"
                .to_owned(),
        ),
    }
}

/// An opening's replay behind its boundary.
struct Replay {
    /// Sent first, as replayed.
    front: Vec<Item>,
    /// Where the ring does not hold the whole span, the second read: from
    /// where, keeping only records that start at or after the offset.
    again: Option<(Position, u64)>,
    /// Where the server already holds a position past the boundary, the
    /// replay is empty and the stream resumes live from that position.
    live_from: Option<Position>,
}

/// **The replay an opening relays behind its boundary** (Spec 7.2): from
/// the server's acknowledged position, or after a server restart a
/// bounded tail from the first record boundary within `backfill` bytes of
/// the boundary, marked at its front. **An acknowledged file the relay no
/// longer serves is a discontinuity**, marked, and the current file is
/// relayed from its start: the relay holds only the run's file. Taken from
/// what the opening read where that holds the span, else read again.
fn plan(ring: Ring, boundary: &Position, resume: &Resume, backfill: u64) -> Replay {
    match resume {
        Resume::Backfill if ring.dropped || ring.start.offset == 0 => {
            let mut front = Vec::new();
            if ring.start.offset > 0 {
                front.push(backfill_mark(ring.start.clone()));
            }
            front.extend(ring.items.into_iter().map(|(item, _)| item));
            Replay {
                front,
                again: None,
                live_from: None,
            }
        }
        Resume::Backfill => Replay {
            front: Vec::new(),
            again: Some((
                relay::zero(&boundary.generation),
                boundary.offset.saturating_sub(backfill),
            )),
            live_from: None,
        },
        // **A position the server holds past the boundary is caught up
        // already**: a boundary taken at its bound can stand short of what
        // a previous connection relayed, and so can one taken at the
        // header's length, a lower bound past which a record may have
        // completed before the header arrived. Nothing is behind it, `caught_up`
        // goes at once, and the stream resumes live from the server's
        // position, which the relay verifies as any resumption.
        Resume::Ack(acked)
            if acked.generation == boundary.generation && acked.offset > boundary.offset =>
        {
            Replay {
                front: Vec::new(),
                again: None,
                live_from: Some(acked.clone()),
            }
        }
        Resume::Ack(acked) if acked.generation == boundary.generation => match ring.after(acked) {
            Some(front) => Replay {
                front,
                again: None,
                live_from: None,
            },
            None => Replay {
                front: Vec::new(),
                again: Some((acked.clone(), 0)),
                live_from: None,
            },
        },
        Resume::Ack(acked) => {
            let zero = relay::zero(&boundary.generation);
            let mark = Item::Mark {
                position: zero.clone(),
                reason: format!(
                    "the acknowledged file ({}) was replaced, and its tail past {} is not readable through the relay, which serves only the current file; the new file is relayed from its start",
                    acked.generation, acked.offset
                ),
            };
            match ring.after(&zero) {
                Some(items) => Replay {
                    front: std::iter::once(mark).chain(items).collect(),
                    again: None,
                    live_from: None,
                },
                None => Replay {
                    front: vec![mark],
                    again: Some((zero, 0)),
                    live_from: None,
                },
            }
        }
    }
}

/// An opening's second read: its boundary, and where a backfill keeps from.
struct Target {
    boundary: Position,
    keep_from: u64,
    /// No record kept yet, so a backfill's mark is still owed.
    first: bool,
}

/// What one read of the door came to, in the order it is sent.
#[derive(Default)]
struct Step {
    /// Behind the opening's boundary, sent as replayed.
    replayed: Vec<Item>,
    /// The replay reached its boundary or ended: `caught_up` follows.
    caught_up: bool,
    /// After any `caught_up`, sent live.
    live: Vec<Item>,
    /// The door closed; a closing frame follows.
    closed: bool,
}

/// **The trace door as one connection holds it** (Spec 7.2): open while
/// admin-con holds the relay's stream, closed while no relay answers, which
/// is the normal state while the agent is unloaded. A stream that ends with
/// the door open is redialed from its position at the next read, so a
/// relay that dropped admin-con while it was not reading, during a verb,
/// costs nothing: the position is verified and the stream resumes.
struct Door {
    socket: Reach,
    backoff: Backoff,
    open: bool,
    /// The stream, while the door is open; none with the door open is a
    /// redial owed from `at`.
    stream: Option<relay::Stream>,
    /// The stream's position: after the last record read from it.
    at: Position,
    /// During an opening's second read, its boundary.
    target: Option<Target>,
    /// The newest heartbeat's time, for the drain.
    heartbeat: Option<u64>,
    /// **A stream that has carried nothing yet**, a redialed one or the one
    /// an opening at the header's length kept unread: one that ends so is a
    /// relay that admits and drops at once, taken as a closed door on the
    /// backoff, which grows with each, rather than redialed without pause.
    /// The verification's stream is not fresh: the opening's read before
    /// it already proved the relay. **A relay that accepts and drops before
    /// carrying anything opens and closes the door on the backoff**, each
    /// opening asking `show`: the flap is the relay's own doing, and the
    /// backoff bounds its rate.
    fresh: bool,
    /// Openings failed, and fresh streams ended, since a stream last
    /// carried something, for the backoff.
    failures: u32,
    next_try: tokio::time::Instant,
    /// The connector's entries, for the relay's refusal of admin-con.
    entries: Entries,
}

impl Door {
    fn closed(socket: Reach, backoff: Backoff, at: Position, entries: Entries) -> Self {
        Self {
            entries,
            socket,
            backoff,
            open: false,
            stream: None,
            at,
            target: None,
            heartbeat: None,
            fresh: false,
            failures: 0,
            next_try: tokio::time::Instant::now(),
        }
    }

    /// The door closed: the next opening is tried at once where a new
    /// file stands behind the relay, else on the backoff.
    fn close(&mut self, at_once: bool) {
        self.open = false;
        self.stream = None;
        self.target = None;
        self.heartbeat = None;
        self.failures = if at_once { 0 } else { self.failures.max(1) };
        self.next_try = tokio::time::Instant::now()
            + if at_once {
                Duration::ZERO
            } else {
                self.backoff.delay(self.failures)
            };
    }

    /// **Hold an opening**: its replay's front, sent as replayed, the marks
    /// of what the opening's read met first, and the frames that follow. Where the ring holds the span the stream stands
    /// at the boundary and `caught_up` follows the front; else the second
    /// read reaches it.
    fn begin(&mut self, opened: Opened, resume: &Resume, backfill: u64) -> Vec<Item> {
        let Opened {
            stream,
            boundary,
            ring,
            marks,
            resumed,
            carried,
            ..
        } = opened;
        // **One mark per discontinuity**: where the opening's read already
        // marked one and started the file again from zero, the server's
        // position stands before that same discontinuity, so the replay
        // starts at zero of the file now served with no second mark.
        let resume = match resume {
            Resume::Ack(_) if !marks.is_empty() => Resume::Ack(relay::zero(&boundary.generation)),
            other => other.clone(),
        };
        let replay = plan(ring, &boundary, &resume, backfill);
        self.open = true;
        self.heartbeat = None;
        // Whether the door keeps the opening's stream, carrying nothing.
        let mut unread = false;
        match (replay.again, replay.live_from) {
            // The server's position, verified by the opening: the door
            // reads the stream that verified it, so position and stream
            // came from one dial. Without one, a redial owed from the
            // position; only an opening that skipped `verify` reaches that,
            // which nothing in service does.
            (None, Some(from)) => {
                drop(stream);
                self.stream = resumed;
                self.at = from;
                self.target = None;
            }
            (None, None) => {
                unread = !carried;
                self.stream = Some(stream);
                self.at = boundary;
                self.target = None;
            }
            (Some((from, keep_from)), _) => {
                drop(stream);
                self.stream = None;
                self.at = from;
                self.target = Some(Target {
                    boundary,
                    keep_from,
                    first: true,
                });
            }
        }
        // **An unread stream proves nothing of the relay** until it carries
        // something: the backoff stands, so a relay that sends a header at
        // the length and drops is not reopened without pause.
        self.fresh = unread;
        if !unread {
            self.failures = 0;
        }
        // The read's own marks lead, ahead of the plan's and of any
        // second read.
        marks.into_iter().chain(replay.front).collect()
    }

    /// **One read of the door**, cancel-safe: the stream's read keeps a
    /// partial record for the next call, and a redial dropped mid-way
    /// leaves the redial owed, nothing having moved.
    async fn read(&mut self) -> Step {
        let mut step = Step::default();
        let Some(stream) = &mut self.stream else {
            self.redial(&mut step).await;
            return step;
        };
        let before = self.at.clone();
        let read = stream.next().await;
        let fresh = std::mem::take(&mut self.fresh);
        if fresh && !matches!(read, Read::Ended(_)) {
            self.failures = 0;
        }
        match read {
            Read::Record { line, digest } => {
                let len = line.len() as u64;
                self.at.offset += len;
                self.at.digest = digest;
                let item = Item::Record {
                    position: self.at.clone(),
                    line,
                };
                self.place(item, before, &mut step);
            }
            Read::Oversized { len, digest } => {
                self.at.offset += len;
                self.at.digest = digest;
                let item = oversized(self.at.clone(), len);
                self.place(item, before, &mut step);
            }
            Read::Heartbeat { wall_ms } => {
                self.heartbeat = Some(wall_ms);
                if let Some(target) = &self.target
                    && self.at.offset < target.boundary.offset
                {
                    let reason = format!(
                        "the file ends at {} short of the replay's boundary at {}: it was truncated or rewritten since the boundary was taken; relayed live from its start",
                        self.at.offset, target.boundary.offset
                    );
                    self.restart(reason, &mut step);
                }
            }
            Read::Truncated { size } => {
                let reason = if self.target.is_some() {
                    format!(
                        "the file shrank to {size} bytes, below offset {}, during the replay; relayed live from its start",
                        self.at.offset
                    )
                } else {
                    format!(
                        "the file was truncated to {size} bytes, below offset {}; relayed from its start",
                        self.at.offset
                    )
                };
                self.restart(reason, &mut step);
            }
            Read::Ended(why) if fresh => {
                tracing::info!(
                    "the trace relay ended a stream before it carried anything ({why}); the door is taken as closed"
                );
                self.failures = self.failures.saturating_add(1);
                self.close(false);
                step.closed = true;
            }
            Read::Ended(why) => {
                tracing::info!(
                    "the trace relay's stream ended ({why}); redialing from {}",
                    self.at.offset
                );
                self.stream = None;
            }
        }
        step
    }

    /// **Truncation and rewrite are marked, and nothing is smoothed** (Spec
    /// 7.2): the file is relayed from its start, live, any replay ended.
    fn restart(&mut self, reason: String, step: &mut Step) {
        let zero = relay::zero(&self.at.generation);
        if self.target.take().is_some() {
            step.caught_up = true;
        }
        step.live.push(Item::Mark {
            position: zero.clone(),
            reason,
        });
        self.at = zero;
        self.stream = None;
    }

    /// One item read: behind the opening's boundary as replayed, else live.
    fn place(&mut self, item: Item, before: Position, step: &mut Step) {
        let Some(target) = &mut self.target else {
            step.live.push(item);
            return;
        };
        let end = self.at.offset;
        if end > target.boundary.offset {
            // **The boundary no longer ends a record**: the file was
            // rewritten since it was taken, so what follows is live.
            step.replayed.push(Item::Mark {
                reason: format!(
                    "the bytes from {} to the replay's boundary at {} no longer end a record: the file was rewritten since the boundary was taken; relayed live from here",
                    before.offset, target.boundary.offset
                ),
                position: before,
            });
            self.target = None;
            step.caught_up = true;
            step.live.push(item);
            return;
        }
        if before.offset >= target.keep_from {
            if std::mem::take(&mut target.first) && target.keep_from > 0 {
                step.replayed.push(backfill_mark(before));
            }
            step.replayed.push(item);
        }
        if end < target.boundary.offset {
            return;
        }
        // **The boundary is checked by its digest before `caught_up`**: a
        // file rewritten in place and regrown past the boundary keeps its
        // identity and hides in its length, and what was replayed of it is
        // not what the boundary named.
        if self.at.digest != target.boundary.digest {
            let reason = format!(
                "the record before the replay's boundary at {end} no longer matches its digest: the file was truncated or rewritten since the boundary was taken, so what was replayed to it is not what the boundary named; relayed live from its start"
            );
            self.restart(reason, step);
            return;
        }
        if target.first && target.keep_from > 0 {
            step.replayed.push(backfill_mark(self.at.clone()));
        }
        self.target = None;
        step.caught_up = true;
    }

    /// **The redial owed by an ended stream**, from the position: the same
    /// file resumes; a refused position, the file truncated or rewritten
    /// below it while admin-con was not reading, is marked and read from
    /// its start; and a relay that serves another file, or none, closed
    /// the door, so the next opening is an admission of the trace.
    async fn redial(&mut self, step: &mut Step) {
        match dial_relay(&self.socket, &self.at, None).await {
            Dial::Open(stream) if stream.identity == self.at.generation => {
                self.stream = Some(*stream);
                self.fresh = true;
            }
            Dial::Open(stream) => {
                tracing::info!(
                    "the trace relay now serves {}, not {}: a new run; the door is taken as closed and opened again",
                    stream.identity,
                    self.at.generation
                );
                self.close(true);
                step.closed = true;
            }
            Dial::Refused if self.at.offset > 0 => {
                let mark = Item::Mark {
                    position: relay::zero(&self.at.generation),
                    reason: format!(
                        "the relay refused offset {}: the file was truncated or rewritten below it while admin-con was not reading; relayed from its start",
                        self.at.offset
                    ),
                };
                if self.target.is_some() {
                    step.replayed.push(mark);
                } else {
                    step.live.push(mark);
                }
                self.at = relay::zero(&self.at.generation);
            }
            Dial::Refused => {
                tracing::error!(
                    "the trace relay refused a request from offset zero; the door is taken as closed"
                );
                self.entries.failure(
                    "trace_relay_refused",
                    "the trace relay refused admin-con's request from offset zero; the trace door is taken as closed",
                );
                self.close(false);
                step.closed = true;
            }
            Dial::Closed(why) | Dial::Shut { why, .. } => {
                tracing::info!("the trace door closed: {why}");
                self.close(false);
                step.closed = true;
            }
        }
    }
}

// ---------- the connection ----------

fn mark_event(seq: u64, reason: String) -> TraceEvent {
    TraceEvent {
        seq,
        mark: Some(reason),
        run: None,
        turn: None,
        kind: None,
        raw: serde_json::Value::Null,
        replayed: false,
    }
}

/// **What waits to be sent**: an item read from the door, made a frame only
/// as it goes, so a replay held in memory costs its records' bytes and
/// never their parsed events; or a frame of admin-con's own, boxed, since
/// a frame is many times an item's size.
enum Out {
    Item { item: Item, replayed: bool },
    Frame(Box<FromClient>),
}

fn outs(items: Vec<Item>, replayed: bool) -> impl Iterator<Item = Out> {
    items
        .into_iter()
        .map(move |item| Out::Item { item, replayed })
}

/// One item as the frame that carries it, none for a blank record. **A
/// record is measured as the frame that carries it** and replaced by a mark
/// where that frame would pass the link's line bound: re-encoding can grow
/// a record past its raw length (a NUL becomes six bytes, a quote two, an
/// invalid byte three), so `RECORD_BOUND` on the raw bytes alone does not
/// keep a frame under `LINE_BOUND`.
fn frame_of(item: Item, replayed: bool, seq: &mut u64) -> Option<FromClient> {
    *seq += 1;
    match item {
        Item::Record { position, line } => {
            if line.iter().all(|b| b.is_ascii_whitespace()) {
                return None;
            }
            let event = match std::str::from_utf8(&line) {
                Ok(text) => parse_line(*seq, text.trim_end()),
                Err(e) => TraceEvent {
                    seq: *seq,
                    mark: Some(format!("record is not UTF-8: {e}")),
                    run: None,
                    turn: None,
                    kind: None,
                    raw: serde_json::Value::String(
                        String::from_utf8_lossy(&line).trim_end().to_owned(),
                    ),
                    replayed: false,
                },
            };
            let frame = FromClient::Event {
                position,
                replayed,
                event,
            };
            let encoded = serde_json::to_vec(&frame).map_or(usize::MAX, |v| v.len());
            if encoded <= LINE_BOUND {
                return Some(frame);
            }
            let FromClient::Event { position, .. } = frame else {
                unreachable!("built as an event above")
            };
            let at = position.offset - line.len() as u64;
            Some(FromClient::Event {
                position,
                replayed,
                event: mark_event(
                    *seq,
                    format!(
                        "a record at offset {at} of {} bytes encodes to a frame of {encoded} bytes, past the {LINE_BOUND} byte line bound, and was not relayed",
                        line.len()
                    ),
                ),
            })
        }
        Item::Mark { position, reason } => Some(FromClient::Event {
            position,
            replayed,
            event: mark_event(*seq, reason),
        }),
    }
}

/// An out as its frame, none for a blank record.
fn frame_out(out: Out, seq: &mut u64) -> Option<FromClient> {
    match out {
        Out::Item { item, replayed } => frame_of(item, replayed, seq),
        Out::Frame(frame) => Some(*frame),
    }
}

/// What one attempt prepared before its hello: the ceiling it declares,
/// and the opening of the door it reports, none where the door is closed.
struct Prepared {
    ceiling: BTreeSet<String>,
    /// Whether the hello stated `move`: the line an `install_prompt` is
    /// admitted under follows it ([`admin_service::prompt_line`]).
    moves: bool,
    /// Whether the hello stated `feed`: the trace rides the feed's door.
    feed: bool,
    /// Whether it stated `side_feed` too: its forks' feed has a door.
    side_feed: bool,
    opened: Option<Opened>,
    /// When the hello left for the server: the server connection's time
    /// from here is not the opening's.
    measured: tokio::time::Instant,
}

/// State shared between the hellos and the serves of the process.
struct Shared {
    prepared: Option<Prepared>,
    /// The next event's sequence number for the server's window.
    seq: u64,
    /// **The last position sent**, on any connection: where the next
    /// opening's read starts, so a living admin-con reads only what is new.
    /// Offset zero of no file at the process's start.
    cursor: Position,
    /// Where this connection's next opening replays from: the server's
    /// acknowledged position at the hello, then the last position sent.
    resume: Resume,
}

/// Run admin-con until `shutdown` is set: the client loop of `client::run`
/// with this plane's hello and serve. `source` is the config's path, re-read
/// before each retry at the cap.
pub async fn run<I: Invoker>(
    cfg: AdminConConfig,
    invoker: Arc<I>,
    source: Option<client::Source>,
    backoff: Backoff,
    shutdown: watch::Receiver<bool>,
    status: &watch::Sender<LinkStatus>,
) -> anyhow::Result<()> {
    let link = Link::new(cfg.link.clone())?;
    let shared = Arc::new(tokio::sync::Mutex::new(Shared {
        prepared: None,
        seq: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
            * 1_000_000,
        cursor: relay::zero(""),
        resume: Resume::Backfill,
    }));
    let reload = || {
        let source = source.as_ref()?;
        match AdminConConfig::load_by(&source.path, &source.trust) {
            Ok(fresh) => Some(fresh.link),
            Err(e) => {
                tracing::warn!("re-reading the config: {e:#}; keeping the credential in hand");
                None
            }
        }
    };
    let hello_shared = shared.clone();
    let hello_invoker = invoker.clone();
    let serve_shutdown = shutdown.clone();
    let slot = Arc::new(Slot::new());
    // **The connector's entries** (Spec 2.14): its own failures, and the
    // box's admin.log read through the service by a task of its own, sent
    // upstream by the connection's pump.
    let entries = Entries::new("admin-con");
    invoker.attach(&entries);
    // **No agent laid, no admin log read** (Spec 7.2): the log does not
    // exist yet, and its absence is no failure.
    let laid = cfg.laid();
    let _log = laid.map(|laid| {
        admin_log::follow(
            laid.admin_socket.to_owned(),
            cfg.link.agent.clone(),
            entries.clone(),
            admin_log::BACKOFF,
            shutdown.clone(),
        )
    });
    // **No `admin_socket`, no trace opened** (Spec 7.2): the empty path
    // stands for none, and `dial_relay` answers it closed for the reason
    // that no agent is laid without dialing.
    let reach = Reach::new(
        laid.map(|laid| laid.admin_socket.to_owned())
            .unwrap_or_default(),
        &cfg.link.agent,
        Some(entries.clone()),
    );
    let hello_entries = entries.clone();
    // Whether the last `grants` ask failed, so that one stretch of failures
    // is one entry, however many attempts it holds.
    let grants_failing = Arc::new(AtomicBool::new(false));
    let transfers = Arc::new(crate::link::transfer_box::TransferSlot::paced(
        cfg.models_dir.clone(),
        cfg.transfer_pace,
    ));
    let hello_transfers = transfers.clone();
    let opts = ServeOptions {
        entries: entries.clone(),
        agent: cfg.link.agent.clone(),
        socket: reach.clone(),
        backoff,
        backfill: cfg.backfill_bytes,
        boundary_bound: cfg.boundary_bound,
        drain_bound: cfg.drain_bound,
        verb_bound: cfg.verb_bound,
        check_bound: cfg.check_bound,
        stop_grace: cfg.stop_grace,
        slot: slot.clone(),
        transfers: transfers.clone(),
        replay_waits: cfg.replay_waits,
    };
    let grants_bound = cfg.grants_bound;
    let socket = reach;
    let backfill = cfg.backfill_bytes;
    let boundary_bound = cfg.boundary_bound;
    // The stop's grace runs from the moment the stop is asked, whatever
    // the link is doing then.
    let stop_asked = {
        let mut signal = shutdown.clone();
        tokio::spawn(async move {
            let _ = signal.wait_for(|stop| *stop).await;
            tokio::time::Instant::now()
        })
    };
    client::run(
        link,
        |link: &LinkConfig| {
            let agent = link.agent.clone();
            let shared = hello_shared.clone();
            let invoker = hello_invoker.clone();
            let socket = socket.clone();
            let entries = hello_entries.clone();
            let failing = grants_failing.clone();
            // **The transfer is offered where the models place stands as
            // admin-con's own** (Spec 8.3), read at each hello, so a place
            // the kit hands over later is offered at the next.
            let offered = hello_transfers.at_hello(link);
            async move {
                // **The ceiling is exactly what `grants` answers** (Spec 8),
                // and an empty list is an answer. **An ask that fails is
                // not one**: a hello sent without it would declare that
                // nothing is granted, and the server would hold that for
                // the whole connection, with the agent not to be loaded and
                // nothing to say why. So the attempt fails, and
                // `client::run` tries again on its backoff. **The ask is
                // bounded**, by the hello's own bound: a `grants` that
                // hangs holds the link down on purpose, and the bound ends
                // that ask so that the next can be made.
                let answered = match tokio::time::timeout(grants_bound, invoker.grants()).await {
                    Ok(Ok(verbs)) => Ok(verbs),
                    Ok(Err(e)) => Err(format!("the grants ask failed ({e:#})")),
                    Err(_) => Err(format!("the grants ask passed its {grants_bound:?} bound")),
                };
                let ceiling: BTreeSet<String> = match answered {
                    Ok(verbs) => {
                        failing.store(false, Ordering::Relaxed);
                        verbs.into_iter().collect()
                    }
                    Err(why) => {
                        // The entry reaches the server once the link is up.
                        if !failing.swap(true, Ordering::Relaxed) {
                            entries.failure(
                                "ceiling_not_read",
                                format!("{why}; no hello is said until the ask is answered"),
                            );
                        }
                        return Err(why);
                    }
                };
                let speaks = Speaks {
                    loops: invoker.speaks_loop(),
                    gates: invoker.speaks_gate(),
                    prompts: invoker.speaks_prompt(),
                    checks: invoker.speaks_check(),
                    seeds: invoker.speaks_seed(),
                    moves: invoker.speaks_move(),
                    holds: invoker.speaks_hold(),
                    conversations: invoker.speaks_conversation(),
                    named: invoker.speaks_named(),
                    replays: invoker.speaks_replay(),
                    keeps: invoker.speaks_keep(),
                    forks: invoker.speaks_fork(),
                    feed: invoker.speaks_feed(),
                    side_feed: invoker.speaks_side_feed(),
                };
                // **The hello reports the door, and an open door's boundary**
                // (Spec 7.2): an opening taken now, before any verb of this
                // connection, its boundary measured at the header's length
                // or the relay's first heartbeat (`measure`). A door that
                // does not open is reported closed, with no boundary, and
                // redialed on the backoff.
                let mut shared = shared.lock().await;
                let from = shared.cursor.clone();
                // **At version 11 the hello's door is closed** (Spec 7.11):
                // the feed's connection opens only once the server has named
                // the instance and the next number, which it does after the
                // hello's answer, and no relay is measured.
                let opened = if speaks.feed {
                    None
                } else {
                    match measure(&socket, &from, backfill, boundary_bound).await {
                        Ok(opened) => Some(opened),
                        Err(why) => {
                            tracing::info!("the trace door is closed at the hello: {why}");
                            None
                        }
                    }
                };
                let tail = opened.as_ref().map(|o| o.boundary.clone());
                shared.prepared = Some(Prepared {
                    ceiling: ceiling.clone(),
                    moves: speaks.moves,
                    feed: speaks.feed,
                    side_feed: speaks.side_feed,
                    opened,
                    measured: tokio::time::Instant::now(),
                });
                Ok(FromClient::Hello {
                    agent,
                    plane: Plane::Admin,
                    door: Some(tail.is_some()),
                    tail,
                    ceiling: Some(ceiling.into_iter().collect()),
                    // **Its hold ends at the landing of any `show` it
                    // served under it** (Spec 7.2), so a close's `show`
                    // can be asked of it (Spec 8). **`loop` only where the
                    // service the grants came from speaks version 2**
                    // (Spec 7.4), read just after the grants, and `gate` where
                    // it speaks version 3, and `prompt` where it speaks version
                    // 4, `check` where it speaks 5, `seed` where it speaks
                    // 6, `move` where it speaks 8 and `hold` where it speaks
                    // 9; **`transfer` only where the models place stands**
                    // (Spec 8.3).
                    capabilities: Some(capabilities(speaks, offered.is_ok())),
                    no_transfer: offered.err().map(str::to_owned),
                    uid: None,
                })
            }
        },
        reload,
        backoff,
        shutdown,
        status,
        Some(entries),
        |conn| {
            serve(
                conn,
                shared.clone(),
                invoker.clone(),
                opts.clone(),
                serve_shutdown.clone(),
            )
        },
    )
    .await;
    let asked = stop_asked
        .await
        .unwrap_or_else(|_| tokio::time::Instant::now());
    orderly_stop(&slot, &cfg.link.agent, asked + cfg.stop_grace).await;
    Ok(())
}

/// **The stop asks nothing of the agent** (Spec 8; the operator's ruling
/// of 2026-10-14): admin-con is a conduit, which creates the pipe and passes
/// the traffic and never acts on the agent, so a shutdown leaves the agent
/// exactly as it stands, whatever the ceiling grants. The link's half (asks
/// still waiting answered `not_started`, the verb in flight's answer sent)
/// is done by the time this runs; here the verb in flight, if any, is
/// waited for within the stop's grace, so its run's end is read and its
/// outcome logged before admin-con exits. **admin-con never stops a run**:
/// past the grace admin-con exits and the run goes on at the weaver-admin
/// service, its outcome recorded in the box's `admin.log`. To the server,
/// this exit is lost contact, raised to the operator.
pub(super) async fn orderly_stop(slot: &Slot, agent: &str, deadline: tokio::time::Instant) {
    match tokio::time::timeout_at(deadline, slot.permit.clone().acquire_owned()).await {
        Ok(_) => tracing::info!(
            "{agent}: admin-con stops, invoking nothing; the agent is left as it stands"
        ),
        Err(_) => {
            let running = slot.running.lock().unwrap().clone();
            tracing::warn!(
                "{agent}: {} still runs at the end of the stop's grace; it runs on at the service, its outcome in the box's admin.log",
                running.as_deref().unwrap_or("a verb")
            );
        }
    }
}

#[derive(Clone)]
struct ServeOptions {
    entries: Entries,
    agent: String,
    /// The trace relay's socket.
    socket: Reach,
    /// The door's redial, the connector's own backoff.
    backoff: Backoff,
    backfill: u64,
    boundary_bound: Duration,
    drain_bound: Duration,
    verb_bound: Duration,
    /// The model's check's own bound (`CHECK_BOUND`).
    check_bound: Duration,
    stop_grace: Duration,
    slot: Arc<Slot>,
    /// **The one transfer** (Spec 8.3).
    transfers: Arc<crate::link::transfer_box::TransferSlot>,
    replay_waits: replay::Waits,
}

/// **admin-con's invocation slot, one per process** (Spec 7.2): held from
/// an invocation's start while admin-con can read its run standing, across
/// connection attempts, so a verb asked on a fresh connection while a
/// timed-out one still runs queues behind it and never runs beside it. The
/// box's own guard stands beside this one, weaver-admin's invocation lock;
/// this slot is what keeps this crate's ordering of answers against the
/// trace.
pub(super) struct Slot {
    permit: Arc<tokio::sync::Semaphore>,
    /// The verb that holds the slot, for the stop's log.
    running: std::sync::Mutex<Option<String>>,
    /// **The one replay admin-con holds**, collected, waiting or running
    /// (`weaver-link-Spec` section 5.4), across connections as the slot is.
    replay: Arc<tokio::sync::Semaphore>,
}

impl Slot {
    pub(super) fn new() -> Self {
        Self {
            permit: Arc::new(tokio::sync::Semaphore::new(1)),
            running: std::sync::Mutex::new(None),
            replay: Arc::new(tokio::sync::Semaphore::new(1)),
        }
    }

    fn free(&self) -> bool {
        self.permit.available_permits() > 0
    }

    /// Wait until the slot is free, without taking it.
    async fn freed(&self) {
        if let Ok(permit) = self.permit.acquire().await {
            drop(permit);
        }
    }
}

/// A verb ask waiting its turn.
struct Ask {
    id: u64,
    verb: String,
    principal: Principal,
    kind: AskKind,
}

/// **What an ask carries beyond its verb** (Spec 7.4): a verb's ask
/// nothing, an install its wire file's digest and bytes, decoded and
/// checked against each other when the frame came, a read nothing.
enum AskKind {
    Verb,
    /// An install, of a loop by name and with a cap where the server named
    /// either (Spec 7.12), else of `default`.
    InstallLoop {
        sha256: String,
        bytes: Vec<u8>,
        name: Option<String>,
        max_decodes: Option<u64>,
    },
    /// A read, of a loop by name where the server named one, else of
    /// `default`.
    ReadLoop {
        name: Option<String>,
    },
    /// The laid loops, listed (Spec 7.12), under `read-loop`'s grant.
    ListLoops,
    /// One laid loop, removed (Spec 7.12).
    RemoveLoop {
        name: String,
    },
    /// A channel's conversation, set or cleared (Spec 7.12).
    SetConversation {
        channel: u64,
        conversation: Option<String>,
    },
    /// The save points kept: the one ask of the frame's three, or none where
    /// the frame held none or more than one.
    KeepSavePoints(Option<admin_service::KeepAsk>),
    GateRequest,
    GateAdopt {
        sha256: String,
        bytes: Vec<u8>,
    },
    InstallPrompt {
        sha256: String,
        bytes: Vec<u8>,
        /// Whether the hello stated `move`, its ceiling judging
        /// `install-state`.
        moves: bool,
    },
    ReadPrompt,
    SavePoints,
    RestoreNamed {
        save_point: String,
    },
    /// The model's check, asked in a `verb` frame and sent to the service
    /// as its own ask, `check_model`.
    CheckModel,
    /// The agent's state seeded: the frame's digest and bytes, decoded and
    /// checked against each other and the frame's rules when it came.
    SeedState {
        sha256: String,
        bytes: Vec<u8>,
    },
    /// The agent's schema laid, judged when the frame came.
    LaySchema(SchemaLay),
    /// The agent's state installed: as a seed's, checked when it came.
    InstallState {
        sha256: String,
        bytes: Vec<u8>,
    },
    /// A held turn released or refused: the answer, and the run and turn
    /// checked against the contract's shape when the frame came.
    HeldTurn {
        answer: HeldAnswer,
        run: String,
        turn: String,
    },
    /// The fixed tables installed alone: the frame's digest and bytes,
    /// checked when it came.
    InstallTables {
        sha256: String,
        bytes: Vec<u8>,
    },
    /// A finished run replayed, or a fork: its ask and its whole stream,
    /// judged as the parts came.
    Replay(Held),
    EndFork,
}

/// **The bound on an ask** (Spec 7.2): the model's check has its own, one
/// full read of the base passing a verb's; every other ask takes the verb's.
fn bound_of(kind: &AskKind, verb_bound: Duration, check_bound: Duration) -> Duration {
    match kind {
        AskKind::CheckModel => check_bound,
        _ => verb_bound,
    }
}

/// The line of a `read_loop`, which answers in a `loop` frame of its own.
const READ_LOOP: &str = "read-loop";
/// The line of an `install_loop`, which answers in a `verb` frame.
const INSTALL_LOOP: &str = "install-loop";
/// The line of a `gate_request`, which answers in a `verb` frame.
const GATE_REQUEST: &str = "gate-request";
/// The line of a `gate_adopt`, which answers in a `verb` frame.
const GATE_ADOPT: &str = "gate-adopt";
/// The line of a `seed_state`, and of an `install_prompt` below version 8,
/// each answered in a `verb` frame.
const SEED: &str = "seed";
/// The line of a `lay_schema`, which answers in a `verb` frame.
const LAY_SCHEMA: &str = "lay-schema";
/// The line of an `install_state`, and of an `install_prompt` from version
/// 8, each answered in a `verb` frame.
pub(crate) const INSTALL_STATE: &str = "install-state";
/// The lines of a `held_turn`, by its answer, each answered in a `verb`
/// frame (the contract's section 8.17).
const RELEASE_TURN: &str = "release-turn";
const REFUSE_TURN: &str = "refuse-turn";
/// The line of an `install_tables`, which answers in a `verb` frame.
const INSTALL_TABLES: &str = "install-tables";
/// The line of a `remove_loop`, which answers in a `verb` frame.
const REMOVE_LOOP: &str = "remove-loop";
/// The line of a `set_conversation`, which answers in a `verb` frame.
const SET_CONVERSATION: &str = "set-conversation";
/// The line of a `replay`, which answers in a `verb` frame.
const REPLAY: &str = "replay";
/// The lines of a `fork` and an `end_fork`, each answered in a `verb` frame.
const FORK: &str = "fork";
const END_FORK: &str = "end-fork";
/// The line of a `keep_save_points`, which answers in a `verb` frame.
const KEEP_SAVE_POINTS: &str = "keep-save-points";
/// The line of a `read_prompt`, which answers in a `prompt` frame of its own.
const READ_PROMPT: &str = "read-prompt";
/// The line of the save points, asked in a `verb` frame and sent to the
/// service as its own ask, `save_points`.
const LIST_SAVE_POINTS: &str = "list-save-points";
/// The line of a `restore_named`, which answers in a `verb` frame.
const RESTORE: &str = "restore";
/// The line of the model's check, asked in a `verb` frame and sent to the
/// service as its own ask, `check_model` (the contract's section 8.13).
const CHECK_MODEL: &str = "check-model";

impl Ask {
    /// **A `show` asked by the server principal is served during the
    /// replay** (Spec 7.2): the server may ask only observation verbs, and
    /// a re-confirmation acts on nothing, so the live events before its
    /// snapshot follow its answer in order and the row converges on it.
    /// The admission's `show` is one; the frame says so by its principal.
    fn served_during_the_replay(&self) -> bool {
        self.verb == "show" && self.principal == Principal::Server
    }
}

/// The asks waiting their turn.
struct Asks {
    waiting: VecDeque<Ask>,
    /// The ids the server reported landed, for the hold to read.
    landed: Vec<u64>,
    /// **The server's word on the feed** (Spec 7.11), in arrival order, for
    /// the feed's door to take.
    feed: Vec<ToClient>,
    /// **Where a `trace_full` goes** (Spec 7.11): the worker's queue, on a
    /// connection whose hello stated `feed`.
    trace_full: Option<tokio::sync::mpsc::Sender<TraceFullAsk>>,
    /// **The line an `install_prompt` runs on** on this connection, which
    /// the ceiling must carry beside `seed`: `install-state` where the hello
    /// stated `move`, `seed` where not (the contract's section 8.16).
    prompt_line: &'static str,
    /// **A replay's stream as its parts come** (`weaver-link-Spec` section
    /// 5.3), this connection's alone, so it goes with it.
    collecting: Option<Collecting>,
    /// The permit of the one replay, and how long its parts are waited for.
    replay_one: Arc<tokio::sync::Semaphore>,
    replay_waits: replay::Waits,
}

impl Asks {
    fn new(moves: bool, replay_one: Arc<tokio::sync::Semaphore>, waits: replay::Waits) -> Self {
        Self {
            waiting: VecDeque::new(),
            landed: Vec::new(),
            feed: Vec::new(),
            trace_full: None,
            prompt_line: if moves { INSTALL_STATE } else { SEED },
            collecting: None,
            replay_one,
            replay_waits: waits,
        }
    }

    /// When the wait for a replay's next part ends, where one is collected.
    fn replay_by(&self) -> Option<tokio::time::Instant> {
        self.collecting.as_ref().map(Collecting::by)
    }

    /// **The bound on ordinary asks waiting is met**: a `show` the server
    /// asked is not counted, since it is what completes an admission or an
    /// opening and the server asks at most one for each.
    fn full(&self) -> bool {
        self.waiting
            .iter()
            .filter(|ask| !ask.served_during_the_replay())
            .count()
            >= VERB_QUEUE
    }

    /// The next ask to serve: during the replay a `show` the server asked,
    /// at once, every other waiting for `caught_up`; after it, the oldest.
    fn next(&mut self, replaying: bool) -> Option<Ask> {
        if !replaying {
            return self.waiting.pop_front();
        }
        let at = self
            .waiting
            .iter()
            .position(Ask::served_during_the_replay)?;
        self.waiting.remove(at)
    }

    fn servable(&self, replaying: bool) -> bool {
        if replaying {
            self.waiting.iter().any(Ask::served_during_the_replay)
        } else {
            !self.waiting.is_empty()
        }
    }
}

async fn serve<I: Invoker>(
    mut conn: Connection,
    shared: Arc<tokio::sync::Mutex<Shared>>,
    invoker: Arc<I>,
    opts: ServeOptions,
    mut shutdown: watch::Receiver<bool>,
) -> Ended {
    let mut shared = shared.lock().await;
    // **The whole stop is bounded by one grace**, from the moment shutdown
    // is seen: the relay gets the grace to finish (a verb in flight its
    // answer, a send to a server that stopped taking bytes no more than
    // what remains), and the close only what is left of it, never a
    // further cadence. A send inside the relay is bounded by a cadence of
    // its own, so without this a server that stopped reading would hold
    // SIGTERM past the grace it was promised.
    let mut signal = shutdown.clone();
    let mut grace_ends = None;
    let ended = {
        let relay = relay(&mut conn, &mut shared, invoker, &opts, &mut shutdown);
        tokio::pin!(relay);
        tokio::select! {
            ended = &mut relay => ended,
            () = async { let _ = signal.wait_for(|stop| *stop).await; } => {
                let ends = tokio::time::Instant::now() + opts.stop_grace;
                grace_ends = Some(ends);
                tokio::time::timeout_at(ends, &mut relay)
                    .await
                    .unwrap_or(Ended::Shutdown)
            }
        }
    };
    drop(shared);
    // **A transfer ends with the connection that carried it** (Spec 8.3),
    // its partials kept for the next.
    opts.transfers.end();
    match grace_ends {
        Some(ends) => {
            conn.close_within(ends.saturating_duration_since(tokio::time::Instant::now()))
                .await
        }
        None if matches!(ended, Ended::Shutdown) => conn.close_within(opts.stop_grace).await,
        None => conn.close().await,
    }
    ended
}

/// What one read of the door sends, in order: what is behind the boundary
/// as replayed, `caught_up` where the replay ended, what is live, and the
/// closing where the door closed.
fn step_outs(step: Step) -> Vec<Out> {
    let mut sent: Vec<Out> = outs(step.replayed, true).collect();
    if step.caught_up {
        sent.push(Out::Frame(Box::new(FromClient::CaughtUp)));
    }
    sent.extend(outs(step.live, false));
    if step.closed {
        sent.push(Out::Frame(Box::new(FromClient::Door {
            open: false,
            wall_ms: now_ms(),
            tail: None,
        })));
    }
    sent
}

/// **What a sent frame moves**: an event's position becomes the last
/// position sent, where the next opening's read starts and this
/// connection's next opening replays from, since the server will hold it.
fn sent(shared: &mut Shared, frame: &FromClient) {
    if let FromClient::Event { position, .. } = frame {
        shared.cursor = position.clone();
        shared.resume = Resume::Ack(position.clone());
    }
}

/// Send in order, each frame moving what it moves.
async fn send_outs(conn: &Connection, shared: &mut Shared, outs: Vec<Out>) -> Result<(), Ended> {
    for out in outs {
        let Some(frame) = frame_out(out, &mut shared.seq) else {
            continue;
        };
        conn.send(frame.clone()).await.map_err(Ended::Lost)?;
        sent(shared, &frame);
    }
    Ok(())
}

/// **An opening of the door on the live connection** (Spec 7.2), taken only
/// while no invocation is in flight: the read to the boundary, raced
/// against the connection, whose asks queue meanwhile, and the stop. An
/// opening that cannot be taken leaves the door closed on the backoff.
/// Answers the frames that report it and replay behind it, none where the
/// door stayed closed.
async fn take_opening(
    conn: &mut Connection,
    door: &mut Door,
    shared: &mut Shared,
    queue: &mut Asks,
    ceiling: &BTreeSet<String>,
    opts: &ServeOptions,
    shutdown: &mut watch::Receiver<bool>,
) -> Result<Option<Vec<Out>>, Ended> {
    let from = shared.cursor.clone();
    let read = measure(&opts.socket, &from, opts.backfill, opts.boundary_bound);
    tokio::pin!(read);
    let measured = loop {
        tokio::select! {
            measured = &mut read => break measured,
            incoming = hear(conn, queue.replay_by()) => {
                if let Some(end) = handle(incoming, conn, queue, ceiling, &opts.agent, &opts.transfers).await {
                    return Err(end);
                }
            }
            _ = shutdown.changed() => {
                decline_waiting(conn, queue).await;
                return Err(Ended::Shutdown);
            }
        }
    };
    let opened = match measured {
        Ok(opened) => opened,
        Err(why) => {
            door.failures = door.failures.saturating_add(1);
            door.next_try = tokio::time::Instant::now() + door.backoff.delay(door.failures);
            tracing::debug!("{}: the trace door stays closed: {why}", opts.agent);
            return Ok(None);
        }
    };
    tracing::info!(
        "{}: the trace door opened at {}:{}",
        opts.agent,
        opened.boundary.generation,
        opened.boundary.offset
    );
    let mut opened = opened;
    // The verification races the connection as the read did: asks queue
    // meanwhile, and the stop is heard.
    let verified = {
        let check = verify(&opts.socket, &mut opened, &shared.resume);
        tokio::pin!(check);
        loop {
            tokio::select! {
                verified = &mut check => break verified,
                incoming = hear(conn, queue.replay_by()) => {
                    if let Some(end) = handle(incoming, conn, queue, ceiling, &opts.agent, &opts.transfers).await {
                        return Err(end);
                    }
                }
                _ = shutdown.changed() => {
                    decline_waiting(conn, queue).await;
                    return Err(Ended::Shutdown);
                }
            }
        }
    };
    let resume = match verified {
        Ok(resume) => resume,
        Err(why) => {
            progress(shared, &opened);
            door.failures = door.failures.saturating_add(1);
            door.next_try = tokio::time::Instant::now() + door.backoff.delay(door.failures);
            tracing::info!(
                "{}: the opening failed at the acknowledged position: {why}",
                opts.agent
            );
            return Ok(None);
        }
    };
    let boundary = opened.boundary.clone();
    let front = door.begin(opened, &resume, opts.backfill);
    let mut sent = vec![Out::Frame(Box::new(FromClient::Door {
        open: true,
        wall_ms: now_ms(),
        tail: Some(boundary),
    }))];
    sent.extend(outs(front, true));
    if door.target.is_none() {
        sent.push(Out::Frame(Box::new(FromClient::CaughtUp)));
    }
    Ok(Some(sent))
}

async fn relay<I: Invoker>(
    conn: &mut Connection,
    shared: &mut Shared,
    invoker: Arc<I>,
    opts: &ServeOptions,
    shutdown: &mut watch::Receiver<bool>,
) -> Ended {
    let Some(prepared) = shared.prepared.take() else {
        return Ended::Lost("the attempt prepared no hello".to_owned());
    };
    let Prepared {
        ceiling,
        moves,
        feed: feeds,
        side_feed,
        mut opened,
        measured,
    } = prepared;
    // **The feed's door at version 11** (Spec 7.11), in place of the
    // relay's, which then stays closed and is never dialed.
    let mut feed = feeds.then(|| {
        let own = FeedDoor::new(opts.socket.path.clone(), &opts.agent, opts.backoff);
        Feeds::new(own, side_feed)
    });
    // **The server connection's time is not the opening's**: the hello's
    // opening was measured before the handshake and the hello, and its
    // deadline moves forward by what they took, so the reserve the
    // verification gets is what the measurement left it. Only this path
    // needs it: a later opening runs on a live connection, with no
    // handshake between its measurement and its verification.
    if let Some(opened) = &mut opened {
        opened.until += measured.elapsed();
    }
    // **Where this connection's openings replay from** (Spec 7.2): the
    // server's acknowledged position, or a backfill where it holds none.
    shared.resume = match conn.acknowledged.clone() {
        Some(acknowledged) => Resume::Ack(acknowledged),
        None => Resume::Backfill,
    };
    let mut door = Door::closed(
        opts.socket.clone(),
        opts.backoff,
        shared.cursor.clone(),
        opts.entries.clone(),
    );
    // **The replay's frames wait here and go out one at a time**, the
    // connection read and any ask served between each (Spec 7.2), so an ask
    // never waits behind a whole step, which on a slow link could outlast
    // the admission `show`'s deadline. Its answer waits behind at most the
    // large frame being written and the one more this loop had in hand,
    // since no ask is read while a send waits (`client::FrameSender`). The
    // frame that ends the replay is the last one queued.
    let mut outbox: VecDeque<Out> = VecDeque::new();
    // **A closed door's hello has no replay**: the server takes `caught_up`
    // as sent, and the door is redialed on the backoff.
    let mut replaying = false;
    // **The hello's verification runs beside the connection**: the server's
    // admission `show` and its deadline start at admission, so the
    // connection is read meanwhile and that `show` is served under the
    // replay's rule, the boundary being measured already; ordinary asks
    // wait for the replay as ever. The task ends with the connection.
    let mut verifying: Option<Verifying> = None;
    match opened {
        Some(mut opened) => {
            let socket = opts.socket.clone();
            let resume = shared.resume.clone();
            verifying = Some(Verifying(tokio::spawn(async move {
                let verified = verify(&socket, &mut opened, &resume).await;
                (opened, verified)
            })));
            replaying = true;
        }
        None => door.close(false),
    }
    let mut queue = Asks::new(moves, opts.slot.replay.clone(), opts.replay_waits);
    // **`trace_full` goes beside the slot** (Spec 7.11), on a connection
    // whose hello stated `feed`.
    let _trace_full = match (feeds, conn.sender()) {
        (true, Some(tx)) => {
            let (asks, worker) = trace_full_worker(invoker.clone(), tx);
            queue.trace_full = Some(asks);
            Some(worker)
        }
        _ => None,
    };
    let mut in_flight = futures::stream::FuturesUnordered::new();
    // Whether a waiting ask's hold behind a detached process was logged.
    let mut held_logged = false;
    // **An opening on the live connection serves its own `show` first,
    // and holds every ordinary ask until that `show` is landed** (Spec
    // 7.2), **at the hello as at every opening**, since the hello is an
    // admission and its `show` is owed whatever the door's state: where the
    // ceiling grants `show`, ordinary asks wait from the hello or the
    // opening until **the server reports that `show` landed**. A local send
    // of the answer is not that: the frame is only queued, and the listener
    // may still fail to land it and close `store_unavailable`, so a release
    // there would be a clock in disguise. **The hold runs on no clock of
    // admin-con's**: the server always asks after a door frame where the
    // ceiling grants `show`, and if it does not, or the `show` faults,
    // answers anything but a state, or does not land, no `landed` comes and
    // its own deadline or refusal closes the connection, which ends the
    // hold.
    let mut opening_show = owes_show(&ceiling);
    // **Every `show` the server asked and this served under the hold**,
    // the landing of any of which releases it (Spec 7.2). Each was invoked
    // after the opening's boundary, so each is the opening's `show` in the
    // hold's sense: a close's `show` or re-ask met while the opening was
    // measured is queued, served under the hold ahead of the opening's own,
    // and the server reports no landing of it (Codex on #113). Kept for
    // its first alone, the hold would wait on that landing for the
    // connection's life.
    let mut held_shows: Vec<u64> = Vec::new();
    loop {
        if *shutdown.borrow_and_update() {
            decline_waiting(conn, &mut queue).await;
            return Ended::Shutdown;
        }
        // Only a held `show`'s landing releases the hold; any other is
        // ignored.
        for id in queue.landed.drain(..) {
            if held_shows.contains(&id) {
                held_shows.clear();
                opening_show = false;
            }
        }
        for frame in queue.feed.drain(..) {
            take_feed_word(feed.as_mut(), frame, &opts.agent);
        }
        // Only a `show` the server asked is served while this holds.
        let restricted = replaying || opening_show;
        // **A verb, one at a time, its answer placed at the invocation**
        // (Spec 7.2): drain the door to the relay's heartbeat, invoke with
        // the door unread, emit the answer, then read on. A second ask
        // waits its turn in arrival order; `VERBS_IN_FLIGHT` is the rule's
        // one number.
        while in_flight.len() < VERBS_IN_FLIGHT
            && queue.servable(restricted)
            && let Ok(permit) = opts.slot.permit.clone().try_acquire_owned()
            && let Some(ask) = queue.next(restricted)
        {
            if opening_show && ask.served_during_the_replay() {
                held_shows.push(ask.id);
            }
            // **During the replay only a `show` the server asked is served,
            // at once and with no drain** (Spec 7.2): the admission's held
            // behind a long backfill would miss its deadline. Its snapshot
            // is taken after the boundary and every live event written
            // before its invocation is relayed after its answer, in order,
            // so the row may briefly read older than the snapshot but
            // converges to it.
            // Every other ask waits for `caught_up` and takes the drain: a
            // record appended after the boundary is live and merely unread,
            // and an ordinary verb answered ahead of it would invert around
            // a person's load or stop.
            //
            // **A verb counts as started only once its invocation begins**
            // (Spec 7.2): one taken from the queue and still draining is
            // answered `not_started` at a stop, so the drain races the stop.
            // Dropping the drain is safe: the door's read is cancel-safe and
            // the connection's writer takes a frame whole or not at all.
            if !restricted {
                let stopped = tokio::select! {
                    biased;
                    _ = shutdown.changed() => true,
                    drained = async {
                        match &mut feed {
                            Some(feed) => drain_feed(conn, &mut feed.own, opts.drain_bound).await,
                            None => drain(conn, &mut door, shared, opts.drain_bound).await,
                        }
                    } => match drained {
                        Ok(()) => false,
                        Err(end) => return end,
                    },
                };
                if stopped || *shutdown.borrow() {
                    drop(permit);
                    decline(conn, &ask).await;
                    decline_waiting(conn, &mut queue).await;
                    return Ended::Shutdown;
                }
            }
            let agent = opts.agent.clone();
            let bound = bound_of(&ask.kind, opts.verb_bound, opts.check_bound);
            let stop = shutdown.clone();
            let invoker = invoker.clone();
            let slot = opts.slot.clone();
            in_flight.push(Box::pin(async move {
                // **The stop is checked as the invocation's first act**, so
                // a verb pushed but not yet polled when the stop came, by
                // the select below or by the grace's loop, never begins:
                // only a verb whose run began is waited for.
                if *stop.borrow() {
                    drop(permit);
                    return (
                        ask.id,
                        ask.verb.clone(),
                        Invocation::NotStarted(ask.verb),
                        bound,
                    );
                }
                // **The invocation runs to its end in a task of its own,
                // which holds the slot until then** (Spec 7.2): at the bound
                // the answer is `unknown` and the task runs on, the slot
                // still held, so no verb runs beside it on this connection
                // or the next.
                *slot.running.lock().unwrap() = Some(ask.verb.clone());
                let verb = ask.verb.clone();
                let task = tokio::spawn({
                    let verb = ask.verb.clone();
                    let principal = ask.principal.clone();
                    let slot = slot.clone();
                    let kind = ask.kind;
                    async move {
                        let ran = match kind {
                            AskKind::Verb => {
                                invoker.run(&agent, &verb, &principal).await.map(Done::Verb)
                            }
                            // **A name or a cap goes by name** (Spec 7.12); an
                            // install naming neither lays `default` as before.
                            AskKind::InstallLoop {
                                sha256,
                                bytes,
                                name: None,
                                max_decodes: None,
                            } => invoker
                                .install_loop(&agent, &sha256, &bytes, &principal)
                                .await
                                .map(Done::Verb),
                            AskKind::InstallLoop {
                                sha256,
                                bytes,
                                name,
                                max_decodes,
                            } => invoker
                                .install_named_loop(
                                    &agent,
                                    name.as_deref().unwrap_or(admin_service::DEFAULT_LOOP),
                                    max_decodes,
                                    &sha256,
                                    &bytes,
                                    &principal,
                                )
                                .await
                                .map(Done::Verb),
                            AskKind::ReadLoop { name: None } => {
                                invoker.read_loop(&agent, &principal).await.map(Done::Loop)
                            }
                            AskKind::ReadLoop { name: Some(name) } => invoker
                                .read_named_loop(&agent, &name, &principal)
                                .await
                                .map(Done::Loop),
                            AskKind::ListLoops => invoker
                                .list_loops(&agent, &principal)
                                .await
                                .map(Done::Loops),
                            AskKind::RemoveLoop { name } => invoker
                                .remove_loop(&agent, &name, &principal)
                                .await
                                .map(Done::Verb),
                            AskKind::SetConversation {
                                channel,
                                conversation,
                            } => invoker
                                .set_conversation(
                                    &agent,
                                    channel,
                                    conversation.as_deref(),
                                    &principal,
                                )
                                .await
                                .map(Done::Verb),
                            AskKind::KeepSavePoints(Some(asked)) => invoker
                                .keep_save_points(&agent, &asked, &principal)
                                .await
                                .map(Done::Verb),
                            // Judged here, since no ask of the service can
                            // say none or two (the contract's section 8.22).
                            AskKind::KeepSavePoints(None) => Err(VerbFault {
                                kind: VerbFault::NOT_STARTED.into(),
                                message: format!(
                                    "exactly one of keep, mark and unmark is asked; {KEEP_SAVE_POINTS} was not asked and did not run"
                                ),
                            }),
                            AskKind::GateRequest => invoker
                                .gate_request(&agent, &principal)
                                .await
                                .map(Done::Verb),
                            AskKind::GateAdopt { sha256, bytes } => invoker
                                .gate_adopt(&agent, &sha256, &bytes, &principal)
                                .await
                                .map(Done::Verb),
                            // **Named `seed` to the server**, the server's line
                            // for the prompt, though a service of version 8 runs
                            // it on `install-state` and its `ran` names that line
                            // (the contract's section 8.16). The answer's object
                            // is carried untouched.
                            AskKind::InstallPrompt {
                                sha256,
                                bytes,
                                moves,
                            } => invoker
                                .install_prompt(&agent, &sha256, &bytes, moves, &principal)
                                .await
                                .map(|mut outcome| {
                                    outcome.verb = SEED.to_owned();
                                    Done::Verb(outcome)
                                }),
                            AskKind::ReadPrompt => invoker
                                .read_prompt(&agent, &principal)
                                .await
                                .map(Done::Prompt),
                            AskKind::SavePoints => invoker
                                .save_points(&agent, &principal)
                                .await
                                .map(Done::Verb),
                            AskKind::RestoreNamed { save_point } => invoker
                                .restore_named(&agent, &save_point, &principal)
                                .await
                                .map(Done::Verb),
                            AskKind::CheckModel => invoker
                                .check_model(&agent, &principal)
                                .await
                                .map(Done::Verb),
                            AskKind::SeedState { sha256, bytes } => invoker
                                .seed_state(&agent, &sha256, &bytes, &principal)
                                .await
                                .map(Done::Verb),
                            AskKind::LaySchema(lay) => invoker
                                .lay_schema(&agent, &lay, &principal)
                                .await
                                .map(Done::Verb),
                            AskKind::InstallState { sha256, bytes } => invoker
                                .install_state(&agent, &sha256, &bytes, &principal)
                                .await
                                .map(Done::Verb),
                            AskKind::HeldTurn { answer, run, turn } => invoker
                                .held_turn(&agent, answer, &run, &turn, &principal)
                                .await
                                .map(Done::Verb),
                            AskKind::InstallTables { sha256, bytes } => invoker
                                .install_tables(&agent, &sha256, &bytes, &principal)
                                .await
                                .map(Done::Verb),
                            // The one replay's permit goes with `held`, once
                            // its run has ended.
                            AskKind::Replay(held) => invoker
                                .replay(&agent, &held.named, &held.bytes, &principal)
                                .await
                                .map(Done::Verb),
                            AskKind::EndFork => invoker
                                .end_fork(&agent, &principal)
                                .await
                                .map(Done::Verb),
                        };
                        *slot.running.lock().unwrap() = None;
                        drop(permit);
                        ran
                    }
                });
                let outcome = match tokio::time::timeout(bound, task).await {
                    Ok(Ok(ran)) => Some(ran),
                    Ok(Err(e)) => Some(Err(VerbFault {
                        kind: VerbFault::FAULT.into(),
                        message: format!("the invocation's task ended without an answer: {e}"),
                    })),
                    Err(_) => None,
                };
                (ask.id, verb, Invocation::Ran(outcome), bound)
            }));
        }
        // **An ask held behind a process an earlier invocation left running
        // is logged once, with that verb's name**: on a fresh connection it
        // can be the admission's `show`, and an operator reading admissions
        // that keep closing `admission_incomplete` reads why here.
        let held = in_flight.is_empty() && queue.servable(restricted) && !opts.slot.free();
        if held && !held_logged {
            let running = opts.slot.running.lock().unwrap().clone();
            tracing::warn!(
                "{}: an ask waits for the invocation slot, held by {} still running past its bound",
                opts.agent,
                running.as_deref().unwrap_or("a verb")
            );
        }
        held_logged = held;
        if !in_flight.is_empty() {
            // **What the server stored is reported while the verb runs**
            // (Spec 7.11): a `taken` relays nothing, so the order of the
            // trace and the answer holds, and the service's buffer is freed
            // for the leave of an `unload` in flight.
            if let Some(feed) = &mut feed
                && feed.taken_due()
            {
                let frames = feed.settle_taken().await;
                if let Err(end) = send_frames(conn, frames).await {
                    return end;
                }
                continue;
            }
            // The connection is still read, so asks queue and a refusal is
            // seen; the door is not, so nothing written during the
            // invocation is emitted ahead of its answer.
            tokio::select! {
                Some((id, verb, outcome, bound)) = in_flight.next() => {
                    if let Err(why) = conn.send(answer(id, &verb, outcome, bound)).await {
                        return Ended::Lost(why);
                    }
                }
                incoming = hear(conn, queue.replay_by()) => {
                    if let Some(end) = handle(incoming, conn, &mut queue, &ceiling, &opts.agent, &opts.transfers).await {
                        return end;
                    }
                }
                _ = shutdown.changed() => {
                    decline_waiting(conn, &mut queue).await;
                    // **The stop waits for the verb in flight within its
                    // grace** (Spec 8), its answer still going out in order;
                    // the process it started is waited for until reaped by
                    // the orderly stop after the link closes. **The link is
                    // read meanwhile**, and what the server stored goes to
                    // the service as before: under `hold` with a full buffer
                    // an `unload` in flight ends only once it is freed.
                    let finished = tokio::time::timeout(opts.stop_grace, async {
                        loop {
                            for frame in queue.feed.drain(..) {
                                take_feed_word(feed.as_mut(), frame, &opts.agent);
                            }
                            if let Some(feed) = &mut feed
                                && feed.taken_due()
                            {
                                let frames = feed.settle_taken().await;
                                if send_frames(conn, frames).await.is_err() {
                                    return;
                                }
                            }
                            tokio::select! {
                                ended = in_flight.next() => {
                                    let Some((id, verb, outcome, bound)) = ended else {
                                        return;
                                    };
                                    if conn.send(answer(id, &verb, outcome, bound)).await.is_err() {
                                        return;
                                    }
                                }
                                incoming = hear(conn, queue.replay_by()) => {
                                    let incoming = match incoming {
                                        Some(incoming) => match begin_nothing(incoming, conn).await {
                                            Some(incoming) => Some(incoming),
                                            None => continue,
                                        },
                                        // A replay's next part is late, for `handle` to say.
                                        None => None,
                                    };
                                    if handle(incoming, conn, &mut queue, &ceiling, &opts.agent, &opts.transfers)
                                        .await
                                        .is_some()
                                    {
                                        return;
                                    }
                                    // An ask that comes now is not begun.
                                    decline_waiting(conn, &mut queue).await;
                                }
                            }
                        }
                    })
                    .await;
                    if finished.is_err() {
                        tracing::warn!("the verb in flight did not finish within the grace");
                    }
                    return Ended::Shutdown;
                }
            }
            continue;
        }
        // **The replay first**, from the resume point through the boundary,
        // each event marked replayed; then the frame that ends it.
        if replaying {
            // **The connection is read before every frame, the first
            // included**, so a `show` the server asked is served before the
            // next frame, and the server's acknowledgements never back up
            // behind the replay.
            if let Some(end) =
                take_incoming(conn, &mut queue, &ceiling, &opts.agent, &opts.transfers).await
            {
                return end;
            }
            if queue.servable(replaying) && opts.slot.free() {
                continue;
            }
            // The hello's verification, its connection read meanwhile.
            if let Some(pending) = &mut verifying {
                tokio::select! {
                    verified = &mut pending.0 => {
                        verifying = None;
                        match verified {
                            Ok((opened, Ok(resume))) => {
                                let front = door.begin(opened, &resume, opts.backfill);
                                outbox.extend(outs(front, true));
                                if door.target.is_none() {
                                    outbox.push_back(Out::Frame(Box::new(FromClient::CaughtUp)));
                                }
                            }
                            // The hello reported the door open; it closes
                            // before anything is behind it.
                            failed => {
                                let why = match failed {
                                    Ok((opened, Err(why))) => {
                                        progress(shared, &opened);
                                        why
                                    }
                                    Err(e) => format!("the verification's task ended: {e}"),
                                    Ok((_, Ok(_))) => unreachable!("matched above"),
                                };
                                tracing::info!(
                                    "{}: the opening failed at the acknowledged position: {why}",
                                    opts.agent
                                );
                                door.close(false);
                                outbox.push_back(Out::Frame(Box::new(FromClient::Door {
                                    open: false,
                                    wall_ms: now_ms(),
                                    tail: None,
                                })));
                            }
                        }
                    }
                    incoming = hear(conn, queue.replay_by()) => {
                        if let Some(end) = handle(incoming, conn, &mut queue, &ceiling, &opts.agent, &opts.transfers).await {
                            return end;
                        }
                    }
                    _ = shutdown.changed() => {
                        decline_waiting(conn, &mut queue).await;
                        return Ended::Shutdown;
                    }
                }
                continue;
            }
            if let Some(out) = outbox.pop_front() {
                let Some(frame) = frame_out(out, &mut shared.seq) else {
                    continue;
                };
                let ends_the_replay = matches!(
                    frame,
                    FromClient::CaughtUp | FromClient::Door { open: false, .. }
                );
                if let Err(why) = conn.send(frame.clone()).await {
                    return Ended::Lost(why);
                }
                sent(shared, &frame);
                if ends_the_replay {
                    replaying = false;
                }
                continue;
            }
            // **The opening's second read**, where what the opening read
            // did not hold the span: the door is read toward its boundary,
            // the connection and the stop still heard.
            tokio::select! {
                step = door.read() => outbox.extend(step_outs(step)),
                incoming = hear(conn, queue.replay_by()) => {
                    if let Some(end) = handle(incoming, conn, &mut queue, &ceiling, &opts.agent, &opts.transfers).await {
                        return end;
                    }
                }
                _ = shutdown.changed() => {
                    decline_waiting(conn, &mut queue).await;
                    return Ended::Shutdown;
                }
            }
            continue;
        }
        // Anything queued past the replay's end is live and goes out first.
        if !outbox.is_empty() {
            let queued: Vec<Out> = outbox.drain(..).collect();
            if let Err(end) = send_outs(conn, shared, queued).await {
                return end;
            }
            continue;
        }
        // **Live**: the door, an ask, the stop, the slot freed by a
        // timed-out verb's process ending while an ask or an opening waits
        // for it, or the door's next opening, taken only while nothing is
        // in flight or waiting to start.
        // **No new opening while an opening's hold stands**: the hold
        // resolves first, its `show` answered or the connection ended, so a
        // `show` from an earlier opening never clears a later one's hold.
        let opening_due = feed.is_none()
            && !door.open
            && !opening_show
            && opts.slot.free()
            && !queue.servable(restricted);
        let next_try = door.next_try;
        // **The feed's own sends go out between reads** (Spec 7.11): its
        // `feed_ask`, and the `from` and `taken` the server's word owes the
        // connection, never inside a read that a select may drop.
        if let Some(feed) = &mut feed {
            if let Err(end) = send_frames(conn, feed.asks()).await {
                return end;
            }
            if feed.settle_due() {
                let frames = feed.settle().await;
                if let Err(end) = send_frames(conn, frames).await {
                    return end;
                }
                continue;
            }
        }
        let feed_open = feed.as_ref().is_some_and(Feeds::is_open);
        let feed_due = feed.as_ref().and_then(Feeds::next_try);
        let feed_try = feed_due.unwrap_or(next_try);
        tokio::select! {
            _ = shutdown.changed() => {
                decline_waiting(conn, &mut queue).await;
                return Ended::Shutdown;
            }
            // The slot freed by a timed-out verb's process ending wakes an
            // ask waiting for it, and a closed door's opening owed after it.
            () = opts.slot.freed(), if !opts.slot.free() && (queue.servable(restricted) || !door.open) => {}
            step = door.read(), if door.open => {
                if let Err(end) = send_outs(conn, shared, step_outs(step)).await {
                    return end;
                }
            }
            frames = async { feed.as_mut().expect("the feed's door").read().await }, if feed_open => {
                if let Err(end) = send_frames(conn, frames).await {
                    return end;
                }
            }
            () = tokio::time::sleep_until(feed_try), if feed_due.is_some() => {
                let frames = feed.as_mut().expect("the feed's door").open().await;
                if let Err(end) = send_frames(conn, frames).await {
                    return end;
                }
            }
            () = tokio::time::sleep_until(next_try), if opening_due => {
                match take_opening(conn, &mut door, shared, &mut queue, &ceiling, opts, shutdown).await {
                    Ok(Some(queued)) => {
                        outbox.extend(queued);
                        replaying = true;
                        opening_show = owes_show(&ceiling);
                    }
                    Ok(None) => {}
                    Err(end) => return end,
                }
            }
            incoming = hear(conn, queue.replay_by()) => {
                if let Some(end) = handle(incoming, conn, &mut queue, &ceiling, &opts.agent, &opts.transfers).await {
                    return end;
                }
            }
        }
    }
}

/// The hello's verification, a task the connection's loop waits on beside
/// its reads; aborted where the connection ends first.
struct Verifying(tokio::task::JoinHandle<(Opened, Result<Resume, String>)>);

impl Drop for Verifying {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// **Whether an admission or an opening owes a `show`, and so holds
/// ordinary asks until the server reports it landed**: where the ceiling
/// grants it. The one place the hold is decided, at the hello and at every
/// opening.
fn owes_show(ceiling: &BTreeSet<String>) -> bool {
    ceiling.contains("show")
}

/// How an invocation ended: it ran, answering admin's object or passing
/// its bound, or it was declined before its run began because a stop came.
enum Invocation {
    /// The invocation's answer or fault, or `None` where it passed its
    /// bound and runs on.
    Ran(Option<Result<Done, VerbFault>>),
    NotStarted(String),
}

/// What an invocation answered: admin's outcome for a verb or an install,
/// or what a read found.
enum Done {
    Verb(VerbOutcome),
    Loop(service_invoker::LoopRead),
    Loops(service_invoker::LoopsRead),
    Prompt(service_invoker::PromptRead),
}

/// **The frame for an ask's fault, by its verb** (Spec 7.4): a loop's read
/// in a `loop` frame, a prompt's read in a `prompt` frame, every other
/// ask's in a `verb` frame.
fn fault_frame(id: u64, verb: &str, fault: VerbFault) -> FromClient {
    if verb == READ_LOOP {
        FromClient::Loop {
            id,
            laid: None,
            none: false,
            loops: None,
            outcome: None,
            error: Some(fault),
        }
    } else if verb == READ_PROMPT {
        FromClient::Prompt {
            id,
            kept: None,
            none: false,
            unkept: None,
            unknown: None,
            outcome: None,
            error: Some(fault),
        }
    } else {
        FromClient::Verb {
            id,
            outcome: None,
            error: Some(fault),
        }
    }
}

/// The answer frame for an invocation, or the typed reason it has none.
/// **A verb that passed its bound answers `unknown`**: the invocation was
/// ended, and whether admin acted before it was is not known here. **A verb
/// declined before its run began answers `not_started`.**
fn answer(id: u64, verb: &str, invocation: Invocation, bound: Duration) -> FromClient {
    use service_invoker::{LoopRead, LoopsRead, PromptRead};
    match invocation {
        Invocation::NotStarted(verb) => not_started(id, &verb),
        Invocation::Ran(Some(Ok(Done::Verb(outcome)))) => FromClient::Verb {
            id,
            outcome: Some(outcome),
            error: None,
        },
        Invocation::Ran(Some(Ok(Done::Loop(read)))) => {
            let (laid, none, outcome) = match read {
                LoopRead::Laid {
                    sha256,
                    laid,
                    bytes,
                    name,
                    max_decodes,
                } => (
                    Some(LaidLoop {
                        sha256,
                        laid,
                        bytes: WireBytes::of(&bytes),
                        name,
                        max_decodes,
                    }),
                    false,
                    None,
                ),
                LoopRead::None => (None, true, None),
                LoopRead::Refused(outcome) => (None, false, Some(outcome)),
            };
            FromClient::Loop {
                id,
                laid,
                none,
                loops: None,
                outcome,
                error: None,
            }
        }
        Invocation::Ran(Some(Ok(Done::Loops(read)))) => {
            let (loops, outcome) = match read {
                LoopsRead::Listed(loops) => (Some(loops), None),
                LoopsRead::Refused(outcome) => (None, Some(outcome)),
            };
            FromClient::Loop {
                id,
                laid: None,
                none: false,
                loops,
                outcome,
                error: None,
            }
        }
        Invocation::Ran(Some(Ok(Done::Prompt(read)))) => {
            let mut frame = FromClient::Prompt {
                id,
                kept: None,
                none: false,
                unkept: None,
                unknown: None,
                outcome: None,
                error: None,
            };
            if let FromClient::Prompt {
                kept,
                none,
                unkept,
                unknown,
                outcome,
                ..
            } = &mut frame
            {
                match read {
                    PromptRead::Kept {
                        sha256,
                        save_point,
                        bytes,
                    } => {
                        *kept = Some(Box::new(KeptPrompt {
                            sha256,
                            save_point,
                            bytes: WireBytes::of(&bytes),
                        }));
                    }
                    PromptRead::None => *none = true,
                    PromptRead::Unkept { sha256, save_point } => {
                        *unkept = Some(Box::new(UnkeptPrompt { sha256, save_point }));
                    }
                    PromptRead::Unknown { save_point } => {
                        *unknown = Some(Box::new(UnknownPrompt { save_point }));
                    }
                    PromptRead::Refused(refusal) => *outcome = Some(refusal),
                }
            }
            frame
        }
        Invocation::Ran(Some(Err(fault))) => fault_frame(id, verb, fault),
        Invocation::Ran(None) => fault_frame(
            id,
            verb,
            VerbFault {
                kind: VerbFault::UNKNOWN.into(),
                message: format!(
                    "the invocation passed its {bound:?} bound and runs on; whether the verb took effect is unknown until the next show"
                ),
            },
        ),
    }
}

/// **Asks still waiting at shutdown are answered `not_started`**, while
/// the link still stands and before a verb in flight gets its grace: none
/// was invoked, so its caller is told it definitely did not run and may be
/// asked again, which a verb lost with the link, whose outcome is unknown,
/// cannot be (Spec 7.2). The whole stop stays under `serve`'s one grace.
async fn decline_waiting(conn: &Connection, queue: &mut Asks) {
    if let Some(collecting) = queue.collecting.take()
        && conn
            .send(not_started(collecting.id, collecting.line().word()))
            .await
            .is_err()
    {
        return;
    }
    for ask in queue.waiting.drain(..) {
        if conn.send(not_started(ask.id, &ask.verb)).await.is_err() {
            return;
        }
    }
}

/// One ask taken from the queue and not yet invoked when the stop came,
/// answered as the waiting ones are.
async fn decline(conn: &Connection, ask: &Ask) {
    let _ = conn.send(not_started(ask.id, &ask.verb)).await;
}

/// **An ask that would begin at once, met by a stop** that waits for a verb:
/// a `trace_full` goes to its worker and a transfer to its task without a
/// place in the queue, so neither is among those that [`decline_waiting`]
/// answers. Each is answered here and not begun. Every other frame is given
/// back, for [`handle`] to take.
async fn begin_nothing(incoming: Incoming, conn: &Connection) -> Option<Incoming> {
    let answer = match incoming {
        Incoming::Frame(ToClient::TraceFull { id, .. }) => FromClient::TraceFull {
            id,
            answer: None,
            refused: None,
            error: Some(VerbFault {
                kind: VerbFault::NOT_STARTED.into(),
                message: "admin-con is stopping; trace_full was not asked".to_owned(),
            }),
        },
        Incoming::Frame(ToClient::Transfer { transfer, .. }) => FromClient::TransferDone {
            transfer,
            outcome: "failed".to_owned(),
            reason: Some("admin-con is stopping; the transfer was not begun".to_owned()),
            files: Vec::new(),
        },
        other => return Some(other),
    };
    // A connection that is gone is the next read's to say.
    let _ = conn.send(answer).await;
    None
}

/// The `not_started` frame for an ask never invoked.
fn not_started(id: u64, verb: &str) -> FromClient {
    fault_frame(
        id,
        verb,
        VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message: format!("admin-con stopped before {verb} was invoked; it did not run"),
        },
    )
}

/// **The drain before a verb** (Spec 7.2): every record the file held when
/// the drain began is emitted ahead of the answer, so an unread older event
/// cannot follow a newer answer. **The measure is the relay's heartbeat**,
/// by the contract's rule that a reader bounding an act of its own places
/// it by the trace's own events, never by the length alone: the header's
/// length is a lower bound read once per request, and a boundary
/// mid-stream would need a new request, which replaces the live stream. A
/// heartbeat dated at or after the drain's start says everything written
/// before it was sent, so the door is read until one comes. A heartbeat
/// already in flight, dated before, says nothing of what was written
/// since. **Where none comes within `bound`**,
/// as under a writer that never idles, the verb is invoked anyway: what is
/// unread then is read after the answer and ordered behind it. The
/// inversion that matters, an unload written before a `show`'s snapshot and
/// relayed after its answer, cannot pass through this gap, since an unload
/// holds the box's invocation lock for its whole run and a `show` meeting
/// it answers `InTransition`, which claims no state; a turn's event ordered
/// behind the answer is a transient the next event corrects. With the door
/// closed there is nothing to drain.
async fn drain(
    conn: &Connection,
    door: &mut Door,
    shared: &mut Shared,
    bound: Duration,
) -> Result<(), Ended> {
    let since = now_ms();
    let until = tokio::time::Instant::now() + bound;
    while door.open {
        // The door's read is cancel-safe, so the bound drops nothing.
        let Ok(step) = tokio::time::timeout_at(until, door.read()).await else {
            tracing::warn!(
                "no heartbeat from the trace relay within {bound:?} of the drain's start; the verb is invoked with what was read"
            );
            return Ok(());
        };
        send_outs(conn, shared, step_outs(step)).await?;
        if door.heartbeat.is_some_and(|at| at >= since) {
            return Ok(());
        }
    }
    Ok(())
}

/// **The drain before a verb at version 11** (Spec 7.11): the feed is read
/// until the service's `idle` names the line after the last relayed, within
/// `bound`; past it the verb is invoked anyway, and what is relayed after is
/// read after the answer. **An `idle` read before the drain's start says
/// nothing of what the service wrote since**, as a heartbeat dated before
/// it says nothing at version 10: what the socket already holds is read
/// first, without waiting, and only then is the last `idle` trusted, since
/// a line read clears it.
async fn drain_feed(
    conn: &Connection,
    feed: &mut impl FeedSource,
    bound: Duration,
) -> Result<(), Ended> {
    // **The bound covers the whole drain**, its first step too: a socket
    // that never runs dry (a backlog after a reconnection, a worker
    // writing faster than the link) would otherwise hold the verb past
    // it. A read that is always ready never lets `timeout_at` see its
    // deadline, so each loop checks it itself.
    let until = tokio::time::Instant::now() + bound;
    // **A `from` the server's word owes goes before the drain reads**
    // (Spec 7.11): an `idle` read before it is sent would be relayed though
    // the service wrote it before reading the `from`, and the server would
    // let a skip stand on it. Sent, its mark holds every such `idle` back.
    if feed.settle_due() {
        let frames = feed.settle().await;
        send_frames(conn, frames).await?;
    }
    // The feed's read is cancel-safe, so a read that would wait drops
    // nothing.
    while feed.is_open()
        && let Some(frames) = futures::FutureExt::now_or_never(feed.read())
    {
        send_frames(conn, frames).await?;
        if tokio::time::Instant::now() >= until {
            tracing::warn!("{}", feed.drain_note(bound));
            return Ok(());
        }
    }
    while !feed.caught() {
        if tokio::time::Instant::now() >= until {
            tracing::warn!("{}", feed.drain_note(bound));
            return Ok(());
        }
        // The feed's read is cancel-safe, so the bound drops nothing.
        let Ok(frames) = tokio::time::timeout_at(until, feed.read()).await else {
            tracing::warn!("{}", feed.drain_note(bound));
            return Ok(());
        };
        send_frames(conn, frames).await?;
    }
    Ok(())
}

/// Send the feed's frames in order.
async fn send_frames(conn: &Connection, frames: Vec<FromClient>) -> Result<(), Ended> {
    for frame in frames {
        conn.send(frame).await.map_err(Ended::Lost)?;
    }
    Ok(())
}

/// **The server's word on the feed**, given to the feed's door; on a
/// connection whose hello stated no `feed` it is the server's defect,
/// logged and dropped.
fn take_feed_word(feed: Option<&mut Feeds>, frame: ToClient, agent: &str) {
    let Some(feed) = feed else {
        tracing::warn!(
            "{agent}: the server sent {} to a connection whose hello stated no feed; dropped",
            client::to_client_name(&frame)
        );
        return;
    };
    // **A number 0 is the server's defect**, logged and dropped: lines are
    // numbered from 1, and the contract refuses a `from` of 0.
    if let ToClient::FeedNext { next: 0, .. }
    | ToClient::FeedFrom { n: 0, .. }
    | ToClient::FeedStored { n: 0, .. } = &frame
    {
        tracing::warn!(
            "{agent}: the server sent {} naming line 0; dropped",
            client::to_client_name(&frame)
        );
        return;
    }
    match frame {
        ToClient::FeedNext {
            instance,
            next,
            side,
        } => match feed.named(side) {
            Some(door) => door.name(instance, next),
            None => tracing::warn!(
                "{agent}: the server sent feed_next of a side feed to a connection whose hello stated no side_feed; dropped"
            ),
        },
        ToClient::FeedFrom { instance, n } => feed.of(&instance).ask_again(instance, n),
        ToClient::FeedStored { instance, n } => feed.of(&instance).stored(instance, n),
        _ => {}
    }
}

/// Read whatever the server has sent without waiting, during the replay.
async fn take_incoming(
    conn: &mut Connection,
    queue: &mut Asks,
    ceiling: &BTreeSet<String>,
    agent: &str,
    transfers: &crate::link::transfer_box::TransferSlot,
) -> Option<Ended> {
    loop {
        let incoming = tokio::select! {
            biased;
            incoming = hear(conn, queue.replay_by()) => incoming,
            _ = std::future::ready(()) => return None,
        };
        if let Some(end) = handle(incoming, conn, queue, ceiling, agent, transfers).await {
            return Some(end);
        }
    }
}

/// **An ask queued, or answered at once** (Spec 8): outside the ceiling
/// it is the server's own defect, answered with a typed error naming the
/// ceiling, logged, nothing run, the connection kept; past the queue's
/// bound it is `busy`. Every ask on the verb plane passes here, a loop's
/// included.
#[allow(clippy::too_many_arguments)]
async fn admit(
    conn: &Connection,
    queue: &mut Asks,
    ceiling: &BTreeSet<String>,
    agent: &str,
    id: u64,
    verb: String,
    principal: Principal,
    kind: AskKind,
) -> Option<Ended> {
    let fault = if !ceiling.contains(&verb) {
        tracing::error!(
            "{agent}: the server asked {verb}, outside the declared ceiling; answered and not run"
        );
        Some(VerbFault {
            kind: VerbFault::OUTSIDE_CEILING.into(),
            message: format!(
                "{verb} is outside the ceiling admin-con declared ({})",
                if ceiling.is_empty() {
                    "empty".to_owned()
                } else {
                    ceiling.iter().cloned().collect::<Vec<_>>().join(", ")
                }
            ),
        })
    } else if !(verb == "show" && principal == Principal::Server) && queue.full() {
        // **The bound is on ordinary asks**: a `show` the server asked is
        // never answered `busy`, since it is what completes an admission or
        // an opening and the server asks at most one for each, so the
        // reserve is that one observation ask and never a second queue.
        Some(VerbFault {
            kind: VerbFault::BUSY.into(),
            message: format!("admin-con holds {VERB_QUEUE} asks waiting, its bound"),
        })
    } else {
        None
    };
    match fault {
        Some(fault) => conn
            .send(fault_frame(id, &verb, fault))
            .await
            .err()
            .map(Ended::Lost),
        None => {
            queue.waiting.push_back(Ask {
                id,
                verb,
                principal,
                kind,
            });
            None
        }
    }
}

/// **What the service the grants came from speaks**, read just after them,
/// each a capability word of the hello.
struct Speaks {
    loops: bool,
    gates: bool,
    prompts: bool,
    checks: bool,
    seeds: bool,
    moves: bool,
    holds: bool,
    conversations: bool,
    named: bool,
    feed: bool,
    side_feed: bool,
    replays: bool,
    keeps: bool,
    forks: bool,
}

/// **The capabilities admin-con's hello states** (Spec 8): `close_show`
/// always, `transfer` where the models place stands (Spec 8.3), and a word for
/// each thing [`Speaks`] holds, where the service speaks the version that
/// brought it (Spec 7.4, 7.5; `weaver-link-Spec` section 5.1 for `replay` and
/// section 6 for `keep` and section 8 for `fork`).
fn capabilities(speaks: Speaks, transfer: bool) -> Vec<String> {
    let Speaks {
        loops,
        gates,
        prompts,
        checks,
        seeds,
        moves,
        holds,
        conversations,
        named,
        feed,
        side_feed,
        replays,
        keeps,
        forks,
    } = speaks;
    let mut names = vec![capability::CLOSE_SHOW.to_owned()];
    if transfer {
        names.push(capability::TRANSFER.to_owned());
    }
    if loops {
        names.push(capability::LOOP.to_owned());
    }
    if gates {
        names.push(capability::GATE.to_owned());
    }
    if prompts {
        names.push(capability::PROMPT.to_owned());
    }
    if checks {
        names.push(capability::CHECK.to_owned());
    }
    if seeds {
        names.push(capability::SEED.to_owned());
    }
    if moves {
        names.push(capability::MOVE.to_owned());
    }
    if holds {
        names.push(capability::HOLD.to_owned());
    }
    if conversations {
        names.push(capability::CONVERSATION.to_owned());
    }
    if named {
        names.push(capability::NAMED.to_owned());
    }
    if feed {
        names.push(capability::FEED.to_owned());
    }
    if side_feed {
        names.push(capability::SIDE_FEED.to_owned());
    }
    if replays {
        names.push(capability::REPLAY.to_owned());
        names.push(capability::PLAY_ON.to_owned());
    }
    if keeps {
        names.push(capability::KEEP.to_owned());
    }
    if forks {
        names.push(capability::FORK.to_owned());
    }
    names
}

/// **The connection read, and a replay's next part waited for**: `None` where
/// that wait ends. What has come is taken first, so a part that waited unread
/// behind admin-con's own work is not late.
async fn hear(conn: &mut Connection, by: Option<tokio::time::Instant>) -> Option<Incoming> {
    tokio::select! {
        biased;
        incoming = conn.recv() => Some(incoming),
        () = async {
            match by {
                Some(by) => tokio::time::sleep_until(by).await,
                None => std::future::pending().await,
            }
        } => None,
    }
}

/// A `replay` or a `fork` answered and not run, in its `verb` frame.
async fn no_replay(
    conn: &Connection,
    agent: &str,
    (id, line): (u64, replay::Line),
    kind: &str,
    why: String,
) -> Option<Ended> {
    let verb = line.word();
    tracing::warn!("{agent}: {verb} {id} answered {kind} and not run: {why}");
    let fault = VerbFault {
        kind: kind.into(),
        message: format!("{why}; {verb} did not run"),
    };
    conn.send(fault_frame(id, verb, fault))
        .await
        .err()
        .map(Ended::Lost)
}

/// **A replay's ask judged before any part** (`weaver-link-Spec` section 5.3,
/// step 2): the ceiling, each member, and that admin-con holds no other. It
/// answers `replay_held` with 0, or the `verb` frame.
async fn begin_replay(
    conn: &Connection,
    queue: &mut Asks,
    ceiling: &BTreeSet<String>,
    agent: &str,
    id: u64,
    principal: Principal,
    named: replay::Named,
) -> Option<Ended> {
    let asked = (id, named.line);
    let verb = named.line.word();
    if !ceiling.contains(verb) {
        let why = format!("{verb} is outside the ceiling admin-con declared");
        return no_replay(conn, agent, asked, VerbFault::OUTSIDE_CEILING, why).await;
    }
    if let Err(why) = named.judge() {
        let why = format!("the {verb} frame was malformed: {why}");
        return no_replay(conn, agent, asked, VerbFault::NOT_STARTED, why).await;
    }
    let Ok(one) = queue.replay_one.clone().try_acquire_owned() else {
        let why =
            "admin-con holds another replay or fork, collected, waiting or running".to_owned();
        return no_replay(conn, agent, asked, VerbFault::BUSY, why).await;
    };
    tracing::info!(
        "{agent}: {verb} {id} of run {:?} through turn {} asked: {} bytes of sha256 {}",
        named.source.run,
        named.source.through,
        named.bytes,
        named.sha256
    );
    queue.collecting = Some(Collecting::begin(
        id,
        principal,
        named,
        queue.replay_waits,
        one,
    ));
    conn.send(FromClient::ReplayHeld { id, n: 0 })
        .await
        .err()
        .map(Ended::Lost)
}

/// **A replay's part** (section 5.3, steps 3 and 4). One of no ask that is
/// collected is dropped with no answer: it was on its way when its ask was
/// refused, or is past the last. With the last the ask waits its turn as
/// every verb ask does.
async fn take_part(
    conn: &Connection,
    queue: &mut Asks,
    agent: &str,
    id: u64,
    n: u64,
    bytes: &WireBytes,
) -> Option<Ended> {
    let collecting = queue.collecting.take_if(|c| c.id == id)?;
    let asked = (id, collecting.line());
    let held = match collecting.take(n, bytes) {
        Err(why) => return no_replay(conn, agent, asked, VerbFault::NOT_STARTED, why).await,
        Ok(Taken::More(collecting, held)) => {
            queue.collecting = Some(collecting);
            held
        }
        Ok(Taken::Whole(_)) if queue.full() => {
            let why = format!("admin-con holds {VERB_QUEUE} asks waiting, its bound");
            return no_replay(conn, agent, asked, VerbFault::BUSY, why).await;
        }
        Ok(Taken::Whole(whole)) => {
            queue.waiting.push_back(Ask {
                id: whole.id,
                verb: asked.1.word().to_owned(),
                principal: whole.principal,
                kind: AskKind::Replay(whole.replay),
            });
            whole.parts
        }
    };
    conn.send(FromClient::ReplayHeld { id, n: held })
        .await
        .err()
        .map(Ended::Lost)
}

/// One frame from the server, or the end of the wait for a replay's part.
async fn handle(
    incoming: Option<Incoming>,
    conn: &Connection,
    queue: &mut Asks,
    ceiling: &BTreeSet<String>,
    agent: &str,
    transfers: &crate::link::transfer_box::TransferSlot,
) -> Option<Ended> {
    let Some(incoming) = incoming else {
        let late = queue.collecting.take()?;
        return no_replay(
            conn,
            agent,
            (late.id, late.line()),
            VerbFault::NOT_STARTED,
            late.late(),
        )
        .await;
    };
    match incoming {
        // **A transfer asked** (Spec 8.3): run beside the relay, in a task
        // of its own, its frames on this connection's write path.
        Incoming::Frame(ToClient::Transfer {
            transfer,
            ticket,
            described,
        }) => {
            let Some(tx) = conn.sender() else {
                return Some(Ended::Lost("the connection is closing".to_owned()));
            };
            tracing::info!("{agent}: transfer {transfer} asked");
            transfers.start(tx, transfer, ticket, *described).await;
            None
        }
        Incoming::Frame(ToClient::Ack { .. }) => None,
        // **A `trace_full`, to its worker** (Spec 7.11): never queued behind
        // a verb, at most `TRACE_FULL_WAITING` waiting, and on a connection
        // that stated no feed answered and never asked.
        Incoming::Frame(ToClient::TraceFull {
            id,
            on_full,
            buffer,
        }) => {
            let fault = |kind: &str, message: String| FromClient::TraceFull {
                id,
                answer: None,
                refused: None,
                error: Some(VerbFault {
                    kind: kind.to_owned(),
                    message,
                }),
            };
            let ask = TraceFullAsk {
                id,
                on_full,
                buffer,
                by: tokio::time::Instant::now() + TRACE_FULL_BOUND,
            };
            let unasked = match &queue.trace_full {
                None => Some(fault(
                    VerbFault::NOT_STARTED,
                    "this connection's hello stated no feed; trace_full was not asked".to_owned(),
                )),
                Some(asks) => match asks.try_send(ask) {
                    Ok(()) => None,
                    Err(tokio::sync::mpsc::error::TrySendError::Full(_)) => Some(fault(
                        VerbFault::BUSY,
                        format!(
                            "admin-con holds {TRACE_FULL_WAITING} trace_full asks waiting, its bound; this one was not asked"
                        ),
                    )),
                    Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => Some(fault(
                        VerbFault::NOT_STARTED,
                        "the trace_full worker has ended; this one was not asked".to_owned(),
                    )),
                },
            };
            match unasked {
                Some(frame) => {
                    tracing::warn!("{agent}: trace_full {id} answered and not asked");
                    conn.send(frame).await.err().map(Ended::Lost)
                }
                None => None,
            }
        }
        Incoming::Frame(ToClient::Replay {
            id,
            principal,
            source,
            session,
            go_on,
            elect,
            bytes,
            sha256,
        }) => {
            let named = replay::Named {
                line: replay::Line::Replay,
                source,
                session,
                go_on,
                elect,
                bytes,
                sha256,
            };
            begin_replay(conn, queue, ceiling, agent, id, principal, named).await
        }
        Incoming::Frame(ToClient::Fork {
            id,
            principal,
            source,
            session,
            go_on,
            elect,
            bytes,
            sha256,
        }) => {
            let named = replay::Named {
                line: replay::Line::Fork,
                source,
                session,
                go_on,
                elect,
                bytes,
                sha256,
            };
            begin_replay(conn, queue, ceiling, agent, id, principal, named).await
        }
        Incoming::Frame(ToClient::EndFork { id, principal }) => {
            admit(
                conn,
                queue,
                ceiling,
                agent,
                id,
                END_FORK.to_owned(),
                principal,
                AskKind::EndFork,
            )
            .await
        }
        Incoming::Frame(ToClient::ReplayPart { id, n, bytes }) => {
            take_part(conn, queue, agent, id, n, &bytes).await
        }
        Incoming::Frame(ToClient::Landed { id }) => {
            queue.landed.push(id);
            None
        }
        Incoming::Frame(
            frame @ (ToClient::FeedNext { .. }
            | ToClient::FeedFrom { .. }
            | ToClient::FeedStored { .. }),
        ) => {
            queue.feed.push(frame);
            None
        }
        Incoming::Frame(ToClient::Verb {
            id,
            verb,
            principal,
        }) => {
            // **A loop's, an enrollment's, a prompt's, a schema's or a
            // state's line is asked by its own frame** (Spec 7.4, 7.9): a
            // `verb` frame naming one is the
            // server's defect, answered and not run, since it would reach the
            // service without the bytes or the answer its frame carries.
            // **`list-save-points` and `check-model` are asked in a `verb`
            // frame**, carrying nothing beside their line, and each goes to
            // the service as its own ask; `restore` in a `verb` frame stays
            // the plain verb.
            if [
                INSTALL_LOOP,
                READ_LOOP,
                GATE_REQUEST,
                GATE_ADOPT,
                SEED,
                READ_PROMPT,
                LAY_SCHEMA,
                INSTALL_STATE,
                RELEASE_TURN,
                REFUSE_TURN,
                INSTALL_TABLES,
                REMOVE_LOOP,
                SET_CONVERSATION,
                REPLAY,
                KEEP_SAVE_POINTS,
                FORK,
                END_FORK,
            ]
            .contains(&verb.as_str())
            {
                tracing::error!(
                    "{agent}: the server asked {verb} in a verb frame; answered and not run"
                );
                let fault = VerbFault {
                    kind: VerbFault::NOT_STARTED.into(),
                    message: format!("{verb} is asked by its own frame, never a verb frame"),
                };
                return conn
                    .send(fault_frame(id, "", fault))
                    .await
                    .err()
                    .map(Ended::Lost);
            }
            let kind = match verb.as_str() {
                LIST_SAVE_POINTS => AskKind::SavePoints,
                CHECK_MODEL => AskKind::CheckModel,
                _ => AskKind::Verb,
            };
            admit(conn, queue, ceiling, agent, id, verb, principal, kind).await
        }
        Incoming::Frame(ToClient::InstallLoop {
            id,
            principal,
            sha256,
            bytes,
            name,
            max_decodes,
        }) => {
            // **The bytes are checked against the digest the server named
            // when the frame comes** (Spec 7.4), before the ask is queued:
            // bytes that do not decode or do not match are the server's
            // defect, answered `not_started` and never written to the
            // service. The service checks them again, and so does the
            // invoker before its write.
            let checked = bytes.decode().and_then(|bytes| {
                if crate::link::admin_service::sha256_hex(&bytes) == sha256 {
                    Ok(bytes)
                } else {
                    Err("its bytes are not the digest it names")
                }
            });
            match checked {
                Ok(bytes) => {
                    admit(
                        conn,
                        queue,
                        ceiling,
                        agent,
                        id,
                        INSTALL_LOOP.to_owned(),
                        principal,
                        AskKind::InstallLoop {
                            sha256,
                            bytes,
                            name,
                            max_decodes,
                        },
                    )
                    .await
                }
                Err(why) => {
                    tracing::error!(
                        "{agent}: the server's install_loop was malformed ({why}); answered and not run"
                    );
                    let fault = VerbFault {
                        kind: VerbFault::NOT_STARTED.into(),
                        message: format!(
                            "the install_loop frame was malformed: {why}; install-loop did not run"
                        ),
                    };
                    conn.send(fault_frame(id, INSTALL_LOOP, fault))
                        .await
                        .err()
                        .map(Ended::Lost)
                }
            }
        }
        Incoming::Frame(ToClient::GateRequest { id, principal }) => {
            admit(
                conn,
                queue,
                ceiling,
                agent,
                id,
                GATE_REQUEST.to_owned(),
                principal,
                AskKind::GateRequest,
            )
            .await
        }
        Incoming::Frame(ToClient::GateAdopt {
            id,
            principal,
            sha256,
            bytes,
        }) => {
            // **Checked as an install's bytes are** (Spec 7.4): bytes that
            // do not decode, pass the 65,536 an answer is bound to, or do
            // not match the digest are the server's defect, answered
            // `not_started` and never written to the service.
            let checked = bytes.decode().and_then(|bytes| {
                if !(1..=crate::link::admin_service::GATE_ANSWER_BOUND).contains(&bytes.len()) {
                    Err("its bytes are outside 1 to 65536")
                } else if crate::link::admin_service::sha256_hex(&bytes) == sha256 {
                    Ok(bytes)
                } else {
                    Err("its bytes are not the digest it names")
                }
            });
            match checked {
                Ok(bytes) => {
                    admit(
                        conn,
                        queue,
                        ceiling,
                        agent,
                        id,
                        GATE_ADOPT.to_owned(),
                        principal,
                        AskKind::GateAdopt { sha256, bytes },
                    )
                    .await
                }
                Err(why) => {
                    tracing::error!(
                        "{agent}: the server's gate_adopt was malformed ({why}); answered and not run"
                    );
                    let fault = VerbFault {
                        kind: VerbFault::NOT_STARTED.into(),
                        message: format!(
                            "the gate_adopt frame was malformed: {why}; gate-adopt did not run"
                        ),
                    };
                    conn.send(fault_frame(id, GATE_ADOPT, fault))
                        .await
                        .err()
                        .map(Ended::Lost)
                }
            }
        }
        Incoming::Frame(ToClient::InstallPrompt {
            id,
            principal,
            sha256,
            bytes,
        }) => {
            // **Checked as an install's bytes are** (Spec 7.4): bytes that
            // do not decode, pass the 32,768 a prompt is bound to
            // (`PROMPT_BOUND`), or do not match the digest are the server's
            // defect, answered `not_started` and never written to the
            // service.
            let bound = crate::link::admin_service::PROMPT_BOUND;
            let checked = bytes.decode().map_err(String::from).and_then(|bytes| {
                if !(1..=bound).contains(&bytes.len()) {
                    Err(format!("its bytes are outside 1 to {bound}"))
                } else if crate::link::admin_service::sha256_hex(&bytes) == sha256 {
                    Ok(bytes)
                } else {
                    Err("its bytes are not the digest it names".to_owned())
                }
            });
            match checked {
                // **From version 8 the service runs it on `install-state`**
                // and reads that line's grant (the contract's section
                // 8.16), so the ceiling must carry that line too. The answer
                // still names `seed`, the server's line for the prompt. Below
                // 8 the line is `seed`, which `admit` judges with its own
                // words.
                Ok(_) if queue.prompt_line != SEED && !ceiling.contains(queue.prompt_line) => {
                    let line = queue.prompt_line;
                    tracing::error!(
                        "{agent}: the server asked install_prompt, whose line {line} is outside the declared ceiling; answered and not run"
                    );
                    let fault = VerbFault {
                        kind: VerbFault::OUTSIDE_CEILING.into(),
                        message: format!(
                            "seed, run on {line} at version 8, is outside the ceiling admin-con declared ({})",
                            if ceiling.is_empty() {
                                "empty".to_owned()
                            } else {
                                ceiling.iter().cloned().collect::<Vec<_>>().join(", ")
                            }
                        ),
                    };
                    conn.send(fault_frame(id, SEED, fault))
                        .await
                        .err()
                        .map(Ended::Lost)
                }
                Ok(bytes) => {
                    admit(
                        conn,
                        queue,
                        ceiling,
                        agent,
                        id,
                        SEED.to_owned(),
                        principal,
                        AskKind::InstallPrompt {
                            sha256,
                            bytes,
                            moves: queue.prompt_line == INSTALL_STATE,
                        },
                    )
                    .await
                }
                Err(why) => {
                    tracing::error!(
                        "{agent}: the server's install_prompt was malformed ({why}); answered and not run"
                    );
                    let fault = VerbFault {
                        kind: VerbFault::NOT_STARTED.into(),
                        message: format!(
                            "the install_prompt frame was malformed: {why}; seed did not run"
                        ),
                    };
                    conn.send(fault_frame(id, SEED, fault))
                        .await
                        .err()
                        .map(Ended::Lost)
                }
            }
        }
        Incoming::Frame(ToClient::SeedState {
            id,
            principal,
            sha256,
            bytes,
        }) => {
            // **Checked as the contract has a connector check a seed** (Spec
            // 7.5; the contract's section 8.14): bytes that do not decode,
            // do not match the digest, or are not a frame of the seed's
            // shape and bounds (`admin_service::check_seed`) are the
            // server's defect, answered `not_started` and never written to
            // the service.
            let checked = bytes.decode().map_err(String::from).and_then(|bytes| {
                if crate::link::admin_service::sha256_hex(&bytes) != sha256 {
                    Err("its bytes are not the digest it names".to_owned())
                } else {
                    crate::link::admin_service::check_seed(&bytes).map(|_| bytes)
                }
            });
            match checked {
                Ok(bytes) => {
                    admit(
                        conn,
                        queue,
                        ceiling,
                        agent,
                        id,
                        SEED.to_owned(),
                        principal,
                        AskKind::SeedState { sha256, bytes },
                    )
                    .await
                }
                Err(why) => {
                    tracing::error!(
                        "{agent}: the server's seed_state was malformed ({why}); answered and not run"
                    );
                    let fault = VerbFault {
                        kind: VerbFault::NOT_STARTED.into(),
                        message: format!(
                            "the seed_state frame was malformed: {why}; seed did not run"
                        ),
                    };
                    conn.send(fault_frame(id, SEED, fault))
                        .await
                        .err()
                        .map(Ended::Lost)
                }
            }
        }
        Incoming::Frame(ToClient::LaySchema {
            id,
            principal,
            sha256,
            version,
            origin,
            bytes,
        }) => {
            // **Checked as the contract has a connector check a schema**
            // (Spec 7.5; the contract's section 8.16): bytes that do not
            // decode, do not match the digest, or are not a file the schema
            // grammar admits within its bound, or a version or origin
            // outside their rules (`SchemaLay::judged`), are the server's
            // defect, answered `not_started` and never written to the
            // service.
            let judged = bytes
                .decode()
                .map_err(String::from)
                .and_then(|bytes| SchemaLay::judged(sha256, version, origin, bytes));
            match judged {
                Ok(lay) => {
                    admit(
                        conn,
                        queue,
                        ceiling,
                        agent,
                        id,
                        LAY_SCHEMA.to_owned(),
                        principal,
                        AskKind::LaySchema(lay),
                    )
                    .await
                }
                Err(why) => {
                    tracing::error!(
                        "{agent}: the server's lay_schema was malformed ({why}); answered and not run"
                    );
                    let fault = VerbFault {
                        kind: VerbFault::NOT_STARTED.into(),
                        message: format!(
                            "the lay_schema frame was malformed: {why}; lay-schema did not run"
                        ),
                    };
                    conn.send(fault_frame(id, LAY_SCHEMA, fault))
                        .await
                        .err()
                        .map(Ended::Lost)
                }
            }
        }
        Incoming::Frame(ToClient::InstallState {
            id,
            principal,
            sha256,
            bytes,
        }) => {
            // **Checked as a seed is** (Spec 7.5; the contract's section
            // 8.16, `seed_state` renamed): the digest and the frame's shape
            // and bounds. A table's rows are judged against the laid schema
            // by the server before it sends and by the root program after.
            let checked = bytes.decode().map_err(String::from).and_then(|bytes| {
                if crate::link::admin_service::sha256_hex(&bytes) != sha256 {
                    Err("its bytes are not the digest it names".to_owned())
                } else {
                    crate::link::admin_service::check_seed(&bytes).map(|_| bytes)
                }
            });
            match checked {
                Ok(bytes) => {
                    admit(
                        conn,
                        queue,
                        ceiling,
                        agent,
                        id,
                        INSTALL_STATE.to_owned(),
                        principal,
                        AskKind::InstallState { sha256, bytes },
                    )
                    .await
                }
                Err(why) => {
                    tracing::error!(
                        "{agent}: the server's install_state was malformed ({why}); answered and not run"
                    );
                    let fault = VerbFault {
                        kind: VerbFault::NOT_STARTED.into(),
                        message: format!(
                            "the install_state frame was malformed: {why}; install-state did not run"
                        ),
                    };
                    conn.send(fault_frame(id, INSTALL_STATE, fault))
                        .await
                        .err()
                        .map(Ended::Lost)
                }
            }
        }
        Incoming::Frame(ToClient::HeldTurn {
            id,
            principal,
            answer,
            run,
            turn,
        }) => {
            // **Checked as the contract has the service check them** (its
            // section 8.17): a run or turn outside 1 to 256 bytes, or with a
            // control character, is the server's defect, answered
            // `not_started` and never sent to the service.
            let line = answer.line();
            if admin_service::is_held_id(&run) && admin_service::is_held_id(&turn) {
                admit(
                    conn,
                    queue,
                    ceiling,
                    agent,
                    id,
                    line.to_owned(),
                    principal,
                    AskKind::HeldTurn { answer, run, turn },
                )
                .await
            } else {
                tracing::error!(
                    "{agent}: the server's held_turn was malformed; answered and not run"
                );
                let fault = VerbFault {
                    kind: VerbFault::NOT_STARTED.into(),
                    message: format!(
                        "the held_turn frame was malformed: its run or turn is outside 1 to {} bytes without a control character; {line} did not run",
                        admin_service::HELD_ID_BOUND
                    ),
                };
                conn.send(fault_frame(id, line, fault))
                    .await
                    .err()
                    .map(Ended::Lost)
            }
        }
        Incoming::Frame(ToClient::InstallTables {
            id,
            principal,
            sha256,
            bytes,
        }) => {
            // **Checked before it is queued** (the contract's section
            // 8.18): the digest, and one JSON object of one member,
            // `entries`, within the bound. Which tables stand and every row
            // are the server's to judge before it sends and the root
            // program's after.
            let checked = bytes.decode().map_err(String::from).and_then(|bytes| {
                if admin_service::sha256_hex(&bytes) != sha256 {
                    Err("its bytes are not the digest it names".to_owned())
                } else {
                    admin_service::check_tables(&bytes).map(|()| bytes)
                }
            });
            match checked {
                Ok(bytes) => {
                    admit(
                        conn,
                        queue,
                        ceiling,
                        agent,
                        id,
                        INSTALL_TABLES.to_owned(),
                        principal,
                        AskKind::InstallTables { sha256, bytes },
                    )
                    .await
                }
                Err(why) => {
                    tracing::error!(
                        "{agent}: the server's install_tables was malformed ({why}); answered and not run"
                    );
                    let fault = VerbFault {
                        kind: VerbFault::NOT_STARTED.into(),
                        message: format!(
                            "the install_tables frame was malformed: {why}; install-tables did not run"
                        ),
                    };
                    conn.send(fault_frame(id, INSTALL_TABLES, fault))
                        .await
                        .err()
                        .map(Ended::Lost)
                }
            }
        }
        Incoming::Frame(ToClient::ReadPrompt { id, principal }) => {
            admit(
                conn,
                queue,
                ceiling,
                agent,
                id,
                READ_PROMPT.to_owned(),
                principal,
                AskKind::ReadPrompt,
            )
            .await
        }
        Incoming::Frame(ToClient::RestoreNamed {
            id,
            principal,
            save_point,
        }) => {
            // **The name is checked against a save point's shape when the
            // frame comes** (Spec 7.4): one outside it is the server's
            // defect, answered `not_started` and never sent to the service.
            if crate::link::admin_service::is_save_point(&save_point) {
                admit(
                    conn,
                    queue,
                    ceiling,
                    agent,
                    id,
                    RESTORE.to_owned(),
                    principal,
                    AskKind::RestoreNamed { save_point },
                )
                .await
            } else {
                tracing::error!(
                    "{agent}: the server's restore_named named no save point of its shape; answered and not run"
                );
                let fault = VerbFault {
                    kind: VerbFault::NOT_STARTED.into(),
                    message: "the restore_named frame was malformed: its save point is not 1 to 255 bytes with no control character; restore did not run".into(),
                };
                conn.send(fault_frame(id, RESTORE, fault))
                    .await
                    .err()
                    .map(Ended::Lost)
            }
        }
        Incoming::Frame(ToClient::ReadLoop {
            id,
            principal,
            name,
        }) => {
            admit(
                conn,
                queue,
                ceiling,
                agent,
                id,
                READ_LOOP.to_owned(),
                principal,
                AskKind::ReadLoop { name },
            )
            .await
        }
        // **The loops by name, their list and a removal** (Spec 7.12):
        // queued as the server sent them. A name or a cap out of the
        // contract's grammar is the server's defect, answered `not_started`
        // by the invoker before a connection opens, as is any of them asked
        // of a service below version 10.
        Incoming::Frame(ToClient::ListLoops { id, principal }) => {
            admit(
                conn,
                queue,
                ceiling,
                agent,
                id,
                READ_LOOP.to_owned(),
                principal,
                AskKind::ListLoops,
            )
            .await
        }
        Incoming::Frame(ToClient::RemoveLoop {
            id,
            principal,
            name,
        }) => {
            admit(
                conn,
                queue,
                ceiling,
                agent,
                id,
                REMOVE_LOOP.to_owned(),
                principal,
                AskKind::RemoveLoop { name },
            )
            .await
        }
        // **A channel's conversation** (Spec 7.12), queued as sent; a channel
        // or a conversation out of the contract's grammar is answered
        // `not_started` by the invoker before a connection opens.
        Incoming::Frame(ToClient::SetConversation {
            id,
            principal,
            channel,
            conversation,
        }) => {
            admit(
                conn,
                queue,
                ceiling,
                agent,
                id,
                SET_CONVERSATION.to_owned(),
                principal,
                AskKind::SetConversation {
                    channel,
                    conversation,
                },
            )
            .await
        }
        // **The save points kept** (the contract's section 8.22), queued as
        // sent; a value out of its shape is answered `not_started` by the
        // invoker, and none or two of the three at the ask's turn, both
        // before a connection opens.
        Incoming::Frame(ToClient::KeepSavePoints {
            id,
            principal,
            keep,
            mark,
            unmark,
        }) => {
            admit(
                conn,
                queue,
                ceiling,
                agent,
                id,
                KEEP_SAVE_POINTS.to_owned(),
                principal,
                AskKind::KeepSavePoints(admin_service::KeepAsk::one_of(keep, mark, unmark)),
            )
            .await
        }
        Incoming::Frame(other) => {
            let what = client::to_client_name(&other);
            tracing::error!("protocol fault: the server sent a {what} frame on the admin plane");
            Some(Ended::Lost(format!(
                "protocol fault: a {what} frame on the admin plane"
            )))
        }
        Incoming::Refused(reason) => Some(Ended::Refused(reason)),
        Incoming::Lost(why) => Some(Ended::Lost(why)),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod bound_tests {
    use super::*;

    /// **The model's check takes its own bound and every other ask the
    /// verb's** (Spec 7.2; the contract's section 8.13): one full read of
    /// the base passes a verb's bound, so the check is answered within
    /// `check_bound_secs`.
    ///
    /// Perturbation (measured 2026-12-10): answer the verb's bound for the
    /// check, and its row is red.
    #[test]
    fn the_check_takes_its_own_bound() {
        let (verb, check) = (Duration::from_secs(960), Duration::from_secs(7200));
        assert_eq!(bound_of(&AskKind::CheckModel, verb, check), check);
        for kind in [
            AskKind::Verb,
            AskKind::ReadLoop { name: None },
            AskKind::SavePoints,
            AskKind::RestoreNamed {
                save_point: "0001-a.save-point".into(),
            },
        ] {
            assert_eq!(bound_of(&kind, verb, check), verb);
        }
    }

    #[derive(serde::Deserialize)]
    struct Bound {
        #[serde(deserialize_with = "check_seconds")]
        b: Duration,
    }

    /// **`check_bound_secs` is a whole number of seconds from one to a
    /// day** (Spec 7.2), two hours where the file names none.
    ///
    /// Perturbation (measured 2026-12-10): drop the check against
    /// `CHECK_BOUND_MAX`, and a bound of a day and a second is taken.
    #[test]
    fn the_checks_bound_is_one_second_to_a_day() {
        assert_eq!(CHECK_BOUND, Duration::from_secs(7200));
        assert_eq!(default_check_bound(), CHECK_BOUND);
        let parsed = |text: &str| toml::from_str::<Bound>(text).map(|b| b.b);
        assert_eq!(parsed("b = 1").unwrap(), Duration::from_secs(1));
        assert_eq!(parsed("b = 86400").unwrap(), CHECK_BOUND_MAX);
        for refused in ["b = 0", "b = 86401", "b = -1"] {
            assert!(parsed(refused).is_err(), "{refused}");
        }
        assert!(MEMBERS.contains(&"check_bound_secs"));
    }
}
