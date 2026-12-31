//! conforms: web-a-verb-asks-the-service-and-reads-its-run-after-a-drop
//! conforms: web-ceiling-is-what-the-services-grants-name
//! conforms: web-the-loop-goes-in-and-out-at-version-2
//! conforms: web-gate-con-is-enrolled-at-the-loops-install
//! conforms: web-the-prompt-and-a-previous-state-go-in-and-out-at-version-4
//! conforms: web-the-models-check-is-asked-at-version-5
//! conforms: web-the-state-is-seeded-at-version-6
//! conforms: web-a-runs-time-is-shown-at-version-7
//! conforms: web-the-schema-is-laid-and-the-state-installed-at-version-8
//! conforms: web-a-held-turns-answer-and-the-tables-are-carried-at-version-9
//!
//! **admin-con's invoker: it asks the weaver-admin service** (Spec 7.2, 8;
//! `weaver-admin-operator-contract` section 8, the operator's rulings of
//! 2026-11-26). The service, on the agent's box, reads the grant at every
//! verb and runs the fixed lines itself; admin-con opens a control
//! connection on its local socket for each ask (`link::admin_service`) and
//! carries what comes back. **Nothing here runs a program**: no command is
//! built, and nothing that crossed the link reaches one, since the service
//! runs fixed lines alone.
//!
//! **One control connection per ask**: the hello's `grants`, each verb,
//! and each `run` poll after a drop open their own, so at most three stand
//! at once, under the service's eight. A verb holds its connection until
//! its final line. A step down to an older version holds a second one while
//! it asks the higher version again, so each of the three may be two for
//! that long.
//!
//! **Every refusal before a start is `not_started`** (nothing ran), the
//! message naming the service's word, and a word that names admin-con's
//! own defect or its config's adds a connector failure entry, which the
//! server raises. `not_granted` and `busy` keep kinds of their own.
//!
//! **A baseline before every verb but `show`**: the verb's own connection
//! first asks `run`, and that answer's `ended` and `standing` are what the
//! service already held, so nothing admin-con remembers between asks (a
//! `show`, its own restart, an exit of the drop table) can make the reading
//! after a drop stale.
//!
//! **After a drop** (the connection closes with the verb outstanding, its
//! run possibly standing), the invocation keeps admin-con's slot and asks
//! the service `run` every `POLL` on a fresh connection, reading its own
//! run by the id `started` named, or with none held, as a run of its verb
//! that the baseline did not hold. It answers the run's final line when the
//! run has ended, `not_started` when the service holds nothing of it, and
//! `unknown` when the service has restarted under another `instance`, no
//! socket has answered for the verb's bound, a poll is refused for good, or
//! the service named the run or an end the baseline did not hold: it keeps
//! its last end alone, so this verb may have ended before that one.
//! While the run stands it polls on, so admin-con's bound answers `unknown`
//! and the slot is held until the run ends. A `show` is never listed as
//! standing or kept as ended, so a dropped `show` is `unknown` at once.
//!
//! **The version, and the fall back below it** (Spec 7.2, 7.8, 7.9, 8.2):
//! every control connection opens at `VERSION`, 15. A service that speaks an
//! earlier one alone refuses `version_unknown` naming the versions it
//! speaks; admin-con then opens at the highest of them below 15 but 12, which
//! it does not speak, asks 15 once more, and where that is refused too keeps
//! opening at the lower one for as long as the service holds the same
//! `instance`, the start it opened under. The second ask is there because a
//! refusal names no instance. A connection whose `instance` is another is a
//! restarted service, which may speak 15, so the next opening asks 15 again.
//! From 7 a final line carries the run's time, which below 7 none does. From
//! 14 the grants name twenty-five lines, `keep-save-points` last, and at 13
//! twenty-four, `replay` last. At 8 they name eighteen, the sixteen,
//! `lay-schema` and
//! `install-state`, and a prompt's install runs on `install-state`; at 7, 6
//! and 5 the sixteen, the fifteen and `check-model`; at 4 the fifteen, the
//! twelve and `seed`, `read-prompt` and `list-save-points`; at 3 the twelve, the ten and `gate-request` and
//! `gate-adopt`; at 2 the ten, the eight and `install-loop` and `read-loop`;
//! at 1 the eight. **An ask a connection's version does not carry is never
//! sent**: it is `not_started`, naming the version, with nothing written.
//!
//! **Gate-con's enrollment** (`gate_request`, `gate_adopt`; the contract's
//! section 8.11) is two verb asks in everything, `gate_adopt` carrying the
//! console's answer as an install carries its wire file, checked against
//! the digest the server named before a byte is written.
//!
//! **The loop in** (`install_loop`) is a verb ask by `install-loop` in
//! everything, its baseline and its drop table included, its bytes checked
//! against the digest the server named before a byte is written. **The loop
//! read back** (`loop`) is a read as `show` is: never standing, so a drop is
//! `unknown`, and its bytes are read exactly to the header's count and
//! checked against the header's digest before anything goes to the server.
//!
//! **The prompt and a previous state** (the contract's section 8.12) follow
//! the loop's two: `install_prompt` is a verb ask by `seed`, from version 8
//! by `install-state`, in everything,
//! its bytes checked against the digest the server named before a byte is
//! written; `prompt` is a read as `loop` is, answered by the prompt and its
//! bytes, `none`, `unkept` or `unknown`; `save_points` is a read as `show`
//! is, answered by `ran`, so it takes no baseline and a drop is `unknown`;
//! and `restore_named` is a verb ask by `restore` in everything, its save
//! point checked against the contract's shape before it is sent.
//!
//! **The agent's state, seeded** (the contract's section 8.14) is a verb ask
//! by `seed` in everything, as `install_prompt` is: `seed_state` carrying
//! the seed's frame, its digest and its rules checked before a byte is
//! written, as the contract has a connector check them.
//!
//! **The model's check at pairing** (the contract's section 8.13) is a verb
//! ask by `check-model` in everything, `check_model` carrying nothing beside
//! its principal. Its answer is the root program's object, carried as it
//! came: `ModelChecked`, or a refusal such as `ModelMismatch` or
//! `ModelUnread`, which the server reads (admin-con parses no refusal class
//! of admin's).

use crate::link::admin_con::{INSTALL_STATE, Invoker, TraceFullBack};
use crate::link::admin_service::seconds;
use crate::link::admin_service::{
    self, ANSWER_WAIT, Ask, CHECK_VERSION, ControlLine, DEFAULT_LOOP, FIRST_VERSION, Final,
    GATE_ANSWER_BOUND, GATE_VERSION, HOLD_VERSION, HeldAnswer, KEEP_VERSION, KeepAsk, LOOP_BOUND,
    LOOP_VERSION, LineError, ListedLoop, LoopAnswer, MAX_DECODES, MOVE_VERSION, NAMED_VERSION,
    Opened, PROMPT_BOUND, PROMPT_VERSION, PromptAnswer, Purpose, REPLAY_VERSION, Refused,
    RunAnswer, SEED_VERSION, SIDE_VERSION, UNSPOKEN, VERSION, word,
};
use crate::link::entries::Entries;
use crate::link::frames::{Principal, TraceFullRefused, VerbFault, VerbOutcome};
use crate::link::replay;
use crate::link::schema_lay::SchemaLay;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// **How often a `run` is asked after a drop**, the brief's cadence.
pub const POLL: Duration = Duration::from_secs(2);

/// The opening's words that may pass, so a poll meeting one waits for the
/// next.
const PASSING: [&str; 2] = [word::FULL, word::OPENING_LATE];

/// **The words that say admin-con or its config is at fault**, each raised
/// as an entry beside the `not_started`: the service judged what admin-con
/// sent and found it wrong, which no retry mends.
const DEFECTS: [&str; 7] = [
    word::OPENING_MALFORMED,
    word::VERSION_UNKNOWN,
    word::PURPOSE_UNKNOWN,
    word::NAME_REFUSED,
    word::ASK_UNKNOWN,
    word::ASK_MALFORMED,
    word::VERB_UNKNOWN,
];

/// The words a verb's control connection can be refused with before its
/// start and that say only that nothing ran, raising no entry.
const QUIET: [&str; 5] = [
    word::OPENING_LATE,
    word::FULL,
    word::GRANT_UNREAD,
    word::NOT_STARTED,
    word::SIDE_FEED_CLOSED,
];

/// Whether `word` says admin-con or its config is at fault, so a refusal
/// by it adds a connector failure entry.
pub(crate) fn is_defect(word: &str) -> bool {
    DEFECTS.contains(&word)
}

/// The kind for a word outside the shape the server's door takes for a
/// kind, the word itself then quoted in the message.
pub(crate) const WORD_UNKNOWN_KIND: &str = "service_word_unknown";

/// The bound on a kind at the server's door, which takes lowercase ASCII
/// letters and underscores alone.
const KIND_BOUND: usize = 64;

/// The bytes of an out-of-shape word a message quotes, before it is cut.
const WORD_QUOTED: usize = 48;

/// **The entry kind for a word of the service's**, the alert's subject at
/// the server: one per word, so an operator reads which. A word the
/// server's door would refuse as a kind (empty, past 64 bytes with its
/// prefix, or holding anything but lowercase letters and underscores) is
/// `service_word_unknown`: the door refuses a whole entry outside its
/// shape and closes the link, and the entry would be sent again at every
/// reconnection, holding the plane refused.
fn entry_kind(word: &str) -> String {
    let kind = format!("service_{word}");
    if in_shape(word) {
        kind
    } else {
        WORD_UNKNOWN_KIND.to_owned()
    }
}

fn in_shape(word: &str) -> bool {
    !word.is_empty()
        && "service_".len() + word.len() <= KIND_BOUND
        && word.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

/// **A connector failure for a refusal by `word`**: its kind, and its
/// message with an out-of-shape word quoted and bounded wherever it
/// stands, and named as outside a kind's shape.
pub(crate) fn service_failure(word: &str, message: String) -> (String, String) {
    if in_shape(word) {
        return (entry_kind(word), message);
    }
    let mut end = word.len().min(WORD_QUOTED);
    while !word.is_char_boundary(end) {
        end -= 1;
    }
    let cut = if end < word.len() { "..." } else { "" };
    let quoted = format!("\"{}{cut}\"", word[..end].escape_default());
    let message = if word.is_empty() {
        message
    } else {
        message.replace(word, &quoted)
    };
    (
        WORD_UNKNOWN_KIND.to_owned(),
        format!("{message} (the service's word {quoted} is outside the shape of a kind)"),
    )
}

/// **A run's time, where the service named both members** (version 7): a
/// line naming one alone is read as naming none.
fn took(started_ms: Option<u64>, elapsed_ms: Option<u64>) -> Option<crate::link::frames::Took> {
    Some(crate::link::frames::Took {
        started_ms: started_ms?,
        elapsed_ms: elapsed_ms?,
    })
}

/// **A read's fault as its message says it**: the read's own words, and
/// at version 7 how long it ran first, as a verb's fault says it.
fn read_fault_said(verb: &str, f: &admin_service::Fault) -> String {
    match took(f.started_ms, f.elapsed_ms) {
        Some(t) => format!(
            "{verb} ran {} and ended with no answer to read: {}",
            seconds(t.elapsed_ms),
            f.detail
        ),
        None => format!("{verb} ended with no answer to read: {}", f.detail),
    }
}

/// **What the invoker knows of the versions the service speaks.**
#[derive(Debug, Default)]
struct Versions {
    /// The `instance` that opened below `VERSION` with `VERSION` refused
    /// after it, and the version it opened at: opened at that one while the
    /// service holds that instance.
    below: Option<(String, u64)>,
    /// The version the last connection opened at.
    opened: Option<u64>,
}

/// **A loop read back** (Spec 7.4): the bytes laid with their digest and
/// when they were laid, none laid, or the root program's refusal, which
/// says why a load would refuse.
#[derive(Debug, Clone)]
pub enum LoopRead {
    /// The loop laid; at version 10 its name and cap as its header named
    /// them (section 8.9), none below it.
    Laid {
        sha256: String,
        laid: String,
        bytes: Vec<u8>,
        name: Option<String>,
        max_decodes: Option<u64>,
    },
    None,
    Refused(VerbOutcome),
}

/// **The laid loops listed** (the contract's section 8.9, version 10):
/// every loop by name, digest, byte count, `laid` and cap, in name order,
/// or the root program's refusal.
#[derive(Debug, Clone)]
pub enum LoopsRead {
    Listed(Vec<ListedLoop>),
    Refused(VerbOutcome),
}

/// **The prompt read back** (Spec 7.4; the contract's section 8.12): the
/// prompt the next load seats, with its digest, its save point and its
/// bytes; none; a prompt whose copy is not kept, named by its digest and
/// save point; a save point naming no prompt; or the root program's
/// refusal.
#[derive(Debug, Clone)]
pub enum PromptRead {
    Kept {
        sha256: String,
        save_point: String,
        bytes: Vec<u8>,
    },
    None,
    Unkept {
        sha256: String,
        save_point: String,
    },
    Unknown {
        save_point: String,
    },
    Refused(VerbOutcome),
}

/// **The lines that are reads as `show` is** (sections 8.4 and 8.12):
/// started beside any run, never listed as standing nor kept as ended, so
/// such an ask takes no baseline and a drop of it is `unknown`.
const READS: [&str; 2] = ["show", "list-save-points"];

/// The service's invoker for one agent.
#[derive(Clone)]
pub struct ServiceInvoker {
    socket: PathBuf,
    agent: String,
    /// The verb's bound: a drop with no socket answering this long is
    /// `unknown`, the slot freed.
    verb_bound: Duration,
    entries: Arc<OnceLock<Entries>>,
    versions: Arc<Mutex<Versions>>,
    /// The poll's cadence: `POLL`, settable in code so a test can reach it.
    pub poll: Duration,
    /// **How long a read waits for each line of the service's answer**:
    /// `ANSWER_WAIT`, which a test shortens.
    pub line_wait: Duration,
}

/// The ways a verb's ask goes out: a verb's line, the loop's line with its
/// bytes, gate-con's request's line, or its adopt's line with its bytes.
enum Sent<'a> {
    Verb(&'a Principal),
    InstallLoop {
        name: &'a str,
        max_decodes: Option<u64>,
        sha256: &'a str,
        bytes: &'a [u8],
        principal: &'a Principal,
    },
    RemoveLoop {
        name: &'a str,
        principal: &'a Principal,
    },
    SetConversation {
        channel: u64,
        conversation: Option<&'a str>,
        principal: &'a Principal,
    },
    KeepSavePoints {
        asked: &'a KeepAsk,
        principal: &'a Principal,
    },
    GateRequest(&'a Principal),
    GateAdopt {
        sha256: &'a str,
        bytes: &'a [u8],
        principal: &'a Principal,
    },
    InstallPrompt {
        sha256: &'a str,
        bytes: &'a [u8],
        /// Whether the hello stated `move`, its ceiling judging
        /// `install-state`.
        moves: bool,
        principal: &'a Principal,
    },
    SavePoints(&'a Principal),
    RestoreNamed {
        save_point: &'a str,
        principal: &'a Principal,
    },
    CheckModel(&'a Principal),
    SeedState {
        sha256: &'a str,
        bytes: &'a [u8],
        principal: &'a Principal,
    },
    LaySchema {
        lay: &'a SchemaLay,
        principal: &'a Principal,
    },
    InstallState {
        sha256: &'a str,
        bytes: &'a [u8],
        principal: &'a Principal,
    },
    HeldTurn {
        answer: HeldAnswer,
        run: &'a str,
        turn: &'a str,
        principal: &'a Principal,
    },
    InstallTables {
        sha256: &'a str,
        bytes: &'a [u8],
        principal: &'a Principal,
    },
    /// A replay's or a fork's line, its frames sent after `started`.
    Replay {
        named: &'a replay::Named,
        bytes: &'a [u8],
        principal: &'a Principal,
    },
    EndFork(&'a Principal),
}

impl Sent<'_> {
    /// The version the ask needs, and what an older one does not carry.
    fn needs(&self) -> Option<(u64, &'static str)> {
        match self {
            Sent::Verb(_) => None,
            // **A loop other than `default`, or a cap, is version 10's**
            // (section 8.9): below it an install lays `default` at 8.
            Sent::InstallLoop {
                name, max_decodes, ..
            } if *name != DEFAULT_LOOP || max_decodes.is_some() => {
                Some((NAMED_VERSION, "no loop by name and no cap"))
            }
            Sent::InstallLoop { .. } => Some((LOOP_VERSION, "no loop")),
            Sent::RemoveLoop { .. } => Some((NAMED_VERSION, "no loop's removal")),
            Sent::SetConversation { .. } => Some((HOLD_VERSION, "no channel's conversation")),
            Sent::GateRequest(_) | Sent::GateAdopt { .. } => {
                Some((GATE_VERSION, "no gate-con enrollment"))
            }
            Sent::InstallPrompt { .. } => Some((PROMPT_VERSION, "no prompt")),
            Sent::SavePoints(_) | Sent::RestoreNamed { .. } => {
                Some((PROMPT_VERSION, "no save points by name"))
            }
            Sent::CheckModel(_) => Some((CHECK_VERSION, "no model's check")),
            Sent::SeedState { .. } => Some((SEED_VERSION, "no state seed")),
            Sent::LaySchema { .. } => Some((MOVE_VERSION, "no schema lay")),
            Sent::InstallState { .. } => Some((MOVE_VERSION, "no state install")),
            Sent::HeldTurn { .. } => Some((HOLD_VERSION, "no held turn's answer")),
            Sent::InstallTables { .. } => Some((HOLD_VERSION, "no tables' install")),
            Sent::Replay { named, .. } => Some(match named.line {
                replay::Line::Replay => (REPLAY_VERSION, "no replay"),
                replay::Line::Fork => (SIDE_VERSION, "no fork"),
            }),
            Sent::EndFork(_) => Some((SIDE_VERSION, "no fork")),
            Sent::KeepSavePoints { .. } => Some((KEEP_VERSION, "no save points kept")),
        }
    }
}

impl std::fmt::Debug for ServiceInvoker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServiceInvoker")
            .field("socket", &self.socket)
            .field("agent", &self.agent)
            .finish_non_exhaustive()
    }
}

/// How a verb's own connection ended short of its final line: the run it
/// may have left standing, read after.
struct Dropped {
    /// The run `started` named, if it came, or the standing run of the verb
    /// the baseline did not hold, once a poll finds it.
    run: Option<String>,
    /// The service's start the verb's connection opened under.
    instance: String,
    /// What the service held just before the verb's ask.
    baseline: Baseline,
    /// **The line a prompt's install ran on**, read from the verb's own
    /// connection, which follows the version it opened at (the contract's
    /// section 8.16); none for any other verb, whose line is its own.
    line: Option<&'static str>,
}

/// **The service's runs just before a verb's ask**, from a `run` on the
/// verb's own connection: the run kept as ended, and every run standing.
#[derive(Default)]
struct Baseline {
    ended: Option<String>,
    standing: Vec<String>,
}

/// **Every word a verb's ask can be refused with before `started`**
/// (`weaver-admin-operator-contract` section 8.2): another word, from a
/// later service, may follow a run's admission, so it goes to the drop
/// table.
const VERB_WORDS: [&str; 14] = [
    word::OPENING_MALFORMED,
    word::OPENING_LATE,
    word::VERSION_UNKNOWN,
    word::PURPOSE_UNKNOWN,
    word::NAME_REFUSED,
    word::FULL,
    word::ASK_UNKNOWN,
    word::ASK_MALFORMED,
    word::VERB_UNKNOWN,
    word::NOT_GRANTED,
    word::GRANT_UNREAD,
    word::BUSY,
    word::NOT_STARTED,
    word::SIDE_FEED_CLOSED,
];

/// **The next frame of a series, where one is left**: its number, for its
/// `fed`. A frame that is not taken is no fault here: the root program may
/// have answered before its input's end, and the line that says so stands to
/// be read, and where there is none the read ends as a drop does.
async fn send_next<'b>(
    conn: &mut admin_service::Connection,
    frames: &mut impl Iterator<Item = (&'b [u8], u64)>,
) -> Option<u64> {
    let (bytes, n) = frames.next()?;
    if let Err(e) = conn.frame(n, bytes).await {
        tracing::info!("frame {n} of the series was not taken ({e}); reading why");
    }
    Some(n)
}

impl ServiceInvoker {
    /// An invoker asking the service at `socket` for the agent `agent`.
    pub fn new(socket: &Path, agent: &str, verb_bound: Duration) -> Self {
        Self {
            socket: socket.to_owned(),
            agent: agent.to_owned(),
            verb_bound,
            entries: Arc::new(OnceLock::new()),
            versions: Arc::new(Mutex::new(Versions::default())),
            poll: POLL,
            line_wait: ANSWER_WAIT,
        }
    }

    /// **The version the last control connection opened at**, `None` before
    /// any: 2 where the service speaks the loop, 1 where it speaks the eight
    /// verbs alone (Spec 7.4).
    pub fn version(&self) -> Option<u64> {
        self.versions.lock().unwrap().opened
    }

    /// **As after a service of `instance` refused `VERSION` and opened at
    /// `version`**: the invoker opens at `version` while that instance
    /// answers. A test's seam, for a server whose transcript holds a later
    /// version's opening.
    #[cfg(any(test, feature = "stand-ins"))]
    pub fn opens_below(&self, instance: &str, version: u64) {
        self.versions.lock().unwrap().below = Some((instance.to_owned(), version));
    }

    /// A connector failure entry, where the entries are attached.
    fn entry(&self, kind: &str, message: String) {
        tracing::warn!("{}: {message}", self.agent);
        if let Some(entries) = self.entries.get() {
            entries.failure(kind, message);
        }
    }

    /// A connector failure for a refusal by the service's `word`.
    fn word_entry(&self, word: &str, message: String) {
        let (kind, message) = service_failure(word, message);
        self.entry(&kind, message);
    }

    /// Open a control connection at `version`.
    async fn open_at(&self, version: u64) -> Result<Opened, admin_service::OpenError> {
        let opened = admin_service::open(
            &self.socket,
            Purpose::Control,
            &self.agent,
            version,
            ANSWER_WAIT,
        )
        .await;
        if let Ok(Opened::Open(conn)) = &opened {
            self.versions.lock().unwrap().opened = Some(conn.version);
        }
        opened
    }

    /// **Open a control connection**, at `VERSION`, or at the highest
    /// version below it that a service speaking no later one names (the
    /// module's note).
    pub(super) async fn control(&self) -> Result<Opened, admin_service::OpenError> {
        let below = self.versions.lock().unwrap().below.clone();
        if let Some((instance, version)) = below {
            match self.open_at(version).await? {
                Opened::Open(conn) if conn.instance == instance => return Ok(Opened::Open(conn)),
                // **Another start**: it may speak `VERSION`.
                Opened::Open(_) => self.versions.lock().unwrap().below = None,
                // **Another start that speaks less**: the version kept is
                // past it, so the opening goes again from `VERSION` and steps
                // down to the highest it names, as a first opening does.
                Opened::Refused(refusal) if refusal.word == word::VERSION_UNKNOWN => {
                    self.versions.lock().unwrap().below = None
                }
                refused => return Ok(refused),
            }
        }
        match self.open_at(VERSION).await? {
            Opened::Refused(refusal) if refusal.word == word::VERSION_UNKNOWN => {
                // **The highest version it names below this connector's**,
                // where it names none at or past it; a list naming none
                // this connector speaks is the refusal as it stands.
                let Some(version) = refusal.versions.as_ref().and_then(|v| {
                    (!v.contains(&VERSION))
                        .then(|| {
                            v.iter()
                                .copied()
                                .filter(|v| (FIRST_VERSION..VERSION).contains(v) && *v != UNSPOKEN)
                                .max()
                        })
                        .flatten()
                }) else {
                    return Ok(Opened::Refused(refusal));
                };
                let conn = match self.open_at(version).await? {
                    Opened::Open(conn) => conn,
                    refused => return Ok(refused),
                };
                // **The refusal named no instance**, and the service may
                // have been replaced before this one opened, so `VERSION`
                // is asked once more: only a refusal that comes after the
                // open is one to keep it by. A replacement after the open is
                // another `instance`, which the next opening sees.
                match self.open_at(VERSION).await {
                    Ok(Opened::Refused(again)) if again.word == word::VERSION_UNKNOWN => {
                        tracing::info!(
                            "{}: the service speaks up to version {version}; asking its lines alone while it holds instance {}",
                            self.agent,
                            conn.instance
                        );
                        self.versions.lock().unwrap().below =
                            Some((conn.instance.clone(), version));
                    }
                    // The service that answers now speaks `VERSION`.
                    Ok(newer @ Opened::Open(_)) => return Ok(newer),
                    // Nothing was said of `VERSION`, so nothing is kept and
                    // the next opening asks again.
                    _ => {}
                }
                Ok(Opened::Open(conn))
            }
            opened => Ok(opened),
        }
    }

    /// **A refusal of the verb before its start**: `not_granted` and `busy`
    /// keep their kinds, every other word is `not_started`, and a word of
    /// admin-con's defect, or one that cannot answer a verb at all, adds an
    /// entry.
    fn refused_before_start(&self, verb: &str, refusal: &Refused) -> VerbFault {
        let fault = |kind: &str, message: String| VerbFault {
            kind: kind.into(),
            message,
        };
        match refusal.word.as_str() {
            word::NOT_GRANTED => fault(
                VerbFault::NOT_GRANTED,
                format!(
                    "the service read the grant of {verb} and it is not granted ({}); it did not run",
                    refusal.detail
                ),
            ),
            // **A `busy` that names no run says why in its own words**: a
            // fork's, while lines of the last one are not taken (section 8.23).
            word::BUSY => fault(
                VerbFault::BUSY,
                match refusal.run.as_deref() {
                    Some(run) => {
                        format!("the service holds run {run} of this agent; {verb} did not run")
                    }
                    None => format!(
                        "the service is busy: {}; {verb} did not run",
                        refusal.detail
                    ),
                },
            ),
            w => {
                let message = format!(
                    "the service refused {verb} before its start, {w}: {}; it did not run",
                    refusal.detail
                );
                if !QUIET.contains(&w) {
                    let why = if DEFECTS.contains(&w) {
                        "admin-con or its config is at fault"
                    } else {
                        "a word that cannot answer a verb"
                    };
                    self.word_entry(w, format!("{message} ({why})"));
                }
                fault(VerbFault::NOT_STARTED, message)
            }
        }
    }

    /// The outcome of a final line.
    fn ended(&self, agent: &str, last: Final) -> Result<VerbOutcome, VerbFault> {
        match last {
            Final::Ran(ran) => {
                if ran.stderr_cut {
                    tracing::info!(
                        "{agent}: the service cut {}'s standard error at 16 KiB",
                        ran.verb
                    );
                }
                Ok(VerbOutcome {
                    took: took(ran.started_ms, ran.elapsed_ms),
                    verb: ran.verb,
                    agent: agent.to_owned(),
                    exit_code: Some(ran.exit_code),
                    answer: Some(ran.answer),
                    raw_stdout: None,
                    stderr: Some(ran.stderr).filter(|s| !s.is_empty()),
                })
            }
            // **A fault's time is said in its message** (version 7), which
            // the page shows whole: a fault carries no answer to set it
            // beside.
            Final::Fault(f) => Err(VerbFault {
                kind: VerbFault::FAULT.into(),
                message: match took(f.started_ms, f.elapsed_ms) {
                    Some(t) => format!(
                        "{} ran {} and ended with no answer to read: {}; read the next show",
                        f.verb,
                        seconds(t.elapsed_ms),
                        f.detail
                    ),
                    None => format!(
                        "{} ran and ended with no answer to read: {}; read the next show",
                        f.verb, f.detail
                    ),
                },
            }),
        }
    }

    /// **The verb on its own connection**: its final line, its refusal, or
    /// how it dropped. `install-loop` goes out as its line and its bytes.
    async fn ask_verb(
        &self,
        agent: &str,
        verb: &str,
        sent: Sent<'_>,
    ) -> Result<Result<VerbOutcome, VerbFault>, Dropped> {
        let not_started = |message: String| VerbFault {
            kind: VerbFault::NOT_STARTED.into(),
            message,
        };
        let mut conn = match self.control().await {
            Ok(Opened::Open(conn)) => conn,
            Ok(Opened::Refused(refusal)) => {
                return Ok(Err(self.refused_before_start(verb, &refusal)));
            }
            Err(admin_service::OpenError::Late) => {
                return Ok(Err(not_started(format!(
                    "the service's socket answered no opening within {ANSWER_WAIT:?}; {verb} did not run"
                ))));
            }
            Err(e) => {
                let message =
                    format!("the service's socket did not open ({e}); {verb} did not run");
                self.entry("service_unreachable", message.clone());
                return Ok(Err(not_started(message)));
            }
        };
        if let Some((needs, carries)) = sent.needs()
            && conn.version < needs
        {
            return Ok(Err(not_started(format!(
                "the service speaks version {}, which carries {carries}; {verb} did not run",
                conn.version
            ))));
        }
        // **A prompt's install runs on the line of the version this
        // connection opened at** (the contract's section 8.16), which a
        // restarted service may have moved since the grants were read; a
        // drop is then read by that line.
        let line = match &sent {
            Sent::InstallPrompt { .. } => Some(admin_service::prompt_line(conn.version)),
            _ => None,
        };
        // **A line the hello's ceiling did not judge is never run**: a hello
        // of a service below 8 declared no `install-state`, so a prompt's
        // install on a connection the upgraded service opens at 8 is refused
        // here, before a byte is written, until admin-con's next hello judges
        // the line.
        if let Sent::InstallPrompt { moves: false, .. } = &sent
            && line == Some(INSTALL_STATE)
        {
            return Ok(Err(not_started(format!(
                "the service now opens at version {}, where the prompt's install runs on {INSTALL_STATE}, a line the ceiling admin-con declared at its hello does not carry; seed did not run, and the line is judged at admin-con's next hello",
                conn.version
            ))));
        }
        let verb: &str = line.unwrap_or(verb);
        // **The baseline**, on the verb's own connection, before its ask:
        // nothing is asked yet, so any failure here is `not_started`.
        let baseline = if READS.contains(&verb) {
            Baseline::default()
        } else {
            let read = match conn.ask(&Ask::Run {}).await {
                Err(e) => Err(format!("the baseline's run ask was not sent ({e})")),
                Ok(()) => match tokio::time::timeout(ANSWER_WAIT, conn.next_control()).await {
                    Ok(Ok(Some(ControlLine::Run(answer)))) if answer.instance == conn.instance => {
                        Ok(Baseline {
                            ended: answer.ended.as_ref().map(|e| e.run().to_owned()),
                            standing: answer.standing.into_iter().map(|s| s.run).collect(),
                        })
                    }
                    Ok(Ok(Some(ControlLine::Refused(refusal)))) => {
                        let message = format!(
                            "the service refused the baseline's run ask, {}: {}; {verb} was not asked and did not run",
                            refusal.word, refusal.detail
                        );
                        self.word_entry(&refusal.word, message.clone());
                        return Ok(Err(not_started(message)));
                    }
                    Ok(Ok(other)) => Err(format!("the baseline's run ask was answered {other:?}")),
                    Ok(Err(e)) => Err(format!("the baseline's run ask carried {e}")),
                    Err(_) => Err(format!(
                        "the baseline's run ask was not answered within {ANSWER_WAIT:?}"
                    )),
                },
            };
            match read {
                Ok(baseline) => baseline,
                Err(why) => {
                    let message = format!("{why}; {verb} was not asked and did not run");
                    self.entry("service_malformed", message.clone());
                    return Ok(Err(not_started(message)));
                }
            }
        };
        let mut dropped = Dropped {
            run: None,
            instance: conn.instance.clone(),
            baseline,
            line,
        };
        // **A listing and a `show` are reads**, as the prompt's is: each of
        // their lines within `line_wait`, so a service that stops answering
        // one is left and admin-con's invocation slot is freed (contract
        // section 8.12).
        let reading = READS.contains(&verb);
        // **A replay's frames wait for its `started`** (section 8.21), then
        // each for the `fed` before it.
        let mut frames = match &sent {
            Sent::Replay { bytes, .. } => bytes.chunks(replay::FRAME_BYTES),
            _ => [].chunks(replay::FRAME_BYTES),
        }
        .zip(1..);
        let mut due = None;
        let asked = match sent {
            Sent::Replay {
                named,
                bytes: _,
                principal,
            } => {
                let frames = named.frames();
                let principal = principal.clone();
                let replay::Named {
                    line,
                    source,
                    session,
                    go_on,
                    elect,
                    bytes,
                    sha256,
                } = named.clone();
                conn.ask(&match line {
                    replay::Line::Replay => Ask::Replay {
                        source,
                        session,
                        go_on,
                        elect,
                        frames,
                        bytes,
                        sha256,
                        principal,
                    },
                    replay::Line::Fork => Ask::Fork {
                        source,
                        session,
                        go_on,
                        elect,
                        frames,
                        bytes,
                        sha256,
                        principal,
                    },
                })
                .await
            }
            Sent::EndFork(principal) => {
                conn.ask(&Ask::EndFork {
                    principal: principal.clone(),
                })
                .await
            }
            Sent::Verb(principal) => {
                conn.ask(&Ask::Verb {
                    verb: verb.to_owned(),
                    principal: principal.clone(),
                })
                .await
            }
            Sent::InstallLoop {
                name,
                max_decodes,
                sha256,
                bytes,
                principal,
            } => {
                // **The loop is named from version 10** (section 8.9);
                // below it the ask names neither, and lays `default`.
                let named = conn.version >= NAMED_VERSION;
                let ask = Ask::InstallLoop {
                    length: bytes.len() as u64,
                    sha256: sha256.to_owned(),
                    name: named.then(|| name.to_owned()),
                    max_decodes: max_decodes.filter(|_| named),
                    principal: principal.clone(),
                };
                conn.ask_with_bytes(&ask, bytes).await
            }
            Sent::RemoveLoop { name, principal } => {
                conn.ask(&Ask::RemoveLoop {
                    name: name.to_owned(),
                    principal: principal.clone(),
                })
                .await
            }
            Sent::SetConversation {
                channel,
                conversation,
                principal,
            } => {
                conn.ask(&Ask::SetConversation {
                    channel,
                    conversation: conversation.map(str::to_owned),
                    principal: principal.clone(),
                })
                .await
            }
            Sent::KeepSavePoints { asked, principal } => {
                conn.ask(&Ask::KeepSavePoints {
                    asked: asked.clone(),
                    principal: principal.clone(),
                })
                .await
            }
            Sent::GateRequest(principal) => {
                conn.ask(&Ask::GateRequest {
                    principal: principal.clone(),
                })
                .await
            }
            Sent::GateAdopt {
                sha256,
                bytes,
                principal,
            } => {
                let ask = Ask::GateAdopt {
                    length: bytes.len() as u64,
                    sha256: sha256.to_owned(),
                    principal: principal.clone(),
                };
                conn.ask_with_bytes(&ask, bytes).await
            }
            Sent::InstallPrompt {
                sha256,
                bytes,
                principal,
                ..
            } => {
                let ask = Ask::InstallPrompt {
                    length: bytes.len() as u64,
                    sha256: sha256.to_owned(),
                    principal: principal.clone(),
                };
                conn.ask_with_bytes(&ask, bytes).await
            }
            Sent::SavePoints(principal) => {
                conn.ask(&Ask::SavePoints {
                    principal: principal.clone(),
                })
                .await
            }
            Sent::RestoreNamed {
                save_point,
                principal,
            } => {
                conn.ask(&Ask::RestoreNamed {
                    save_point: save_point.to_owned(),
                    principal: principal.clone(),
                })
                .await
            }
            Sent::CheckModel(principal) => {
                conn.ask(&Ask::CheckModel {
                    principal: principal.clone(),
                })
                .await
            }
            Sent::SeedState {
                sha256,
                bytes,
                principal,
            } => {
                let ask = Ask::SeedState {
                    length: bytes.len() as u64,
                    sha256: sha256.to_owned(),
                    principal: principal.clone(),
                };
                conn.ask_with_bytes(&ask, bytes).await
            }
            Sent::LaySchema { lay, principal } => {
                let ask = Ask::LaySchema {
                    length: lay.bytes().len() as u64,
                    sha256: lay.sha256().to_owned(),
                    version: lay.version(),
                    origin: lay.origin().to_owned(),
                    principal: principal.clone(),
                };
                conn.ask_with_bytes(&ask, lay.bytes()).await
            }
            Sent::InstallState {
                sha256,
                bytes,
                principal,
            } => {
                let ask = Ask::InstallState {
                    length: bytes.len() as u64,
                    sha256: sha256.to_owned(),
                    principal: principal.clone(),
                };
                conn.ask_with_bytes(&ask, bytes).await
            }
            Sent::HeldTurn {
                answer,
                run,
                turn,
                principal,
            } => {
                conn.ask(&Ask::HeldTurn {
                    answer,
                    run: run.to_owned(),
                    turn: turn.to_owned(),
                    principal: principal.clone(),
                })
                .await
            }
            Sent::InstallTables {
                sha256,
                bytes,
                principal,
            } => {
                let ask = Ask::InstallTables {
                    length: bytes.len() as u64,
                    sha256: sha256.to_owned(),
                    principal: principal.clone(),
                };
                conn.ask_with_bytes(&ask, bytes).await
            }
        };
        if asked.is_err() {
            // Whether the ask reached the service is not known here; its
            // `run` answer says.
            return Err(dropped);
        }
        loop {
            let line = if reading {
                match tokio::time::timeout(self.line_wait, conn.next_control()).await {
                    Ok(line) => line,
                    Err(_) => return Err(dropped),
                }
            } else {
                conn.next_control().await
            };
            match line {
                Ok(Some(ControlLine::Started { run })) if dropped.run.is_none() => {
                    dropped.run = Some(run);
                    due = send_next(&mut conn, &mut frames).await;
                }
                Ok(Some(ControlLine::Fed { n })) if due == Some(n) => {
                    due = send_next(&mut conn, &mut frames).await;
                }
                Ok(Some(ControlLine::Ran(ran))) => return Ok(self.ended(agent, Final::Ran(ran))),
                Ok(Some(ControlLine::Fault(fault))) => {
                    return Ok(self.ended(agent, Final::Fault(fault)));
                }
                Ok(Some(ControlLine::Refused(refusal)))
                    if dropped.run.is_none() && VERB_WORDS.contains(&refusal.word.as_str()) =>
                {
                    return Ok(Err(self.refused_before_start(verb, &refusal)));
                }
                Ok(Some(ControlLine::Refused(refusal))) => {
                    // `ask_outstanding`, a refusal after `started`, or a
                    // word no verb's refusal holds: the run may stand, so
                    // its `run` answer says.
                    self.word_entry(
                        &refusal.word,
                        format!(
                            "the service refused {verb}'s connection with {} while the verb was outstanding: {}; its run is read after",
                            refusal.word, refusal.detail
                        ),
                    );
                    return Err(dropped);
                }
                Ok(Some(other)) => {
                    self.entry(
                        "service_malformed",
                        format!(
                            "the service sent {other:?} on {verb}'s connection, not a line of a verb; its run is read after"
                        ),
                    );
                    return Err(dropped);
                }
                Ok(None) | Err(LineError::Io(_) | LineError::Truncated) => return Err(dropped),
                Err(e) => {
                    self.entry(
                        "service_malformed",
                        format!("{verb}'s connection carried {e}; its run is read after"),
                    );
                    return Err(dropped);
                }
            }
        }
    }

    /// One `run` poll on a fresh connection: its answer, `None` where the
    /// socket did not answer or a passing word met it, or the word that
    /// ends the poll.
    async fn poll_once(&self) -> Result<Option<RunAnswer>, String> {
        let mut conn = match self.control().await {
            Ok(Opened::Open(conn)) => conn,
            Ok(Opened::Refused(refusal)) if PASSING.contains(&refusal.word.as_str()) => {
                return Ok(None);
            }
            Ok(Opened::Refused(refusal)) => return Err(refusal.word),
            Err(_) => return Ok(None),
        };
        if conn.ask(&Ask::Run {}).await.is_err() {
            return Ok(None);
        }
        match tokio::time::timeout(ANSWER_WAIT, conn.next_control()).await {
            Ok(Ok(Some(ControlLine::Run(answer)))) => Ok(Some(answer)),
            Ok(Ok(Some(ControlLine::Refused(refusal)))) => Err(refusal.word),
            _ => Ok(None),
        }
    }

    /// **The drop table**: the run read by `run` polls until it says
    /// what came of the verb.
    async fn after_drop(
        &self,
        agent: &str,
        verb: &str,
        mut dropped: Dropped,
    ) -> Result<VerbOutcome, VerbFault> {
        let fault = |kind: &str, message: String| VerbFault {
            kind: kind.into(),
            message,
        };
        tracing::info!(
            "{agent}: {verb}'s connection dropped with the verb outstanding; asking the service run"
        );
        let mut answered = tokio::time::Instant::now();
        let mut first = true;
        loop {
            if !first {
                tokio::time::sleep(self.poll).await;
            }
            first = false;
            let answer = match self.poll_once().await {
                Ok(Some(answer)) => answer,
                Ok(None) => {
                    if answered.elapsed() >= self.verb_bound {
                        return Err(fault(
                            VerbFault::UNKNOWN,
                            format!(
                                "no socket answered within {:?} after {verb}'s connection dropped; whether it took effect is unknown until the next show",
                                self.verb_bound
                            ),
                        ));
                    }
                    continue;
                }
                Err(w) => {
                    let message = format!(
                        "the service refused a run poll after {verb}'s connection dropped, {w}; whether it took effect is unknown until the next show"
                    );
                    self.word_entry(&w, message.clone());
                    return Err(fault(VerbFault::UNKNOWN, message));
                }
            };
            answered = tokio::time::Instant::now();
            if answer.instance != dropped.instance {
                return Err(fault(
                    VerbFault::UNKNOWN,
                    format!(
                        "the service restarted after {verb}'s connection dropped; whether it took effect is unknown until the next show"
                    ),
                ));
            }
            let baseline = &dropped.baseline;
            let mine = |run: &str, of: &str| match &dropped.run {
                Some(id) => run == id,
                None => {
                    of == verb
                        && baseline.ended.as_deref() != Some(run)
                        && !baseline.standing.iter().any(|b| b == run)
                }
            };
            if let Some(standing) = answer.standing.iter().find(|s| mine(&s.run, &s.verb)) {
                dropped.run = Some(standing.run.clone());
                continue;
            }
            let last_ended = answer.ended.as_ref().map(|e| e.run().to_owned());
            if let Some(last) = answer.ended
                && mine(last.run(), last.verb())
            {
                return self.ended(agent, last);
            }
            // **The service keeps its last end alone.** So a run that it
            // named, or an end that the baseline did not hold, leaves open
            // whether this verb ran and ended before that one.
            if dropped.run.is_some() || last_ended != dropped.baseline.ended {
                return Err(fault(
                    VerbFault::UNKNOWN,
                    format!(
                        "the service holds no run of {verb} after its connection dropped, though it may have run and ended before the last run that the service names; whether it took effect is unknown until the next show"
                    ),
                ));
            }
            return Err(fault(
                VerbFault::NOT_STARTED,
                format!(
                    "the service holds no run of {verb} after its connection dropped; it did not run"
                ),
            ));
        }
    }
}

impl ServiceInvoker {
    /// **The loop in** (Spec 7.4): `bytes`, whose digest the server named as
    /// `sha256`, to the service's `install_loop`. Checked first, before a
    /// byte is written: a length outside 1 to `LOOP_BOUND`, or bytes whose
    /// digest is not `sha256`, is `not_started` with nothing sent. Then it is
    /// a verb ask by `install-loop` in everything, to its final line, its
    /// refusal before its start, or after a drop what the `run` answer says.
    /// The wire file's text goes to the service and to no log line. It
    /// lays the loop [`DEFAULT_LOOP`] at its default cap, at every version
    /// (section 8.9).
    pub async fn install_loop(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        self.install_named_loop(agent, DEFAULT_LOOP, None, sha256, bytes, principal)
            .await
    }

    /// **A loop in by name** (the contract's section 8.9, version 10): as
    /// [`ServiceInvoker::install_loop`], the loop `name` with the cap
    /// `max_decodes`, or 8 where it is `None`. A name outside the loop
    /// grammar (`admin_service::is_loop_name`, `wires` refused) or a cap
    /// outside 1 to 63 is the server's defect, `not_started` with nothing
    /// sent, since the service's `ask_malformed` would close the connection.
    /// A loop other than `default`, or a cap, asked of a service below 10 is
    /// `not_started` too: it would lay `default` at 8.
    pub async fn install_named_loop(
        &self,
        agent: &str,
        name: &str,
        max_decodes: Option<u64>,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "install-loop";
        let refuse = |message: String| {
            Err(VerbFault {
                kind: VerbFault::NOT_STARTED.into(),
                message,
            })
        };
        if !admin_service::is_loop_name(name) {
            return refuse(format!(
                "the loop's name {name:?} is outside 1 to 64 bytes of a to z, 0 to 9 and -, or is {}; {VERB} was not asked and did not run",
                admin_service::RETIRED_LOOP
            ));
        }
        if let Some(cap) = max_decodes
            && !MAX_DECODES.contains(&cap)
        {
            return refuse(format!(
                "the loop's max_decodes {cap} is outside 1 to 63; {VERB} was not asked and did not run"
            ));
        }
        if !(1..=LOOP_BOUND).contains(&bytes.len()) {
            return refuse(format!(
                "a wire file of {} bytes is outside 1 to {LOOP_BOUND}; {VERB} was not asked and did not run",
                bytes.len()
            ));
        }
        let digest = admin_service::sha256_hex(bytes);
        if digest != sha256 {
            return refuse(format!(
                "the wire file's digest is {digest}, not the {sha256} the server named; {VERB} was not asked and did not run"
            ));
        }
        tracing::info!(
            "{agent}: asking the service {VERB} of the loop {name}, {} bytes of sha256 {sha256}, for {principal:?}",
            bytes.len()
        );
        let sent = Sent::InstallLoop {
            name,
            max_decodes,
            sha256,
            bytes,
            principal,
        };
        match self.ask_verb(agent, VERB, sent).await {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, VERB, dropped).await,
        }
    }

    /// **Gate-con's request** (Spec 7.4, the contract's section 8.11): the
    /// service's `gate_request`, a verb ask by `gate-request` in
    /// everything. Its answer carries the request's PEM, which holds no
    /// secret.
    pub async fn gate_request(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "gate-request";
        tracing::info!("{agent}: asking the service {VERB}, for {principal:?}");
        match self
            .ask_verb(agent, VERB, Sent::GateRequest(principal))
            .await
        {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, VERB, dropped).await,
        }
    }

    /// **Gate-con's adopt** (Spec 7.4, the contract's section 8.11): the
    /// console's answer, whose digest the server named as `sha256`, to the
    /// service's `gate_adopt`. Checked first, as an install's bytes are: a
    /// length outside 1 to `GATE_ANSWER_BOUND`, or bytes whose digest is not
    /// `sha256`, is `not_started` with nothing sent. Then a verb ask by
    /// `gate-adopt` in everything.
    pub async fn gate_adopt(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "gate-adopt";
        let refuse = |message: String| {
            Err(VerbFault {
                kind: VerbFault::NOT_STARTED.into(),
                message,
            })
        };
        if !(1..=GATE_ANSWER_BOUND).contains(&bytes.len()) {
            return refuse(format!(
                "an answer of {} bytes is outside 1 to {GATE_ANSWER_BOUND}; {VERB} was not asked and did not run",
                bytes.len()
            ));
        }
        let digest = admin_service::sha256_hex(bytes);
        if digest != sha256 {
            return refuse(format!(
                "the answer's digest is {digest}, not the {sha256} the server named; {VERB} was not asked and did not run"
            ));
        }
        tracing::info!(
            "{agent}: asking the service {VERB}, {} bytes of sha256 {sha256}, for {principal:?}",
            bytes.len()
        );
        let sent = Sent::GateAdopt {
            sha256,
            bytes,
            principal,
        };
        match self.ask_verb(agent, VERB, sent).await {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, VERB, dropped).await,
        }
    }

    /// **The loop read back** (Spec 7.4): the loop [`DEFAULT_LOOP`]'s, at
    /// every version ([`ServiceInvoker::read_named_loop`]).
    pub async fn read_loop(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<LoopRead, VerbFault> {
        self.read_named_loop(agent, DEFAULT_LOOP, principal).await
    }

    /// **A read's control connection** (sections 8.9 and 8.12): opened, at
    /// `needs` or later, or the fault that says the read did not run.
    async fn read_connection(
        &self,
        verb: &str,
        needs: u64,
        carries: &str,
    ) -> Result<admin_service::Connection, VerbFault> {
        let fault = |kind: &str, message: String| VerbFault {
            kind: kind.into(),
            message,
        };
        let conn = match self.control().await {
            Ok(Opened::Open(conn)) => conn,
            Ok(Opened::Refused(refusal)) => return Err(self.refused_before_start(verb, &refusal)),
            Err(admin_service::OpenError::Late) => {
                return Err(fault(
                    VerbFault::NOT_STARTED,
                    format!(
                        "the service's socket answered no opening within {ANSWER_WAIT:?}; {verb} did not run"
                    ),
                ));
            }
            Err(e) => {
                let message =
                    format!("the service's socket did not open ({e}); {verb} did not run");
                self.entry("service_unreachable", message.clone());
                return Err(fault(VerbFault::NOT_STARTED, message));
            }
        };
        if conn.version < needs {
            return Err(fault(
                VerbFault::NOT_STARTED,
                format!(
                    "the service speaks version {}, which carries {carries}; {verb} did not run",
                    conn.version
                ),
            ));
        }
        Ok(conn)
    }

    /// **One loop read back by name** (Spec 7.4; the contract's section
    /// 8.9): the service's `loop`, a read as `show` is, naming `name` from
    /// version 10. Its bytes are read exactly to the header's count and
    /// checked against the header's digest: a short count, a byte past it,
    /// a digest that differs, or a header naming another loop than the one
    /// asked or a cap outside 1 to 63 is admin-con's `fault`, and nothing of
    /// them goes on. A loop other than `default` asked of a service below 10
    /// is `not_started`. A refusal before its start is as a verb's; a drop
    /// is `unknown`, since a read is never listed as standing. A line that
    /// does not parse, or past its bound, is `fault`: a read changes
    /// nothing, so its outcome is known.
    pub async fn read_named_loop(
        &self,
        agent: &str,
        name: &str,
        principal: &Principal,
    ) -> Result<LoopRead, VerbFault> {
        const VERB: &str = "read-loop";
        let fault = |kind: &str, message: String| VerbFault {
            kind: kind.into(),
            message,
        };
        let unknown = |why: String| {
            Err(fault(
                VerbFault::UNKNOWN,
                format!("{why}; a read is never listed as standing, so what it read is unknown"),
            ))
        };
        if !admin_service::is_loop_name(name) {
            return Err(fault(
                VerbFault::NOT_STARTED,
                format!(
                    "the loop's name {name:?} is outside 1 to 64 bytes of a to z, 0 to 9 and -, or is {}; {VERB} was not asked and did not run",
                    admin_service::RETIRED_LOOP
                ),
            ));
        }
        tracing::info!("{agent}: asking the service {VERB} of the loop {name}, for {principal:?}");
        let (needs, carries) = if name == DEFAULT_LOOP {
            (LOOP_VERSION, "no loop")
        } else {
            (NAMED_VERSION, "no loop by name")
        };
        let mut conn = self.read_connection(VERB, needs, carries).await?;
        let version = conn.version;
        let ask = Ask::Loop {
            name: (version >= NAMED_VERSION).then(|| name.to_owned()),
            principal: principal.clone(),
        };
        if conn.ask(&ask).await.is_err() {
            return unknown(format!("{VERB}'s ask was not written whole"));
        }
        let mut started = false;
        loop {
            // **Each line of a read within `line_wait`**: a read changes
            // nothing and has no run to poll, so a service that stops
            // answering one is left, its connection closed as this returns,
            // and admin-con's invocation slot is freed for the next ask.
            let line = match tokio::time::timeout(self.line_wait, conn.next_control()).await {
                Ok(line) => line,
                Err(_) => {
                    return unknown(format!(
                        "the service sent no line of {VERB} within {:?}, and its connection was closed",
                        self.line_wait
                    ));
                }
            };
            match line {
                Ok(Some(ControlLine::Started { .. })) if !started => started = true,
                Ok(Some(ControlLine::Loop(LoopAnswer::None(_)))) => return Ok(LoopRead::None),
                Ok(Some(ControlLine::Loop(LoopAnswer::Laid(header)))) => {
                    let mine = |why: String| {
                        let message = format!(
                            "the service's loop answer {why}; nothing of it was carried (admin-con's fault)"
                        );
                        self.entry("service_malformed", message.clone());
                        Err(fault(VerbFault::FAULT, message))
                    };
                    let length = match header.judge_at(version, name) {
                        Ok(length) => length,
                        Err(why) => return mine(format!("frames nothing: {why}")),
                    };
                    let bytes = match conn.read_bytes(length).await {
                        Ok(bytes) => bytes,
                        Err(LineError::Truncated) => {
                            return mine(format!(
                                "ended short of the {length} bytes its header names"
                            ));
                        }
                        Err(e) => return mine(format!("carried {e}")),
                    };
                    let digest = admin_service::sha256_hex(&bytes);
                    if digest != header.sha256 {
                        return mine(format!(
                            "carried bytes of sha256 {digest}, not the {} its header names",
                            header.sha256
                        ));
                    }
                    return Ok(LoopRead::Laid {
                        sha256: header.sha256,
                        laid: header.laid,
                        bytes,
                        name: header.name,
                        max_decodes: header.max_decodes,
                    });
                }
                Ok(Some(ControlLine::Ran(ran))) => {
                    return self.ended(agent, Final::Ran(ran)).map(LoopRead::Refused);
                }
                Ok(Some(ControlLine::Fault(f))) => {
                    return Err(fault(VerbFault::FAULT, read_fault_said(VERB, &f)));
                }
                Ok(Some(ControlLine::Refused(refusal)))
                    if !started && VERB_WORDS.contains(&refusal.word.as_str()) =>
                {
                    return Err(self.refused_before_start(VERB, &refusal));
                }
                Ok(Some(other)) => {
                    let message = format!(
                        "the service sent {other:?} on {VERB}'s connection, not a line of a read"
                    );
                    self.entry("service_malformed", message.clone());
                    return unknown(message);
                }
                Ok(None) | Err(LineError::Io(_) | LineError::Truncated) => {
                    return unknown(format!(
                        "{VERB}'s connection dropped with the read outstanding"
                    ));
                }
                Err(e) => {
                    let message = format!(
                        "{VERB}'s connection carried a line that cannot be read, {e}; nothing of it was carried (admin-con's fault)"
                    );
                    self.entry("service_malformed", message.clone());
                    return Err(fault(VerbFault::FAULT, message));
                }
            }
        }
    }

    /// **The laid loops listed** (Spec 7.4; the contract's section 8.9,
    /// version 10): the service's `loops`, a read under `read-loop`'s grant
    /// as `loop` is, answered by every laid loop in name order. A list of
    /// more than 8, out of name order, or of a loop outside the contract's
    /// shapes (`admin_service::judge_loops`) is admin-con's `fault`, and
    /// nothing of it goes on. A service below 10 is `not_started`. A refusal
    /// before its start is as a verb's; a drop is `unknown`, and a line that
    /// cannot be read is `fault`, as a loop's read has them.
    pub async fn list_loops(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<LoopsRead, VerbFault> {
        const VERB: &str = "read-loop";
        let fault = |kind: &str, message: String| VerbFault {
            kind: kind.into(),
            message,
        };
        let unknown = |why: String| {
            Err(fault(
                VerbFault::UNKNOWN,
                format!(
                    "{why}; a read is never listed as standing, so what the list read is unknown"
                ),
            ))
        };
        tracing::info!("{agent}: asking the service loops, for {principal:?}");
        let mut conn = self
            .read_connection(VERB, NAMED_VERSION, "no list of the loops")
            .await?;
        let ask = Ask::Loops {
            principal: principal.clone(),
        };
        if conn.ask(&ask).await.is_err() {
            return unknown("the loops ask was not written whole".to_owned());
        }
        let mut started = false;
        loop {
            // **Each line within `line_wait`**, as a loop's read.
            let line = match tokio::time::timeout(self.line_wait, conn.next_control()).await {
                Ok(line) => line,
                Err(_) => {
                    return unknown(format!(
                        "the service sent no line of the loops ask within {:?}, and its connection was closed",
                        self.line_wait
                    ));
                }
            };
            match line {
                Ok(Some(ControlLine::Started { .. })) if !started => started = true,
                Ok(Some(ControlLine::Loops(loops))) => {
                    if let Err(why) = admin_service::judge_loops(&loops) {
                        let message = format!(
                            "the service's loops answer is refused: {why}; nothing of it was carried (admin-con's fault)"
                        );
                        self.entry("service_malformed", message.clone());
                        return Err(fault(VerbFault::FAULT, message));
                    }
                    return Ok(LoopsRead::Listed(loops));
                }
                Ok(Some(ControlLine::Ran(ran))) => {
                    return self.ended(agent, Final::Ran(ran)).map(LoopsRead::Refused);
                }
                Ok(Some(ControlLine::Fault(f))) => {
                    return Err(fault(VerbFault::FAULT, read_fault_said(VERB, &f)));
                }
                Ok(Some(ControlLine::Refused(refusal)))
                    if !started && VERB_WORDS.contains(&refusal.word.as_str()) =>
                {
                    return Err(self.refused_before_start(VERB, &refusal));
                }
                Ok(Some(other)) => {
                    let message = format!(
                        "the service sent {other:?} on the loops ask's connection, not a line of a read"
                    );
                    self.entry("service_malformed", message.clone());
                    return unknown(message);
                }
                Ok(None) | Err(LineError::Io(_) | LineError::Truncated) => {
                    return unknown(
                        "the loops ask's connection dropped with the read outstanding".to_owned(),
                    );
                }
                Err(e) => {
                    let message = format!(
                        "the loops ask's connection carried a line that cannot be read, {e}; nothing of it was carried (admin-con's fault)"
                    );
                    self.entry("service_malformed", message.clone());
                    return Err(fault(VerbFault::FAULT, message));
                }
            }
        }
    }

    /// **One laid loop removed** (Spec 7.4; the contract's section 8.9,
    /// version 10): the service's `remove_loop`, a verb ask by
    /// `remove-loop` in everything, its drop table included. A name outside
    /// the loop grammar (`wires` refused) is the server's defect,
    /// `not_started` with nothing sent; a service below 10 is `not_started`.
    /// The answer is the root program's object as it came: `loop_removed`
    /// naming the loop, or `no_loop`, or a refusal, which admin-con carries
    /// and never parses.
    pub async fn remove_loop(
        &self,
        agent: &str,
        name: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "remove-loop";
        if !admin_service::is_loop_name(name) {
            return Err(VerbFault {
                kind: VerbFault::NOT_STARTED.into(),
                message: format!(
                    "the loop's name {name:?} is outside 1 to 64 bytes of a to z, 0 to 9 and -, or is {}; {VERB} was not asked and did not run",
                    admin_service::RETIRED_LOOP
                ),
            });
        }
        tracing::info!("{agent}: asking the service {VERB} of the loop {name}, for {principal:?}");
        let sent = Sent::RemoveLoop { name, principal };
        match self.ask_verb(agent, VERB, sent).await {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, VERB, dropped).await,
        }
    }

    /// **A channel's conversation set** (Spec 7.4; the contract's section
    /// 8.19, version 9): the service's `set_conversation`, a verb ask by
    /// `set-conversation` in everything, its drop table included. A channel
    /// past 2^53 - 1, or a conversation outside 1 to 64 bytes of ASCII
    /// letters, digits, `.`, `_` and `-`, is the server's defect,
    /// `not_started` with nothing sent; `None` clears the channel's
    /// conversation. The answer is the root program's object as it came:
    /// `conversation_kept` naming `at`, or a refusal, which admin-con carries
    /// and never parses.
    pub async fn set_conversation(
        &self,
        agent: &str,
        channel: u64,
        conversation: Option<&str>,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "set-conversation";
        let fits = channel <= admin_service::CHANNEL_MAX
            && conversation.is_none_or(admin_service::is_conversation);
        if !fits {
            return Err(VerbFault {
                kind: VerbFault::NOT_STARTED.into(),
                message: format!(
                    "the channel is past {} or the conversation is outside 1 to {} bytes of ASCII letters, digits, ., _ and -; {VERB} was not asked and did not run",
                    admin_service::CHANNEL_MAX,
                    admin_service::CONVERSATION_BOUND
                ),
            });
        }
        tracing::info!(
            "{agent}: asking the service {VERB} of channel {channel}, for {principal:?}"
        );
        let sent = Sent::SetConversation {
            channel,
            conversation,
            principal,
        };
        match self.ask_verb(agent, VERB, sent).await {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, VERB, dropped).await,
        }
    }

    /// **The save points kept, asked** (the contract's section 8.22, version
    /// 14): the service's `keep_save_points`, a verb ask by
    /// `keep-save-points` in everything, its drop table included. A value out
    /// of its shape is the server's defect, `not_started` with nothing sent.
    /// The answer is the root program's object as it came: `save_points_kept`,
    /// `save_point_not_here` or `keep_refused`, which admin-con carries and
    /// never parses.
    pub async fn keep_save_points(
        &self,
        agent: &str,
        asked: &KeepAsk,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "keep-save-points";
        if !asked.admitted() {
            return Err(VerbFault {
                kind: VerbFault::NOT_STARTED.into(),
                message: format!(
                    "the number to keep is not 1 to {}, the save point is not 64 lowercase hex characters, or the owner is neither person nor tp- and 16 of them; {VERB} was not asked and did not run",
                    admin_service::KEEP_MAX
                ),
            });
        }
        tracing::info!("{agent}: asking the service {VERB}, {asked:?}, for {principal:?}");
        let sent = Sent::KeepSavePoints { asked, principal };
        match self.ask_verb(agent, VERB, sent).await {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, VERB, dropped).await,
        }
    }
}

impl ServiceInvoker {
    /// **The full-buffer setting and the buffer's size** (Spec 7.11; the
    /// contract's section 8.5.4): one control connection, opened for this
    /// ask alone, at version 11, one `trace_full` line and its answer. It
    /// takes no invocation slot and runs no root line, so it goes while a
    /// verb holds the slot. A service that opens below 11 is not asked; a
    /// line written and not answered is `unknown`, since the service may
    /// have applied it. admin-con bounds the whole.
    pub async fn trace_full(
        &self,
        on_full: Option<admin_service::OnFull>,
        buffer: Option<u64>,
    ) -> Result<TraceFullBack, VerbFault> {
        let fault = |kind: &str, message: String| VerbFault {
            kind: kind.to_owned(),
            message,
        };
        let mut conn = match self.control().await {
            Ok(Opened::Open(conn)) => conn,
            Ok(Opened::Refused(refusal)) => {
                return Err(fault(
                    VerbFault::NOT_STARTED,
                    format!(
                        "the service refused trace_full's connection, {}: {}",
                        refusal.word, refusal.detail
                    ),
                ));
            }
            Err(e) => {
                return Err(fault(
                    VerbFault::NOT_STARTED,
                    format!("trace_full's connection did not open: {e}"),
                ));
            }
        };
        if conn.version < admin_service::FEED_VERSION {
            return Err(fault(
                VerbFault::NOT_STARTED,
                format!(
                    "the service opened at version {}, below {}; trace_full was not asked",
                    conn.version,
                    admin_service::FEED_VERSION
                ),
            ));
        }
        if let Err(e) = conn.ask(&Ask::TraceFull { on_full, buffer }).await {
            return Err(fault(
                VerbFault::UNKNOWN,
                format!(
                    "trace_full could not be written whole, so whether it was applied is unknown: {e}"
                ),
            ));
        }
        let unknown = |why: String| {
            Err(fault(
                VerbFault::UNKNOWN,
                format!("{why}, so whether trace_full was applied is unknown"),
            ))
        };
        match conn.next_control().await {
            Ok(Some(ControlLine::TraceFull(answer))) if answer.holds() => {
                Ok(TraceFullBack::Answer(answer))
            }
            // **A refusal outside the contract's shape is not carried**: the
            // server's door would refuse the whole connection for it, every
            // verb in flight with it, and each reconnection again. It is
            // the service's defect, answered `unknown` as a bad answer is.
            Ok(Some(ControlLine::Refused(refusal))) => {
                let refused = TraceFullRefused {
                    word: refusal.word,
                    ceiling: refusal.ceiling,
                };
                if refused.holds() {
                    Ok(TraceFullBack::Refused(refused))
                } else {
                    unknown(
                        "the service refused trace_full outside the contract's shape (a word not of [a-z_], 1 to 64 bytes, or a ceiling on a word other than buffer_refused)"
                            .to_owned(),
                    )
                }
            }
            Ok(Some(other)) => unknown(format!("the service answered trace_full with {other:?}")),
            Ok(None) => unknown("the service closed trace_full's connection unanswered".to_owned()),
            Err(e) => unknown(format!(
                "the service's answer to trace_full did not read: {e}"
            )),
        }
    }

    /// **The agent's system prompt in** (Spec 7.4; the contract's section
    /// 8.12): `bytes`, whose digest the server named as `sha256`, to the
    /// service's `install_prompt`. Checked first, before a byte is written:
    /// a length outside 1 to `PROMPT_BOUND`, or bytes whose digest is not
    /// `sha256`, is `not_started` with nothing sent. Then it is a verb ask by
    /// `seed` in everything. The root program judges the text; the prompt's
    /// text goes to the service and to no log line.
    pub async fn install_prompt(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        moves: bool,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        // **Its line is `install-state` from version 8** (the contract's
        // section 8.16), `seed` before it: named here by the version the
        // grants were read at, and asked and read after a drop by the version
        // its own connection opened at (`ask_verb`).
        let verb = admin_service::prompt_line(self.version().unwrap_or(FIRST_VERSION));
        let refuse = |message: String| {
            Err(VerbFault {
                kind: VerbFault::NOT_STARTED.into(),
                message,
            })
        };
        if !(1..=PROMPT_BOUND).contains(&bytes.len()) {
            return refuse(format!(
                "a prompt of {} bytes is outside 1 to {PROMPT_BOUND}; {verb} was not asked and did not run",
                bytes.len()
            ));
        }
        let digest = admin_service::sha256_hex(bytes);
        if digest != sha256 {
            return refuse(format!(
                "the prompt's digest is {digest}, not the {sha256} the server named; {verb} was not asked and did not run"
            ));
        }
        tracing::info!(
            "{agent}: asking the service {verb}, {} bytes of sha256 {sha256}, for {principal:?}",
            bytes.len()
        );
        let sent = Sent::InstallPrompt {
            sha256,
            bytes,
            moves,
            principal,
        };
        match self.ask_verb(agent, verb, sent).await {
            Ok(done) => done,
            Err(dropped) => {
                {
                    let line = dropped.line.unwrap_or(verb);
                    self.after_drop(agent, line, dropped)
                }
                .await
            }
        }
    }

    /// **The agent's state, seeded** (Spec 7.5; the contract's section
    /// 8.14): `bytes`, the seed's frame whose digest the server named as
    /// `sha256`, to the service's `seed_state`. Checked first, before a byte
    /// is written, as a connector checks a seed before it sends: bytes whose
    /// digest is not `sha256`, or a frame outside its shape and bounds
    /// (`admin_service::check_seed`), are `not_started` with nothing sent.
    /// Then it is a verb ask by `seed` in everything. The root program
    /// judges the frame again; its text goes to the service and to no log
    /// line.
    pub async fn seed_state(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "seed";
        let refuse = |message: String| {
            Err(VerbFault {
                kind: VerbFault::NOT_STARTED.into(),
                message,
            })
        };
        let digest = admin_service::sha256_hex(bytes);
        if digest != sha256 {
            return refuse(format!(
                "the seed's digest is {digest}, not the {sha256} the server named; {VERB} was not asked and did not run"
            ));
        }
        let entries = match admin_service::check_seed(bytes) {
            Ok(frame) => frame.entries.len(),
            Err(why) => {
                return refuse(format!(
                    "the seed's frame is refused: {why}; {VERB} was not asked and did not run"
                ));
            }
        };
        tracing::info!(
            "{agent}: asking the service seed_state, {} bytes of sha256 {sha256} carrying {entries} entries, for {principal:?}",
            bytes.len()
        );
        let sent = Sent::SeedState {
            sha256,
            bytes,
            principal,
        };
        match self.ask_verb(agent, VERB, sent).await {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, VERB, dropped).await,
        }
    }

    /// **The agent's schema, laid** (Spec 7.5; the contract's section
    /// 8.16) to the service's `lay_schema`, a verb ask by `lay-schema` in
    /// everything. **It was judged where its frame arrived** and is not judged
    /// again here: a [`SchemaLay`] cannot be had otherwise. The root program
    /// judges the file again.
    pub async fn lay_schema(
        &self,
        agent: &str,
        lay: &SchemaLay,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "lay-schema";
        tracing::info!(
            "{agent}: asking the service lay_schema, {} bytes of sha256 {}, version {}, for {principal:?}",
            lay.bytes().len(),
            lay.sha256(),
            lay.version()
        );
        let sent = Sent::LaySchema { lay, principal };
        match self.ask_verb(agent, VERB, sent).await {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, VERB, dropped).await,
        }
    }

    /// **The agent's state, installed** (Spec 7.5; the contract's section
    /// 8.16): `seed_state` renamed, run on `install-state`, and checked as
    /// a seed is before a byte is written (`admin_service::check_seed`). A
    /// table's rows are judged against the laid schema by the server before
    /// it sends and by the root program after; admin-con holds no schema.
    pub async fn install_state(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "install-state";
        let refuse = |message: String| {
            Err(VerbFault {
                kind: VerbFault::NOT_STARTED.into(),
                message,
            })
        };
        let digest = admin_service::sha256_hex(bytes);
        if digest != sha256 {
            return refuse(format!(
                "the state's digest is {digest}, not the {sha256} the server named; {VERB} was not asked and did not run"
            ));
        }
        let entries = match admin_service::check_seed(bytes) {
            Ok(frame) => frame.entries.len(),
            Err(why) => {
                return refuse(format!(
                    "the state's frame is refused: {why}; {VERB} was not asked and did not run"
                ));
            }
        };
        tracing::info!(
            "{agent}: asking the service install_state, {} bytes of sha256 {sha256} carrying {entries} entries, for {principal:?}",
            bytes.len()
        );
        let sent = Sent::InstallState {
            sha256,
            bytes,
            principal,
        };
        match self.ask_verb(agent, VERB, sent).await {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, VERB, dropped).await,
        }
    }

    /// **The save points** (Spec 7.4; the contract's section 8.12): the
    /// service's `save_points`, a read as `show` is, answered by `ran`
    /// carrying the root program's object. A drop is `unknown`, since a read
    /// is never listed as standing.
    pub async fn save_points(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "list-save-points";
        tracing::info!("{agent}: asking the service {VERB}, for {principal:?}");
        match self
            .ask_verb(agent, VERB, Sent::SavePoints(principal))
            .await
        {
            Ok(done) => done,
            Err(_) => Err(VerbFault {
                kind: VerbFault::UNKNOWN.into(),
                message: format!(
                    "{VERB}'s connection dropped, or sent no line within {:?}, with the read outstanding; a read is never listed as standing, so what it read is unknown",
                    self.line_wait
                ),
            }),
        }
    }

    /// **The save point the next load restores, named** (Spec 7.4; the
    /// contract's section 8.12): the service's `restore_named`. The name is
    /// checked first against a save point's shape (1 to 255 bytes, no
    /// control character), or it is `not_started` with nothing sent. Then
    /// it is a verb ask by `restore` in everything.
    pub async fn restore_named(
        &self,
        agent: &str,
        save_point: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "restore";
        if !admin_service::is_save_point(save_point) {
            return Err(VerbFault {
                kind: VerbFault::NOT_STARTED.into(),
                message: format!(
                    "the save point named is not 1 to {} bytes with no control character; {VERB} was not asked and did not run",
                    admin_service::SAVE_POINT_BOUND
                ),
            });
        }
        tracing::info!(
            "{agent}: asking the service {VERB} of the save point {save_point:?}, for {principal:?}"
        );
        let sent = Sent::RestoreNamed {
            save_point,
            principal,
        };
        match self.ask_verb(agent, VERB, sent).await {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, VERB, dropped).await,
        }
    }

    /// **The model's check at pairing** (Spec 7.4; the contract's section
    /// 8.13): the service's `check_model`, a verb ask by `check-model` in
    /// everything, its baseline and its drop table included. Its answer is
    /// the root program's object as it came, one full read of the base, so
    /// admin-con's own bound on it is `check_bound_secs` and not the verb's
    /// (`admin_con::CHECK_BOUND`).
    pub async fn check_model(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "check-model";
        tracing::info!("{agent}: asking the service {VERB}, for {principal:?}");
        match self
            .ask_verb(agent, VERB, Sent::CheckModel(principal))
            .await
        {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, VERB, dropped).await,
        }
    }

    /// **A held turn released or refused** (the contract's section 8.17):
    /// the service's `held_turn`, a verb ask by the line of its answer,
    /// `release-turn` or `refuse-turn`, in everything, its baseline and its
    /// drop table included. A run or turn outside the contract's shape
    /// (`admin_service::is_held_id`) is the server's defect, `not_started`
    /// with nothing sent. The answer is the root program's object as it
    /// came: `turn_released`, `turn_refused`, or a refusal such as
    /// `not_held` or `unanswered`, which admin-con carries and never parses.
    pub async fn held_turn(
        &self,
        agent: &str,
        answer: HeldAnswer,
        run: &str,
        turn: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        let verb = answer.line();
        if !admin_service::is_held_id(run) || !admin_service::is_held_id(turn) {
            return Err(VerbFault {
                kind: VerbFault::NOT_STARTED.into(),
                message: format!(
                    "the held turn's run or turn is outside 1 to {} bytes without a control character; {verb} was not asked and did not run",
                    admin_service::HELD_ID_BOUND
                ),
            });
        }
        tracing::info!("{agent}: asking the service held_turn, {verb}, for {principal:?}");
        let sent = Sent::HeldTurn {
            answer,
            run,
            turn,
            principal,
        };
        match self.ask_verb(agent, verb, sent).await {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, verb, dropped).await,
        }
    }

    /// **The fixed tables installed alone** (the contract's section 8.18):
    /// the service's `install_tables`, a verb ask by `install-tables` in
    /// everything, checked before a byte is written: the digest the server
    /// named, and one JSON object of one member, `entries`, within the
    /// bound (`admin_service::check_tables`). Which tables stand and every
    /// row are judged by the server before it sends and by the root program
    /// after; admin-con holds no schema.
    pub async fn install_tables(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "install-tables";
        let refuse = |message: String| {
            Err(VerbFault {
                kind: VerbFault::NOT_STARTED.into(),
                message,
            })
        };
        let digest = admin_service::sha256_hex(bytes);
        if digest != sha256 {
            return refuse(format!(
                "the tables' digest is {digest}, not the {sha256} the server named; {VERB} was not asked and did not run"
            ));
        }
        if let Err(why) = admin_service::check_tables(bytes) {
            return refuse(format!(
                "the tables' frame is refused: {why}; {VERB} was not asked and did not run"
            ));
        }
        tracing::info!(
            "{agent}: asking the service install_tables, {} bytes of sha256 {sha256}, for {principal:?}",
            bytes.len()
        );
        let sent = Sent::InstallTables {
            sha256,
            bytes,
            principal,
        };
        match self.ask_verb(agent, VERB, sent).await {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, VERB, dropped).await,
        }
    }

    /// **A finished run replayed** (`weaver-link-Spec` section 5; the
    /// contract's section 8.21): the service's `replay`, a verb ask by the
    /// line of that name, its stream sent in the contract's frames. admin-con
    /// judges the stream's digest as its parts come, and the root program
    /// judges it again. **A `fork` goes the same way by its own line** (section
    /// 8.23), as `named.line` says.
    pub async fn replay(
        &self,
        agent: &str,
        named: &replay::Named,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        let verb = named.line.word();
        let wrong = named.judge().err().or_else(|| {
            (bytes.len() as u64 != named.bytes)
                .then(|| "the stream is not of the length its ask names".to_owned())
        });
        if let Some(why) = wrong {
            return Err(VerbFault {
                kind: VerbFault::NOT_STARTED.into(),
                message: format!("{why}; {verb} was not asked and did not run"),
            });
        }
        // **The log names the source, the cut, the size and the digest**, and
        // nothing of what was said.
        tracing::info!(
            "{agent}: asking the service {verb} of run {:?} through turn {}, {} bytes of sha256 {}, for {principal:?}",
            named.source.run,
            named.source.through,
            named.bytes,
            named.sha256
        );
        let sent = Sent::Replay {
            named,
            bytes,
            principal,
        };
        match self.ask_verb(agent, verb, sent).await {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, verb, dropped).await,
        }
    }

    /// **The fork ended** (`weaver-link-Spec` section 9; the contract's
    /// section 8.23): the service's `end_fork`, a verb ask by `end-fork`.
    pub async fn end_fork(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        const VERB: &str = "end-fork";
        tracing::info!("{agent}: asking the service {VERB}, for {principal:?}");
        match self.ask_verb(agent, VERB, Sent::EndFork(principal)).await {
            Ok(done) => done,
            Err(dropped) => self.after_drop(agent, VERB, dropped).await,
        }
    }

    /// **The prompt read back** (Spec 7.4; the contract's section 8.12):
    /// the service's `prompt`, a read as `loop` is. A header's bytes are
    /// read exactly to its count and checked against its digest: a short
    /// count, a byte past it, a digest that differs, or an answer outside
    /// the contract's shapes is admin-con's `fault`, and nothing of it goes
    /// on. `none`, `unkept` and `unknown` carry no bytes. A refusal before
    /// its start is as a verb's; a drop is `unknown`, and a line that does
    /// not parse, or past its bound, is `fault`.
    pub async fn read_prompt(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<PromptRead, VerbFault> {
        const VERB: &str = "read-prompt";
        let fault = |kind: &str, message: String| VerbFault {
            kind: kind.into(),
            message,
        };
        let unknown = |why: String| {
            Err(fault(
                VerbFault::UNKNOWN,
                format!("{why}; a read is never listed as standing, so what it read is unknown"),
            ))
        };
        tracing::info!("{agent}: asking the service {VERB}, for {principal:?}");
        let mut conn = match self.control().await {
            Ok(Opened::Open(conn)) => conn,
            Ok(Opened::Refused(refusal)) => return Err(self.refused_before_start(VERB, &refusal)),
            Err(admin_service::OpenError::Late) => {
                return Err(fault(
                    VerbFault::NOT_STARTED,
                    format!(
                        "the service's socket answered no opening within {ANSWER_WAIT:?}; {VERB} did not run"
                    ),
                ));
            }
            Err(e) => {
                let message =
                    format!("the service's socket did not open ({e}); {VERB} did not run");
                self.entry("service_unreachable", message.clone());
                return Err(fault(VerbFault::NOT_STARTED, message));
            }
        };
        if conn.version < PROMPT_VERSION {
            return Err(fault(
                VerbFault::NOT_STARTED,
                format!(
                    "the service speaks version {}, which carries no prompt; {VERB} did not run",
                    conn.version
                ),
            ));
        }
        let ask = Ask::Prompt {
            principal: principal.clone(),
        };
        if conn.ask(&ask).await.is_err() {
            return unknown(format!("{VERB}'s ask was not written whole"));
        }
        let mine = |why: String| {
            let message = format!(
                "the service's prompt answer {why}; nothing of it was carried (admin-con's fault)"
            );
            self.entry("service_malformed", message.clone());
            Err(fault(VerbFault::FAULT, message))
        };
        let mut started = false;
        loop {
            // **Each line of a read within `line_wait`**, as the loop's.
            let line = match tokio::time::timeout(self.line_wait, conn.next_control()).await {
                Ok(line) => line,
                Err(_) => {
                    return unknown(format!(
                        "the service sent no line of {VERB} within {:?}, and its connection was closed",
                        self.line_wait
                    ));
                }
            };
            match line {
                Ok(Some(ControlLine::Started { .. })) if !started => started = true,
                Ok(Some(ControlLine::Prompt(PromptAnswer::Kept(header)))) => {
                    let length = match header.judge() {
                        Ok(length) => length,
                        Err(why) => return mine(format!("frames nothing: {why}")),
                    };
                    let bytes = match conn.read_bytes(length).await {
                        Ok(bytes) => bytes,
                        Err(LineError::Truncated) => {
                            return mine(format!(
                                "ended short of the {length} bytes its header names"
                            ));
                        }
                        Err(e) => return mine(format!("carried {e}")),
                    };
                    let digest = admin_service::sha256_hex(&bytes);
                    if digest != header.sha256 {
                        return mine(format!(
                            "carried bytes of sha256 {digest}, not the {} its header names",
                            header.sha256
                        ));
                    }
                    return Ok(PromptRead::Kept {
                        sha256: header.sha256,
                        save_point: header.save_point,
                        bytes,
                    });
                }
                Ok(Some(ControlLine::Prompt(bare))) => {
                    if let Err(why) = bare.judge_bare() {
                        return mine(why);
                    }
                    return Ok(match bare {
                        PromptAnswer::None(_) => PromptRead::None,
                        PromptAnswer::Unkept(u) => PromptRead::Unkept {
                            sha256: u.unkept.sha256,
                            save_point: u.unkept.save_point,
                        },
                        PromptAnswer::Unknown(u) => PromptRead::Unknown {
                            save_point: u.unknown.save_point,
                        },
                        PromptAnswer::Kept(_) => unreachable!("matched above"),
                    });
                }
                Ok(Some(ControlLine::Ran(ran))) => {
                    return self.ended(agent, Final::Ran(ran)).map(PromptRead::Refused);
                }
                Ok(Some(ControlLine::Fault(f))) => {
                    return Err(fault(VerbFault::FAULT, read_fault_said(VERB, &f)));
                }
                Ok(Some(ControlLine::Refused(refusal)))
                    if !started && VERB_WORDS.contains(&refusal.word.as_str()) =>
                {
                    return Err(self.refused_before_start(VERB, &refusal));
                }
                Ok(Some(other)) => {
                    let message = format!(
                        "the service sent {other:?} on {VERB}'s connection, not a line of a read"
                    );
                    self.entry("service_malformed", message.clone());
                    return unknown(message);
                }
                Ok(None) | Err(LineError::Io(_) | LineError::Truncated) => {
                    return unknown(format!(
                        "{VERB}'s connection dropped with the read outstanding"
                    ));
                }
                Err(e) => {
                    let message = format!(
                        "{VERB}'s connection carried a line that cannot be read, {e}; nothing of it was carried (admin-con's fault)"
                    );
                    self.entry("service_malformed", message.clone());
                    return Err(fault(VerbFault::FAULT, message));
                }
            }
        }
    }
}

impl Invoker for ServiceInvoker {
    fn attach(&self, entries: &Entries) {
        let _ = self.entries.set(entries.clone());
    }

    /// **`loop` is stated where the grants' connection opened at version
    /// 2 or later** (Spec 7.4): the hello reads this just after the grants,
    /// on the version that connection opened at.
    fn speaks_loop(&self) -> bool {
        self.version().is_some_and(|v| v >= LOOP_VERSION)
    }

    /// **`gate` is stated where the grants' connection opened at version 3**
    /// (Spec 7.4, the contract's section 8.11), read as `loop` is.
    fn speaks_gate(&self) -> bool {
        self.version().is_some_and(|v| v >= GATE_VERSION)
    }

    /// **`prompt` is stated where the grants' connection opened at version
    /// 4** (Spec 7.4, the contract's section 8.12), read as `loop` is.
    fn speaks_prompt(&self) -> bool {
        self.version().is_some_and(|v| v >= PROMPT_VERSION)
    }

    /// **`check` is stated where the grants' connection opened at version
    /// 5** (Spec 7.4, the contract's section 8.13), read as `loop` is.
    fn speaks_check(&self) -> bool {
        self.version().is_some_and(|v| v >= CHECK_VERSION)
    }

    async fn check_model(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::check_model(self, agent, principal).await
    }

    /// **`seed` is stated where the grants' connection opened at version
    /// 6** (Spec 7.5, the contract's section 8.14), read as `loop` is.
    fn speaks_seed(&self) -> bool {
        self.version().is_some_and(|v| v >= SEED_VERSION)
    }

    async fn seed_state(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::seed_state(self, agent, sha256, bytes, principal).await
    }

    /// **`move` is stated where the grants' connection opened at version
    /// 8** (Spec 7.5, the contract's section 8.16), read as `seed` is.
    fn speaks_move(&self) -> bool {
        self.version().is_some_and(|v| v >= MOVE_VERSION)
    }

    async fn lay_schema(
        &self,
        agent: &str,
        lay: &SchemaLay,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::lay_schema(self, agent, lay, principal).await
    }

    async fn install_state(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::install_state(self, agent, sha256, bytes, principal).await
    }

    /// **`hold` is stated where the grants' connection opened at version
    /// 9** (the contract's sections 8.17 and 8.18), read as `move` is.
    fn speaks_hold(&self) -> bool {
        self.version().is_some_and(|v| v >= HOLD_VERSION)
    }

    /// **`replay` is stated where the grants' connection opened at version
    /// 13** (`weaver-link-Spec` section 5.1), read as `move` is.
    fn speaks_replay(&self) -> bool {
        self.version().is_some_and(|v| v >= REPLAY_VERSION)
    }

    async fn replay(
        &self,
        agent: &str,
        named: &replay::Named,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::replay(self, agent, named, bytes, principal).await
    }

    /// **`fork` is stated where the grants' connection opened at version 15**
    /// (`weaver-link-Spec` section 9), read as `replay` is.
    fn speaks_fork(&self) -> bool {
        self.version().is_some_and(|v| v >= SIDE_VERSION)
    }

    async fn end_fork(&self, agent: &str, principal: &Principal) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::end_fork(self, agent, principal).await
    }

    /// **`keep` is stated where the grants' connection opened at version
    /// 14** (the contract's section 8.22), read as `replay` is.
    fn speaks_keep(&self) -> bool {
        self.version().is_some_and(|v| v >= KEEP_VERSION)
    }

    async fn keep_save_points(
        &self,
        agent: &str,
        asked: &KeepAsk,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::keep_save_points(self, agent, asked, principal).await
    }

    /// **`conversation` is stated beside `hold`** (the contract's section
    /// 8.19, version 9), read as `hold` is.
    fn speaks_conversation(&self) -> bool {
        self.speaks_hold()
    }

    async fn set_conversation(
        &self,
        agent: &str,
        channel: u64,
        conversation: Option<&str>,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::set_conversation(self, agent, channel, conversation, principal).await
    }

    /// **`named` is stated where the grants' connection opened at version
    /// 10** (the contract's section 8.9), read as `hold` is.
    fn speaks_named(&self) -> bool {
        self.version().is_some_and(|v| v >= NAMED_VERSION)
    }

    /// **`feed` is stated where the grants' connection opened at version
    /// 11** (the contract's section 8.5), read as `named` is.
    fn speaks_feed(&self) -> bool {
        self.version()
            .is_some_and(|v| v >= admin_service::FEED_VERSION)
    }

    /// **`side_feed` is stated where the grants' connection opened at version
    /// 15** (the contract's section 8.5.6), read as `feed` is.
    fn speaks_side_feed(&self) -> bool {
        self.version()
            .is_some_and(|v| v >= admin_service::SIDE_VERSION)
    }

    async fn trace_full(
        &self,
        on_full: Option<admin_service::OnFull>,
        buffer: Option<u64>,
    ) -> Result<TraceFullBack, VerbFault> {
        ServiceInvoker::trace_full(self, on_full, buffer).await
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
        ServiceInvoker::install_named_loop(self, agent, name, max_decodes, sha256, bytes, principal)
            .await
    }

    async fn read_named_loop(
        &self,
        agent: &str,
        name: &str,
        principal: &Principal,
    ) -> Result<LoopRead, VerbFault> {
        ServiceInvoker::read_named_loop(self, agent, name, principal).await
    }

    async fn list_loops(&self, agent: &str, principal: &Principal) -> Result<LoopsRead, VerbFault> {
        ServiceInvoker::list_loops(self, agent, principal).await
    }

    async fn remove_loop(
        &self,
        agent: &str,
        name: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::remove_loop(self, agent, name, principal).await
    }

    async fn held_turn(
        &self,
        agent: &str,
        answer: HeldAnswer,
        run: &str,
        turn: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::held_turn(self, agent, answer, run, turn, principal).await
    }

    async fn install_tables(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::install_tables(self, agent, sha256, bytes, principal).await
    }

    async fn install_prompt(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        moves: bool,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::install_prompt(self, agent, sha256, bytes, moves, principal).await
    }

    async fn read_prompt(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<PromptRead, VerbFault> {
        ServiceInvoker::read_prompt(self, agent, principal).await
    }

    async fn save_points(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::save_points(self, agent, principal).await
    }

    async fn restore_named(
        &self,
        agent: &str,
        save_point: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::restore_named(self, agent, save_point, principal).await
    }

    async fn gate_request(
        &self,
        agent: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::gate_request(self, agent, principal).await
    }

    async fn gate_adopt(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::gate_adopt(self, agent, sha256, bytes, principal).await
    }

    async fn install_loop(
        &self,
        agent: &str,
        sha256: &str,
        bytes: &[u8],
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        ServiceInvoker::install_loop(self, agent, sha256, bytes, principal).await
    }

    async fn read_loop(&self, agent: &str, principal: &Principal) -> Result<LoopRead, VerbFault> {
        ServiceInvoker::read_loop(self, agent, principal).await
    }

    /// **The ceiling is exactly what the service's grants answer names**,
    /// among the eight verbs (Spec 7.2, 8): a refusal or a line of another
    /// shape is an error naming why, so no hello is said and the ask is
    /// made again. The caller bounds the whole ask.
    async fn grants(&self) -> anyhow::Result<Vec<String>> {
        let mut conn = match self.control().await? {
            Opened::Open(conn) => conn,
            Opened::Refused(refusal) => anyhow::bail!(
                "the service refused the grants' connection, {}: {}",
                refusal.word,
                refusal.detail
            ),
        };
        conn.ask(&Ask::Grants {}).await?;
        let lines = admin_service::lines(conn.version);
        match conn.next_control().await? {
            Some(ControlLine::Grants { verbs }) => {
                let (known, other): (Vec<String>, Vec<String>) =
                    verbs.into_iter().partition(|v| lines.contains(&v.as_str()));
                if !other.is_empty() {
                    tracing::warn!(
                        "{}: the grants name verbs admin-con does not ask, left out: {}",
                        self.agent,
                        other.join(", ")
                    );
                }
                Ok(known)
            }
            Some(ControlLine::Refused(refusal)) => anyhow::bail!(
                "the service refused the grants, {}: {}",
                refusal.word,
                refusal.detail
            ),
            Some(other) => anyhow::bail!("the service answered the grants with {other:?}"),
            None => anyhow::bail!("the service closed the grants' connection unanswered"),
        }
    }

    /// **One verb, to what came of it**: its final line, its refusal before
    /// its start, or, after a drop, what the service's `run` answer says.
    /// The principal goes to the service for its record and nowhere else.
    async fn run(
        &self,
        agent: &str,
        verb: &str,
        principal: &Principal,
    ) -> Result<VerbOutcome, VerbFault> {
        tracing::info!("{agent}: asking the service {verb}, for {principal:?}");
        match self.ask_verb(agent, verb, Sent::Verb(principal)).await {
            Ok(done) => done,
            // **A `show` is never standing nor kept as ended** (section
            // 8.4), so no `run` answer can say what came of one.
            Err(_) if verb == "show" => Err(VerbFault {
                kind: VerbFault::UNKNOWN.into(),
                message: "show's connection dropped with the verb outstanding; a show is never listed as standing or ended, so whether it ran is unknown".into(),
            }),
            Err(dropped) => self.after_drop(agent, verb, dropped).await,
        }
    }
}
