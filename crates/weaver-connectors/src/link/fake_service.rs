//! **A fake weaver-admin service for tests**, written from
//! `weaver-admin-operator-contract` section 8 alone (its section 8.10): a Unix
//! socket in a temporary directory, admitting the test's own uid in place of
//! the connector account's, judging each opening line, and serving the three
//! purposes as the contract states them. It reaches no agent and no
//! privileged program: a verb's answer is scripted, and a trace connection is
//! spliced to a `FakeRelay` serving a temporary file.
//!
//! What it can do, the contract's list:
//! - refuse an opening with any word, or a malformed one by its own judging,
//!   and delay its answer;
//! - answer the grants with a list, refuse them `grants_unread`, or stay
//!   silent;
//! - answer a verb with `started` and a scripted final line, or from a state
//!   it holds (a `show` `in_transition` for a set count), refuse it with
//!   any word of section 8.4, end it as a `fault`, or hold its final line;
//! - refuse `busy` by its machine A, and `not_granted` a verb that a grants
//!   answer listed;
//! - drop a control connection before `started` or while a verb runs, hold a
//!   run unstarted, and answer a later `run` with it standing or ended;
//! - forget its runs as a restart does, drawing a new `instance`, while a
//!   scripted run goes on;
//! - run a hook before it takes its state and one after, which write the
//!   trace file, and record each verb it ran with its principal;
//! - on a trace connection, refuse `relay_unreachable`, splice to the relay,
//!   close before the header as a relay that died (refusing the next opening
//!   `relay_unreachable`) or as one whose window passed (admitting the next);
//! - on a log connection, send scripted messages, `log_behind`, or close, the
//!   newest log connection replacing the older;
//! - speak version 5 (the model's check at pairing, section 8.13), version
//!   4 (the prompt and a previous state, section 8.12), version 3 (gate-con's enrollment, section 8.11), version 2 (the loop
//!   in and out, section 8.9) or version 1 alone, refusing a later opening
//!   `version_unknown` with the versions it speaks;
//! - at version 2, take an `install_loop` and its bytes within its wait,
//!   judge the digest as the root program does, and lay the loop; answer a
//!   `loop` with the laid loop and its header, with none, or with raw bytes
//!   a test scripts, a header that disagrees with what follows it included;
//! - at version 3, answer a `gate_request` by making a key and its request
//!   with this repository's own `request` in a temporary folder, and a
//!   `gate_adopt` and its bytes by this repository's own `adopt` against
//!   the request it kept, laying the config with a `gate_socket` line, so a
//!   test drives the console's answer through the command that reads it on
//!   the box. It answers `gate_enrolled` once a config stands and
//!   `gate_not_requested` with no request, as the root lines do;
//! - at version 4, take an `install_prompt` and its bytes within its wait,
//!   judge the digest and the text as the root program does, and keep the
//!   prompt under a new save point (`prompt_seeded`, or `prompt_refused`
//!   naming `digest` or `encoding`); answer a `prompt` with the prompt kept
//!   and its bytes, `none`, `unkept` or `unknown` as it holds, or with raw
//!   bytes a test scripts; answer `save_points` with the listing it holds;
//!   and take a `restore_named`, recording the name, naming a listed and
//!   loadable save point (`restore_named`) or refusing `restore_unnamed`;
//! - at version 5, take a `check_model`, counting it, and answer it with
//!   `started` and a configured object, `model_checked` or a refusal such as
//!   `model_mismatch` or `model_unread`, at its configured exit, or refuse
//!   it `not_granted` or `busy` as any verb (WeaverAgent #750, merged, main
//!   `29021b0f`);
//! - at version 6, take a `seed_state` and its bytes within its wait,
//!   keeping them, and judge the digest and the frame as the root program
//!   does: exit 0 `state_seeded` naming the prompt's digest and length, a
//!   save point and each entry's key, digest and length in the order sent,
//!   the prompt kept for the next load, or exit 1 `prompt_refused` naming
//!   `digest` or `entries` (WeaverAgent #762, merged, main `8d4b9556`);
//! - at version 9, take a `held_turn`, recording the line it ran and the
//!   run and turn it carried, and answer it with `started` and
//!   `turn_released` or `turn_refused` naming them, or a refusal a test
//!   scripts by the line (`not_held` among them), refusing one whose `turn`
//!   is not a string `ask_malformed`; and take an `install_tables` and its
//!   bytes within its wait, keeping them, judging the digest as the root
//!   program does: exit 0 `tables_installed` naming the digest, the length
//!   and the save point published, or exit 1 `tables_refused` naming
//!   `digest` (WeaverAgent #809, merged, main `f459becb`); and take a
//!   `set_conversation`, recording the channel and the conversation it
//!   carried, and answer it with `started` and `conversation_kept` naming
//!   them and the `at` it holds, refusing one whose conversation is not
//!   `null` or of the grammar `ask_malformed` (section 8.19);
//! - at version 14, take a `keep_save_points` (section 8.22), recording
//!   what it was asked, and keep a number and marks: answer `started` and
//!   `save_points_kept` naming both, `save_point_not_here` for a mark on a
//!   digest its listed save points lack, `keep_refused` naming `count` for a
//!   mark past the hundredth, and refuse a value out of its shape
//!   `ask_malformed`. From 14 its `list-save-points` answer names `keep` and
//!   each line's `marks`;
//! - at version 10, lay loops by name (section 8.9): take an
//!   `install_loop` naming a loop and a cap, recording the name, the cap
//!   and the bytes, and lay it, a ninth name refused `loop_refused` naming
//!   `count`; answer a `loop` naming a loop with its frame naming it or
//!   none, a `loops` with every laid loop in name order, and a
//!   `remove_loop` with `loop_removed` or `no_loop`, recording the name;
//!   and refuse a name out of the grammar `ask_malformed`. Below version
//!   10 an `install_loop` and a `loop` are the loop `default`'s at the
//!   default cap, and a name or a cap on them is not read, as the
//!   service reads neither;
//! - refuse `ask_malformed` a line naming a member twice, for `held_turn`,
//!   `install_tables` and `set_conversation` from version 9 and the four
//!   loop asks at version 10 (section 8.2), so a repeated member never
//!   reads as its last;
//! - mirror two of the laying's refusals as WeaverAgent's act S15-B states
//!   them at its act-branch commit `ea274ae2` (section 8.16, B4 #830 and B8
//!   #829): a `lay_schema` asked on a connection of version 9 of a file
//!   declaring no `routes` exits 1 `schema_refused` naming `routes`, as the
//!   line's `"routes":"required"` asks; and against the schema laid, at
//!   every version, a `seed_state` or `install_state` whose row of a
//!   table an append or a prepared write names holds an `origin` other than `operator`, or whose `routes`
//!   holds a 17th `group` row, exits 1 `tables_refused` naming `check`, the
//!   table, the row and the check (`origin` with its column). Every other
//!   check, and a lay's `query.<n>`, is a script's.
//!
//! **It serves one agent**: the name its first opening names, judged by the
//! rule; an opening naming another is refused `name_refused`. Its runs, its
//! log connection and its scripts are that one agent's, as the contract
//! counts them by agent. A restart, and the fake's drop, close every
//! connection that stands, as a real service's process ending does.

use crate::link::admin_service::{
    self, Final, Purpose, Ran, Refused, Standing, VERBS, read_line, to_line, word,
};
use crate::link::frames::Principal;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::unix::OwnedWriteHalf;
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{Notify, mpsc, watch};
use tokio::task::JoinHandle;

/// How the fake answers a grants ask.
#[derive(Clone)]
pub enum Grants {
    List(Vec<String>),
    Unread,
    Silent,
}

/// What a scripted verb comes to.
pub enum Act {
    /// Exit 0 with the state the fake holds, taken as the root program
    /// starts: `{"kind":"state",...}`, or for a `show` `in_transition`
    /// while its count lasts. What an unscripted verb answers.
    State,
    /// Exit 0 or 1 with one object: `ran`.
    Answer {
        exit_code: i32,
        answer: serde_json::Value,
        stderr: String,
        stderr_cut: bool,
    },
    /// Ended any other way: `fault`, with its detail.
    Fault(String),
    /// The loop's install, the bytes and the digest its ask named, and the
    /// loop and its cap: exit 0 `loop_installed` where they agree, the loop
    /// laid, exit 1 `loop_refused` naming `digest` where not, and naming
    /// `count` for a ninth name. What an unscripted `install-loop` answers.
    Install {
        bytes: Vec<u8>,
        sha256: String,
        name: String,
        max_decodes: u64,
    },
    /// The loop `name` read back: the laid loop's header and bytes, naming
    /// it and its cap where `named` (version 10), or none. What an
    /// unscripted `loop` answers.
    ReadLoop { name: String, named: bool },
    /// Every laid loop in name order (version 10): what an unscripted
    /// `loops` answers.
    ListLoops,
    /// **One laid loop removed** (version 10): exit 0 `loop_removed`
    /// naming it, or `no_loop` where none of the name is laid. What an
    /// unscripted `remove_loop` answers.
    RemoveLoop { name: String },
    /// **A channel's conversation kept** (section 8.19): exit 0
    /// `conversation_kept` naming the channel, the conversation and the
    /// `at` the fake holds. What an unscripted `set_conversation` answers.
    SetConversation {
        channel: u64,
        conversation: Option<String>,
    },
    /// **The save points kept** (section 8.22): the root program's answer
    /// from the number and marks the fake holds. What an unscripted
    /// `keep_save_points` answers.
    KeepSavePoints { asked: admin_service::KeepAsk },
    /// A `read-loop` whose final is these bytes, as they stand, and then the
    /// close: a header and bytes that disagree with it.
    LoopRaw(Vec<u8>),
    /// The prompt's install, the bytes and the digest its ask named: what an
    /// unscripted `seed` answers.
    Seed { bytes: Vec<u8>, sha256: String },
    /// The prompt read back as the fake holds it: what an unscripted
    /// `read-prompt` answers.
    ReadPrompt,
    /// A `read-prompt` whose final is these bytes, as they stand, and then
    /// the close.
    PromptRaw(Vec<u8>),
    /// The listing the fake holds: what an unscripted `list-save-points`
    /// answers.
    SavePoints,
    /// A save point named for the next load: what an unscripted
    /// `restore_named` answers.
    RestoreNamed { save_point: String },
    /// The model's check: the configured exit and object
    /// ([`State::check`]). What an unscripted `check-model` answers.
    CheckModel,
    /// The state's seed, the frame and the digest its ask named: what an
    /// unscripted `seed_state` or `install_state` answers.
    SeedState { bytes: Vec<u8>, sha256: String },
    /// **A held turn's answer** (section 8.17): exit 0 `turn_released` or
    /// `turn_refused` naming the run and the turn, by the answer. What an
    /// unscripted `held_turn` answers; a test scripts `not_held`,
    /// `unanswered` or any other refusal by the line.
    HeldTurn {
        answer: admin_service::HeldAnswer,
        run: String,
        turn: String,
    },
    /// **The fixed tables' install** (section 8.18), the bytes and the
    /// digest its ask named: exit 0 `tables_installed` naming the digest,
    /// the length and the save point published where they agree, and exit 1
    /// `tables_refused` naming `digest` where not. What an unscripted
    /// `install_tables` answers.
    InstallTables { bytes: Vec<u8>, sha256: String },
    /// **A replay** (section 8.21): what [`State::replay_answer`] holds, once
    /// its last frame is in, or at once where [`State::replay_early`] says so.
    Replay { whole: Arc<Notify> },
    /// **A fork's end** (section 8.23): what [`State::fork_ended`] holds.
    EndFork,
    /// The schema's lay, the bytes and the frame's members: what an
    /// unscripted `lay_schema` answers.
    LaySchema {
        bytes: Vec<u8>,
        sha256: String,
        version: u64,
        origin: String,
        /// The frame's line asks for `routes`: the ask came on a connection
        /// of version 9 (section 8.16).
        routes_required: bool,
    },
    /// Gate-con's key and request made, as `gate-request` makes them: what
    /// an unscripted `gate-request` answers.
    GateRequest,
    /// The console's answer adopted, as `gate-adopt` adopts it: what an
    /// unscripted `gate-adopt` answers.
    GateAdopt { bytes: Vec<u8>, sha256: String },
    /// Refused before machine A, with a word of section 8.4 such as
    /// `grant_unread`: nothing ran.
    Refuse(Refused),
    /// Granted and admitted, and the root program could not be started.
    StartFails,
    /// The connection closes before the grant's read answers: nothing is
    /// taken, so nothing stands and nothing ends.
    Vanish,
    /// Admitted, then this refusal on the connection before `started` and
    /// a close, while the run goes on as `State` to its end: a later
    /// service refusing with a word after taking a run.
    RefuseTaken(Refused),
    /// As `RefuseTaken`, the refusal sent after `started`.
    RefuseAfterStart(Refused),
}

/// Where a scripted verb drops its control connection.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    Never,
    /// Once the run stands from its grant, while it is held before its
    /// start: `started_ms` is null, and nothing has been sent.
    Unstarted,
    /// Once the run stands, before `started` is sent.
    BeforeStarted,
    /// Once `started` is sent, while the run goes on.
    WhileRunning,
}

/// **One scripted invocation**, taken by the next verb ask it matches.
pub struct Script {
    /// The verb it answers; `None` answers any verb.
    pub verb: Option<String>,
    pub act: Act,
    /// Run as the root program starts, before the fake takes its state: a
    /// test writes the trace file here, as admin writes it just ahead.
    pub before: Option<Box<dyn FnOnce() + Send>>,
    /// Run once the state is taken, as admin writes while the verb runs.
    pub after: Option<Box<dyn FnOnce() + Send>>,
    /// The state the fake holds from then on.
    pub then_state: Option<String>,
    /// How long the root program runs before its final line.
    pub delay: Duration,
    /// Held after the run stands and before its root program starts, until
    /// notified: `started_ms` is null meanwhile.
    pub hold_start: Option<Arc<Notify>>,
    /// Held before the final line, until notified.
    pub release: Option<Arc<Notify>>,
    pub cut: Cut,
}

impl Script {
    /// A verb that exits 0 with the given object.
    pub fn answer(verb: Option<&str>, answer: serde_json::Value) -> Self {
        Self::of(
            verb,
            Act::Answer {
                exit_code: 0,
                answer,
                stderr: String::new(),
                stderr_cut: false,
            },
        )
    }

    pub fn of(verb: Option<&str>, act: Act) -> Self {
        Self {
            verb: verb.map(str::to_owned),
            act,
            before: None,
            after: None,
            then_state: None,
            delay: Duration::ZERO,
            hold_start: None,
            release: None,
            cut: Cut::Never,
        }
    }
}

/// **A loop the fake lays** (section 8.9): its bytes, digest, when it was
/// laid and its decode cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeLoop {
    pub bytes: Vec<u8>,
    pub sha256: String,
    pub laid: String,
    pub max_decodes: u64,
}

/// A message the test sends down the log connection standing.
enum LogOut {
    Line(Vec<u8>),
    Behind,
    Close,
}

/// What a test does to the fake before it judges an opening.
pub type BeforeOpening = Box<dyn FnOnce(&mut State) + Send>;

/// **What the fake holds**, which a test reads and sets through
/// `FakeService::with`.
pub struct State {
    pub instance: String,
    /// Refuse every opening of the purpose (`None`: of any purpose) with
    /// this refusal, after `answer_delay`; `full` is sent before the
    /// opening line is read, as the contract places it.
    pub refuse: Option<(Option<Purpose>, Refused)>,
    pub answer_delay: Duration,
    /// Sent in place of the answer, as it stands, and the connection closed.
    pub raw_answer: Option<Vec<u8>>,
    /// How long the fake waits for the opening line: the service's 10 s.
    pub opening_wait: Duration,
    pub grants: Grants,
    /// The verbs whose grant reads granted at the verb; `None` reads the
    /// grants answer's list.
    pub granted: Option<Vec<String>>,
    scripts: VecDeque<Script>,
    /// The state `show` answers.
    pub show_state: String,
    /// How many `show` runs answer `in_transition` before one answers the
    /// state.
    pub in_transition: usize,
    /// A delay added to every run of one verb, whatever its order.
    pub slow: Option<(String, Duration)>,
    /// A verb whose every run ends as a `fault`, no script taken.
    pub fails: Option<String>,
    /// The runs machine A holds, a `show` never among them.
    pub held: Vec<Standing>,
    ended: Option<Final>,
    /// Every verb whose root program started, with its principal.
    pub ran: Vec<(String, Principal)>,
    /// `start <verb>` as each root program starts and `end <verb>` as its
    /// final line is sent, in order.
    pub runs: Vec<String>,
    /// The one agent the fake serves, named by its first opening.
    pub agent: Option<String>,
    /// The relay's socket a trace connection is spliced to.
    pub relay: Option<PathBuf>,
    /// **At version 11, the trace connections' recorded answers** (contract
    /// section 8.5.3), one taken by each opening in order; with none queued
    /// a connection is answered as an agent with no feed yet: `open`, then
    /// `idle` naming line 1 at [`State::feed_idle`].
    pub feeds: VecDeque<crate::link::fake_feed::Served>,
    /// The same for the side connections (section 8.5.6).
    pub side_feeds: VecDeque<crate::link::fake_feed::Served>,
    /// Every line a connector sent on a trace connection at version 11,
    /// each with the connection's count from 1.
    pub feed_heard: Vec<(u64, Vec<u8>)>,
    /// **Lines a test queues after the recorded ones**, written on the
    /// trace connection standing within 20 ms, as a worker writes while
    /// the feed was quiet; counted in `feed_later_written` once written.
    pub feed_later: VecDeque<Vec<u8>>,
    pub feed_later_written: usize,
    /// **The service closes every trace connection** within 20 ms while
    /// set, as at a restart of its intake.
    pub close_feeds: bool,
    /// Trace connections opened at version 11.
    pub feed_conns: u64,
    /// While nothing is sent, an `idle` this often (5 s at the service).
    pub feed_idle: Duration,
    pub relay_died: bool,
    pub die_next: bool,
    pub window_next: bool,
    pub stall_next: bool,
    /// **Each agent's full-buffer setting and size** (section 8.5.4), held
    /// in the fake's memory as the service holds them: an agent with no
    /// entry is `hold` at the ceiling.
    pub trace_settings: std::collections::BTreeMap<String, (admin_service::OnFull, u64)>,
    /// The ceiling every agent's size is judged against (section 8.5.2).
    pub trace_ceiling: u64,
    /// Every `trace_full` line a connector sent, as sent.
    pub trace_full_heard: Vec<Vec<u8>>,
    /// A wait before each `trace_full` is answered.
    pub trace_full_delay: Duration,
    /// A word each `trace_full` that passes its shape is refused with,
    /// `agent_unknown` or `buffer_full`, nothing changed.
    pub trace_full_refuse: Option<&'static str>,
    /// The ceiling that refusal names, of any word, for a refusal outside
    /// the contract's shape.
    pub trace_full_refuse_ceiling: Option<u64>,
    /// Every log opening is admitted and closed at once, nothing sent.
    pub log_closes_at_once: bool,
    log: Option<(u64, mpsc::UnboundedSender<LogOut>)>,
    log_seq: u64,
    /// **Gate-con's folder on the fake's box**: its key, its kept request
    /// and its config, as `gate_request` and `gate_adopt` lay them.
    pub gate_dir: Option<tempfile::TempDir>,
    /// The bytes of every `gate_adopt` whose bytes all arrived, in order.
    pub adopts: Vec<Vec<u8>>,
    /// Every opening the fake answered `open`, by purpose.
    pub opened: Vec<Purpose>,
    /// The highest version the fake speaks: 10 by default, 14 for a service
    /// that keeps save points, 13 for one that takes a replay, 9 for a service
    /// of one loop, 8 for a service
    /// with no held turn's answer and no tables' install, 7 for a service
    /// with no schema lay and no state install, 6 for one whose final lines
    /// carry no run's time, 5 for a service
    /// with no state seed, 4 for one with no model's check, 3 for one with
    /// no prompt, 2 for a service of
    /// the loop and no enrollment, or 1 for one of the eight verbs alone.
    pub speaks: u64,
    /// Every version an opening asked, in order, refused or not.
    pub asked: Vec<u64>,
    /// Run one at each opening, before it is judged: a test replaces the
    /// service between two dials.
    pub before_openings: VecDeque<BeforeOpening>,
    /// How long an install's bytes may take after its line: the service's
    /// 10 seconds.
    pub bytes_wait: Duration,
    /// **The loops laid, by name** (section 8.9): `default` alone below
    /// version 10.
    pub loops: std::collections::BTreeMap<String, FakeLoop>,
    /// The bytes of every install whose bytes all arrived, in order.
    pub installs: Vec<Vec<u8>>,
    /// The loop and the cap each of [`State::installs`] named, `default`
    /// and none below version 10.
    pub installs_named: Vec<(String, Option<u64>)>,
    /// Every loop a `remove_loop` named, in order.
    pub removals: Vec<String>,
    /// **Every `set_conversation` the fake took** (section 8.19): the
    /// channel and the conversation, in order.
    pub conversations: Vec<(u64, Option<String>)>,
    /// The `at` a `conversation_kept` names: `next_load` by default.
    pub conversation_at: &'static str,
    /// **The prompt the next load seats**, as a `prompt` reads it back.
    pub prompt: FakePrompt,
    /// The bytes of every `install_prompt` whose bytes all arrived, in order.
    pub prompts: Vec<Vec<u8>>,
    /// The `save_points` object `list-save-points` answers.
    pub save_points: serde_json::Value,
    /// Every save point a `restore_named` named, in order.
    pub restores: Vec<String>,
    /// Every `keep_save_points` ask the fake took, its members as they came.
    pub keeps: Vec<serde_json::Value>,
    /// How many save points are kept (section 8.22): 10 by default.
    pub keep: u64,
    /// The marks that stand, in the order they were put.
    pub marks: Vec<admin_service::SavePointMark>,
    /// **What a `check_model` answers** (section 8.13): the root program's
    /// exit and its object. By default exit 0 and `model_checked` naming
    /// `bf16`, one file and [`FAKE_ARTIFACT`].
    pub check: (i32, serde_json::Value),
    /// How many `check_model` asks the fake took.
    pub checks: u64,
    /// The bytes of every `seed_state` and `install_state` whose bytes all
    /// arrived, in order.
    pub seeds: Vec<Vec<u8>>,
    /// The line each of [`State::seeds`] ran: `seed` for a `seed_state`,
    /// `install-state` for an `install_state` (section 8.16).
    pub seed_lines: Vec<&'static str>,
    /// The bytes of every `lay_schema` whose bytes all arrived, in order.
    pub lays: Vec<Vec<u8>>,
    /// **The schema laid**: its bytes, digest, version and origin, as a
    /// `lay_schema` that passed laid them.
    pub schema: Option<(Vec<u8>, String, u64, String)>,
    /// **Every `held_turn` the fake took** (section 8.17): the line it ran,
    /// and the run and turn it carried, in order.
    pub holds: Vec<(&'static str, String, String)>,
    /// The bytes of every `install_tables` whose bytes all arrived, in
    /// order (section 8.18).
    pub tables: Vec<Vec<u8>>,
    /// Every `replay` ask the fake took, its members as they came.
    pub replays: Vec<serde_json::Value>,
    /// Each frame of a replay as it came: its number and its bytes.
    pub replay_frames: Vec<(u64, Vec<u8>)>,
    /// What the root program answers a replay or a fork: its exit and its
    /// object.
    pub replay_answer: (i32, serde_json::Value),
    /// Whether a side connection stands, as a fork needs it (section 8.23).
    pub side_heard: bool,
    /// What the root program answers a fork's end.
    pub fork_ended: (i32, serde_json::Value),
    /// **The root program answers after this many frames**, before its
    /// input's end: the service sends its final line in place of a `fed`.
    pub replay_early: Option<u64>,
    /// The service's connection closes after this many frames.
    pub replay_cut: Option<u64>,
}

/// **Two of the root program's checks of a laying, mirrored** (section
/// 8.16 at WeaverAgent's `ea274ae2`): against the schema laid, each entry
/// keyed by a table's name read as its rows; a row of a table some named
/// append names whose `origin` is not `operator` refuses check `origin`
/// naming its column, the tables in the file's order, and then a 17th
/// `group` row of `routes` refuses check `group_routes`. Every other check
/// is a script's. The fake sends no parts, so a row's place is its index.
/// At every connection version, as the root program judges them. **First,
/// an entry of a table a rule names refuses `prompt_refused` naming
/// `entries`**, an empty array included, its sentence on standard error.
fn laying_refused(
    s: &State,
    frame: &crate::state_value::SeedFrame,
) -> Option<(serde_json::Value, String)> {
    use crate::schema_file::fixed_rows;
    let (bytes, ..) = s.schema.as_ref()?;
    let file = crate::schema_file::parse(bytes).ok()?;
    if let Some((key, table)) = frame.entries.iter().find_map(|(key, _)| {
        let ruled = |t: &&crate::schema_file::Table| {
            file.ruled(&t.name) && crate::state_value::names_a_table(key, [t.name.as_str()])
        };
        file.tables.iter().find(ruled).map(|t| (key, &t.name))
    }) {
        return Some((
            serde_json::json!({"kind": "prompt_refused", "cause": "entries"}),
            format!(
                "weaver-admin: install-state: the entry \"{key}\" is not the rows of the table it names: a rule fills \"{table}\", which no install does\n"
            ),
        ));
    }
    let rows = |table: &str| -> Vec<serde_json::Map<String, serde_json::Value>> {
        frame
            .entries
            .iter()
            .find(|(key, _)| key == table)
            .and_then(|(_, value)| serde_json::from_str(value.spelling()).ok())
            .unwrap_or_default()
    };
    let refusal = |table: &str, row: usize, check: &str, column: Option<&str>| {
        let mut object = serde_json::json!({
            "kind": "tables_refused",
            "cause": "check",
            "table": table,
            "row": row,
            "check": check,
        });
        if let Some(column) = column {
            object["column"] = column.into();
        }
        (object, String::new())
    };
    for table in file.tables.iter().filter(|t| file.marks_origin(&t.name)) {
        if let Some(row) = rows(&table.name)
            .iter()
            .position(|row| fixed_rows::judge_origin(row).is_err())
        {
            return Some(refusal(&table.name, row, "origin", Some("origin")));
        }
    }
    let routes = rows(crate::schema_file::fixed::ROUTES);
    fixed_rows::group_past_bound(&routes)
        .map(|row| refusal(crate::schema_file::fixed::ROUTES, row, "group_routes", None))
}

/// The artifact the fake's default `model_checked` names.
pub const FAKE_ARTIFACT: &str =
    "models--fake--base/snapshots/0123456789abcdef0123456789abcdef01234567/base.gguf";

/// **The prompt the fake holds for the next load** (section 8.12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FakePrompt {
    None,
    Kept {
        bytes: Vec<u8>,
        sha256: String,
        save_point: String,
    },
    Unkept {
        sha256: String,
        save_point: String,
    },
    Unknown {
        save_point: String,
    },
}

/// A fresh `instance`: 16 lowercase hex digits from the OS's random source.
fn draw() -> String {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).expect("the OS draws random bytes");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

/// The fake service.
pub struct FakeService {
    _dir: tempfile::TempDir,
    pub socket: PathBuf,
    state: Arc<Mutex<State>>,
    run: JoinHandle<()>,
    /// Bumped at a restart; dropped with the fake. Every connection
    /// closes at either.
    epoch: watch::Sender<u64>,
}

impl FakeService {
    /// A fake service standing at a temporary socket, granting `grants` and
    /// answering `show` with `state`.
    pub fn start(grants: &[&str], state: &str) -> Self {
        let dir = crate::test_dir::socket_dir().unwrap();
        let socket = dir.path().join(crate::test_dir::SOCKET);
        let state = Arc::new(Mutex::new(State {
            instance: draw(),
            refuse: None,
            answer_delay: Duration::ZERO,
            raw_answer: None,
            opening_wait: Duration::from_secs(10),
            grants: Grants::List(grants.iter().map(|g| (*g).to_owned()).collect()),
            granted: None,
            scripts: VecDeque::new(),
            show_state: state.to_owned(),
            in_transition: 0,
            slow: None,
            fails: None,
            held: Vec::new(),
            ended: None,
            ran: Vec::new(),
            runs: Vec::new(),
            agent: None,
            relay: None,
            feeds: VecDeque::new(),
            side_feeds: VecDeque::new(),
            feed_heard: Vec::new(),
            feed_later: VecDeque::new(),
            feed_later_written: 0,
            close_feeds: false,
            feed_conns: 0,
            feed_idle: Duration::from_secs(5),
            relay_died: false,
            die_next: false,
            window_next: false,
            stall_next: false,
            trace_settings: std::collections::BTreeMap::new(),
            trace_ceiling: 67_108_864,
            trace_full_heard: Vec::new(),
            trace_full_delay: Duration::ZERO,
            trace_full_refuse: None,
            trace_full_refuse_ceiling: None,
            log_closes_at_once: false,
            log: None,
            log_seq: 0,
            opened: Vec::new(),
            speaks: 10,
            replays: Vec::new(),
            replay_frames: Vec::new(),
            replay_answer: (0, serde_json::json!({"kind": "replaying"})),
            side_heard: true,
            fork_ended: (0, serde_json::json!({"kind": "fork_ended", "lost": 0})),
            replay_early: None,
            replay_cut: None,
            gate_dir: Some(crate::test_dir::tempdir().unwrap()),
            adopts: Vec::new(),
            asked: Vec::new(),
            before_openings: VecDeque::new(),
            bytes_wait: Duration::from_secs(10),
            loops: std::collections::BTreeMap::new(),
            installs: Vec::new(),
            installs_named: Vec::new(),
            removals: Vec::new(),
            conversations: Vec::new(),
            conversation_at: "next_load",
            prompt: FakePrompt::None,
            prompts: Vec::new(),
            save_points: serde_json::json!({"kind": "save_points", "lines": []}),
            restores: Vec::new(),
            keeps: Vec::new(),
            keep: 10,
            marks: Vec::new(),
            check: (
                0,
                serde_json::json!({
                    "kind": "model_checked",
                    "file_type": "bf16",
                    "files": 1,
                    "artifact": FAKE_ARTIFACT,
                }),
            ),
            checks: 0,
            seeds: Vec::new(),
            seed_lines: Vec::new(),
            lays: Vec::new(),
            schema: None,
            holds: Vec::new(),
            tables: Vec::new(),
        }));
        let listener = UnixListener::bind(&socket).unwrap();
        let shared = state.clone();
        let (epoch, _) = watch::channel(0u64);
        let epochs = epoch.clone();
        let run = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                tokio::spawn(serve(stream, shared.clone(), epochs.subscribe()));
            }
        });
        Self {
            _dir: dir,
            socket,
            state,
            run,
            epoch,
        }
    }

    /// Read or set what the fake holds.
    pub fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        f(&mut self.state.lock().unwrap())
    }

    /// Refuse every opening of `purpose` (`None`: any) with `word`.
    pub fn refuse(&self, purpose: Option<Purpose>, word: &str) {
        self.with(|s| {
            s.refuse = Some((
                purpose,
                Refused::new(word, format!("the fake refuses {word}")),
            ))
        });
    }

    /// Another run of `verb` came and went while every opening was refused, and
    /// none is refused from here: in one step, so no opening is answered between
    /// the end before it and its own.
    pub fn ended_since(&self, verb: &str) {
        self.with(|s| {
            s.ended = Some(Final::Ran(Ran {
                run: draw(),
                verb: verb.to_owned(),
                started_ms: None,
                elapsed_ms: None,
                exit_code: 0,
                answer: serde_json::json!({"kind": "valid"}),
                stderr: String::new(),
                stderr_cut: false,
            }));
            s.refuse = None;
        });
    }

    pub fn script(&self, script: Script) {
        self.with(|s| s.scripts.push_back(script));
    }

    /// **The service restarts**: every connection standing closes, a new
    /// `instance`, no run kept, every agent's trace settings back to `hold`
    /// and the ceiling (fixture N03), and a run it started goes on with its
    /// end recorded nowhere and sent to no one.
    pub fn restart(&self) {
        self.with(|s| {
            s.instance = draw();
            s.held.clear();
            s.trace_settings.clear();
            s.ended = None;
        });
        self.epoch.send_modify(|e| *e += 1);
    }

    /// The next trace opening is answered `open` and closed before any
    /// header byte, as a relay that died after the dial; every opening
    /// after it is refused `relay_unreachable`.
    pub fn relay_dies_next(&self) {
        self.with(|s| s.die_next = true);
    }

    /// The next trace opening is answered `open` and closed before any
    /// header byte, as a relay whose window passed; the next is admitted.
    pub fn window_passes_next(&self) {
        self.with(|s| s.window_next = true);
    }

    /// The next trace opening is answered `open` and closed before any
    /// header byte, as a relay whose window passed, and the one after it is
    /// answered `open` and sends nothing until the connector closes, as a
    /// relay that took the request late and is slow to answer.
    pub fn window_passes_then_stalls(&self) {
        self.with(|s| {
            s.window_next = true;
            s.stall_next = true;
        });
    }

    /// Send one message down the log connection standing, if one stands.
    pub fn log(&self, event: &admin_service::LogEvent) {
        self.send_log(LogOut::Line(event.to_line()));
    }

    /// Send raw bytes down the log connection standing, as they stand.
    pub fn log_raw(&self, bytes: &[u8]) {
        self.send_log(LogOut::Line(bytes.to_vec()));
    }

    /// `refused` `log_behind`, then the close.
    pub fn log_behind(&self) {
        self.send_log(LogOut::Behind);
    }

    /// Close the log connection standing, with nothing sent.
    pub fn log_close(&self) {
        self.send_log(LogOut::Close);
    }

    fn send_log(&self, out: LogOut) {
        if let Some((_, tx)) = &self.state.lock().unwrap().log {
            let _ = tx.send(out);
        }
    }
}

impl Drop for FakeService {
    /// The accept loop ends, and every connection closes as the epoch's
    /// sender goes with the fake.
    fn drop(&mut self) {
        self.run.abort();
        self.epoch.send_modify(|e| *e += 1);
    }
}

/// **The root program's name rule, as the fake judges it**: non-empty ASCII
/// letters, digits, `-` and `_`, and never `admin`.
fn name_judges(name: &str) -> bool {
    !name.is_empty()
        && name != "admin"
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// **A line naming a member twice, at any depth** (section 8.2): it
/// parses as JSON, and a reader that keeps every member finds one name
/// twice in one object. `serde_json::Value` keeps the last, so
/// `{"name":"evil","name":"triage"}` would read `triage`; the service
/// refuses it `ask_malformed` instead.
fn names_a_member_twice(line: &[u8]) -> bool {
    use serde::de::{Deserializer, Error, MapAccess, SeqAccess, Visitor};
    struct Unique;
    struct Each;
    impl<'de> serde::Deserialize<'de> for Unique {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            d.deserialize_any(Each)
        }
    }
    impl<'de> Visitor<'de> for Each {
        type Value = Unique;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a JSON value")
        }
        fn visit_bool<E: Error>(self, _: bool) -> Result<Unique, E> {
            Ok(Unique)
        }
        fn visit_i64<E: Error>(self, _: i64) -> Result<Unique, E> {
            Ok(Unique)
        }
        fn visit_u64<E: Error>(self, _: u64) -> Result<Unique, E> {
            Ok(Unique)
        }
        fn visit_f64<E: Error>(self, _: f64) -> Result<Unique, E> {
            Ok(Unique)
        }
        fn visit_str<E: Error>(self, _: &str) -> Result<Unique, E> {
            Ok(Unique)
        }
        fn visit_unit<E: Error>(self) -> Result<Unique, E> {
            Ok(Unique)
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Unique, A::Error> {
            while seq.next_element::<Unique>()?.is_some() {}
            Ok(Unique)
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Unique, A::Error> {
            let mut seen = std::collections::HashSet::new();
            while let Some(key) = map.next_key::<String>()? {
                if !seen.insert(key) {
                    return Err(A::Error::custom("a member named twice"));
                }
                map.next_value::<Unique>()?;
            }
            Ok(Unique)
        }
    }
    serde_json::from_slice::<serde_json::Value>(line).is_ok()
        && serde_json::from_slice::<Unique>(line).is_err()
}

async fn write(stream: &mut UnixStream, bytes: &[u8]) {
    let _ = stream.write_all(bytes).await;
}

fn refused(refusal: Refused) -> Vec<u8> {
    to_line(&serde_json::json!({ "refused": refusal }))
}

/// **One connection**: admission, the opening line, and its purpose.
async fn serve(mut stream: UnixStream, state: Arc<Mutex<State>>, mut epoch: watch::Receiver<u64>) {
    // **The peer is judged at accept**: the test's own uid alone.
    // SAFETY: geteuid takes nothing and cannot fail.
    let me = unsafe { libc::geteuid() };
    match stream.peer_cred() {
        Ok(cred) if cred.uid() == me => {}
        _ => return,
    }
    let (refuse, delay, raw, wait) = {
        let s = state.lock().unwrap();
        (
            s.refuse.clone(),
            s.answer_delay,
            s.raw_answer.clone(),
            s.opening_wait,
        )
    };
    if let Some((_, refusal)) = refuse.as_ref().filter(|(_, r)| r.word == word::FULL) {
        write(&mut stream, &refused(refusal.clone())).await;
        return;
    }
    let mut reader = BufReader::new(stream);
    let line = match tokio::time::timeout(wait, read_line(&mut reader, 4096)).await {
        Err(_) => {
            write(
                reader.get_mut(),
                &refused(Refused::new(word::OPENING_LATE, "no opening line in time")),
            )
            .await;
            return;
        }
        Ok(Ok(Some(line))) => line,
        Ok(Ok(None)) => return,
        Ok(Err(_)) => {
            write(
                reader.get_mut(),
                &refused(Refused::new(
                    word::OPENING_MALFORMED,
                    "past its bound or cut",
                )),
            )
            .await;
            return;
        }
    };
    let judged = judge(&line).and_then(|(version, purpose, agent)| {
        let mut s = state.lock().unwrap();
        if let Some(before) = s.before_openings.pop_front() {
            before(&mut s);
        }
        s.asked.push(version);
        // Version 12 is spoken by no service yet (section 8.21).
        if version > s.speaks || version == admin_service::UNSPOKEN {
            let mut refusal = Refused::new(word::VERSION_UNKNOWN, "a version above the service's");
            refusal.versions = Some(
                (1..=s.speaks)
                    .filter(|v| *v != admin_service::UNSPOKEN)
                    .collect(),
            );
            return Err(Box::new(refusal));
        }
        match &s.agent {
            Some(served) if *served != agent => Err(Box::new(Refused::new(
                word::NAME_REFUSED,
                "the fake serves one agent, and this is another",
            ))),
            Some(_) => Ok((version, purpose, agent)),
            None => {
                s.agent = Some(agent.clone());
                Ok((version, purpose, agent))
            }
        }
    });
    let (version, purpose, agent) = match judged {
        Ok(judged) => judged,
        Err(refusal) => {
            write(reader.get_mut(), &refused(*refusal)).await;
            return;
        }
    };
    tokio::time::sleep(delay).await;
    if let Some(raw) = raw {
        write(reader.get_mut(), &raw).await;
        return;
    }
    if let Some((only, refusal)) = refuse
        && only.is_none_or(|only| only == purpose)
    {
        write(reader.get_mut(), &refused(refusal)).await;
        return;
    }
    // **A restart or the fake's drop closes the connection**: the trace
    // and log futures are dropped with their streams; a control connection
    // closes its shared writer itself, since a verb's task holds it.
    match purpose {
        Purpose::Control => control(reader, state, epoch, version, agent).await,
        Purpose::Trace => {
            tokio::select! {
                () = trace(reader, state, version) => {}
                _ = epoch.changed() => {}
            }
        }
        Purpose::SideTrace => {
            tokio::select! {
                () = feed(reader, state, version, purpose) => {}
                _ = epoch.changed() => {}
            }
        }
        Purpose::Log => {
            tokio::select! {
                () = log(reader, state, version) => {}
                _ = epoch.changed() => {}
            }
        }
    }
}

/// The root program's input of a replay: its end, however it comes, lets the
/// run go on.
struct Whole(Arc<Notify>);

impl Drop for Whole {
    fn drop(&mut self) {
        self.0.notify_one();
    }
}

/// **Judge an opening line** as the contract's table does: its version,
/// judged against what the fake speaks by the caller, its purpose and its
/// agent.
fn judge(line: &[u8]) -> Result<(u64, Purpose, String), Box<Refused>> {
    let malformed = |why: &str| Refused::new(word::OPENING_MALFORMED, why);
    let value: serde_json::Value =
        serde_json::from_slice(line).map_err(|_| malformed("does not parse"))?;
    let body = value
        .as_object()
        .filter(|o| o.len() == 1)
        .and_then(|o| o.get("weaver_admin"))
        .and_then(|b| b.as_object())
        .ok_or_else(|| malformed("lacks a member"))?;
    let version = body
        .get("version")
        .and_then(|v| v.as_u64())
        .filter(|v| *v >= 1)
        .ok_or_else(|| malformed("the version is not a positive integer"))?;
    let (Some(purpose), Some(agent)) = (
        body.get("purpose").and_then(|p| p.as_str()),
        body.get("agent").and_then(|a| a.as_str()),
    ) else {
        return Err(Box::new(malformed("lacks a member")));
    };
    let purpose = match purpose {
        "control" => Purpose::Control,
        "trace" => Purpose::Trace,
        "log" => Purpose::Log,
        "side-trace" if version >= admin_service::SIDE_VERSION => Purpose::SideTrace,
        _ => {
            let mut refusal = Refused::new(word::PURPOSE_UNKNOWN, "not a purpose of version 1");
            refusal.purposes = Some(vec!["control".into(), "trace".into(), "log".into()]);
            return Err(Box::new(refusal));
        }
    };
    if !name_judges(agent) {
        return Err(Box::new(Refused::new(
            word::NAME_REFUSED,
            "the name fails the rule",
        )));
    }
    Ok((version, purpose, agent.to_owned()))
}

/// **A principal of exactly its shape** (section 8.4): `{"kind":"server"}`,
/// or `{"kind":"person","person_id":"pe-<16 lowercase hex>"}`, and no
/// other member.
fn principal(value: &serde_json::Value) -> Option<Principal> {
    let o = value.as_object()?;
    match (o.get("kind")?.as_str()?, o.len()) {
        ("server", 1) => Some(Principal::Server),
        ("person", 2) => {
            let id = o.get("person_id")?.as_str()?;
            let hex = id.strip_prefix("pe-")?;
            (hex.len() == 16 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))).then(
                || Principal::Person {
                    person_id: id.to_owned(),
                },
            )
        }
        _ => None,
    }
}

/// The writing half of a control connection, shared by its asks; `None`
/// once the fake has closed it.
type Writer = Arc<tokio::sync::Mutex<Option<OwnedWriteHalf>>>;

async fn say(writer: &Writer, bytes: &[u8]) {
    if let Some(w) = writer.lock().await.as_mut() {
        let _ = w.write_all(bytes).await;
    }
}

/// Close the connection's writing half: the connector reads its end.
async fn close(writer: &Writer) {
    if let Some(mut w) = writer.lock().await.take() {
        let _ = w.shutdown().await;
    }
}

fn open_line(state: &Arc<Mutex<State>>, purpose: Purpose, version: u64) -> Vec<u8> {
    let mut s = state.lock().unwrap();
    s.opened.push(purpose);
    to_line(&serde_json::json!({"open": {"version": version, "instance": s.instance}}))
}

/// **A control connection**: one ask at a time, each answered by a task of
/// its own, so a run goes on when the connection closes.
async fn control(
    reader: BufReader<UnixStream>,
    state: Arc<Mutex<State>>,
    mut epoch: watch::Receiver<u64>,
    version: u64,
    agent: String,
) {
    let open = open_line(&state, Purpose::Control, version);
    let (read, mut write_half) = reader.into_inner().into_split();
    let _ = write_half.write_all(&open).await;
    let writer: Writer = Arc::new(tokio::sync::Mutex::new(Some(write_half)));
    let outstanding = Arc::new(AtomicBool::new(false));
    let mut read = BufReader::new(read);
    // A replay's frames due after the one at hand, and who waits for the last.
    let mut series: Option<(u64, u64, Whole)> = None;
    loop {
        let next = tokio::select! {
            next = read_line(&mut read, 4096) => next,
            _ = epoch.changed() => {
                close(&writer).await;
                return;
            }
        };
        let line = match next {
            Ok(Some(line)) => line,
            Ok(None) => return,
            Err(_) => {
                say(
                    &writer,
                    &refused(Refused::new(word::ASK_MALFORMED, "past its bound")),
                )
                .await;
                close(&writer).await;
                return;
            }
        };
        // **A frame of the open series** (section 8.20, steps 3 and 4).
        if let Some((n, frames, whole)) = series.take()
            && outstanding.load(Ordering::SeqCst)
        {
            let ask: serde_json::Value = serde_json::from_slice(&line).unwrap_or_default();
            let length = ask["frame"]["length"].as_u64().unwrap_or(0);
            // Judged before a byte of it is held or waited for.
            let within = (1..=262_144).contains(&length);
            let mut bytes = vec![0u8; if within { length as usize } else { 0 }];
            if !within
                || read.read_exact(&mut bytes).await.is_err()
                || ask["frame"]["n"] != n
                || ask["frame"]["sha256"] != admin_service::sha256_hex(&bytes)
            {
                say(
                    &writer,
                    &refused(Refused::new(word::ASK_MALFORMED, "not the next frame")),
                )
                .await;
                close(&writer).await;
                return;
            }
            let (early, cut) = {
                let mut s = state.lock().unwrap();
                s.replay_frames.push((n, bytes));
                (s.replay_early == Some(n), s.replay_cut == Some(n))
            };
            if cut {
                close(&writer).await;
                return;
            }
            if early {
                continue;
            }
            say(&writer, &to_line(&serde_json::json!({"fed": {"n": n}}))).await;
            if n < frames {
                series = Some((n + 1, frames, whole));
            }
            continue;
        }
        if outstanding.load(Ordering::SeqCst) {
            say(
                &writer,
                &refused(Refused::new(word::ASK_OUTSTANDING, "one ask at a time")),
            )
            .await;
            close(&writer).await;
            return;
        }
        let malformed = || refused(Refused::new(word::ASK_MALFORMED, "not an ask of its shape"));
        let Some((name, body)) = serde_json::from_slice::<serde_json::Value>(&line)
            .ok()
            .and_then(|v| v.as_object().filter(|o| o.len() == 1).cloned())
            .and_then(|o| o.into_iter().next())
            .filter(|(_, body)| body.is_object())
        else {
            say(&writer, &malformed()).await;
            close(&writer).await;
            return;
        };
        // **An ask naming `length` frames bytes**: at version 2 an
        // `install_loop` alone, at 3 a `gate_adopt` too; anywhere else it is
        // malformed, since what follows can no longer be told from a line
        // (section 8.2).
        let framed = (version >= 2 && name == "install_loop")
            || (version >= 3 && name == "gate_adopt")
            || (version >= 4 && name == "install_prompt")
            || (version >= 6 && name == "seed_state")
            || (version >= 8 && (name == "lay_schema" || name == "install_state"))
            || (version >= 9 && name == "install_tables");
        if body.get("length").is_some() && !framed {
            say(&writer, &malformed()).await;
            close(&writer).await;
            return;
        }
        // **A member named twice is malformed** (section 8.2): for the
        // three asks of version 9, and from 10 the four loop asks.
        let judged_whole = (version >= 9
            && ["held_turn", "install_tables", "set_conversation"].contains(&name.as_str()))
            || (version >= admin_service::KEEP_VERSION && name == "keep_save_points")
            || (version >= 10
                && ["install_loop", "loop", "loops", "remove_loop"].contains(&name.as_str()));
        if judged_whole && names_a_member_twice(&line) {
            say(
                &writer,
                &refused(Refused::new(word::ASK_MALFORMED, "a member is named twice")),
            )
            .await;
            close(&writer).await;
            return;
        }
        // **A loop's name and cap** (section 8.9): required and judged from
        // version 10; below it the service reads neither member and acts on
        // `default` at the default cap, as WeaverAgent's service does.
        let loop_name = |body: &serde_json::Value| -> Result<String, &'static str> {
            if version < 10 {
                return Ok(admin_service::DEFAULT_LOOP.to_owned());
            }
            body.get("name")
                .and_then(serde_json::Value::as_str)
                .filter(|n| admin_service::is_loop_name(n))
                .map(str::to_owned)
                .ok_or("the loop's name is not 1 to 64 bytes of a to z, 0 to 9 and -, other than wires")
        };
        match name.as_str() {
            "grants" => {
                let grants = state.lock().unwrap().grants.clone();
                match grants {
                    Grants::List(verbs) => {
                        let line = to_line(&serde_json::json!({"grants": {"verbs": verbs}}));
                        say(&writer, &line).await;
                    }
                    Grants::Unread => {
                        say(
                            &writer,
                            &refused(Refused::new(word::GRANTS_UNREAD, "a read failed")),
                        )
                        .await;
                    }
                    Grants::Silent => {
                        outstanding.store(true, Ordering::SeqCst);
                    }
                }
            }
            "run" => {
                let line = {
                    let s = state.lock().unwrap();
                    // **`ended` at the asking connection's version**
                    // (version 7): its time only where that names it.
                    let ended = s.ended.clone().map(|e| at_version(e, version));
                    to_line(&serde_json::json!({"run": {
                        "instance": s.instance,
                        "standing": s.held,
                        "ended": ended,
                    }}))
                };
                say(&writer, &line).await;
            }
            "verb" => {
                let verb = body.get("verb").and_then(|v| v.as_str()).map(str::to_owned);
                let principal = body.get("principal").and_then(principal);
                let (Some(verb), Some(principal)) = (verb, principal) else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                if !VERBS.contains(&verb.as_str()) {
                    say(
                        &writer,
                        &refused(Refused::new(word::VERB_UNKNOWN, "not one of the eight")),
                    )
                    .await;
                    continue;
                }
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        verb,
                        principal,
                        Act::State,
                    )
                    .await;
                });
            }
            "install_loop" if framed => {
                // **The frame, then the bytes within the wait** (section
                // 8.9): a frame of another shape, or bytes late, is refused
                // `ask_malformed` and closes the connection.
                let length = body
                    .get("length")
                    .and_then(|l| l.as_u64())
                    .filter(|l| (1..=admin_service::LOOP_BOUND as u64).contains(l));
                let sha256 = body
                    .get("sha256")
                    .and_then(|d| d.as_str())
                    .filter(|d| admin_service::is_sha256(d))
                    .map(str::to_owned);
                let principal = body.get("principal").and_then(principal);
                let (Some(length), Some(sha256), Some(principal)) = (length, sha256, principal)
                else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                let loop_named = match loop_name(&body) {
                    Ok(name) => name,
                    Err(detail) => {
                        say(&writer, &refused(Refused::new(word::ASK_MALFORMED, detail))).await;
                        close(&writer).await;
                        return;
                    }
                };
                let cap = match body.get("max_decodes") {
                    None => None,
                    Some(cap) if version >= 10 => match cap
                        .as_u64()
                        .filter(|c| admin_service::MAX_DECODES.contains(c))
                    {
                        Some(cap) => Some(cap),
                        None => {
                            say(&writer, &malformed()).await;
                            close(&writer).await;
                            return;
                        }
                    },
                    Some(_) => None,
                };
                let wait = state.lock().unwrap().bytes_wait;
                let mut bytes = vec![0u8; length as usize];
                let got = tokio::time::timeout(wait, read.read_exact(&mut bytes)).await;
                if !matches!(got, Ok(Ok(_))) {
                    say(
                        &writer,
                        &refused(Refused::new(
                            word::ASK_MALFORMED,
                            "the bytes came late or short",
                        )),
                    )
                    .await;
                    close(&writer).await;
                    return;
                }
                {
                    let mut s = state.lock().unwrap();
                    s.installs.push(bytes.clone());
                    s.installs_named.push((loop_named.clone(), cap));
                }
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let act = Act::Install {
                        bytes,
                        sha256,
                        name: loop_named,
                        max_decodes: cap.unwrap_or(8),
                    };
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        "install-loop".into(),
                        principal,
                        act,
                    )
                    .await;
                });
            }
            "gate_request" if version >= 3 => {
                let Some(principal) = body.get("principal").and_then(principal) else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        "gate-request".into(),
                        principal,
                        Act::GateRequest,
                    )
                    .await;
                });
            }
            "gate_adopt" if framed => {
                // **Section 8.9's frame at its own bound** (section 8.11).
                let length = body
                    .get("length")
                    .and_then(|l| l.as_u64())
                    .filter(|l| (1..=admin_service::GATE_ANSWER_BOUND as u64).contains(l));
                let sha256 = body
                    .get("sha256")
                    .and_then(|d| d.as_str())
                    .filter(|d| admin_service::is_sha256(d))
                    .map(str::to_owned);
                let principal = body.get("principal").and_then(principal);
                let (Some(length), Some(sha256), Some(principal)) = (length, sha256, principal)
                else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                let wait = state.lock().unwrap().bytes_wait;
                let mut bytes = vec![0u8; length as usize];
                let got = tokio::time::timeout(wait, read.read_exact(&mut bytes)).await;
                if !matches!(got, Ok(Ok(_))) {
                    say(
                        &writer,
                        &refused(Refused::new(
                            word::ASK_MALFORMED,
                            "the bytes came late or short",
                        )),
                    )
                    .await;
                    close(&writer).await;
                    return;
                }
                state.lock().unwrap().adopts.push(bytes.clone());
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let act = Act::GateAdopt { bytes, sha256 };
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        "gate-adopt".into(),
                        principal,
                        act,
                    )
                    .await;
                });
            }
            "install_prompt" if framed => {
                // **Section 8.9's frame at the prompt's bound** (section
                // 8.12): a frame of another shape, or bytes late, is refused
                // `ask_malformed` and closes the connection.
                let length = body
                    .get("length")
                    .and_then(|l| l.as_u64())
                    .filter(|l| (1..=admin_service::PROMPT_BOUND as u64).contains(l));
                let sha256 = body
                    .get("sha256")
                    .and_then(|d| d.as_str())
                    .filter(|d| admin_service::is_sha256(d))
                    .map(str::to_owned);
                let principal = body.get("principal").and_then(principal);
                let (Some(length), Some(sha256), Some(principal)) = (length, sha256, principal)
                else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                let wait = state.lock().unwrap().bytes_wait;
                let mut bytes = vec![0u8; length as usize];
                let got = tokio::time::timeout(wait, read.read_exact(&mut bytes)).await;
                if !matches!(got, Ok(Ok(_))) {
                    say(
                        &writer,
                        &refused(Refused::new(
                            word::ASK_MALFORMED,
                            "the bytes came late or short",
                        )),
                    )
                    .await;
                    close(&writer).await;
                    return;
                }
                state.lock().unwrap().prompts.push(bytes.clone());
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let act = Act::Seed { bytes, sha256 };
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        admin_service::prompt_line(version).into(),
                        principal,
                        act,
                    )
                    .await;
                });
            }
            "seed_state" | "install_state" if framed => {
                // **Section 8.9's frame at the seed's bound** (section
                // 8.14): a frame of another shape, or bytes late, is refused
                // `ask_malformed` and closes the connection.
                let length = body
                    .get("length")
                    .and_then(|l| l.as_u64())
                    .filter(|l| (1..=crate::state_value::SEED_FRAME_BOUND as u64).contains(l));
                let sha256 = body
                    .get("sha256")
                    .and_then(|d| d.as_str())
                    .filter(|d| admin_service::is_sha256(d))
                    .map(str::to_owned);
                let principal = body.get("principal").and_then(principal);
                let (Some(length), Some(sha256), Some(principal)) = (length, sha256, principal)
                else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                let wait = state.lock().unwrap().bytes_wait;
                let mut bytes = vec![0u8; length as usize];
                let got = tokio::time::timeout(wait, read.read_exact(&mut bytes)).await;
                if !matches!(got, Ok(Ok(_))) {
                    say(
                        &writer,
                        &refused(Refused::new(
                            word::ASK_MALFORMED,
                            "the bytes came late or short",
                        )),
                    )
                    .await;
                    close(&writer).await;
                    return;
                }
                let line = if name == "install_state" {
                    "install-state"
                } else {
                    "seed"
                };
                {
                    let mut s = state.lock().unwrap();
                    s.seeds.push(bytes.clone());
                    s.seed_lines.push(line);
                }
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let act = Act::SeedState { bytes, sha256 };
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        line.into(),
                        principal,
                        act,
                    )
                    .await;
                });
            }
            "lay_schema" if framed => {
                // **Section 8.9's frame at the schema's bound, with its two
                // members** (section 8.16): a frame of another shape, or
                // bytes late, is refused `ask_malformed` and closes the
                // connection.
                let length = body
                    .get("length")
                    .and_then(|l| l.as_u64())
                    .filter(|l| (1..=admin_service::SCHEMA_BOUND as u64).contains(l));
                let sha256 = body
                    .get("sha256")
                    .and_then(|d| d.as_str())
                    .filter(|d| admin_service::is_sha256(d))
                    .map(str::to_owned);
                let schema_version = body
                    .get("version")
                    .and_then(|v| v.as_u64())
                    .filter(|v| (1..=i64::MAX as u64).contains(v));
                let origin = body
                    .get("origin")
                    .and_then(|o| o.as_str())
                    .filter(|o| {
                        (1..=admin_service::ORIGIN_BOUND).contains(&o.len())
                            && o.bytes().all(|b| (0x20..=0x7e).contains(&b))
                    })
                    .map(str::to_owned);
                let principal = body.get("principal").and_then(principal);
                let (
                    Some(length),
                    Some(sha256),
                    Some(schema_version),
                    Some(origin),
                    Some(principal),
                ) = (length, sha256, schema_version, origin, principal)
                else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                let wait = state.lock().unwrap().bytes_wait;
                let mut bytes = vec![0u8; length as usize];
                let got = tokio::time::timeout(wait, read.read_exact(&mut bytes)).await;
                if !matches!(got, Ok(Ok(_))) {
                    say(
                        &writer,
                        &refused(Refused::new(
                            word::ASK_MALFORMED,
                            "the bytes came late or short",
                        )),
                    )
                    .await;
                    close(&writer).await;
                    return;
                }
                state.lock().unwrap().lays.push(bytes.clone());
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let act = Act::LaySchema {
                        bytes,
                        sha256,
                        version: schema_version,
                        origin,
                        routes_required: version >= admin_service::HOLD_VERSION,
                    };
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        "lay-schema".into(),
                        principal,
                        act,
                    )
                    .await;
                });
            }
            "install_tables" if framed => {
                // **Section 8.9's frame at the tables' bound** (section
                // 8.18): a frame of another shape, or bytes late, is refused
                // `ask_malformed` and closes the connection.
                let length = body
                    .get("length")
                    .and_then(|l| l.as_u64())
                    .filter(|l| (1..=admin_service::TABLES_BOUND as u64).contains(l));
                let sha256 = body
                    .get("sha256")
                    .and_then(|d| d.as_str())
                    .filter(|d| admin_service::is_sha256(d))
                    .map(str::to_owned);
                let principal = body.get("principal").and_then(principal);
                let (Some(length), Some(sha256), Some(principal)) = (length, sha256, principal)
                else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                let wait = state.lock().unwrap().bytes_wait;
                let mut bytes = vec![0u8; length as usize];
                let got = tokio::time::timeout(wait, read.read_exact(&mut bytes)).await;
                if !matches!(got, Ok(Ok(_))) {
                    say(
                        &writer,
                        &refused(Refused::new(
                            word::ASK_MALFORMED,
                            "the bytes came late or short",
                        )),
                    )
                    .await;
                    close(&writer).await;
                    return;
                }
                state.lock().unwrap().tables.push(bytes.clone());
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let act = Act::InstallTables { bytes, sha256 };
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        "install-tables".into(),
                        principal,
                        act,
                    )
                    .await;
                });
            }
            "replay" | "fork"
                if version
                    >= match name.as_str() {
                        "fork" => admin_service::SIDE_VERSION,
                        _ => admin_service::REPLAY_VERSION,
                    } =>
            {
                let (Some(frames), Some(principal)) = (
                    body.get("frames").and_then(|f| f.as_u64()),
                    body.get("principal").and_then(principal),
                ) else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                // **A fork needs a side connection** (section 8.23).
                if name == "fork" && !state.lock().unwrap().side_heard {
                    let closed = Refused::new(word::SIDE_FEED_CLOSED, "no side connection stands");
                    say(&writer, &refused(closed)).await;
                    continue;
                }
                state.lock().unwrap().replays.push(body.clone());
                let whole = Arc::new(Notify::new());
                series = Some((1, frames, Whole(whole.clone())));
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let act = Act::Replay { whole };
                    let verb = name;
                    run(&state, &writer, &outstanding, version, verb, principal, act).await;
                });
            }
            "held_turn" if version >= 9 => {
                // **The answer, the run and the turn** (section 8.17): an
                // answer of `release` or `refuse`, the run and the turn each
                // a string of 1 to 256 bytes with no control character; a
                // member of another shape is `ask_malformed`.
                let answer = body
                    .get("answer")
                    .and_then(|a| a.as_str())
                    .and_then(|a| match a {
                        "release" => Some(admin_service::HeldAnswer::Release),
                        "refuse" => Some(admin_service::HeldAnswer::Refuse),
                        _ => None,
                    });
                let id = |key: &str| {
                    body.get(key)
                        .and_then(|v| v.as_str())
                        .filter(|v| admin_service::is_held_id(v))
                        .map(str::to_owned)
                };
                let principal = body.get("principal").and_then(principal);
                let (Some(answer), Some(held_run), Some(turn), Some(principal)) =
                    (answer, id("run"), id("turn"), principal)
                else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                state
                    .lock()
                    .unwrap()
                    .holds
                    .push((answer.line(), held_run.clone(), turn.clone()));
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let act = Act::HeldTurn {
                        answer,
                        run: held_run,
                        turn,
                    };
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        answer.line().into(),
                        principal,
                        act,
                    )
                    .await;
                });
            }
            "prompt" | "save_points" if version >= 4 => {
                let Some(principal) = body.get("principal").and_then(principal) else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                let (verb, act) = if name == "prompt" {
                    ("read-prompt", Act::ReadPrompt)
                } else {
                    ("list-save-points", Act::SavePoints)
                };
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        verb.into(),
                        principal,
                        act,
                    )
                    .await;
                });
            }
            "restore_named" if version >= 4 => {
                let save_point = body
                    .get("save_point")
                    .and_then(|v| v.as_str())
                    .filter(|v| (1..=admin_service::SAVE_POINT_BOUND).contains(&v.len()))
                    .map(str::to_owned);
                let principal = body.get("principal").and_then(principal);
                let (Some(save_point), Some(principal)) = (save_point, principal) else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                state.lock().unwrap().restores.push(save_point.clone());
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let act = Act::RestoreNamed { save_point };
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        "restore".into(),
                        principal,
                        act,
                    )
                    .await;
                });
            }
            "check_model" if version >= 5 => {
                let Some(principal) = body.get("principal").and_then(principal) else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                state.lock().unwrap().checks += 1;
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        "check-model".into(),
                        principal,
                        Act::CheckModel,
                    )
                    .await;
                });
            }
            "loop" if version >= 2 => {
                let Some(principal) = body.get("principal").and_then(principal) else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                let loop_named = match loop_name(&body) {
                    Ok(name) => name,
                    Err(detail) => {
                        say(&writer, &refused(Refused::new(word::ASK_MALFORMED, detail))).await;
                        close(&writer).await;
                        return;
                    }
                };
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let act = Act::ReadLoop {
                        name: loop_named,
                        named: version >= 10,
                    };
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        "read-loop".into(),
                        principal,
                        act,
                    )
                    .await;
                });
            }
            "loops" if version >= 10 => {
                // Members beside the principal are not read, as the service
                // reads none.
                let principal = body.get("principal").and_then(principal);
                let Some(principal) = principal else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        "read-loop".into(),
                        principal,
                        Act::ListLoops,
                    )
                    .await;
                });
            }
            "remove_loop" if version >= 10 => {
                let Some(principal) = body.get("principal").and_then(principal) else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                let loop_named = match body.get("name").map(|_| loop_name(&body)) {
                    Some(Ok(name)) => name,
                    Some(Err(detail)) => {
                        say(&writer, &refused(Refused::new(word::ASK_MALFORMED, detail))).await;
                        close(&writer).await;
                        return;
                    }
                    None => {
                        say(&writer, &malformed()).await;
                        close(&writer).await;
                        return;
                    }
                };
                state.lock().unwrap().removals.push(loop_named.clone());
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let act = Act::RemoveLoop { name: loop_named };
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        "remove-loop".into(),
                        principal,
                        act,
                    )
                    .await;
                });
            }
            "set_conversation" if version >= 9 => {
                // **The channel and the conversation** (section 8.19): an
                // integer from 0 to 2^53 - 1, and `null` or 1 to 64 bytes of
                // the grammar; a member of another shape is `ask_malformed`.
                let channel = body
                    .get("channel")
                    .and_then(|c| c.as_u64())
                    .filter(|c| *c <= admin_service::CHANNEL_MAX);
                let conversation = match body.get("conversation") {
                    Some(serde_json::Value::Null) => Some(None),
                    Some(serde_json::Value::String(c)) if admin_service::is_conversation(c) => {
                        Some(Some(c.clone()))
                    }
                    _ => None,
                };
                let principal = body.get("principal").and_then(principal);
                let (Some(channel), Some(conversation), Some(principal)) =
                    (channel, conversation, principal)
                else {
                    say(
                        &writer,
                        &refused(Refused::new(
                            word::ASK_MALFORMED,
                            "the conversation is not null or 1 to 64 bytes of ASCII letters, digits, ., _ and -",
                        )),
                    )
                    .await;
                    close(&writer).await;
                    return;
                };
                state
                    .lock()
                    .unwrap()
                    .conversations
                    .push((channel, conversation.clone()));
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let act = Act::SetConversation {
                        channel,
                        conversation,
                    };
                    run(
                        &state,
                        &writer,
                        &outstanding,
                        version,
                        "set-conversation".into(),
                        principal,
                        act,
                    )
                    .await;
                });
            }
            "keep_save_points" if version >= admin_service::KEEP_VERSION => {
                // **One of the three** (section 8.22), each value of its
                // shape, and the principal; anything else is
                // `ask_malformed`.
                let mut members = body.as_object().cloned().unwrap_or_default();
                let principal = members.remove("principal").and_then(|p| principal(&p));
                let asked = (members.len() == 1)
                    .then(|| serde_json::from_value(serde_json::Value::Object(members)).ok())
                    .flatten()
                    .filter(admin_service::KeepAsk::admitted);
                let (Some(asked), Some(principal)) = (asked, principal) else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                state.lock().unwrap().keeps.push(body.clone());
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let act = Act::KeepSavePoints { asked };
                    let verb = "keep-save-points".into();
                    run(&state, &writer, &outstanding, version, verb, principal, act).await;
                });
            }
            "end_fork" if version >= admin_service::SIDE_VERSION => {
                let principal = body.get("principal").and_then(principal);
                let Some(principal) =
                    principal.filter(|_| body.as_object().is_some_and(|b| b.len() == 1))
                else {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                };
                outstanding.store(true, Ordering::SeqCst);
                let (state, writer, outstanding) =
                    (state.clone(), writer.clone(), outstanding.clone());
                tokio::spawn(async move {
                    let (act, verb) = (Act::EndFork, "end-fork".into());
                    run(&state, &writer, &outstanding, version, verb, principal, act).await;
                });
            }
            // **The full-buffer setting and the size** (section 8.5.4): any
            // member but the two, or an `on_full` of another word, is
            // `ask_malformed` and closes; the word a test sets is answered
            // next, as `agent_unknown` comes before the size is judged; a
            // size outside the floor to the ceiling is `buffer_refused`,
            // naming the ceiling, and changes nothing. Answered at once,
            // never `busy`, its lines in the service's member order.
            "trace_full" if version >= admin_service::FEED_VERSION => {
                state.lock().unwrap().trace_full_heard.push(line.clone());
                let members = body.as_object().unwrap();
                let on_full = members
                    .get("on_full")
                    .map(|v| v.as_str().and_then(admin_service::OnFull::parse));
                let shaped = members.keys().all(|k| k == "on_full" || k == "buffer")
                    && on_full.is_none_or(|o| o.is_some());
                if !shaped {
                    say(&writer, &malformed()).await;
                    close(&writer).await;
                    return;
                }
                let delay = state.lock().unwrap().trace_full_delay;
                tokio::time::sleep(delay).await;
                let answer = {
                    let mut s = state.lock().unwrap();
                    let ceiling = s.trace_ceiling;
                    let buffer = members.get("buffer").map(|b| {
                        b.as_u64()
                            .filter(|b| (admin_service::BUFFER_FLOOR..=ceiling).contains(b))
                    });
                    if let Some(word) = s.trace_full_refuse {
                        let mut refused =
                            serde_json::json!({"word": word, "detail": "the fake's word"});
                        if let Some(ceiling) = s.trace_full_refuse_ceiling {
                            refused["ceiling"] = ceiling.into();
                        }
                        Err(to_line(&serde_json::json!({ "refused": refused })))
                    } else if let Some(None) = buffer {
                        Err(format!(
                            "{{\"refused\":{{\"word\":\"{}\",\"detail\":\"the buffer is not an integer from 33554432 to the ceiling\",\"ceiling\":{ceiling}}}}}\n",
                            word::BUFFER_REFUSED
                        )
                        .into_bytes())
                    } else {
                        let entry = s
                            .trace_settings
                            .entry(agent.clone())
                            .or_insert((admin_service::OnFull::Hold, ceiling));
                        if let Some(Some(on_full)) = on_full {
                            entry.0 = on_full;
                        }
                        if let Some(Some(buffer)) = buffer {
                            entry.1 = buffer;
                        }
                        Ok(format!(
                            "{{\"trace_full\":{{\"on_full\":\"{}\",\"buffer\":{},\"ceiling\":{ceiling}}}}}\n",
                            entry.0.as_str(),
                            entry.1
                        )
                        .into_bytes())
                    }
                };
                match answer {
                    Ok(line) | Err(line) => say(&writer, &line).await,
                }
            }
            _ => {
                say(
                    &writer,
                    &refused(Refused::new(
                        word::ASK_UNKNOWN,
                        format!("not an ask of version {version}"),
                    )),
                )
                .await;
            }
        }
    }
}

/// The answer a verb gives from the state the fake holds, a `show` taking
/// one of its `in_transition` count.
fn state_answer(s: &mut State, show: bool) -> serde_json::Value {
    if show && s.in_transition > 0 {
        s.in_transition -= 1;
        return serde_json::json!({"kind": "in_transition", "constituents": [4100]});
    }
    let load = if s.show_state == "idle" {
        serde_json::json!({"declaration": "sha-show"})
    } else {
        serde_json::Value::Null
    };
    serde_json::json!({"kind": "state", "state": s.show_state, "load": load})
}

/// **One verb ask, to its final line**: the grant read in the request, then
/// machine A, then the run. `unscripted` is what it comes to where no
/// script takes it: the state the fake holds for a verb, and the loop's own
/// for `install-loop` and `read-loop`.
///
/// **The ask's flag is cleared before its last line goes out**, so the
/// connector's next ask, sent as soon as that line arrives, never meets
/// `ask_outstanding`.
async fn run(
    state: &Arc<Mutex<State>>,
    writer: &Writer,
    outstanding: &AtomicBool,
    version: u64,
    verb: String,
    principal: Principal,
    unscripted: Act,
) {
    let last_line = async |bytes: Vec<u8>| {
        outstanding.store(false, Ordering::SeqCst);
        say(writer, &bytes).await;
    };
    // **Never held nor kept as ended**: a `show`, and a `read-loop`, which
    // starts beside any run (section 8.9).
    let show = ["show", "read-loop", "read-prompt", "list-save-points"].contains(&verb.as_str());
    // The script it takes, the grant's read and machine A, under one lock.
    let admitted = {
        let mut s = state.lock().unwrap();
        let script = if s.fails.as_deref() == Some(verb.as_str()) {
            Script::of(None, Act::Fault(format!("{verb} faulted")))
        } else {
            let at = s.scripts.iter().position(|script| match &script.verb {
                Some(v) => *v == verb,
                None => true,
            });
            at.and_then(|at| s.scripts.remove(at))
                .unwrap_or_else(|| Script::of(None, unscripted))
        };
        // **The grant is read first** (section 8.4): a scripted
        // `grant_unread` is that read failing; `not_granted` whatever
        // stands; any other scripted refusal only for a granted verb.
        let scripted = match &script.act {
            Act::Refuse(refusal) => Some(refusal.clone()),
            _ => None,
        };
        let granted = s
            .granted
            .clone()
            .unwrap_or_else(|| match &s.grants {
                Grants::List(verbs) => verbs.clone(),
                _ => Vec::new(),
            })
            .contains(&verb);
        if let Some(refusal) = scripted.clone().filter(|r| r.word == word::GRANT_UNREAD) {
            Err(refusal)
        } else if !granted {
            Err(Refused::new(word::NOT_GRANTED, "the grant's read exited 1"))
        } else if let Some(refusal) = scripted {
            Err(refusal)
        } else {
            let holder = s.held.first().cloned();
            let beside = holder
                .as_ref()
                .is_some_and(|h| verb == "force-unload" && h.verb == "unload" && s.held.len() == 1);
            match holder {
                Some(holder) if !show && !beside => {
                    let mut refusal = Refused::new(word::BUSY, "another run stands");
                    refusal.run = Some(holder.run);
                    Err(refusal)
                }
                _ => {
                    let run = draw();
                    if !show {
                        s.held.push(Standing {
                            run: run.clone(),
                            verb: verb.clone(),
                            started_ms: None,
                        });
                    }
                    Ok((run, s.instance.clone(), script))
                }
            }
        }
    };
    let (run, instance, script) = match admitted {
        Ok(admitted) => admitted,
        Err(refusal) => {
            last_line(refused(refusal)).await;
            return;
        }
    };
    let Script {
        act,
        before,
        after,
        then_state,
        delay,
        hold_start,
        release,
        cut,
        ..
    } = script;
    let act = match act {
        Act::Vanish => {
            state.lock().unwrap().held.retain(|h| h.run != run);
            close(writer).await;
            return;
        }
        Act::RefuseTaken(refusal) => {
            say(writer, &refused(refusal)).await;
            close(writer).await;
            Act::State
        }
        other => other,
    };
    let (act, after_start) = match act {
        Act::RefuseAfterStart(refusal) => (Act::State, Some(refusal)),
        other => (other, None),
    };
    if cut == Cut::Unstarted {
        close(writer).await;
    }
    if let Some(gate) = hold_start {
        gate.notified().await;
    }
    if matches!(act, Act::StartFails) {
        state.lock().unwrap().held.retain(|h| h.run != run);
        last_line(refused(Refused::new(
            word::NOT_STARTED,
            "the root program could not start",
        )))
        .await;
        return;
    }
    // **The root program starts**, and the run's time with it (version 7):
    // one wall-clock reading is the standing run's `started_ms` and the
    // final line's, and `elapsed_ms` runs from it, so a run held before its
    // start counts none of the wait.
    let started_ms = now_ms();
    let began = std::time::Instant::now();
    {
        let mut s = state.lock().unwrap();
        if let Some(held) = s.held.iter_mut().find(|h| h.run == run) {
            held.started_ms = Some(started_ms);
        }
        s.ran.push((verb.clone(), principal));
        s.runs.push(format!("start {verb}"));
    }
    if let Some(hook) = before {
        hook();
    }
    let snapshot = state_answer(&mut state.lock().unwrap(), verb == "show");
    if let Some(hook) = after {
        hook();
    }
    if let Some(then) = then_state {
        state.lock().unwrap().show_state = then;
    }
    if cut == Cut::BeforeStarted {
        close(writer).await;
    }
    say(
        writer,
        &to_line(&serde_json::json!({"started": {"run": run}})),
    )
    .await;
    if let Some(refusal) = after_start {
        say(writer, &refused(refusal)).await;
        close(writer).await;
    }
    if cut == Cut::WhileRunning {
        close(writer).await;
    }
    let slow = state.lock().unwrap().slow.clone();
    let slow = slow
        .filter(|(v, _)| *v == verb)
        .map_or(Duration::ZERO, |(_, d)| d);
    tokio::time::sleep(delay + slow).await;
    if let Some(gate) = release {
        gate.notified().await;
    }
    if let Act::Replay { whole } = &act {
        whole.notified().await;
    }
    // **A prompt's read's final is its header and bytes, or a bare
    // answer**, never a run's line, and it is kept nowhere (section 8.12).
    if matches!(act, Act::ReadPrompt | Act::PromptRaw(_)) {
        let raw = matches!(act, Act::PromptRaw(_));
        let out = {
            let mut s = state.lock().unwrap();
            s.runs.push(format!("end {verb}"));
            match act {
                Act::PromptRaw(raw) => raw,
                _ => match &s.prompt {
                    FakePrompt::Kept {
                        bytes,
                        sha256,
                        save_point,
                    } => {
                        let mut out = to_line(&serde_json::json!({"prompt": {
                            "length": bytes.len(), "sha256": sha256, "save_point": save_point,
                        }}));
                        out.extend_from_slice(bytes);
                        out
                    }
                    FakePrompt::None => to_line(&serde_json::json!({"prompt": {"none": {}}})),
                    FakePrompt::Unkept { sha256, save_point } => to_line(
                        &serde_json::json!({"prompt": {"unkept": {"sha256": sha256, "save_point": save_point}}}),
                    ),
                    FakePrompt::Unknown { save_point } => to_line(
                        &serde_json::json!({"prompt": {"unknown": {"save_point": save_point}}}),
                    ),
                },
            }
        };
        last_line(out).await;
        if raw {
            close(writer).await;
        }
        return;
    }
    // **A read's final is its header and bytes, or none, or the list**,
    // never a run's line, and it is kept nowhere.
    if matches!(act, Act::ReadLoop { .. } | Act::LoopRaw(_) | Act::ListLoops) {
        let raw = matches!(act, Act::LoopRaw(_));
        let out = {
            let mut s = state.lock().unwrap();
            s.runs.push(format!("end {verb}"));
            match act {
                Act::LoopRaw(raw) => raw,
                Act::ListLoops => {
                    let listed: Vec<serde_json::Value> = s
                        .loops
                        .iter()
                        .map(|(name, l)| {
                            serde_json::json!({
                                "name": name, "sha256": l.sha256, "bytes": l.bytes.len(),
                                "laid": l.laid, "max_decodes": l.max_decodes,
                            })
                        })
                        .collect();
                    to_line(&serde_json::json!({ "loops": listed }))
                }
                Act::ReadLoop { name, named } => match s.loops.get(&name) {
                    Some(l) => {
                        let mut header = serde_json::json!({
                            "length": l.bytes.len(), "sha256": l.sha256, "laid": l.laid,
                        });
                        if named {
                            header["name"] = name.clone().into();
                            header["max_decodes"] = l.max_decodes.into();
                        }
                        let mut out = to_line(&serde_json::json!({ "loop": header }));
                        out.extend_from_slice(&l.bytes);
                        out
                    }
                    None => to_line(&serde_json::json!({"loop": {"none": {}}})),
                },
                _ => unreachable!("a read's act"),
            }
        };
        last_line(out).await;
        if raw {
            close(writer).await;
        }
        return;
    }
    let final_line = {
        let mut s = state.lock().unwrap();
        let last = match act {
            Act::State => Final::Ran(Ran {
                run: run.clone(),
                verb: verb.clone(),
                started_ms: None,
                elapsed_ms: None,
                exit_code: 0,
                answer: snapshot,
                stderr: String::new(),
                stderr_cut: false,
            }),
            Act::Answer {
                exit_code,
                answer,
                stderr,
                stderr_cut,
            } => Final::Ran(Ran {
                run: run.clone(),
                verb: verb.clone(),
                started_ms: None,
                elapsed_ms: None,
                exit_code,
                answer,
                stderr,
                stderr_cut,
            }),
            Act::Fault(detail) => Final::Fault(admin_service::Fault {
                run: run.clone(),
                verb: verb.clone(),
                started_ms: None,
                elapsed_ms: None,
                detail,
            }),
            Act::Install {
                bytes,
                sha256,
                name,
                max_decodes,
            } => {
                // **The root program's install** (section 8.9): the digest,
                // then a ninth name refused `count`, then the loop of the
                // name laid, replacing that loop alone.
                let digest = admin_service::sha256_hex(&bytes);
                let ninth =
                    !s.loops.contains_key(&name) && s.loops.len() >= admin_service::LOOPS_BOUND;
                let (exit_code, answer) = if digest != sha256 {
                    (
                        1,
                        serde_json::json!({"kind": "loop_refused", "cause": "digest"}),
                    )
                } else if ninth {
                    (
                        1,
                        serde_json::json!({"kind": "loop_refused", "cause": "count"}),
                    )
                } else {
                    let laid = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
                    let length = bytes.len();
                    s.loops.insert(
                        name.clone(),
                        FakeLoop {
                            bytes,
                            sha256: digest.clone(),
                            laid,
                            max_decodes,
                        },
                    );
                    (
                        0,
                        serde_json::json!({
                            "kind": "loop_installed", "sha256": digest, "bytes": length,
                            "name": name, "max_decodes": max_decodes,
                        }),
                    )
                };
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code,
                    answer,
                    stderr: String::new(),
                    stderr_cut: false,
                })
            }
            Act::GateRequest => {
                let (exit_code, answer) = gate_request(&s);
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code,
                    answer,
                    stderr: String::new(),
                    stderr_cut: false,
                })
            }
            Act::GateAdopt { bytes, sha256 } => {
                let (exit_code, answer) = gate_adopt(&s, &bytes, &sha256);
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code,
                    answer,
                    stderr: String::new(),
                    stderr_cut: false,
                })
            }
            Act::Seed { bytes, sha256 } => {
                // **The root program's judge** (section 8.12): the digest,
                // then UTF-8 with no NUL; a prompt that passes is kept under
                // a save point published for it.
                let digest = admin_service::sha256_hex(&bytes);
                let text = std::str::from_utf8(&bytes)
                    .ok()
                    .filter(|t| !t.contains('\0'));
                let (exit_code, answer) = if digest != sha256 {
                    (
                        1,
                        serde_json::json!({"kind": "prompt_refused", "cause": "digest"}),
                    )
                } else if text.is_none() {
                    (
                        1,
                        serde_json::json!({"kind": "prompt_refused", "cause": "encoding"}),
                    )
                } else {
                    // One sequence for both seeding asks (CodeRabbit on
                    // #416): each is counted at its intake, so the sum
                    // names every save point once in either order.
                    let save_point =
                        format!("{:04}-seed.save-point", s.prompts.len() + s.seeds.len());
                    let length = bytes.len();
                    s.prompt = FakePrompt::Kept {
                        bytes,
                        sha256: digest.clone(),
                        save_point: save_point.clone(),
                    };
                    (
                        0,
                        serde_json::json!({"kind": "prompt_seeded", "sha256": digest, "bytes": length, "save_point": save_point}),
                    )
                };
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code,
                    answer,
                    stderr: String::new(),
                    stderr_cut: false,
                })
            }
            Act::SeedState { bytes, sha256 } => {
                // **The root program's judge** (section 8.14): the digest,
                // then the frame; a seed that passes keeps its prompt under a
                // save point published for it, and names each entry.
                let digest = admin_service::sha256_hex(&bytes);
                let frame = admin_service::check_seed(&bytes);
                let laying = frame.as_ref().ok().and_then(|f| laying_refused(&s, f));
                let mut stderr = String::new();
                let (exit_code, answer) = match (frame, laying) {
                    _ if digest != sha256 => (
                        1,
                        serde_json::json!({"kind": "prompt_refused", "cause": "digest"}),
                    ),
                    (Err(_), _) => (
                        1,
                        serde_json::json!({"kind": "prompt_refused", "cause": "entries"}),
                    ),
                    (Ok(_), Some((refused, said))) => {
                        stderr = said;
                        (1, refused)
                    }
                    (Ok(frame), None) => {
                        let save_point =
                            format!("{:04}-seed.save-point", s.prompts.len() + s.seeds.len());
                        let prompt = frame.prompt.into_bytes();
                        let prompt_digest = admin_service::sha256_hex(&prompt);
                        let entries: Vec<serde_json::Value> = frame
                            .entries
                            .iter()
                            .map(|(key, value)| {
                                serde_json::json!({"key": key, "sha256": value.sha256(), "bytes": value.spelling().len()})
                            })
                            .collect();
                        let answer = serde_json::json!({
                            "kind": "state_seeded",
                            "sha256": prompt_digest,
                            "bytes": prompt.len(),
                            "save_point": save_point,
                            "entries": entries,
                        });
                        s.prompt = FakePrompt::Kept {
                            bytes: prompt,
                            sha256: prompt_digest,
                            save_point,
                        };
                        (0, answer)
                    }
                };
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code,
                    answer,
                    stderr,
                    stderr_cut: false,
                })
            }
            Act::LaySchema {
                bytes,
                sha256,
                version: schema_version,
                origin,
                routes_required,
            } => {
                // **The root program's lay** (section 8.16): the digest,
                // then the grammar, then, where the frame asks for them on
                // a connection of version 9, `routes`; nothing laid lays
                // it, the same laid again answers `again`, and any other
                // refuses `laid`.
                let digest = admin_service::sha256_hex(&bytes);
                let parsed = crate::schema_file::parse(&bytes);
                let (exit_code, answer) = if digest != sha256 {
                    (
                        1,
                        serde_json::json!({"kind": "schema_refused", "cause": "digest"}),
                    )
                } else if parsed.is_err() {
                    (
                        1,
                        serde_json::json!({"kind": "schema_refused", "cause": "grammar"}),
                    )
                } else if routes_required && !parsed.as_ref().is_ok_and(|f| f.declares_routes()) {
                    (
                        1,
                        serde_json::json!({"kind": "schema_refused", "cause": "routes"}),
                    )
                } else {
                    let this = (
                        bytes.clone(),
                        digest.clone(),
                        schema_version,
                        origin.clone(),
                    );
                    let again = match &s.schema {
                        None => {
                            s.schema = Some(this);
                            Some(false)
                        }
                        Some(laid) if *laid == this => Some(true),
                        Some(_) => None,
                    };
                    match again {
                        Some(again) => (
                            0,
                            serde_json::json!({"kind": "schema_laid", "sha256": digest, "bytes": bytes.len(), "version": schema_version, "origin": origin, "again": again}),
                        ),
                        None => (
                            1,
                            serde_json::json!({"kind": "schema_refused", "cause": "laid"}),
                        ),
                    }
                };
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code,
                    answer,
                    stderr: String::new(),
                    stderr_cut: false,
                })
            }
            Act::SavePoints => Final::Ran(Ran {
                run: run.clone(),
                verb: verb.clone(),
                started_ms: None,
                elapsed_ms: None,
                exit_code: 0,
                answer: listing(&s, version),
                stderr: String::new(),
                stderr_cut: false,
            }),
            Act::RestoreNamed { save_point } => {
                // **Judged as `restore` judges a save point** (section
                // 8.12): listed, and loadable, by name or by digest.
                let named = s.save_points["lines"].as_array().and_then(|lines| {
                    lines
                        .iter()
                        .find(|line| {
                            (line["name"] == save_point.as_str()
                                || line["sha256"] == save_point.as_str())
                                && line["loadable"] == true
                        })
                        .cloned()
                });
                // **`RestoreNamed` as WeaverAgent's `wire.rs` writes it at
                // `b3ab595b`**: the line's published `name` and its digest as
                // `save_point`, whichever form was asked.
                let (exit_code, answer) = match named {
                    Some(line) => (
                        0,
                        serde_json::json!({
                            "kind": "restore_named",
                            "save_point": line["sha256"],
                            "name": line["name"],
                        }),
                    ),
                    None => (1, serde_json::json!({"kind": "restore_unnamed"})),
                };
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code,
                    answer,
                    stderr: String::new(),
                    stderr_cut: false,
                })
            }
            Act::HeldTurn {
                answer,
                run: held_run,
                turn,
            } => {
                // **`TurnReleased` or `TurnRefused`, naming the run and the
                // turn** (section 8.17), as admin's lifecycle answers are
                // tagged by `kind`.
                let kind = match answer {
                    admin_service::HeldAnswer::Release => "turn_released",
                    admin_service::HeldAnswer::Refuse => "turn_refused",
                };
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code: 0,
                    answer: serde_json::json!({"kind": kind, "run": held_run, "turn": turn}),
                    stderr: String::new(),
                    stderr_cut: false,
                })
            }
            Act::InstallTables { bytes, sha256 } => {
                // **The root program's install of the tables** (section
                // 8.18): the digest, then the save point it published.
                let digest = admin_service::sha256_hex(&bytes);
                let (exit_code, answer) = if digest != sha256 {
                    (
                        1,
                        serde_json::json!({"kind": "tables_refused", "cause": "digest"}),
                    )
                } else {
                    (
                        0,
                        serde_json::json!({
                            "kind": "tables_installed",
                            "sha256": digest,
                            "bytes": bytes.len(),
                            "save_point": format!("{:04}-tables.save-point", s.tables.len()),
                        }),
                    )
                };
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code,
                    answer,
                    stderr: String::new(),
                    stderr_cut: false,
                })
            }
            Act::Replay { .. } => {
                let (exit_code, answer) = s.replay_answer.clone();
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code,
                    answer,
                    stderr: String::new(),
                    stderr_cut: false,
                })
            }
            Act::EndFork => {
                let (exit_code, answer) = s.fork_ended.clone();
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code,
                    answer,
                    stderr: String::new(),
                    stderr_cut: false,
                })
            }
            Act::CheckModel => {
                let (exit_code, answer) = s.check.clone();
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code,
                    answer,
                    stderr: String::new(),
                    stderr_cut: false,
                })
            }
            Act::RemoveLoop { name } => {
                let answer = if s.loops.remove(&name).is_some() {
                    serde_json::json!({"kind": "loop_removed", "name": name})
                } else {
                    serde_json::json!({"kind": "no_loop"})
                };
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code: 0,
                    answer,
                    stderr: String::new(),
                    stderr_cut: false,
                })
            }
            Act::KeepSavePoints { asked } => {
                let (exit_code, answer) = keep_points(&mut s, asked);
                Final::Ran(Ran {
                    run: run.clone(),
                    verb: verb.clone(),
                    started_ms: None,
                    elapsed_ms: None,
                    exit_code,
                    answer,
                    stderr: String::new(),
                    stderr_cut: false,
                })
            }
            Act::SetConversation {
                channel,
                conversation,
            } => Final::Ran(Ran {
                run: run.clone(),
                verb: verb.clone(),
                started_ms: None,
                elapsed_ms: None,
                exit_code: 0,
                answer: serde_json::json!({
                    "kind": "conversation_kept",
                    "channel": channel,
                    "conversation": conversation,
                    "at": s.conversation_at,
                }),
                stderr: String::new(),
                stderr_cut: false,
            }),
            Act::ReadLoop { .. }
            | Act::LoopRaw(_)
            | Act::ListLoops
            | Act::ReadPrompt
            | Act::PromptRaw(_) => {
                unreachable!("answered above")
            }
            Act::Refuse(_)
            | Act::StartFails
            | Act::Vanish
            | Act::RefuseTaken(_)
            | Act::RefuseAfterStart(_) => unreachable!("answered before the start"),
        };
        // **Kept as the last ended**, unless a `show`, or a run of a start
        // the service has since forgotten.
        let mine = s.held.iter().position(|h| h.run == run);
        if let Some(at) = mine {
            s.held.remove(at);
        }
        let elapsed_ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
        let last = timed(last, started_ms, elapsed_ms);
        if !show && s.instance == instance {
            s.ended = Some(last.clone());
        }
        s.runs.push(format!("end {verb}"));
        at_version(last, version)
    };
    last_line(to_line(&final_line)).await;
}

/// A final line with the run's time on it.
fn timed(last: Final, started_ms: u64, elapsed_ms: u64) -> Final {
    match last {
        Final::Ran(mut ran) => {
            ran.started_ms = Some(started_ms);
            ran.elapsed_ms = Some(elapsed_ms);
            Final::Ran(ran)
        }
        Final::Fault(mut fault) => {
            fault.started_ms = Some(started_ms);
            fault.elapsed_ms = Some(elapsed_ms);
            Final::Fault(fault)
        }
    }
}

/// **The root program's `keep-save-points`, kept small** (section 8.22): the
/// ask done on the number and marks held, so the same ask twice answers the
/// same. A mark on a digest no listed save point has is
/// `save_point_not_here`; an unmark of one that is gone is done.
fn keep_points(s: &mut State, asked: admin_service::KeepAsk) -> (i32, serde_json::Value) {
    match asked {
        admin_service::KeepAsk::Keep(number) => s.keep = number,
        admin_service::KeepAsk::Mark(mark) => {
            let listed = s.save_points["lines"].as_array().is_some_and(|lines| {
                lines
                    .iter()
                    .any(|l| l["sha256"] == mark.save_point.as_str())
            });
            if !listed {
                return (
                    0,
                    serde_json::json!({"kind": "save_point_not_here", "save_point": mark.save_point}),
                );
            }
            if !s.marks.contains(&mark) {
                if s.marks.len() >= 100 {
                    return (
                        1,
                        serde_json::json!({"kind": "keep_refused", "cause": "count"}),
                    );
                }
                s.marks.push(mark);
            }
        }
        admin_service::KeepAsk::Unmark(mark) => s.marks.retain(|held| *held != mark),
    }
    (
        0,
        serde_json::json!({"kind": "save_points_kept", "keep": s.keep, "marks": s.marks}),
    )
}

/// **The listing as `list-save-points` answers it at `version`**: from 14
/// with the number kept and each line's `marks`, its owners (section 8.22).
fn listing(s: &State, version: u64) -> serde_json::Value {
    let mut listing = s.save_points.clone();
    if version < admin_service::KEEP_VERSION {
        return listing;
    }
    if let Some(lines) = listing["lines"].as_array_mut() {
        for line in lines {
            let owners: Vec<&str> = s
                .marks
                .iter()
                .filter(|mark| line["sha256"] == mark.save_point.as_str())
                .map(|mark| mark.owner.as_str())
                .collect();
            line["marks"] = serde_json::json!(owners);
        }
    }
    listing["keep"] = serde_json::json!(s.keep);
    listing
}

/// **A final line as a connection opened at `version` reads it**: the
/// run's time only at [`admin_service::TIMED_VERSION`] or later.
fn at_version(last: Final, version: u64) -> Final {
    if version >= admin_service::TIMED_VERSION {
        return last;
    }
    match last {
        Final::Ran(mut ran) => {
            ran.started_ms = None;
            ran.elapsed_ms = None;
            Final::Ran(ran)
        }
        Final::Fault(mut fault) => {
            fault.started_ms = None;
            fault.elapsed_ms = None;
            Final::Fault(fault)
        }
    }
}

/// **Gate-con's paths in the fake's folder**: its key, its kept request
/// beside it, and its config.
pub fn gate_paths(s: &State) -> (PathBuf, PathBuf, PathBuf) {
    let dir = s.gate_dir.as_ref().expect("the fake's gate folder").path();
    let key = dir.join("gate-con.key");
    let request = dir.join("gate-con.key.request");
    (key, request, dir.join("gate-con.toml"))
}

/// The gate socket the fake's adopt appends, as the root line appends the
/// agent's.
pub const FAKE_GATE_SOCKET: &str = "/fake/gate.sock";

/// **`gate-request` as the root line runs it** (`weaver-admin-Spec` section
/// 4): an enrolled agent refused `gate_enrolled`; a key or request no adopt
/// took removed; this repository's `request` making the key, its line kept
/// beside it; the answer naming the request's PEM.
fn gate_request(s: &State) -> (i32, serde_json::Value) {
    let (key, request, config) = gate_paths(s);
    if config.exists() {
        return (1, serde_json::json!({"kind": "gate_enrolled"}));
    }
    let _ = std::fs::remove_file(&key);
    let _ = std::fs::remove_file(&request);
    // SAFETY: getegid takes nothing and cannot fail.
    let group = unsafe { libc::getegid() };
    match crate::link::key_config::request(&key, group) {
        Ok(pem) => {
            let line = serde_json::json!({"event": "request", "request": pem});
            std::fs::write(&request, format!("{line}\n")).unwrap();
            (
                0,
                serde_json::json!({"kind": "gate_request", "request": pem}),
            )
        }
        Err(e) => (
            1,
            serde_json::json!({"kind": "gate_refused", "cause": "request", "reason": format!("{e:?}")}),
        ),
    }
}

/// **`gate-adopt` as the root line runs it** (`weaver-admin-Spec` section
/// 4): the digest judged; `gate_enrolled` where a config stands,
/// `gate_not_requested` where no request does; this repository's `adopt`
/// against the kept request, its refusal `gate_refused` naming `answer` and
/// its reason; the config laid with its `gate_socket` line, the request
/// removed, and the answer naming the agent, its identity and the config's
/// digest.
fn gate_adopt(s: &State, bytes: &[u8], sha256: &str) -> (i32, serde_json::Value) {
    let refused = |cause: &str, reason: &str| {
        (
            1,
            serde_json::json!({"kind": "gate_refused", "cause": cause, "reason": reason}),
        )
    };
    if admin_service::sha256_hex(bytes) != sha256 {
        return refused("digest", "");
    }
    let (key, request, config) = gate_paths(s);
    if config.exists() {
        return (1, serde_json::json!({"kind": "gate_enrolled"}));
    }
    if !key.exists() || !request.exists() {
        return (1, serde_json::json!({"kind": "gate_not_requested"}));
    }
    let dir = key.parent().unwrap().to_path_buf();
    let answer = dir.join(format!("answer-{}.json", draw()));
    let out = dir.join(format!("out-{}.toml", draw()));
    std::fs::write(&answer, bytes).unwrap();
    let adopted = crate::link::key_config::adopt(&crate::link::key_config::Adopting {
        plane: crate::link::frames::Plane::Gate,
        request: &request,
        answer: &answer,
        key_file: &key,
        out: &out,
    });
    let _ = std::fs::remove_file(&answer);
    let answered = match adopted {
        Ok(answered) => answered,
        Err(crate::link::key_config::AdoptRefused::Refused(reason)) => {
            return refused("answer", reason);
        }
        Err(other) => return refused("adopt", &format!("{other:?}")),
    };
    let mut text = std::fs::read_to_string(&out).unwrap();
    let _ = std::fs::remove_file(&out);
    text.push_str(&format!("gate_socket = \"{FAKE_GATE_SOCKET}\"\n"));
    std::fs::write(&config, &text).unwrap();
    let _ = std::fs::remove_file(&request);
    (
        0,
        serde_json::json!({
            "kind": "gate_adopted",
            "agent": answered.agent,
            "agent_id": answered.agent_id,
            "sha256": admin_service::sha256_hex(text.as_bytes()),
        }),
    )
}

/// **A trace connection**: the relay's dial before `open`, then the splice.
async fn trace(reader: BufReader<UnixStream>, state: Arc<Mutex<State>>, version: u64) {
    if version >= admin_service::FEED_VERSION {
        return feed(reader, state, version, Purpose::Trace).await;
    }
    let mut reader = reader;
    let (relay, die, window, stall) = {
        let mut s = state.lock().unwrap();
        let relay = s.relay.clone().filter(|_| !s.relay_died);
        let die = std::mem::take(&mut s.die_next);
        let window = std::mem::take(&mut s.window_next);
        // The stall waits for the opening after the window's.
        let stall = !die && !window && std::mem::take(&mut s.stall_next);
        if die {
            s.relay_died = true;
        }
        (relay, die, window, stall)
    };
    let unreachable = || refused(Refused::new(word::RELAY_UNREACHABLE, "no relay stands"));
    let Some(relay) = relay else {
        write(reader.get_mut(), &unreachable()).await;
        return;
    };
    if stall {
        // `open`, then nothing until the connector closes.
        let open = open_line(&state, Purpose::Trace, version);
        write(reader.get_mut(), &open).await;
        let _ = tokio::time::timeout(
            Duration::from_secs(60),
            tokio::io::copy(&mut reader, &mut tokio::io::sink()),
        )
        .await;
        return;
    }
    if die || window {
        // `open`, then a close before any header byte.
        let open = open_line(&state, Purpose::Trace, version);
        write(reader.get_mut(), &open).await;
        let mut request = Vec::new();
        let _ = tokio::time::timeout(
            Duration::from_secs(1),
            tokio::io::AsyncBufReadExt::read_until(&mut reader, b'\n', &mut request),
        )
        .await;
        return;
    }
    let Ok(mut dialed) = UnixStream::connect(&relay).await else {
        write(reader.get_mut(), &unreachable()).await;
        return;
    };
    let open = open_line(&state, Purpose::Trace, version);
    write(reader.get_mut(), &open).await;
    let early = reader.buffer().to_vec();
    if !early.is_empty() {
        let _ = dialed.write_all(&early).await;
    }
    let mut client = reader.into_inner();
    let _ = tokio::io::copy_bidirectional(&mut client, &mut dialed).await;
}

/// The instance of the fake's side feed.
pub const SIDE_INSTANCE: &str = "51de51de51de51de";

/// **A trace connection at version 11** (contract section 8.5.3): `open`,
/// then `from` within 10 seconds, then the recorded lines, or `idle` while
/// none is queued; every line the connector sends is recorded.
///
/// A side connection (section 8.5.6) is served from its own queue.
async fn feed(
    reader: BufReader<UnixStream>,
    state: Arc<Mutex<State>>,
    version: u64,
    purpose: Purpose,
) {
    let side = purpose == Purpose::SideTrace;
    let (served, count, idle) = {
        let mut s = state.lock().unwrap();
        s.opened.push(purpose);
        s.feed_conns += 1;
        let served = match side {
            true => s.side_feeds.pop_front(),
            false => s.feeds.pop_front(),
        };
        (served, s.feed_conns, s.feed_idle)
    };
    let open = match &served {
        Some(served) => served.open.clone(),
        None => {
            let own = state.lock().unwrap().instance.clone();
            to_line(&match side {
                true => serde_json::json!({"open": {
                    "version": version, "instance": SIDE_INSTANCE, "beside": own}}),
                false => serde_json::json!({"open": {"version": version, "instance": own}}),
            })
        }
    };
    let (read, mut write) = reader.into_inner().into_split();
    let mut lines = BufReader::new(read);
    let _ = write.write_all(&open).await;
    let heard = |state: &Arc<Mutex<State>>, line: Vec<u8>| {
        state.lock().unwrap().feed_heard.push((count, line));
    };
    // `from` first, within 10 seconds of `open`.
    let mut first = Vec::new();
    match tokio::time::timeout(
        Duration::from_secs(10),
        tokio::io::AsyncBufReadExt::read_until(&mut lines, b'\n', &mut first),
    )
    .await
    {
        Ok(Ok(n)) if n > 0 && first.starts_with(b"{\"from\":") => heard(&state, first),
        _ => {
            let _ = write
                .write_all(&refused(Refused::new(
                    word::ASK_MALFORMED,
                    "no from within 10 seconds of open",
                )))
                .await;
            return;
        }
    }
    let (queued, closes) = match served {
        Some(served) => (served.lines, served.closes),
        None => (Vec::new(), false),
    };
    // **`idle` names the next line's number**: one past the last line sent,
    // 1 where none was.
    let mut next = queued
        .iter()
        .rev()
        .find_map(|line| {
            serde_json::from_slice::<serde_json::Value>(line)
                .ok()?
                .get("n")?
                .as_u64()
        })
        .map_or(1, |n| n + 1);
    let reading = async {
        loop {
            let mut line = Vec::new();
            match tokio::io::AsyncBufReadExt::read_until(&mut lines, b'\n', &mut line).await {
                Ok(0) | Err(_) => return,
                Ok(_) => heard(&state, line),
            }
        }
    };
    let writing = async {
        for line in queued {
            if write.write_all(&line).await.is_err() {
                return;
            }
        }
        if closes {
            return;
        }
        // **`idle` once the feed has been quiet for `idle`**, and a line a
        // test queues written within 20 ms.
        let mut quiet = tokio::time::Instant::now();
        loop {
            tokio::time::sleep(idle.min(Duration::from_millis(20))).await;
            if state.lock().unwrap().close_feeds {
                return;
            }
            let later: Vec<Vec<u8>> = match side {
                true => Vec::new(),
                false => state.lock().unwrap().feed_later.drain(..).collect(),
            };
            if !later.is_empty() {
                for line in &later {
                    if write.write_all(line).await.is_err() {
                        return;
                    }
                    if let Some(n) = serde_json::from_slice::<serde_json::Value>(line)
                        .ok()
                        .and_then(|v| v.get("n")?.as_u64())
                    {
                        next = n + 1;
                    }
                }
                state.lock().unwrap().feed_later_written += later.len();
                quiet = tokio::time::Instant::now();
                continue;
            }
            if quiet.elapsed() >= idle {
                let idle_line = to_line(&serde_json::json!({"idle": {"next": next}}));
                if write.write_all(&idle_line).await.is_err() {
                    return;
                }
                quiet = tokio::time::Instant::now();
            }
        }
    };
    tokio::select! {
        () = reading => {}
        () = writing => {}
    }
}

/// **A log connection**: the newest replaces the older when it opens.
async fn log(reader: BufReader<UnixStream>, state: Arc<Mutex<State>>, version: u64) {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let open = {
        let mut s = state.lock().unwrap();
        s.log_seq += 1;
        let seq = s.log_seq;
        // The older connection's channel closes as its sender is dropped.
        s.log = Some((seq, tx));
        s.opened.push(Purpose::Log);
        to_line(&serde_json::json!({"open": {"version": version, "instance": s.instance}}))
    };
    let mut stream = reader.into_inner();
    write(&mut stream, &open).await;
    if state.lock().unwrap().log_closes_at_once {
        return;
    }
    let mut byte = [0u8; 1];
    loop {
        tokio::select! {
            out = rx.recv() => match out {
                Some(LogOut::Line(bytes)) => write(&mut stream, &bytes).await,
                Some(LogOut::Behind) => {
                    write(&mut stream, &refused(Refused::new(word::LOG_BEHIND, "1 MiB unsent"))).await;
                    return;
                }
                Some(LogOut::Close) | None => return,
            },
            read = stream.read(&mut byte) => match read {
                Ok(0) | Err(_) => return,
                Ok(_) => {
                    write(&mut stream, &refused(Refused::new(word::ASK_MALFORMED, "a byte on a log connection"))).await;
                    return;
                }
            },
        }
    }
}

/// A connection that sends `bytes` as its opening line and returns the
/// service's answer as it came, for tests of the fake's own judging.
pub async fn raw_opening(socket: &Path, bytes: &[u8]) -> Vec<u8> {
    let mut stream = UnixStream::connect(socket).await.unwrap();
    let _ = stream.write_all(bytes).await;
    let mut answer = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut answer)).await;
    answer
}
