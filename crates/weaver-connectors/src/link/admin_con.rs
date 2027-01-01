//! conforms: web-a-connector-never-acts-on-the-agent
//! conforms: web-the-schema-is-laid-and-the-state-installed-at-version-8
//! conforms: web-a-held-turns-answer-and-the-tables-are-carried-at-version-9
//! conforms: web-admin-con-drains-the-feed-to-its-idle-before-a-verb
//!
//! admin-con, the management plane's connector (Spec sections 7.2 and 8):
//! beside the agent as its own unprivileged service user, a client of the
//! server's listener over the link with the admin credential the register
//! verb minted. It reads the agent's trace through the weaver-admin
//! service's socket, as the feed (`link::feed_door`).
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
//! feed's `idle`) and before anything read after
//! the invocation, and only one verb runs at a time.

use crate::link::admin_log;
use crate::link::admin_service::{self, HeldAnswer, OnFull};
use crate::link::client::{
    self, Backoff, Connection, Ended, Incoming, Link, LinkConfig, LinkStatus,
};
use crate::link::entries::Entries;
use crate::link::feed_door::{FeedDoor, FeedSource};
use crate::link::frames::{
    FromClient, KeptPrompt, LaidLoop, Plane, Principal, ToClient, TraceFullRefused, UnkeptPrompt,
    UnknownPrompt, VerbFault, VerbOutcome, WireBytes, capability,
};
pub use crate::link::frames::{TRACE_FULL_BOUND, VERB_QUEUE};
use crate::link::replay;
use crate::link::replay_parts::{Collecting, Held, Taken};
use crate::link::schema_lay::SchemaLay;
use crate::link::service_invoker;
use futures::StreamExt;
use serde::Deserialize;
use std::collections::{BTreeSet, VecDeque};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::watch;

/// **The bound on the drain before a verb** (Spec 7.2): where the feed's
/// `idle` has not come this long after the drain's start, the verb is invoked
/// anyway, so a writer that never idles cannot hold an `unload` back.
pub const DRAIN_BOUND: Duration = Duration::from_secs(10);
/// The bound on one invocation when the config names none (Spec 7.2): it
/// must exceed the longest load, so that one that answers in time is never
/// answered `unknown`. That is the box's own load bound, 900 seconds unless the
/// agent's root names another, and the 120 that an agent with a tool of
/// shell-con's has for its files (`weaver-shell-con-Spec` section 12.3).
pub const VERB_BOUND: Duration = Duration::from_secs(1080);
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
/// longest load, 1,020 seconds, plus the unload's 105, plus a margin, so a stop
/// that meets a `load` or an `unload` in flight waits for it.
pub const STOP_GRACE: Duration = Duration::from_secs(1200);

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
    /// connection is the feed.
    fn speaks_feed(&self) -> bool {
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
/// once an agent is laid), the verb's bound and the stop's grace (Spec 7.2,
/// 8).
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
    /// a member, or a box fact that is not absolute: a box fact is never resolved against admin-con's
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
    /// fact the invoker's choice, the feed's door and the start line each
    /// read (Spec 7.2).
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

/// What one attempt prepared before its hello: the ceiling it declares.
struct Prepared {
    ceiling: BTreeSet<String>,
    /// Whether the hello stated `move`: the line an `install_prompt` is
    /// admitted under follows it ([`admin_service::prompt_line`]).
    moves: bool,
    /// Whether the hello stated `feed`: an agent is laid, and the trace
    /// rides the feed's door.
    feed: bool,
}

/// State shared between the hellos and the serves of the process.
struct Shared {
    prepared: Option<Prepared>,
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
    let shared = Arc::new(tokio::sync::Mutex::new(Shared { prepared: None }));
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
    let ceiling_known = Arc::new(admin_log::Ceiling::default());
    let _log = laid.map(|laid| {
        admin_log::follow(
            laid.admin_socket.to_owned(),
            cfg.link.agent.clone(),
            entries.clone(),
            admin_log::BACKOFF,
            ceiling_known.clone(),
            shutdown.clone(),
        )
    });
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
        agent: cfg.link.agent.clone(),
        // **No `admin_socket`, no trace opened** (Spec 7.2).
        socket: laid.map(|laid| laid.admin_socket.to_owned()),
        backoff,
        drain_bound: cfg.drain_bound,
        verb_bound: cfg.verb_bound,
        check_bound: cfg.check_bound,
        stop_grace: cfg.stop_grace,
        slot: slot.clone(),
        transfers: transfers.clone(),
        replay_waits: cfg.replay_waits,
    };
    let grants_bound = cfg.grants_bound;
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
            let entries = hello_entries.clone();
            let failing = grants_failing.clone();
            let ceiling_known = ceiling_known.clone();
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
                        ceiling_known.answered(!verbs.is_empty());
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
                    feed: invoker.speaks_feed(),
                };
                // **The hello's door is closed** (Spec 7.11): the feed's
                // connection opens only once the server has named the instance
                // and the next number, which it does after the hello's answer.
                shared.lock().await.prepared = Some(Prepared {
                    ceiling: ceiling.clone(),
                    moves: speaks.moves,
                    feed: speaks.feed,
                });
                Ok(FromClient::Hello {
                    agent,
                    plane: Plane::Admin,
                    door: Some(false),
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
    agent: String,
    /// The weaver-admin service's socket, none with no agent laid.
    socket: Option<PathBuf>,
    /// The feed's redial, the connector's own backoff.
    backoff: Backoff,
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
    /// A finished run replayed: its ask and its whole stream, judged as the
    /// parts came.
    Replay(Held),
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
    /// **A `show` asked by the server principal is served under the hold**
    /// (Spec 7.2): the server may ask only observation verbs, and a
    /// re-confirmation acts on nothing, so the live events before its
    /// snapshot follow its answer in order and the row converges on it.
    /// The admission's `show` is one; the frame says so by its principal.
    fn served_under_the_hold(&self) -> bool {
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
            .filter(|ask| !ask.served_under_the_hold())
            .count()
            >= VERB_QUEUE
    }

    /// The next ask to serve: under the hold a `show` the server asked, at
    /// once, every other waiting for its end; after it, the oldest.
    fn next(&mut self, held: bool) -> Option<Ask> {
        if !held {
            return self.waiting.pop_front();
        }
        let at = self.waiting.iter().position(Ask::served_under_the_hold)?;
        self.waiting.remove(at)
    }

    fn servable(&self, held: bool) -> bool {
        if held {
            self.waiting.iter().any(Ask::served_under_the_hold)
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
    // is seen: the exchange gets the grace to finish (a verb in flight its
    // answer, a send to a server that stopped taking bytes no more than
    // what remains), and the close only what is left of it, never a
    // further cadence. A send inside the exchange is bounded by a cadence of
    // its own, so without this a server that stopped reading would hold
    // SIGTERM past the grace it was promised.
    let mut signal = shutdown.clone();
    let mut grace_ends = None;
    let ended = {
        let carried = carry(&mut conn, &mut shared, invoker, &opts, &mut shutdown);
        tokio::pin!(carried);
        tokio::select! {
            ended = &mut carried => ended,
            () = async { let _ = signal.wait_for(|stop| *stop).await; } => {
                let ends = tokio::time::Instant::now() + opts.stop_grace;
                grace_ends = Some(ends);
                tokio::time::timeout_at(ends, &mut carried)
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

/// One admitted connection, carried to its end.
async fn carry<I: Invoker>(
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
    } = prepared;
    // **The feed's door** (Spec 7.11), none with no agent laid.
    let mut feed = match &opts.socket {
        Some(socket) if feeds => Some(FeedDoor::new(socket.clone(), &opts.agent, opts.backoff)),
        _ => None,
    };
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
    // **An opening serves its own `show` first, and holds every ordinary ask
    // until that `show` is landed** (Spec 7.2): the admission is one and the
    // feed's door another (#1168). Where the ceiling grants `show`, ordinary
    // asks wait from the hello or the door frame until **the server reports
    // that `show` landed**. A local send of the answer is not that: the frame
    // is only queued, and the listener may still fail to land it and close
    // `store_unavailable`, so a release there would be a clock in disguise.
    // **The hold runs on no clock of admin-con's**: the server always asks at
    // an opening where the ceiling grants `show`, and if it does not, or the
    // `show` faults, answers anything but a state, or does not land, no
    // `landed` comes and its own deadline or refusal closes the connection,
    // which ends the hold.
    let mut opening_show = owes_show(&ceiling);
    // **Every `show` the server asked and this served under the hold**,
    // the landing of any of which releases it (Spec 7.2): a re-ask is
    // served under the hold too, and the server may report no landing of
    // the first (Codex on #113). Kept for its first alone, the hold would
    // wait on that landing for the connection's life.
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
        // **A verb, one at a time, its answer placed at the invocation**
        // (Spec 7.2): drain the feed to the service's `idle`, invoke with
        // the feed unread, emit the answer, then read on. A second ask
        // waits its turn in arrival order; `VERBS_IN_FLIGHT` is the rule's
        // one number.
        while in_flight.len() < VERBS_IN_FLIGHT
            && queue.servable(opening_show)
            && let Ok(permit) = opts.slot.permit.clone().try_acquire_owned()
            && let Some(ask) = queue.next(opening_show)
        {
            if opening_show && ask.served_under_the_hold() {
                held_shows.push(ask.id);
            }
            // **Under the hold only a `show` the server asked is served, at
            // once and with no drain** (Spec 7.2): the opening's held
            // behind a long drain would miss its deadline. Every live event
            // written before its invocation is relayed after its answer, in
            // order, so the row may briefly read older than the snapshot but
            // converges to it. Every other ask takes the drain: an ordinary
            // verb answered ahead of a record merely unread would invert
            // around a person's load or stop.
            //
            // **A verb counts as started only once its invocation begins**
            // (Spec 7.2): one taken from the queue and still draining is
            // answered `not_started` at a stop, so the drain races the stop.
            // Dropping the drain is safe: the feed's read is cancel-safe and
            // the connection's writer takes a frame whole or not at all.
            if !opening_show {
                let stopped = tokio::select! {
                    biased;
                    _ = shutdown.changed() => true,
                    drained = async {
                        match &mut feed {
                            Some(feed) => drain_feed(conn, feed, opts.drain_bound).await,
                            None => Ok(()),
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
        let held = in_flight.is_empty() && queue.servable(opening_show) && !opts.slot.free();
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
            // seen; the feed is not, so nothing written during the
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
        // **Live**: the feed, an ask, the stop, or the slot freed by a
        // timed-out verb's process ending while an ask waits for it.
        // **The feed's own sends go out between reads** (Spec 7.11): its
        // `feed_ask`, and the `from` and `taken` the server's word owes the
        // connection, never inside a read that a select may drop.
        if let Some(feed) = &mut feed {
            if feed.ask_due() {
                let ask = feed.ask();
                if let Err(why) = conn.send(ask).await {
                    return Ended::Lost(why);
                }
            }
            if feed.settle_due() {
                let frames = feed.settle().await;
                if let Err(end) = send_frames(conn, frames).await {
                    return end;
                }
                continue;
            }
        }
        let feed_open = feed.as_ref().is_some_and(FeedDoor::is_open);
        // **The feed's opening waits for a standing hold, and sets one**
        // (#1168): the server asks a `show` after its door frame too.
        let feed_due = !opening_show && feed.as_ref().is_some_and(FeedDoor::opening_due);
        let feed_try = feed
            .as_ref()
            .map_or_else(tokio::time::Instant::now, |f| f.next_try);
        tokio::select! {
            _ = shutdown.changed() => {
                decline_waiting(conn, &mut queue).await;
                return Ended::Shutdown;
            }
            // The slot freed by a timed-out verb's process ending wakes an
            // ask waiting for it.
            () = opts.slot.freed(), if !opts.slot.free() && queue.servable(opening_show) => {}
            frames = async { feed.as_mut().expect("the feed's door").read().await }, if feed_open => {
                if let Err(end) = send_frames(conn, frames).await {
                    return end;
                }
            }
            () = tokio::time::sleep_until(feed_try), if feed_due => {
                let feed = feed.as_mut().expect("the feed's door");
                let frames = feed.open().await;
                opening_show = feed.is_open() && owes_show(&ceiling);
                if let Err(end) = send_frames(conn, frames).await {
                    return end;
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

/// **Whether an opening, the admission or the feed's door, owes a `show`, and
/// so holds ordinary asks until the server reports it landed**: where the
/// ceiling grants it. The one place the hold is decided.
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
        && conn.send(not_started(collecting.id, REPLAY)).await.is_err()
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

/// **The drain before a verb** (Spec 7.11): the feed is read until the
/// service's `idle` names the line after the last relayed, within `bound`,
/// so an unread older event cannot follow a newer answer. Past the bound the
/// verb is invoked anyway, and what is relayed after is read after the
/// answer. The inversion that matters, an unload written before a `show`'s
/// snapshot and relayed after its answer, cannot pass through this gap, since
/// an unload holds the box's invocation lock for its whole run and a `show`
/// meeting it answers `InTransition`, which claims no state; a turn's event
/// ordered behind the answer is a transient the next event corrects. **An
/// `idle` read before the drain's start says nothing of what the service
/// wrote since**: what the socket already holds is read first, without
/// waiting, and only then is the last `idle` trusted, since a line read
/// clears it.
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
fn take_feed_word(feed: Option<&mut FeedDoor>, frame: ToClient, agent: &str) {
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
        ToClient::FeedNext { instance, next } => feed.name(instance, next),
        ToClient::FeedFrom { instance, n } => feed.ask_again(instance, n),
        ToClient::FeedStored { instance, n } => feed.stored(instance, n),
        _ => {}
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
    replays: bool,
    keeps: bool,
}

/// **The capabilities admin-con's hello states** (Spec 8): `close_show`
/// always, `transfer` where the models place stands (Spec 8.3), and a word for
/// each thing [`Speaks`] holds, where the service speaks the version that
/// brought it (Spec 7.4, 7.5; `weaver-link-Spec` section 5.1 for `replay` and
/// section 6 for `keep`).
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
        replays,
        keeps,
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
    if replays {
        names.push(capability::REPLAY.to_owned());
        names.push(capability::PLAY_ON.to_owned());
    }
    if keeps {
        names.push(capability::KEEP.to_owned());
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

/// A `replay` answered and not run, in its `verb` frame.
async fn no_replay(
    conn: &Connection,
    agent: &str,
    id: u64,
    kind: &str,
    why: String,
) -> Option<Ended> {
    tracing::warn!("{agent}: replay {id} answered {kind} and not run: {why}");
    let fault = VerbFault {
        kind: kind.into(),
        message: format!("{why}; replay did not run"),
    };
    conn.send(fault_frame(id, REPLAY, fault))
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
    if !ceiling.contains(REPLAY) {
        let why = "replay is outside the ceiling admin-con declared".to_owned();
        return no_replay(conn, agent, id, VerbFault::OUTSIDE_CEILING, why).await;
    }
    if let Err(why) = named.judge() {
        let why = format!("the replay frame was malformed: {why}");
        return no_replay(conn, agent, id, VerbFault::NOT_STARTED, why).await;
    }
    let Ok(one) = queue.replay_one.clone().try_acquire_owned() else {
        let why = "admin-con holds another replay, collected, waiting or running".to_owned();
        return no_replay(conn, agent, id, VerbFault::BUSY, why).await;
    };
    tracing::info!(
        "{agent}: replay {id} of run {:?} through turn {} asked: {} bytes of sha256 {}",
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
    let held = match collecting.take(n, bytes) {
        Err(why) => return no_replay(conn, agent, id, VerbFault::NOT_STARTED, why).await,
        Ok(Taken::More(collecting, held)) => {
            queue.collecting = Some(collecting);
            held
        }
        Ok(Taken::Whole(_)) if queue.full() => {
            let why = format!("admin-con holds {VERB_QUEUE} asks waiting, its bound");
            return no_replay(conn, agent, id, VerbFault::BUSY, why).await;
        }
        Ok(Taken::Whole(whole)) => {
            queue.waiting.push_back(Ask {
                id: whole.id,
                verb: REPLAY.to_owned(),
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
        return no_replay(conn, agent, late.id, VerbFault::NOT_STARTED, late.late()).await;
    };
    match incoming {
        // **A transfer asked** (Spec 8.3): run beside the exchange, in a task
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
                source,
                session,
                go_on,
                elect,
                bytes,
                sha256,
            };
            begin_replay(conn, queue, ceiling, agent, id, principal, named).await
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

    /// The number that follows `name` in one of the workspace's files.
    fn number(path: &str, name: &str) -> u64 {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        let text = std::fs::read_to_string(&path).expect("the file stands");
        let digits: String = text
            .split_once(name)
            .unwrap_or_else(|| panic!("{} holds no {name}", path.display()))
            .1
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '_')
            .filter(|c| *c != '_')
            .collect();
        digits.parse().expect("a number")
    }

    /// **admin-con waits longer than the longest load** (#1122): admin's own
    /// default bound, and what the lay of an agent's files adds to it. The stop
    /// waits longer than that, and the unit longer than the stop. This crate
    /// links none of the agent's, so the numbers are read where they stand.
    ///
    /// Perturbation: put the bound back to 960 seconds, and a load that takes
    /// its time is answered `unknown` while it still may succeed.
    #[test]
    fn a_verbs_wait_is_longer_than_the_longest_load() {
        let load = number(
            "../weaver-admin/src/main.rs",
            "DEFAULT_LOAD_BOUND: std::time::Duration = std::time::Duration::from_secs(",
        );
        let files = number("../weaver-types/src/wire.rs", "FILES_BOUND_MS: u64 = ") / 1000;
        let unit = number(
            "../../deploy/units/weaver-web-admin-con@.service.in",
            "\nTimeoutStopSec=",
        );
        assert!(
            VERB_BOUND.as_secs() >= load + files + 60,
            "{load} + {files}"
        );
        assert!(STOP_GRACE >= VERB_BOUND + Duration::from_secs(120));
        assert_eq!(unit, STOP_GRACE.as_secs() + 60);
    }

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
