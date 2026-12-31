//! **What admin-con's tests stand on**: a trace file behind the fake relay and
//! the fake weaver-admin service, a running admin-con, and an invoker of
//! scripted steps. The tests here and those that run the real server share it.

use super::admin_con::{self, AdminConConfig, Invoker, NoVerbs};
use super::client::{Backoff, LinkStatus, Source, Trust};
use super::fake_relay::FakeRelay;
use super::fake_server::FakeServer;
use super::fake_service::{Act, FakeService, Script};
use super::frames::{Plane, Principal, VerbFault, VerbOutcome};
use super::gate_con_rig::FAST;
use super::schema_lay::SchemaLay;
use super::service_invoker::ServiceInvoker;
use super::tests::SOON;
use serde_json::json;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// The stop's grace in these tests, where the service's default covers a
/// load at the box's bound and would hold every stop for minutes.
pub const GRACE: Duration = Duration::from_secs(5);

/// A trace file in a temporary directory, the fake relay that serves it,
/// and the fake weaver-admin service whose trace connections splice to
/// that relay: the door admin-con reads it through.
pub struct Trace {
    pub _dir: tempfile::TempDir,
    pub path: PathBuf,
    pub relay: FakeRelay,
    /// The fake service the trace is opened on.
    pub service: FakeService,
    /// The service's socket, the config's `admin_socket`.
    pub socket: PathBuf,
}

/// One trace record: its kind, and `n` in its payload to tell events apart.
pub fn record(n: u64, kind: &str) -> String {
    format!(
        "{}\n",
        json!({
            "kind": kind, "run": "run-1", "wall_ms": 1_790_000_000_000i64 + n as i64,
            "payload": {"n": n, "declaration": format!("sha-{n}")}
        })
    )
}

// A test's rig, public to the tests of both ends alone.
#[allow(clippy::len_without_is_empty, clippy::new_without_default)]
impl Trace {
    /// An empty trace whose relay runs: the door open.
    pub fn new() -> Self {
        Self::with(|relay| relay)
    }

    /// An empty trace whose relay is shaped by `shape` and runs.
    pub fn with(shape: impl FnOnce(FakeRelay) -> FakeRelay) -> Self {
        let mut trace = Self::closed_with(shape);
        trace.relay.start();
        trace
    }

    /// An empty trace whose relay does not run: the door closed.
    pub fn closed() -> Self {
        Self::closed_with(|relay| relay)
    }

    pub fn closed_with(shape: impl FnOnce(FakeRelay) -> FakeRelay) -> Self {
        let dir = crate::test_dir::tempdir().unwrap();
        let path = dir.path().join("trace.ndjson");
        std::fs::write(&path, "").unwrap();
        let relay = shape(FakeRelay::new(&path));
        let service = FakeService::start(&["show"], "idle");
        service.with(|s| s.relay = Some(relay.socket.clone()));
        let socket = service.socket.clone();
        // Beside the socket, where `installed` names it.
        Self {
            _dir: dir,
            path,
            relay,
            service,
            socket,
        }
    }

    pub fn append_raw(&self, bytes: &[u8]) {
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&self.path)
            .unwrap();
        f.write_all(bytes).unwrap();
        f.sync_all().unwrap();
    }

    pub fn append(&self, n: u64, kind: &str) {
        self.append_raw(record(n, kind).as_bytes());
    }

    pub fn len(&self) -> u64 {
        std::fs::metadata(&self.path).unwrap().len()
    }
}

/// One scripted invocation, as the fake service runs it.
#[derive(Default)]
pub struct Step {
    pub delay: Duration,
    /// Written to the trace file before the snapshot, as admin would have
    /// written it just ahead of the invocation.
    pub first_append: Option<(PathBuf, String)>,
    /// Written to the trace file after the snapshot, as admin would while
    /// the verb ran.
    pub then_append: Option<(PathBuf, String)>,
    pub then_state: Option<String>,
}

/// Append one line to a file and sync it.
pub fn append_line(path: &Path, line: &str) {
    let mut f = std::fs::OpenOptions::new().append(true).open(path).unwrap();
    f.write_all(line.as_bytes()).unwrap();
    f.sync_all().unwrap();
}

/// **The fake weaver-admin service, and admin-con's real client of it**
/// (`link::fake_service`, `link::service_invoker`): the service grants a
/// configured set, answers `show` with the state it holds as the verb
/// starts, and records what ran; admin-con's verbs reach it over its
/// socket exactly as they reach the box's.
pub struct Service {
    pub fake: FakeService,
    pub invoker: ServiceInvoker,
}

impl Service {
    pub fn new(grants: &[&str], state: &str) -> Arc<Self> {
        let fake = FakeService::start(grants, state);
        let invoker = ServiceInvoker::new(&fake.socket, "karl", admin_con::VERB_BOUND);
        Arc::new(Self { fake, invoker })
    }

    /// The next `n` runs of `show` answer `in_transition`.
    pub fn in_transition_for(&self, n: usize) {
        self.fake.with(|s| s.in_transition = n);
    }

    pub fn fail(&self, verb: &str) {
        self.fake.with(|s| s.fails = Some(verb.to_owned()));
    }

    pub fn slow(&self, verb: &str, delay: Duration) {
        self.fake.with(|s| s.slow = Some((verb.to_owned(), delay)));
    }

    pub fn script(&self, step: Step) {
        let mut script = Script::of(None, Act::State);
        script.delay = step.delay;
        script.then_state = step.then_state;
        script.before = step
            .first_append
            .map(|(path, line)| Box::new(move || append_line(&path, &line)) as _);
        script.after = step
            .then_append
            .map(|(path, line)| Box::new(move || append_line(&path, &line)) as _);
        self.fake.script(script);
    }

    pub fn set_state(&self, state: &str) {
        self.fake.with(|s| s.show_state = state.to_owned());
    }

    /// The verbs the service ran, in order.
    pub fn ran(&self) -> Vec<String> {
        self.fake
            .with(|s| s.ran.iter().map(|(verb, _)| verb.clone()).collect())
    }
}

impl Invoker for Service {
    fn attach(&self, entries: &crate::link::entries::Entries) {
        self.invoker.attach(entries);
    }

    fn speaks_loop(&self) -> bool {
        self.invoker.speaks_loop()
    }

    fn speaks_gate(&self) -> bool {
        self.invoker.speaks_gate()
    }

    fn speaks_prompt(&self) -> bool {
        self.invoker.speaks_prompt()
    }

    fn speaks_check(&self) -> bool {
        self.invoker.speaks_check()
    }

    fn speaks_seed(&self) -> bool {
        self.invoker.speaks_seed()
    }

    async fn seed_state(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::seed_state(&self.invoker, agent, sha256, bytes, principal).await
    }

    fn speaks_move(&self) -> bool {
        self.invoker.speaks_move()
    }

    async fn lay_schema(
        &self,
        agent: &str,
        lay: &SchemaLay,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::lay_schema(&self.invoker, agent, lay, principal).await
    }

    async fn install_state(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::install_state(&self.invoker, agent, sha256, bytes, principal).await
    }

    fn speaks_hold(&self) -> bool {
        self.invoker.speaks_hold()
    }

    fn speaks_replay(&self) -> bool {
        self.invoker.speaks_replay()
    }

    async fn replay(
        &self,
        agent: &str,
        named: &super::replay::Named,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::replay(&self.invoker, agent, named, bytes, principal).await
    }

    fn speaks_fork(&self) -> bool {
        self.invoker.speaks_fork()
    }

    async fn end_fork(&self, agent: &str, principal: &Principal) -> Result<VerbOutcome, VerbFault> {
        Invoker::end_fork(&self.invoker, agent, principal).await
    }

    async fn held_turn(
        &self,
        agent: &str,
        answer: super::admin_service::HeldAnswer,
        run: &str,
        turn: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::held_turn(&self.invoker, agent, answer, run, turn, principal).await
    }

    async fn install_tables(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::install_tables(&self.invoker, agent, sha256, bytes, principal).await
    }

    fn speaks_keep(&self) -> bool {
        self.invoker.speaks_keep()
    }

    async fn keep_save_points(
        &self,
        agent: &str,
        asked: &super::admin_service::KeepAsk,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::keep_save_points(&self.invoker, agent, asked, principal).await
    }

    fn speaks_conversation(&self) -> bool {
        self.invoker.speaks_conversation()
    }

    async fn set_conversation(
        &self,
        agent: &str,
        channel: u64,
        conversation: Option<&str>,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::set_conversation(&self.invoker, agent, channel, conversation, principal).await
    }

    fn speaks_named(&self) -> bool {
        self.invoker.speaks_named()
    }

    async fn install_named_loop(
        &self,
        agent: &str,
        name: &str,
        max_decodes: Option<u64>,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::install_named_loop(
            &self.invoker,
            agent,
            name,
            max_decodes,
            sha256,
            bytes,
            principal,
        )
        .await
    }

    async fn read_named_loop(
        &self,
        agent: &str,
        name: &str,
        principal: &Principal,
    ) -> Result<super::service_invoker::LoopRead, VerbFault> {
        Invoker::read_named_loop(&self.invoker, agent, name, principal).await
    }

    async fn list_loops(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<super::service_invoker::LoopsRead, VerbFault> {
        Invoker::list_loops(&self.invoker, agent, principal).await
    }

    async fn remove_loop(
        &self,
        agent: &str,
        name: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::remove_loop(&self.invoker, agent, name, principal).await
    }

    async fn check_model(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::check_model(&self.invoker, agent, principal).await
    }

    async fn install_prompt(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        moves: bool,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::install_prompt(&self.invoker, agent, sha256, bytes, moves, principal).await
    }

    async fn read_prompt(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<super::service_invoker::PromptRead, VerbFault> {
        Invoker::read_prompt(&self.invoker, agent, principal).await
    }

    async fn save_points(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::save_points(&self.invoker, agent, principal).await
    }

    async fn restore_named(
        &self,
        agent: &str,
        save_point: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::restore_named(&self.invoker, agent, save_point, principal).await
    }

    async fn gate_request(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::gate_request(&self.invoker, agent, principal).await
    }

    async fn gate_adopt(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::gate_adopt(&self.invoker, agent, sha256, bytes, principal).await
    }

    async fn install_loop(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        Invoker::install_loop(&self.invoker, agent, sha256, bytes, principal).await
    }

    async fn read_loop(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<super::service_invoker::LoopRead, VerbFault> {
        Invoker::read_loop(&self.invoker, agent, principal).await
    }

    async fn grants(&self) -> anyhow::Result<Vec<String>> {
        self.invoker.grants().await
    }

    async fn run(
        &self,
        agent: &str,
        verb: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        self.invoker.run(agent, verb, principal).await
    }
}

/// admin-con run in-process.
pub struct Running {
    pub stop: watch::Sender<bool>,
    pub status: watch::Receiver<LinkStatus>,
    pub task: JoinHandle<anyhow::Result<()>>,
}

impl Running {
    pub fn start<I: Invoker>(cfg: AdminConConfig, invoker: Arc<I>) -> Self {
        Self::start_with(cfg, invoker, FAST)
    }

    pub fn start_with<I: Invoker>(cfg: AdminConConfig, invoker: Arc<I>, backoff: Backoff) -> Self {
        Self::launch(cfg, invoker, None, backoff)
    }

    /// From the installed config at its path, re-read at a capped retry.
    pub fn from_file(path: &Path) -> Self {
        Self::launch(config(path), Arc::new(NoVerbs), Some(own(path)), FAST)
    }

    /// As the binary runs it: `admin_con::run_as_configured`, whose invoker the config
    /// chooses (Spec 7.2).
    pub fn serving(cfg: AdminConConfig) -> Self {
        let (stop, shutdown) = watch::channel(false);
        let (status_tx, status) = watch::channel(LinkStatus::default());
        let task = tokio::spawn(async move {
            admin_con::run_as_configured(cfg, None, FAST, shutdown, &status_tx).await
        });
        Self { stop, status, task }
    }

    pub fn launch<I: Invoker>(
        cfg: AdminConConfig,
        invoker: Arc<I>,
        source: Option<Source>,
        backoff: Backoff,
    ) -> Self {
        let (stop, shutdown) = watch::channel(false);
        let (status_tx, status) = watch::channel(LinkStatus::default());
        let task = tokio::spawn(async move {
            admin_con::run(cfg, invoker, source, backoff, shutdown, &status_tx).await
        });
        Self { stop, status, task }
    }

    pub fn status(&self) -> LinkStatus {
        self.status.borrow().clone()
    }

    pub async fn wait(&mut self, what: &str, cond: impl Fn(&LinkStatus) -> bool) -> LinkStatus {
        self.wait_for(SOON, what, cond).await
    }

    /// As `wait`, for up to `bound`.
    pub async fn wait_for(
        &mut self,
        bound: Duration,
        what: &str,
        cond: impl Fn(&LinkStatus) -> bool,
    ) -> LinkStatus {
        let reached = tokio::time::timeout(bound, self.status.wait_for(|s| cond(s)))
            .await
            .ok()
            .and_then(|r| r.ok().map(|s| s.clone()));
        match reached {
            Some(s) => s,
            None => panic!("admin-con never reached {what}: {:?}", self.status()),
        }
    }

    pub async fn stop(self) {
        let _ = self.stop.send(true);
        tokio::time::timeout(SOON * 2, self.task)
            .await
            .expect("admin-con stops on shutdown")
            .unwrap()
            .unwrap();
    }
}

/// The config at `path`, read again as the test's own files are read.
fn own(path: &Path) -> Source {
    Source {
        path: path.to_owned(),
        trust: Trust::invoking(),
    }
}

/// admin-con's config at `path`: a test's files are its own account's, so
/// it is read under `Trust::invoking` and not under the installed rule.
pub fn config(path: &Path) -> AdminConConfig {
    let mut cfg = AdminConConfig::load_by(path, &Trust::invoking()).unwrap();
    cfg.stop_grace = GRACE;
    cfg
}

/// admin-con's config for a fake server and a fake relay.
pub fn prompt_config(server: &FakeServer, trace: &Trace) -> AdminConConfig {
    AdminConConfig {
        link: server.link(Plane::Admin),
        admin_socket: Some(trace.socket.clone()),
        backfill_bytes: admin_con::DEFAULT_BACKFILL_BYTES,
        verb_bound: admin_con::VERB_BOUND,
        check_bound: admin_con::CHECK_BOUND,
        stop_grace: GRACE,
        grants_bound: Duration::from_secs(super::client::HELLO_SECS),
        boundary_bound: admin_con::BOUNDARY_BOUND,
        drain_bound: admin_con::DRAIN_BOUND,
        models_dir: None,
        transfer_pace: Default::default(),
        replay_waits: Default::default(),
    }
}
