//! conforms: web-describes-laying-names-an-adapter-only-where-the-tuple-holds-one
//! conforms: web-the-laying-carries-the-decoders-sha-256-and-its-file-type-one-parts-digest-a-string-and-a-splits-a-list-in-split-order
//! conforms: web-a-runs-time-is-shown-at-version-7
//!
//! The link's vocabulary (Spec section 8, and the clauses of 7.2 the server
//! enacts): NDJSON over the TLS stream, one frame per line, `svc` the tag.
//! Acts 3 and 4 implement the client side of these shapes.

use crate::adapters::gate::GateClose;
use crate::traceview::TraceEvent;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// A frame line's bound, inclusive, excluding the delimiter. A line past it
/// with no delimiter found has left the framing and the connection closes
/// below any frame, the gate contract's own rule for its lines.
pub const LINE_BOUND: usize = 4 * 1024 * 1024;

/// **The longest send cadence the link carries, a day**, held by both ends
/// from this one constant: the server refuses a silence bound above four
/// times it (the cadence being the bound divided by four, Spec 8), and a
/// connector refuses a hello's answer naming more, a fault rather than a
/// configuration (a timer that far out would overflow).
pub const CADENCE_MAX_SECS: u64 = 86_400;

// ---------- the bounds and words a connector keeps and the server reads ----------

/// The bound on dialing, the handshake, the hello and its answer: the
/// server's own handshake bound.
pub const HELLO_SECS: u64 = 10;

/// The bound on a setup ask from the dial to its answer.
pub const ASK_SECS: u64 = 30;

/// Verb asks waiting behind the one in flight.
pub const VERB_QUEUE: usize = 16;

/// **The bound on one `trace_full`** (Spec 7.11): from the frame's receipt
/// to the service's answer, the wait behind the asks before it, the
/// opening, the ask and the answer included. Past it the ask is answered a
/// fault and the change is said not confirmed.
pub const TRACE_FULL_BOUND: Duration = Duration::from_secs(10);

/// **The fault for an ask that never reached the gate**, gate-con's own
/// like `busy` and not one of the gate's kinds: answered at shutdown to
/// every ask still waiting behind the in-flight bound, so its caller knows
/// the turn did not run.
pub const TURN_NOT_STARTED: &str = "not_started";

/// The entries' source for a line of `admin.log`.
pub const ADMIN_LOG_SOURCE: &str = "admin_log";

/// A server frame's tag, for a log line.
pub fn to_client_name(frame: &ToClient) -> &'static str {
    match frame {
        ToClient::HelloAnswer { .. } => "hello_answer",
        ToClient::Turn { .. } => "turn",
        ToClient::Verb { .. } => "verb",
        ToClient::TraceFull { .. } => "trace_full",
        ToClient::InstallLoop { .. } => "install_loop",
        ToClient::ReadLoop { .. } => "read_loop",
        ToClient::GateRequest { .. } => "gate_request",
        ToClient::GateAdopt { .. } => "gate_adopt",
        ToClient::InstallPrompt { .. } => "install_prompt",
        ToClient::SeedState { .. } => "seed_state",
        ToClient::LaySchema { .. } => "lay_schema",
        ToClient::InstallState { .. } => "install_state",
        ToClient::HeldTurn { .. } => "held_turn",
        ToClient::InstallTables { .. } => "install_tables",
        ToClient::Replay { .. } => "replay",
        ToClient::ReplayPart { .. } => "replay_part",
        ToClient::ListLoops { .. } => "list_loops",
        ToClient::RemoveLoop { .. } => "remove_loop",
        ToClient::SetConversation { .. } => "set_conversation",
        ToClient::KeepSavePoints { .. } => "keep_save_points",
        ToClient::Fork { .. } => "fork",
        ToClient::EndFork { .. } => "end_fork",
        ToClient::ReadPrompt { .. } => "read_prompt",
        ToClient::RestoreNamed { .. } => "restore_named",
        ToClient::Ack { .. } => "ack",
        ToClient::Landed { .. } => "landed",
        ToClient::EntryAck { .. } => "entry_ack",
        ToClient::Refusal { .. } => "refusal",
        ToClient::Described { .. } => "described",
        ToClient::Accepted => "accepted",
        ToClient::Serving { .. } => "serving",
        ToClient::Transfer { .. } => "transfer",
        ToClient::FeedNext { .. } => "feed_next",
        ToClient::FeedFrom { .. } => "feed_from",
        ToClient::FeedStored { .. } => "feed_stored",
    }
}

/// **A capability a connector states in its hello** (Spec 8): a name for
/// something the connector can take from the server that a connector built
/// before the name existed cannot, so the server offers it only to one
/// that states the name. An absent list is read as none, and a name a
/// server does not know is ignored.
pub mod capability {
    /// **The server may ask `show` at a close of the trace door and again
    /// while it answers `in_transition`** (Spec 7.2): the connector's
    /// opening hold ends at the landing of any `show` it served under the
    /// hold, so a close's `show` met during an opening never holds it.
    pub const CLOSE_SHOW: &str = "close_show";
    /// **The connector takes the `install_loop` and `read_loop` frames**
    /// (Spec 7.4, 8), stated only where its service opened at the operator
    /// contract's version 2, so a connector whose service speaks version 1
    /// is never sent either.
    pub const LOOP: &str = "loop";
    /// **The connector takes the `gate_request` and `gate_adopt` frames**
    /// (Spec 7.4, 8), stated only where its service opened at the operator
    /// contract's version 3 (its section 8.11), so a connector whose service
    /// speaks an earlier one is never sent either.
    pub const GATE: &str = "gate";
    /// **The connector takes the `install_prompt`, `read_prompt` and
    /// `restore_named` frames, and `list-save-points` in a `verb` frame**
    /// (Spec 7.4, 8), stated only where its service opened at the operator
    /// contract's version 4 (its section 8.12), so a connector whose service
    /// speaks an earlier one is never sent any of them.
    pub const PROMPT: &str = "prompt";
    /// **The connector carries `check-model` to its service's own ask**
    /// (Spec 7.4, 8): stated only where its service opened at the operator
    /// contract's version 5 (its section 8.13). The ask rides a `verb` frame
    /// and the ceiling names its line only at version 5 too.
    pub const CHECK: &str = "check";
    /// **The connector takes the `seed_state` frame** (Spec 7.5, 8): stated
    /// only where its service opened at the operator contract's version 6
    /// (its section 8.14), so a connector whose service speaks an earlier
    /// one is never sent it. Its line is `seed`, as `install_prompt`'s is.
    pub const SEED: &str = "seed";
    /// **The connector takes the `lay_schema` and `install_state` frames**
    /// (Spec 7.5, 8): stated only where its service opened at the operator
    /// contract's version 8 (its section 8.16), so a connector whose service
    /// speaks an earlier one is never sent either. Their lines are
    /// `lay-schema` and `install-state`, and such a connector runs an
    /// `install_prompt` on `install-state` too.
    pub const MOVE: &str = "move";
    /// **The connector takes the `held_turn` and `install_tables` frames**
    /// (Spec 8): stated only where its service opened at the operator
    /// contract's version 9 (its sections 8.17 and 8.18), so a connector
    /// whose service speaks an earlier one is never sent either. Their lines
    /// are `release-turn` or `refuse-turn`, by the answer, and
    /// `install-tables`.
    pub const HOLD: &str = "hold";
    /// **The connector takes the `set_conversation` frame** (Spec 7.12):
    /// stated only where its service opened at the operator contract's
    /// version 9 (its section 8.19), beside [`HOLD`], so a connector whose
    /// service speaks an earlier one, or one built before the frame, is
    /// never sent it. Its line is `set-conversation`.
    pub const CONVERSATION: &str = "conversation";
    /// **The connector takes the loops by name** (Spec 7.12): an
    /// `install_loop` or a `read_loop` naming a loop or a cap, and the
    /// `list_loops` and `remove_loop` frames, stated only where its service
    /// opened at the operator contract's version 10 (its section 8.9), so a
    /// connector whose service speaks an earlier one, or one built before
    /// the names, is never sent a name it would drop. The lines are
    /// `install-loop`, `read-loop` and `remove-loop`.
    pub const NAMED: &str = "named";
    /// **admin-con copies a transfer's files into the models place its
    /// config names** (Spec 8.3): stated only where `models_dir` stands as a
    /// directory admin-con's own user owns, reached without a link.
    pub const TRANSFER: &str = "transfer";
    /// **The connector carries the trace's feed** (Spec 7.11): stated only
    /// where its service opened at the operator contract's version 11 (its
    /// section 8.5), so the server names the feed's next line and takes the
    /// `feed_*` frames from it alone; a connector below it relays the trace
    /// as section 7.2 has it.
    pub const FEED: &str = "feed";
    /// **The connector carries the feed of the agent's forks beside it**
    /// (`weaver-link-Spec` section 8): stated only where its service opened
    /// at the operator contract's version 15 (its section 8.5.6), with
    /// `feed`. The server sends the `feed_next` with `side` to no other, and
    /// a server that never sends one is never sent a side line.
    pub const SIDE_FEED: &str = "side_feed";
    /// **The connector takes the `replay` and `replay_part` frames**
    /// (`weaver-link-Spec` section 5): stated only where its service opened
    /// at the operator contract's version 13 (its section 8.21), so a
    /// connector whose service speaks an earlier one is never sent either.
    /// The line is `replay`.
    pub const REPLAY: &str = "replay";
    /// **The `replay` frame's `go_on` may be an object** (`weaver-link-Spec`
    /// section 5.7): stated with `replay`, since the contract's version 13
    /// holds both.
    pub const PLAY_ON: &str = "play_on";
    /// **The connector takes the `keep_save_points` frame**
    /// (`weaver-link-Spec` section 6): stated only where its service opened
    /// at the operator contract's version 14 (its section 8.22), so a
    /// connector whose service speaks an earlier one is never sent it. Its
    /// line is `keep-save-points`.
    pub const KEEP: &str = "keep";
    /// **On the gate plane: the agent's gate takes `conversation`, `person`
    /// and `run` on a request line** (`weaver-link-Spec` section 7, for
    /// `weaver-gate-world-contract` section 2). gate-con states it for the
    /// build that it came with, so the server sends the three to that agent
    /// alone.
    pub const LINE_NAMES: &str = "line_names";
    /// **The connector takes the `fork` and `end_fork` frames**
    /// (`weaver-link-Spec` section 9): stated only where its service opened
    /// at the operator contract's version 15 (its section 8.23), beside
    /// `side_feed`. Their lines are `fork` and `end-fork`.
    pub const FORK: &str = "fork";
}

/// **A wire file's bytes on the link, in standard base64** (Spec 7.4): at
/// most 349,528 characters for the 262,144 bytes the contract admits, well
/// within the link's line. **Its `Debug` names its length alone**, so no
/// frame logged by `Debug` carries the wire file's text.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WireBytes(pub String);

impl WireBytes {
    /// The bytes, encoded.
    pub fn of(bytes: &[u8]) -> Self {
        use base64::Engine as _;
        WireBytes(base64::engine::general_purpose::STANDARD.encode(bytes))
    }

    /// The bytes, decoded, or why not: past the base64 of 262,144 bytes, or
    /// not standard base64.
    pub fn decode(&self) -> Result<Vec<u8>, &'static str> {
        use base64::Engine as _;
        if self.0.len() > WIRE_BYTES_BOUND {
            return Err("its bytes pass the base64 of 262144");
        }
        base64::engine::general_purpose::STANDARD
            .decode(&self.0)
            .map_err(|_| "its bytes are not standard base64")
    }
}

impl std::fmt::Debug for WireBytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WireBytes({} base64 characters)", self.0.len())
    }
}

/// The base64 of the contract's 262,144 bytes.
pub const WIRE_BYTES_BOUND: usize = 349_528;

/// **A feed line's part carries at most this many of the line's bytes**
/// (Spec 7.11, 8): a line of up to 16 MiB rides in parts, each well within
/// the link's line once encoded.
pub const FEED_PART_BYTES: usize = 1024 * 1024;

/// The base64 of [`FEED_PART_BYTES`].
pub const FEED_PART_BASE64: usize = 1_398_104;

/// **A worker's line is at most this many bytes** (Spec 7.11; contract
/// section 8.5.1): the service sends one past it as `malformed`, so the
/// body a feed line carries is never longer.
pub const FEED_BODY_BOUND: usize = 16 * 1024 * 1024;

/// **A feed line's envelope past its body**: `{"n":`, a number of at most
/// 20 digits, `,"prev":"`, 64 hex digits, `",`, the body member's name, the
/// colon and the closing brace, well within this.
pub const FEED_ENVELOPE_BOUND: usize = 256;

/// **A feed line is at most this many bytes**, without its newline
/// (Spec 7.11): a body of [`FEED_BODY_BOUND`] in its envelope. Past it is a
/// fault of the connection.
pub const FEED_LINE_BOUND: usize = FEED_BODY_BOUND + FEED_ENVELOPE_BOUND;

/// **The parts of the longest feed line**, at [`FEED_PART_BYTES`] each.
pub const FEED_PARTS_BOUND: u32 = FEED_LINE_BOUND.div_ceil(FEED_PART_BYTES) as u32;

impl WireBytes {
    /// The bytes of one feed line's part, decoded, or why not: past the
    /// base64 of [`FEED_PART_BYTES`], or not standard base64.
    pub fn decode_part(&self) -> Result<Vec<u8>, &'static str> {
        use base64::Engine as _;
        if self.0.len() > FEED_PART_BASE64 {
            return Err("its bytes pass the base64 of 1048576");
        }
        base64::engine::general_purpose::STANDARD
            .decode(&self.0)
            .map_err(|_| "its bytes are not standard base64")
    }
}

/// **The loop a `read_loop` found laid** (Spec 7.4): its digest, the
/// file's modification time in UTC as the service named it, and its bytes;
/// and, where the read named its loop (Spec 7.12), the loop's name and
/// decode cap as the service's header named them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaidLoop {
    pub sha256: String,
    pub laid: String,
    pub bytes: WireBytes,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_decodes: Option<u64>,
}

/// **The prompt a `read_prompt` found** (Spec 7.4): its digest, the
/// published save point that holds it, and its bytes, the prompt's UTF-8
/// text as the service carried it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptPrompt {
    pub sha256: String,
    pub save_point: String,
    pub bytes: WireBytes,
}

/// **A prompt held whose copy is not kept** (Spec 7.4): entered before the
/// operator contract's version 4, named by its digest and its save point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnkeptPrompt {
    pub sha256: String,
    pub save_point: String,
}

/// **A save point whose manifest line names no prompt** (Spec 7.4): the
/// agent's state may hold one the next load seats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnknownPrompt {
    pub save_point: String,
}

/// **Why an admin hello offers no transfer** (Spec 8.3), one word each:
/// the config names no `models_dir`, the place is missing, it is not a
/// directory, it is reached through a link, or admin-con's user does not
/// own it.
pub mod no_transfer {
    pub const NOT_CONFIGURED: &str = "not_configured";
    pub const MISSING: &str = "missing";
    pub const NOT_A_DIRECTORY: &str = "not_a_directory";
    pub const A_LINK: &str = "a_link";
    pub const NOT_OWN: &str = "not_own";
    /// Every word, for the server's check of a hello's.
    pub const ALL: [&str; 5] = [NOT_CONFIGURED, MISSING, NOT_A_DIRECTORY, A_LINK, NOT_OWN];
}

/// **A transfer's bound** (Spec 8.3): its ticket ends this long after the
/// ask, whatever else has happened.
pub const TRANSFER_BOUND_SECS: u64 = 24 * 60 * 60;

/// **The fewest seconds between two `transfer_progress` frames** (Spec
/// 8.3).
pub const TRANSFER_PROGRESS_SECS: u64 = 1;

/// **One file's progress in a transfer** (Spec 8.3): its blob, its bytes
/// and the bytes written so far.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferProgress {
    pub blob: String,
    pub bytes: u64,
    pub done: u64,
}

/// **One path's result in a transfer** (Spec 8.3): `found` (it stood and
/// matched, no byte moved), `pulled`, or `failed` with its reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferFile {
    pub path: String,
    pub blob: String,
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    pub result: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// A transfer file's results.
pub mod transfer_result {
    pub const FOUND: &str = "found";
    pub const PULLED: &str = "pulled";
    pub const FAILED: &str = "failed";
}

/// One read of a frame line.
#[derive(Debug)]
pub enum Line {
    Frame(String),
    /// The peer closed, or the stream failed.
    Closed,
    /// Over the bound with no delimiter found, or not UTF-8.
    Malformed(&'static str),
}

/// **The link's one line reader, for both halves**, so the framing rule
/// has one copy: the server's listener and the connectors' client read
/// through it.
///
/// **The bound is held per read, not after buffering**: what the
/// underlying buffer holds is appended and checked chunk by chunk, so a
/// peer streaming bytes with no delimiter costs at most the bound and one
/// buffer before the line is refused. **And it is cancel-safe**: the only
/// await is the buffer's fill, and a chunk is appended and consumed with
/// no await between, so a read dropped inside a `select!` leaves the
/// partial line in place for the next call rather than losing its bytes.
pub struct LineReader<R> {
    reader: tokio::io::BufReader<R>,
    buf: Vec<u8>,
    bound: usize,
}

impl<R: tokio::io::AsyncRead + Unpin> LineReader<R> {
    pub fn new(read: R) -> Self {
        Self::with_bound(read, LINE_BOUND)
    }

    /// A reader whose lines are bounded tighter than the link's, as the
    /// pairing's first frame is (`PAIR_FIRST_FRAME_BOUND`).
    pub fn with_bound(read: R, bound: usize) -> Self {
        Self {
            reader: tokio::io::BufReader::new(read),
            buf: Vec::new(),
            bound,
        }
    }

    /// The stream read from, for what its connection answers outside the
    /// framing, as a pairing's exporter does.
    pub fn get_ref(&self) -> &R {
        self.reader.get_ref()
    }

    /// The stream, for a write between two reads: bytes the reader buffered
    /// stay buffered.
    pub fn get_mut(&mut self) -> &mut R {
        self.reader.get_mut()
    }

    /// **The stream past the last line read, as raw bytes** (Spec 8.3, a
    /// `serving` line's file): the buffered reader is handed on whole, so
    /// the bytes it already holds after that line are the first it yields.
    /// A partial line not yet delimited is not among them, since a line is
    /// consumed only once its delimiter is found.
    pub fn into_raw(self) -> tokio::io::BufReader<R> {
        self.reader
    }

    /// The next line, under the bound.
    pub async fn next(&mut self) -> Line {
        use tokio::io::AsyncBufReadExt;
        loop {
            let chunk = match self.reader.fill_buf().await {
                Ok(chunk) => chunk,
                Err(_) => return Line::Closed,
            };
            if chunk.is_empty() {
                return Line::Closed;
            }
            if let Some(i) = chunk.iter().position(|&b| b == b'\n') {
                self.buf.extend_from_slice(&chunk[..i]);
                self.reader.consume(i + 1);
                break;
            }
            let n = chunk.len();
            self.buf.extend_from_slice(chunk);
            self.reader.consume(n);
            if self.buf.len() > self.bound {
                self.buf.clear();
                return Line::Malformed("a line passed the bound with no delimiter");
            }
        }
        let line = std::mem::take(&mut self.buf);
        if line.len() > self.bound {
            return Line::Malformed("a line passed the bound");
        }
        match String::from_utf8(line) {
            Ok(s) => Line::Frame(s.trim_end().to_owned()),
            Err(_) => Line::Malformed("a line is not UTF-8"),
        }
    }
}

/// The plane a credential is bound to (Spec 8): a gate-con credential
/// cannot speak as admin-con.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Plane {
    Gate,
    Admin,
}

impl Plane {
    pub fn as_str(&self) -> &'static str {
        match self {
            Plane::Gate => "gate",
            Plane::Admin => "admin",
        }
    }
}

impl std::fmt::Display for Plane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Plane {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "gate" => Ok(Plane::Gate),
            "admin" => Ok(Plane::Admin),
            other => Err(format!("not a plane: {other} (gate or admin)")),
        }
    }
}

/// The acknowledged position of Spec 7.2, in the relay's terms: the file's
/// identity as the relay's header names it (device, inode and birth time),
/// the byte offset within the file at a record boundary, and the sha256 hex
/// of the whole record ending there, empty at offset zero. The server holds
/// it for the life of its process and persists nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub generation: String,
    pub offset: u64,
    pub digest: String,
}

/// The outcome of one verb as admin answered it (Spec 7.2): one JSON object,
/// a `lifecycle-answer` or a `lifecycle-refusal`, carried verbatim, with
/// whatever the invocation reported beside it so nothing is swallowed. The
/// invoker that produces it is admin-con's (`link::admin_con`); this crate
/// carries no privileged one.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerbOutcome {
    pub verb: String,
    pub agent: String,
    pub exit_code: Option<i32>,
    /// The answer parsed as one JSON object, when it is one.
    pub answer: Option<serde_json::Value>,
    /// The raw answer, kept when it did not parse so nothing is swallowed.
    pub raw_stdout: Option<String>,
    pub stderr: Option<String>,
    /// **The run's time, beside the answer and never in it**, where the
    /// service named it (its version 7, `ran`'s `started_ms` and
    /// `elapsed_ms`). Absent from an older admin-con or service, and skipped
    /// when absent, so either side reads the other's frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took: Option<Took>,
}

/// **When a run started and how long it took** (`weaver-admin-operator-
/// contract` version 7): Unix milliseconds and milliseconds, as the
/// service wrote them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Took {
    pub started_ms: u64,
    pub elapsed_ms: u64,
}

/// Who a verb is asked for, **a claim and never an authorization input on
/// the box** (Spec 8, 2.13): the requesting person, by their `pe-`
/// identity, which a rename leaves standing and the audit names them by,
/// or the server for its own asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Principal {
    Server,
    Person { person_id: String },
}

/// admin-con's typed error on a verb answer (Spec 8): why the verb was not
/// run, never a refusal of the connection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerbFault {
    pub kind: String,
    pub message: String,
}

/// **The service's refusal of a `trace_full`** (Spec 7.11): its word, and
/// the ceiling a `buffer_refused` names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceFullRefused {
    pub word: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ceiling: Option<u64>,
}

impl TraceFullRefused {
    /// **Of the contract's shape** (section 8.5.4): a word of `[a-z_]`,
    /// 1 to 64 bytes, naming a ceiling only on `buffer_refused`. admin-con
    /// carries no other, and the server's door refuses any other.
    pub fn holds(&self) -> bool {
        (1..=64).contains(&self.word.len())
            && self
                .word
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'_')
            && (self.ceiling.is_none()
                || self.word == crate::link::admin_service::word::BUFFER_REFUSED)
    }
}

impl VerbFault {
    /// The ask names a verb outside the ceiling admin-con declared: the
    /// server's own defect, answered and not run, the connection kept.
    pub const OUTSIDE_CEILING: &'static str = "outside_ceiling";
    /// admin-con holds as many asks as it waits behind, its bound; or the
    /// weaver-admin service holds another run of the agent, which the
    /// message names. Nothing ran.
    pub const BUSY: &'static str = "busy";
    /// The weaver-admin service read the grant at the verb and found it not
    /// granted, though the ceiling named it: the box's rule changed since
    /// the hello. Nothing ran (`weaver-admin-operator-contract` section 8.4).
    pub const NOT_GRANTED: &'static str = "not_granted";
    /// The verb was not started: admin-con stopped before invoking it, or
    /// the service refused it before its root program started (the
    /// message naming the service's word). It did not run, and may be
    /// asked again.
    pub const NOT_STARTED: &'static str = "not_started";
    /// The invocation passed its bound and was ended: whether admin acted
    /// is not known. A bound passed is this fault, never an outcome, so
    /// the fact has one shape.
    pub const UNKNOWN: &'static str = "unknown";
    /// The server's own: admin answered, and the store could not land the
    /// answer, so the ask answers the failure and is owed again.
    pub const NOT_LANDED: &'static str = "not_landed";
    /// The invocation ended with no answer to read: a status other than an
    /// answer's or a refusal's, no answer object, or one past its bound.
    /// The caller reads the next `show` for the real state.
    pub const FAULT: &'static str = "fault";
}

/// The gate adapter's typed error as a connector carries it (section 7.1's
/// variants verbatim in kind).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnFault {
    pub kind: String,
    pub message: String,
}

/// **The bound on one entry's object**, rendered (Spec 2.14): the
/// connector replaces a larger one with an entry saying so, and the
/// server's door refuses one past it.
pub const ENTRY_BOUND: usize = 16 * 1024;

/// Frames a connector sends the server.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "svc", rename_all = "snake_case")]
pub enum FromClient {
    /// The roster: the agent's name and the plane, a check against the
    /// certificate's binding and never a source (Spec 8). On the admin
    /// plane the trace door's state, and where it is open the position
    /// admin-con took as the opening's boundary, which fixes the replay's
    /// end (Spec 7.2); a closed door carries none.
    Hello {
        agent: String,
        plane: Plane,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tail: Option<Position>,
        /// **On the admin plane, the trace door's state** (Spec 7.2, 2.12):
        /// open where admin-con reached the relay, closed where it did not.
        /// Absent on the gate plane.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        door: Option<bool>,
        /// **On the admin plane, the ceiling** (Spec 8): exactly the verbs
        /// admin-con's invoker `grants`, the lines the box's sudo rules
        /// grant its user. Absent on the gate plane, which declares none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ceiling: Option<Vec<String>>,
        /// **The capabilities the connector states** ([`capability`], Spec
        /// 8): absent from a connector built before the first, and read as
        /// none. On the gate plane there is one, [`capability::LINE_NAMES`].
        #[serde(default, skip_serializing_if = "Option::is_none")]
        capabilities: Option<Vec<String>>,
        /// **On the admin plane, why no transfer is offered** ([`no_transfer`],
        /// Spec 8.3): present only where the capabilities lack
        /// [`capability::TRANSFER`] and the connector reads `models_dir`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        no_transfer: Option<String>,
        /// **On the gate plane, the uid gate-con runs as** (Spec 8, 6.6):
        /// what the agent's first route names, since the gate admits a
        /// caller by it. Absent from a gate-con built before it, and on the
        /// admin plane. A fact a person reads and approves, never one the
        /// server authorizes by.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        uid: Option<u32>,
    },
    /// At the cadence the hello's answer named.
    Heartbeat,
    /// **The parts of a `replay` up to `n` are held** (`weaver-link-Spec`
    /// section 5.2): 0 answers the ask and says that the first may come, and
    /// the last says that the ask now waits its turn.
    ReplayHeld { id: u64, n: u64 },
    /// **The replay has reached the boundary** (Spec 7.2): sent once by
    /// admin-con when what it relays from behind the file's tail is done,
    /// immediately after the hello's answer when there is nothing to
    /// replay. The server classifies every event before it as replayed and
    /// every event after it as live.
    CaughtUp,
    /// The gate plane's answer to a turn ask: the close, or the typed
    /// error.
    Turn {
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        close: Option<GateClose>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<TurnFault>,
    },
    /// The admin plane's answer to a verb ask: admin's JSON object
    /// verbatim with its exit status, or the typed reason it was not run.
    Verb {
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outcome: Option<VerbOutcome>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<VerbFault>,
    },
    /// **A `read_loop`'s or a `list_loops`'s answer** (Spec 7.4, 7.12):
    /// exactly one of the loop laid, `none` where no loop is laid, the laid
    /// loops listed, admin's refusal as an outcome, or the typed reason it
    /// was not read. An `install_loop` and a `remove_loop` are answered by
    /// `verb` frames, being verb asks by `install-loop` and `remove-loop` in
    /// everything.
    Loop {
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        laid: Option<LaidLoop>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        none: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        loops: Option<Vec<crate::link::admin_service::ListedLoop>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outcome: Option<VerbOutcome>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<VerbFault>,
    },
    /// **A `read_prompt`'s answer** (Spec 7.4): exactly one of the prompt
    /// kept, `none`, a prompt whose copy is not kept, a save point naming no
    /// prompt, admin's refusal as an outcome, or the typed reason it was not
    /// read. An `install_prompt` and a `restore_named` are answered by
    /// `verb` frames, being verb asks by `seed` and `restore`.
    Prompt {
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kept: Option<Box<KeptPrompt>>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        none: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unkept: Option<Box<UnkeptPrompt>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unknown: Option<Box<UnknownPrompt>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outcome: Option<VerbOutcome>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<VerbFault>,
    },
    /// **The trace door's state changed on the live connection** (Spec
    /// 7.2, 2.12), dated by admin-con. **An opening is an admission of the
    /// trace**: it carries the boundary admin-con took, events until the
    /// next `caught_up` are the opening's replay, and the server asks
    /// `show` where the ceiling grants it. A closing carries none.
    Door {
        open: bool,
        wall_ms: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tail: Option<Position>,
    },
    /// One trace event from admin-con with its position and whether it
    /// was relayed from behind the file's tail (Spec 7.2). **`replayed`
    /// appears twice on the wire.** The frame's own flag is admin-con's
    /// word, a check the listener logs against its verdict, which the
    /// replay's end (`caught_up`) decides. The `replayed` member inside
    /// `event` is the window's, set by the listener when it lands the
    /// frame; its value on the wire carries nothing, admin-con leaving it
    /// false, and `serde(default)` keeps a connector that omits it
    /// readable.
    Event {
        position: Position,
        replayed: bool,
        event: TraceEvent,
    },
    /// **One log entry the connector met, sent upstream** (Spec 2.14, 8):
    /// a line of the box's `admin.log`, or the connector's own failure,
    /// identified by the connector's run (drawn at its start) and a
    /// sequence, delivered at least once and acknowledged by `entry_ack`.
    Entry {
        run: String,
        seq: u64,
        source: String,
        entry: serde_json::Value,
    },
    /// **admin-con asks for the feed's next line** (Spec 7.11) before a
    /// trace connection it opens while the plane stays up; the server
    /// answers `feed_next`. At the plane's opening the server names it
    /// unasked. With `side` it asks of the feed of the agent's forks, on a
    /// connection that stated [`capability::SIDE_FEED`].
    FeedAsk {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        side: bool,
    },
    /// **An instance of the agent's service admin-con met** (Spec 7.11),
    /// at a trace connection's opening and before any of its lines, so
    /// the server knows an instance whose lines it never catches. **`beside`
    /// is on a side feed's alone**, and names the agent's own feed that it
    /// stands beside, before any line of it.
    FeedInstance {
        instance: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        beside: Option<String>,
    },
    /// **One part of one feed line** (Spec 7.11): the instance, the line's
    /// number, the part's index from 0 and the parts' count, the trace
    /// connection it came by (admin-con's own count of them), and at most
    /// [`FEED_PART_BYTES`] of the line's bytes as sent, its newline left
    /// off.
    Feed {
        instance: String,
        n: u64,
        part: u32,
        parts: u32,
        conn: u64,
        bytes: WireBytes,
    },
    /// **The service's `idle`**, as it came: the number its next line
    /// will take.
    FeedIdle {
        instance: String,
        conn: u64,
        next: u64,
    },
    /// **The service's `gone`**, as it came: the lines below `oldest` were
    /// taken already.
    FeedGone {
        instance: String,
        conn: u64,
        oldest: u64,
    },
    /// **A `trace_full`'s answer** (Spec 7.11, 8), naming the ask's id and
    /// exactly one of three: the service's `answer`; its `refused`, with
    /// the ceiling a `buffer_refused` names; or admin-con's own fault, where
    /// no answer came within [`crate::link::admin_con::TRACE_FULL_BOUND`],
    /// its queue was full, or its service speaks below version 11.
    TraceFull {
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer: Option<crate::link::admin_service::TraceFull>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        refused: Option<TraceFullRefused>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<VerbFault>,
    },
    /// **A setup ask, the setup connection's first frame and its only one**
    /// (Spec 8.3): `admin-con setup` under the admin plane's credential, its
    /// roster a check against the certificate's binding as a hello's is. It
    /// opens no trace door, asks no `show` and counts for nothing in
    /// presence, and the server answers it once and closes.
    Setup {
        agent: String,
        plane: Plane,
        ask: SetupAsk,
    },
    /// **A transfer's progress** (Spec 8.3), at most one each
    /// [`TRANSFER_PROGRESS_SECS`]: each file of the plan with the bytes
    /// written so far. Held in the server's memory alone.
    TransferProgress {
        transfer: String,
        files: Vec<TransferProgress>,
    },
    /// **A transfer's end** (Spec 8.3), sent once: `done` where every path
    /// stands and matches, else `failed` with its reason, and one entry per
    /// path of the plan.
    TransferDone {
        transfer: String,
        outcome: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        files: Vec<TransferFile>,
    },
}

/// **What a setup connection asks** (Spec 8.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum SetupAsk {
    /// The setup's agent, its models, the models drive's need, the laying
    /// once Confirm stands, and the SSH keys.
    Describe,
    /// The survey's report for one stage, carried as the text admin-con
    /// read, which the console keeps verbatim.
    Report { stage: Stage, report: String },
    /// **One file of the picks, by its blob, from `offset`** (Spec 8.3):
    /// answered with a `serving` line and the file's raw bytes from the
    /// offset to its end, then the close. The blob is compared with the
    /// linked setup's verified picks and joined to no path.
    Pull { blob: String, offset: u64 },
    /// **One file of a transfer, by its ticket** (Spec 8.3): admitted beside
    /// the live admin connection only where the ticket is live, of the
    /// asking row, and names the blob; answered as `pull` is.
    TicketedPull {
        ticket: String,
        blob: String,
        offset: u64,
    },
}

/// **A setup report's stage** (Spec 8.3), the command's argument, so the
/// console reads nothing of the image's format to know it. `weaver-survey/2`
/// has one, `pairing`; a frame naming version 1's `drives` does not parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Pairing,
}

impl Stage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Stage::Pairing => "pairing",
        }
    }
}

/// **The bound on a setup report** (Spec 8.3), inclusive: admin-con
/// refuses a larger one before it dials, and the console refuses it
/// `too_large`.
pub const REPORT_BOUND: usize = 64 * 1024;

/// **`setup describe`'s answer** (Spec 8.3). Every path is under the models
/// mount, in Hugging Face's layout, and the box joins its own mount to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Described {
    pub agent: String,
    pub agent_id: String,
    /// Whether the setup's pairing was the replace-box write. The drive
    /// setup does not read it (Spec 8.3).
    pub replacement: bool,
    /// One entry per role picked, `decoder` and `adapter`, absent until the
    /// models page's first pick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<std::collections::BTreeMap<String, DescribedModel>>,
    /// The models drive's need: the bytes of the picks' distinct blobs.
    pub bytes: u64,
    /// The members the agent is laid from, absent until Confirm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laying: Option<DescribedLaying>,
    /// **Always empty** (the Planner's brief of 2026-11-28, part 5): the
    /// appliance ships with SSH off and no SSH key goes down. The member
    /// stands for its reader's shape.
    pub ssh_keys: Vec<DescribedKey>,
}

/// A role's pick as `setup describe` names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DescribedModel {
    pub repository: String,
    pub commit: String,
    /// The path of the choice's first part, or of the adapter's one file.
    pub artifact: String,
    pub files: Vec<DescribedFile>,
    /// The console's own download: `running`, `verified`, `failed` or
    /// `cancelled`.
    pub pull: String,
}

/// One file of a pick, by its place in the snapshot and its blob.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DescribedFile {
    pub path: String,
    pub blob: String,
    pub bytes: u64,
    /// The file's SHA-256, absent while a file kept in git is still
    /// downloading, since the console computes it once the file lands.
    pub sha256: Option<String>,
}

/// The confirmed tuple's members the agent is laid from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DescribedLaying {
    pub tuple: String,
    pub artifact: String,
    /// **The decoder's SHA-256** (Spec 8.3; WeaverAgent #750's serving
    /// decode binding): one string for a model of one part, a list in split
    /// order for a split, which the box's agent-creation tool writes into
    /// the binding's `sha256`. Absent from an older console's answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<Digests>,
    /// **The base's file type**, `bf16`, `f16` or `q8_0`, written into the
    /// binding's `file-type`; absent on a tuple confirmed before the
    /// precision was declared (Spec 6.2), and from an older console's answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_type: Option<String>,
    /// **The adapter, only where the tuple holds one** (Spec 8.3): absent,
    /// the laying is a base-only load, as the adapter binding's ADP-1 omits
    /// its table. An answer carrying one reads as it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adapter: Option<DescribedAdapter>,
    pub devices: Vec<i32>,
    pub context_capacity: i64,
    pub turn_context: String,
}

/// **One digest or a split's list** (WeaverAgent #750, `weaver-types-Spec`'s
/// `BaseDigest`), untagged: a string, or a list of strings in split order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Digests {
    One(String),
    Split(Vec<String>),
}

impl Digests {
    /// One for a single part, the list for more.
    pub fn of(mut parts: Vec<String>) -> Digests {
        if parts.len() == 1 {
            Digests::One(parts.remove(0))
        } else {
            Digests::Split(parts)
        }
    }
}

/// The adapter's members of the laying.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DescribedAdapter {
    pub artifact: String,
    pub sha256: String,
    pub base_blake3: String,
    pub scale: f64,
}

/// An SSH key as the member once carried it, with its OpenSSH fingerprint;
/// none is sent now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DescribedKey {
    pub key: String,
    pub fingerprint: String,
}

/// Frames the server sends a connector.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "svc", rename_all = "snake_case")]
pub enum ToClient {
    /// The send cadence, the silence bound divided by four (Spec 8), **the
    /// silence bound itself**, which the connector checks the cadence
    /// against (no opening's hold is timed by it: the hold runs on no clock
    /// of the connector's), and
    /// on the admin plane the acknowledged position this server process
    /// holds, or none after a restart (Spec 7.2).
    HelloAnswer {
        cadence_secs: u64,
        silence_secs: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        acknowledged: Option<Position>,
    },
    /// **One line for the agent's gate** (`weaver-link-Spec` section 7). The
    /// three names go only to a gate-con that stated
    /// [`capability::LINE_NAMES`], and gate-con puts each that it was given
    /// into the line.
    Turn {
        id: u64,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        conversation: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        run: Option<String>,
    },
    Verb {
        id: u64,
        verb: String,
        /// The principal, as a claim the box records (Spec 8).
        principal: Principal,
    },
    /// **The agent's wire file, to install** (Spec 7.4): sent only to an
    /// admin-con that stated `loop` and whose ceiling carries
    /// `install-loop`. admin-con checks the bytes against `sha256` before
    /// it writes one to the service, and answers with a `verb` frame.
    ///
    /// **A loop by name and its cap** (Spec 7.12) go only to an admin-con
    /// that stated [`capability::NAMED`]; with neither, the install lays
    /// the loop `default`.
    InstallLoop {
        id: u64,
        principal: Principal,
        sha256: String,
        bytes: WireBytes,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_decodes: Option<u64>,
    },
    /// **The agent's wire file, read back** (Spec 7.4), under the same
    /// conditions with `read-loop`; answered by a `loop` frame. A loop by
    /// name (Spec 7.12) goes only to an admin-con that stated
    /// [`capability::NAMED`]; with none, the read is the loop `default`'s.
    ReadLoop {
        id: u64,
        principal: Principal,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    /// **The laid loops, listed** (Spec 7.12; the contract's section 8.9,
    /// version 10): sent only to an admin-con that stated
    /// [`capability::NAMED`] and whose ceiling carries `read-loop`, the
    /// list's line; answered by a `loop` frame carrying `loops`.
    ListLoops { id: u64, principal: Principal },
    /// **One laid loop, removed** (Spec 7.12; the contract's section 8.9,
    /// version 10): sent only to an admin-con that stated
    /// [`capability::NAMED`] and whose ceiling carries `remove-loop`; the
    /// name is of 8.9's grammar, `wires` reserved. Answered by a `verb`
    /// frame.
    RemoveLoop {
        id: u64,
        principal: Principal,
        name: String,
    },
    /// **A channel's conversation, set or cleared** (Spec 7.12; the
    /// contract's section 8.19, version 9): sent only to an admin-con that
    /// stated [`capability::CONVERSATION`] and whose ceiling carries
    /// `set-conversation`. The channel is a `routes` row's position, 0 to
    /// 2^53 - 1; the conversation is 1 to 64 bytes of ASCII letters,
    /// digits, `.`, `_` and `-`, or none to clear it. Answered by a `verb`
    /// frame.
    SetConversation {
        id: u64,
        principal: Principal,
        channel: u64,
        conversation: Option<String>,
    },
    /// **The save points the agent keeps** (`weaver-link-Spec` section 6; the
    /// contract's section 8.22, version 14): sent only to an admin-con that
    /// stated [`capability::KEEP`] and whose ceiling carries
    /// `keep-save-points`. Exactly one of `keep`, `mark` and `unmark` stands:
    /// the number to keep, 1 to 1000, or a mark to put or to take off.
    /// Answered by a `verb` frame.
    KeepSavePoints {
        id: u64,
        principal: Principal,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        keep: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mark: Option<crate::link::admin_service::SavePointMark>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unmark: Option<crate::link::admin_service::SavePointMark>,
    },
    /// **Gate-con's key and request, made on the box** (Spec 7.4): sent only
    /// to an admin-con that stated `gate` and whose ceiling carries
    /// `gate-request`; answered by a `verb` frame.
    GateRequest { id: u64, principal: Principal },
    /// **The console's answer, adopted into gate-con's config** (Spec 7.4),
    /// under the same conditions with `gate-adopt`: the answer's bytes in
    /// base64, at most 65,536 decoded, which admin-con checks against
    /// `sha256` before it writes one to the service; answered by a `verb`
    /// frame.
    GateAdopt {
        id: u64,
        principal: Principal,
        sha256: String,
        bytes: WireBytes,
    },
    /// **The agent's system prompt, to install** (Spec 7.4): sent only to
    /// an admin-con that stated `prompt` and whose ceiling carries `seed`.
    /// The bytes are the prompt's UTF-8 text in base64, at most 32,768
    /// decoded (`admin_service::PROMPT_BOUND`), which admin-con checks against `sha256` before it writes
    /// one to the service; answered by a `verb` frame.
    InstallPrompt {
        id: u64,
        principal: Principal,
        sha256: String,
        bytes: WireBytes,
    },
    /// **The agent's state, seeded** (Spec 7.5): sent only to an admin-con
    /// that stated `seed` and whose ceiling carries `seed`. The bytes are
    /// the seed's frame (`state_value::seed_frame`: the system prompt and
    /// every entry) in base64, at most 262,144 decoded, which admin-con
    /// checks against `sha256` and the frame's rules before it writes one
    /// to the service; answered by a `verb` frame.
    SeedState {
        id: u64,
        principal: Principal,
        sha256: String,
        bytes: WireBytes,
    },
    /// **The agent's schema, laid** (Spec 7.5): sent only to an admin-con
    /// that stated `move` and whose ceiling carries `lay-schema`. The bytes
    /// are the schema file as the server wrote it, in base64, at most 65,536
    /// decoded, with the server's `version` for the file and its `origin`,
    /// which admin-con checks against `sha256`, the file's grammar and the
    /// two members' rules before it writes one to the service; answered by a
    /// `verb` frame.
    LaySchema {
        id: u64,
        principal: Principal,
        sha256: String,
        version: u64,
        origin: String,
        bytes: WireBytes,
    },
    /// **The agent's state, installed** (Spec 7.5): `seed_state` renamed,
    /// sent only to an admin-con that stated `move` and whose ceiling
    /// carries `install-state`. The bytes are the seed's frame, a table's
    /// rows an entry under the table's name, checked as a seed's; answered
    /// by a `verb` frame.
    InstallState {
        id: u64,
        principal: Principal,
        sha256: String,
        bytes: WireBytes,
    },
    /// **A held turn released or refused** (Spec 8; the contract's section
    /// 8.17), sent only to an admin-con that stated `hold` and whose
    /// ceiling carries the answer's line, `release-turn` or `refuse-turn`.
    /// `run` and `turn` are the trace's `Held` record's, copied as its
    /// envelope carries them. Answered by a `verb` frame naming the line.
    HeldTurn {
        id: u64,
        principal: Principal,
        answer: crate::link::admin_service::HeldAnswer,
        run: String,
        turn: String,
    },
    /// **The fixed tables installed alone** (Spec 8; the contract's section
    /// 8.18), sent only to an admin-con that stated `hold` and whose ceiling
    /// carries `install-tables`. The bytes are one JSON object of one
    /// member, `entries`; answered by a `verb` frame.
    InstallTables {
        id: u64,
        principal: Principal,
        sha256: String,
        bytes: WireBytes,
    },
    /// **A finished run replayed** (`weaver-link-Spec` section 5), sent only
    /// to an admin-con that stated `replay` and whose ceiling carries the line
    /// of that name. It names the stream and carries none of it: each
    /// `replay_held` asks for the next `replay_part`, and one `verb` frame
    /// answers the whole. Every member is named, `null` where it holds
    /// nothing.
    Replay {
        id: u64,
        principal: Principal,
        source: crate::link::replay::Source,
        session: String,
        go_on: serde_json::Value,
        elect: crate::link::replay::Elect,
        bytes: u64,
        sha256: String,
    },
    /// **An earlier turn talked on from beside the run that stands**
    /// (`weaver-link-Spec` section 9), sent only to an admin-con that stated
    /// [`capability::FORK`] and whose ceiling carries `fork`. It is a
    /// `replay` in everything of the link, its `go_on` always an object.
    Fork {
        id: u64,
        principal: Principal,
        source: crate::link::replay::Source,
        session: String,
        go_on: serde_json::Value,
        elect: crate::link::replay::Elect,
        bytes: u64,
        sha256: String,
    },
    /// **The fork ended and the real run served again**, under the same
    /// conditions with `end-fork`. Answered by a `verb` frame.
    EndFork { id: u64, principal: Principal },
    /// **A piece of the stream** a `replay` or a `fork` named, `n` from 1: 1048576 bytes
    /// in base64, the last what remains. Sent after the `replay_held` before
    /// it.
    ReplayPart { id: u64, n: u64, bytes: WireBytes },
    /// **The prompt the next load seats, read back** (Spec 7.4), under the
    /// same conditions with `read-prompt`; answered by a `prompt` frame.
    ReadPrompt { id: u64, principal: Principal },
    /// **The save point the next load restores, named** (Spec 7.4), under
    /// the same conditions with `restore`: a published name or a 64-hex
    /// digest, 1 to 255 bytes with no control character; answered by a
    /// `verb` frame. The save points themselves are listed by
    /// `list-save-points`, asked in a `verb` frame since it carries nothing
    /// beside its line.
    RestoreNamed {
        id: u64,
        principal: Principal,
        save_point: String,
    },
    /// The position the server has landed through.
    Ack { position: Position },
    /// **The server landed the observation of a `show` it asked itself**,
    /// at an admission or at an opening (Spec 7.2): sent only after the
    /// store took it, so a `show` whose landing fails, stalls or carries no
    /// state gets none and the connection closes instead. A close's `show`
    /// gets none either. admin-con's hold on ordinary asks ends here, at
    /// the landing of any `show` it served under the hold, and nowhere else
    /// but the connection's end.
    Landed { id: u64 },
    /// **The feed's next line, as the catch holds it** (Spec 7.11): the
    /// instance it last held for the agent, none where it holds none, and
    /// the next number it needs, at each opening of the plane and in
    /// answer to each `feed_ask`. admin-con opens a trace connection only
    /// once it has this. **With `side` it is the feed of the agent's
    /// forks**, sent only to a connection that stated
    /// [`capability::SIDE_FEED`].
    FeedNext {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instance: Option<String>,
        next: u64,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        side: bool,
    },
    /// **Ask again from `n`** (Spec 7.11): the server's alone, after a
    /// skip or when a full catch has room again; admin-con sends `from` on
    /// a trace connection of that instance alone.
    FeedFrom { instance: String, n: u64 },
    /// **The highest line of the instance written and synced with every
    /// line below it** (Spec 7.11): admin-con reports it `taken` by the
    /// rule of section 7.11, and drops one of an instance it no longer
    /// carries.
    FeedStored { instance: String, n: u64 },
    /// **The full-buffer setting and the buffer's size** (Spec 7.11, 8),
    /// the server's own ask, sent only to a connection whose hello stated
    /// [`capability::FEED`]: each member where the store sets it, neither
    /// a read. admin-con carries it on a control connection of its own,
    /// outside its invocation slot, and answers `trace_full`.
    TraceFull {
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on_full: Option<crate::link::admin_service::OnFull>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        buffer: Option<u64>,
    },
    /// **The server took the connector's entries of the run through the
    /// sequence** (Spec 2.14): logged, or met before as a resend.
    EntryAck { run: String, seq: u64 },
    /// Typed, before the connection closes.
    Refusal { reason: Refusal },
    /// **`setup describe`'s answer** (Spec 8.3), before the close.
    Described {
        /// Boxed, so every other frame stays small.
        described: Box<Described>,
    },
    /// **A setup report kept** (Spec 8.3), before the close.
    Accepted,
    /// **A transfer asked** (Spec 8.3), on the admin connection: its
    /// identity (`tr-`), the one-time ticket each file's connection presents,
    /// and the plan, the answer `setup describe` gives.
    Transfer {
        transfer: String,
        ticket: String,
        described: Box<Described>,
    },
    /// **A pull served** (Spec 8.3): the blob, its whole bytes and the
    /// offset asked, after which the connection carries the file's raw
    /// bytes from the offset to its end, `bytes - offset` of them, and then
    /// closes. No frame follows it.
    Serving {
        blob: String,
        bytes: u64,
        offset: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// The credential is absent from the register or revoked (Spec 8).
    NotLive,
    /// The hello's name or plane disagrees with the certificate's binding.
    RosterMismatch,
    /// A connection is already installed for this credential.
    AlreadyConnected,
    /// Silent for the bound.
    Silence,
    /// A frame that belongs to the other plane.
    WrongPlane,
    /// A line that is not a frame, or a frame out of order.
    Malformed,
    /// The store could not land what this connection carried; the
    /// connection closes at the last acknowledged position and the
    /// connector reconnects and resends (Spec 7.2).
    StoreUnavailable,
    /// The admission's `show` did not answer with a usable observation
    /// within the silence bound, so the row would keep its tuple and load
    /// state from before the reconnect; the connection closes so the
    /// reconnect asks it again.
    AdmissionIncomplete,
    /// A setup ask on a row no setup's pairing links (Spec 8.3).
    NoSetup,
    /// A setup report for a confirmed setup, which never changes (Spec 8.3).
    SetupClosed,
    /// A setup report past `REPORT_BOUND` (Spec 8.3).
    TooLarge,
    /// A pull of a blob whose pick's pull is not verified: running, failed
    /// or cancelled (Spec 8.3). The one refusal a box waits on.
    NotVerified,
    /// A pull of a blob none of the linked setup's picks names (Spec 8.3).
    NotPicked,
    /// A pull past the bound on transfers in flight (Spec 8.3).
    Busy,
    /// A pull whose cache file fails its checks (Spec 8.3): missing, not a
    /// regular file, or not the bytes its pull recorded. The console logs
    /// it.
    CacheFault,
    /// A credential at the other plane's door (Spec 8): the config names the
    /// wrong address.
    WrongDoor,
    /// **A ticketed pull whose ticket is unknown, ended or another row's**
    /// (Spec 8.3).
    NoTicket,
}

impl Refusal {
    pub fn as_str(&self) -> &'static str {
        match self {
            Refusal::NotLive => "not_live",
            Refusal::RosterMismatch => "roster_mismatch",
            Refusal::AlreadyConnected => "already_connected",
            Refusal::Silence => "silence",
            Refusal::WrongPlane => "wrong_plane",
            Refusal::Malformed => "malformed",
            Refusal::StoreUnavailable => "store_unavailable",
            Refusal::AdmissionIncomplete => "admission_incomplete",
            Refusal::NoSetup => "no_setup",
            Refusal::SetupClosed => "setup_closed",
            Refusal::TooLarge => "too_large",
            Refusal::NotVerified => "not_verified",
            Refusal::NotPicked => "not_picked",
            Refusal::Busy => "busy",
            Refusal::CacheFault => "cache_fault",
            Refusal::WrongDoor => "wrong_door",
            Refusal::NoTicket => "no_ticket",
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// **The pairing protocol's ALPN name** (Spec 8.2). A ClientHello that
/// offers it meets the pairing configuration, and every other the mutual-TLS
/// configuration as built.
pub const PAIR_PROTOCOL: &[u8] = b"weaver-pair/1";

/// The pairing's first frame's bound, inclusive, excluding the delimiter
/// (Spec 8.2): the box's name, admin-con's certificate request and two
/// reports of `REPORT_BOUND` each, escaped as JSON strings, fit inside.
pub const PAIR_FIRST_FRAME_BOUND: usize = 288 * 1024;

/// **One of the first frame's reports** (Spec 8.2): its stage and the text
/// as the survey wrote it, which the console keeps verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairReport {
    pub stage: Stage,
    pub report: String,
}

/// **Whether a text is one JSON object** within `REPORT_BOUND`, the check
/// the box makes before it dials and the console at the first frame and
/// at a setup report; nothing more of it is parsed (Spec 8.3).
pub fn one_report(report: &str) -> bool {
    report.len() <= REPORT_BOUND
        && report.trim_start().starts_with('{')
        && serde_json::from_str::<serde::de::IgnoredAny>(report).is_ok()
}

/// **The first frame's reports refused, or not** (Spec 8.2): `no_report`
/// without a `pairing` stage report, `report_refused` where one is not one
/// JSON object within its bound or the stage is named twice.
pub fn reports_refused(reports: &[PairReport]) -> Option<&'static str> {
    if reports.iter().any(|r| !one_report(&r.report)) {
        return Some(pair_reason::REPORT_REFUSED);
    }
    let named = |stage: Stage| reports.iter().filter(|r| r.stage == stage).count();
    if named(Stage::Pairing) > 1 {
        return Some(pair_reason::REPORT_REFUSED);
    }
    if named(Stage::Pairing) == 0 {
        return Some(pair_reason::NO_REPORT);
    }
    None
}

/// **A frame the box sends on a pairing connection** (Spec 8.2), apart from
/// the plane frames: a pairing connection carries no credential and speaks
/// none of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "svc", rename_all = "snake_case", deny_unknown_fields)]
pub enum PairFromBox {
    /// The first frame: the box's name, as the box claims it, and
    /// admin-con's certificate request, PKCS #10 in PEM: the pairing enrolls
    /// admin-con alone (the operator's rulings of 2026-11-25). It carries
    /// nothing of the code. The earlier hello, which carried a gate request
    /// too, is not this frame and is refused `frame_refused`.
    Hello {
        r#box: String,
        admin_request: String,
        /// **The survey's report**, the receipt (the operator's ruling of
        /// 2026-11-25): one, at the stage `pairing`, the one stage of
        /// `weaver-survey/2`. An absent member reads as none, refused
        /// `no_report`; a report at version 1's stage `drives` does not
        /// parse, so the frame is refused `frame_refused`.
        #[serde(default)]
        reports: Vec<PairReport>,
    },
    /// **The box's word** (Spec 8.2, the exchange's step 5): it wrote the
    /// answer, and the console may write the row.
    Written,
}

/// **A frame the console sends on a pairing connection** (Spec 8.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "svc", rename_all = "snake_case", deny_unknown_fields)]
pub enum PairToBox {
    /// The box waits: what is left of its ten minutes, and the cadence of
    /// the heartbeats that follow, from which the box knows the console
    /// silent at four of them.
    Waiting {
        expires_in_secs: u64,
        cadence_secs: u64,
    },
    Heartbeat,
    /// Ten minutes from the dial with no code entered. The console closes.
    Expired,
    /// The console refused, with its reason (`pair_reason`). The console
    /// closes.
    Refused {
        reason: String,
    },
    /// **The exchange's answer** (Spec 8.2, step 4): the agent's name, the
    /// row's identity, the box as the row will hold it, the name the
    /// server's certificate is verified under, the authority's certificate,
    /// and admin-con's certificate signed over the box's request, each in
    /// PEM. No key: the box made it.
    Answer {
        agent: String,
        agent_id: String,
        r#box: String,
        server_name: String,
        authority: String,
        admin: String,
    },
    /// **The console's last word** (Spec 8.2, step 6): the row stands with
    /// the answer's certificate live. The console closes.
    Paired,
}

/// The reasons a console refuses a pairing with (Spec 8.2, `pair`'s
/// `refused` line).
pub mod pair_reason {
    /// Past the waiting connections' bound, in all or from one peer.
    pub const BUSY: &str = "busy";
    /// A live row holds the box the connection claims and the setup's name.
    pub const BOX_AND_NAME_LIVE: &str = "box_and_name_live";
    /// The setup left its pairing step since the entry.
    pub const SETUP_CLOSED: &str = "setup_closed";
    /// A certificate request is not ECDSA P-256 with SHA-256 whose own
    /// signature verifies.
    pub const REQUEST_REFUSED: &str = "request_refused";
    /// The first frame is not this console's hello: among others the
    /// earlier hello that carried a gate request too (Spec 8.2).
    pub const FRAME_REFUSED: &str = "frame_refused";
    /// The first frame carries no `pairing` stage report.
    pub const NO_REPORT: &str = "no_report";
    /// The code entered for this appliance missed `TRIES` times on New
    /// agent, so its connection is closed (Spec 8.2): the script dials anew.
    pub const CODE_MISSED: &str = "code_missed";
    /// A report is not one JSON object within its bound, or a stage is
    /// named twice.
    pub const REPORT_REFUSED: &str = "report_refused";
    /// The `pairing` report's `format` does not read as `weaver-survey/2`:
    /// another version, none, one of another type, or a report from which
    /// no member can be read (Spec 8.2, the Planner's rulings of
    /// 2026-11-25).
    pub const FORMAT_REFUSED: &str = "format_refused";
}

#[cfg(test)]
mod shape {
    use super::*;

    /// **A verb's outcome carries the run's time beside its answer**, and
    /// either side reads the other's frame: an outcome with a time names
    /// `took` and reads back with it; one with none names no `took`, so an
    /// older server reads it as before; and a frame from an older
    /// admin-con, naming no `took`, reads as none.
    ///
    /// Perturbation (measured 2026-12-12): drop `skip_serializing_if` from
    /// `took`, and an outcome with no time names `"took":null`.
    #[test]
    fn a_verbs_time_is_beside_its_answer_and_optional_both_ways() {
        let mut outcome = VerbOutcome {
            verb: "load".into(),
            agent: "karl".into(),
            exit_code: Some(0),
            answer: Some(serde_json::json!({"kind": "loaded"})),
            raw_stdout: None,
            stderr: None,
            took: None,
        };
        let bare = serde_json::to_value(&outcome).unwrap();
        assert!(bare.get("took").is_none(), "{bare}");
        let older: VerbOutcome = serde_json::from_value(bare).unwrap();
        assert_eq!(older.took, None);
        outcome.took = Some(Took {
            started_ms: 1_795_651_200_000,
            elapsed_ms: 1840,
        });
        let timed = serde_json::to_value(&outcome).unwrap();
        assert_eq!(
            timed["took"],
            serde_json::json!({"started_ms": 1_795_651_200_000_u64, "elapsed_ms": 1840})
        );
        assert_eq!(timed["answer"], serde_json::json!({"kind": "loaded"}));
        let again: VerbOutcome = serde_json::from_value(timed).unwrap();
        assert_eq!(again.took, outcome.took);
    }

    /// The tag is `svc` and the variants are snake case, the seed's shape,
    /// so acts 3 and 4 build against one convention.
    #[test]
    fn frames_round_trip_under_the_svc_tag() {
        let hello = FromClient::Hello {
            agent: "karl".into(),
            plane: Plane::Admin,
            tail: Some(Position {
                generation: "g1".into(),
                offset: 120,
                digest: "d".into(),
            }),
            ceiling: Some(vec!["show".to_owned()]),
            door: Some(true),
            no_transfer: None,
            uid: None,
            capabilities: Some(vec![capability::CLOSE_SHOW.to_owned()]),
        };
        let line = serde_json::to_string(&hello).unwrap();
        assert!(line.starts_with("{\"svc\":\"hello\""), "{line}");
        assert!(line.contains("\"plane\":\"admin\""), "{line}");
        assert!(line.contains("\"capabilities\":[\"close_show\"]"), "{line}");
        let back: FromClient = serde_json::from_str(&line).unwrap();
        assert!(matches!(
            back,
            FromClient::Hello {
                plane: Plane::Admin,
                ..
            }
        ));

        let answer = ToClient::HelloAnswer {
            cadence_secs: 15,
            silence_secs: 60,
            acknowledged: None,
        };
        let line = serde_json::to_string(&answer).unwrap();
        assert_eq!(
            line,
            "{\"svc\":\"hello_answer\",\"cadence_secs\":15,\"silence_secs\":60}"
        );
        // A cadence with no bound is not an answer.
        assert!(
            serde_json::from_str::<ToClient>("{\"svc\":\"hello_answer\",\"cadence_secs\":15}")
                .is_err()
        );

        let refusal = ToClient::Refusal {
            reason: Refusal::NotLive,
        };
        assert_eq!(
            serde_json::to_string(&refusal).unwrap(),
            "{\"svc\":\"refusal\",\"reason\":\"not_live\"}"
        );
        assert!(serde_json::from_str::<FromClient>("{\"svc\":\"heartbeat\"}").is_ok());
        assert!(serde_json::from_str::<FromClient>("{\"svc\":\"caught_up\"}").is_ok());
        assert!(serde_json::from_str::<FromClient>("{\"svc\":\"nonsense\"}").is_err());

        // **A hello's member a side does not know is ignored** (Spec 8):
        // a server reads a newer connector's hello, and a connector built
        // before the first capability says hello without the list, which is
        // read as none.
        let newer = r#"{"svc":"hello","agent":"karl","plane":"admin","door":false,"ceiling":["show"],"capabilities":["close_show","a_later_one"],"a_later_member":1}"#;
        assert!(matches!(
            serde_json::from_str::<FromClient>(newer).unwrap(),
            FromClient::Hello {
                capabilities: Some(c),
                ..
            } if c == ["close_show", "a_later_one"]
        ));
        // On the gate plane too, as a gate-con spells it (`weaver-link-Spec`
        // section 7).
        let gates = r#"{"svc":"hello","agent":"karl","plane":"gate","capabilities":["line_names"],"uid":975}"#;
        assert!(matches!(
            serde_json::from_str::<FromClient>(gates).unwrap(),
            FromClient::Hello {
                plane: Plane::Gate,
                door: None,
                ceiling: None,
                capabilities: Some(c),
                ..
            } if c == [capability::LINE_NAMES]
        ));
        let older =
            r#"{"svc":"hello","agent":"karl","plane":"admin","door":false,"ceiling":["show"]}"#;
        assert!(matches!(
            serde_json::from_str::<FromClient>(older).unwrap(),
            FromClient::Hello {
                capabilities: None,
                ..
            }
        ));
    }
}

#[cfg(test)]
mod prompt_shape {
    use super::*;

    /// **The prompt's frames are spelled under the `svc` tag** (Spec 8;
    /// the operator contract's section 8.12 carried over the link): three
    /// asks to admin-con and one answer back, a `none` answer carrying
    /// `none: true` and every member it does not hold left out.
    #[test]
    fn the_prompts_frames_are_spelled_under_the_svc_tag() {
        let line = |frame: &ToClient| serde_json::to_string(frame).unwrap();
        let install = ToClient::InstallPrompt {
            id: 1,
            principal: Principal::Server,
            sha256: "ab".repeat(32),
            bytes: WireBytes::of(b"hi"),
        };
        let said = line(&install);
        assert!(
            said.starts_with("{\"svc\":\"install_prompt\",\"id\":1,"),
            "{said}"
        );
        assert!(matches!(
            serde_json::from_str::<ToClient>(&said).unwrap(),
            ToClient::InstallPrompt { id: 1, .. }
        ));
        assert_eq!(
            line(&ToClient::ReadPrompt {
                id: 2,
                principal: Principal::Server
            }),
            "{\"svc\":\"read_prompt\",\"id\":2,\"principal\":{\"kind\":\"server\"}}"
        );
        assert_eq!(
            line(&ToClient::RestoreNamed {
                id: 3,
                principal: Principal::Server,
                save_point: "0001-a.save-point".into(),
            }),
            "{\"svc\":\"restore_named\",\"id\":3,\"principal\":{\"kind\":\"server\"},\"save_point\":\"0001-a.save-point\"}"
        );
        let none = FromClient::Prompt {
            id: 2,
            kept: None,
            none: true,
            unkept: None,
            unknown: None,
            outcome: None,
            error: None,
        };
        let said = serde_json::to_string(&none).unwrap();
        assert_eq!(said, "{\"svc\":\"prompt\",\"id\":2,\"none\":true}");
        assert!(matches!(
            serde_json::from_str::<FromClient>(&said).unwrap(),
            FromClient::Prompt {
                id: 2,
                none: true,
                kept: None,
                ..
            }
        ));
    }
}

#[cfg(test)]
mod reader {
    use super::*;
    use std::time::Duration;
    use tokio::io::AsyncWriteExt;

    /// **A read dropped mid-line keeps its bytes.** gate-con's relay drops
    /// a pending read whenever a turn completes, so half a line read before
    /// the drop must still be there for the next call: exactly one intact
    /// frame comes out.
    #[tokio::test]
    async fn a_read_dropped_mid_line_keeps_its_bytes() {
        let (mut peer, ours) = tokio::io::duplex(1024);
        let mut reader = LineReader::new(ours);
        peer.write_all(br#"{"svc":"tu"#).await.unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(50), reader.next())
                .await
                .is_err(),
            "no line yet"
        );
        peer.write_all(br#"rn","id":7,"text":"hi"}"#).await.unwrap();
        peer.write_all(b"\n").await.unwrap();
        match reader.next().await {
            Line::Frame(line) => {
                assert_eq!(line, r#"{"svc":"turn","id":7,"text":"hi"}"#);
                assert!(matches!(
                    serde_json::from_str::<ToClient>(&line).unwrap(),
                    ToClient::Turn { id: 7, .. }
                ));
            }
            other => panic!("expected the whole frame, got {other:?}"),
        }
        assert!(
            tokio::time::timeout(Duration::from_millis(50), reader.next())
                .await
                .is_err(),
            "exactly one frame"
        );
    }
}

#[cfg(test)]
mod keep_shape {
    use super::*;
    use crate::link::admin_service::{KeepAsk, SavePointMark};

    /// **The frame's three forms are spelled under the `svc` tag and read
    /// back**, and a frame with none or two of the three reads and says no
    /// one ask (`weaver-link-Spec` section 6).
    ///
    /// Perturbations: drop `skip_serializing_if` from a member, or let
    /// `one_of` take the first of two.
    #[test]
    fn the_keep_frame_holds_one_of_three() {
        let d = "d".repeat(64);
        let mark = SavePointMark {
            save_point: d.clone(),
            owner: "tp-0123456789abcdef".to_owned(),
        };
        let start = r#"{"svc":"keep_save_points","id":5,"principal":{"kind":"server"}"#;
        let object = format!(r#"{{"save_point":"{d}","owner":"tp-0123456789abcdef"}}"#);
        for (keep, put, off, member, asked) in [
            (
                Some(10),
                None,
                None,
                r#""keep":10"#.to_owned(),
                KeepAsk::Keep(10),
            ),
            (
                None,
                Some(mark.clone()),
                None,
                format!(r#""mark":{object}"#),
                KeepAsk::Mark(mark.clone()),
            ),
            (
                None,
                None,
                Some(mark.clone()),
                format!(r#""unmark":{object}"#),
                KeepAsk::Unmark(mark.clone()),
            ),
        ] {
            let line = format!("{start},{member}}}");
            let frame = ToClient::KeepSavePoints {
                id: 5,
                principal: Principal::Server,
                keep,
                mark: put,
                unmark: off,
            };
            assert_eq!(serde_json::to_string(&frame).unwrap(), line);
            let ToClient::KeepSavePoints {
                id: 5,
                keep,
                mark,
                unmark,
                ..
            } = serde_json::from_str(&line).unwrap()
            else {
                panic!("{line}");
            };
            assert_eq!(KeepAsk::one_of(keep, mark, unmark), Some(asked));
        }
        for members in [
            String::new(),
            format!(r#","keep":10,"mark":{object}"#),
            format!(r#","keep":10,"unmark":{object}"#),
            format!(r#","mark":{object},"unmark":{object}"#),
            format!(r#","keep":10,"mark":{object},"unmark":{object}"#),
        ] {
            let line = format!("{start}{members}}}");
            let ToClient::KeepSavePoints {
                keep, mark, unmark, ..
            } = serde_json::from_str(&line).unwrap()
            else {
                panic!("{line}");
            };
            assert_eq!(KeepAsk::one_of(keep, mark, unmark), None, "{line}");
        }
    }
}
