//! conforms: web-the-service-socket-bounds-every-line
//! conforms: web-the-loop-goes-in-and-out-at-version-2
//! conforms: web-gate-con-is-enrolled-at-the-loops-install
//! conforms: web-the-prompt-and-a-previous-state-go-in-and-out-at-version-4
//! conforms: web-the-models-check-is-asked-at-version-5
//! conforms: web-the-state-is-seeded-at-version-6
//! conforms: web-a-runs-time-is-shown-at-version-7
//! conforms: web-the-schema-is-laid-and-the-state-installed-at-version-8
//! conforms: web-a-held-turns-answer-and-the-tables-are-carried-at-version-9
//! conforms: web-a-channels-conversation-and-the-named-loops-are-carried-at-version-10
//!
//! **admin-con's client of the weaver-admin service's socket** (Spec 7.2,
//! 7.4), per `weaver-admin-operator-contract` section 8: the connector asks
//! the service which lines are granted, to run a verb, to install the agent's
//! loops, its schema, its state and its tables, to read a loop or the prompt
//! back, for the save points and to name one for the next load, to check the
//! model at pairing, to answer a held turn, to replay a run, for the agent's
//! feed, and for the admin log's lines, and invokes nothing itself.
//!
//! **One version is spoken** (section 8.2), [`VERSION`], in every opening:
//! the service and its connector come in one install, so the connector steps
//! down to no older service.
//!
//! **A loop's, a prompt's, a state's, a schema's and the tables' bytes travel
//! raw beside their line** (sections 8.9, 8.12, 8.16 and 8.18): an
//! `install_loop`, `install_prompt`, `lay_schema`,
//! `install_state` or `install_tables` line
//! naming `length` and `sha256`, then exactly `length`
//! bytes, written within `BYTES_WAIT`; a
//! `loop` or `prompt` answer's header, then exactly the bytes it names, read
//! within `BYTES_WAIT` and no more.
//!
//! **The framing is the contract's** (its section 8.2): every message is one
//! JSON object on one line ending in a newline, externally tagged, its one
//! member naming the message. Each connection opens with one line from the
//! connector naming the version, the purpose and the agent, and the service
//! answers it with `open`, naming its `instance`, or with one `refused` line
//! and the close. On a trace connection, after `open`, the bytes are the
//! feed's (`link::feed`), so this module hands the stream over and reads no more of
//! it.
//!
//! **Every line is read within its bound and never past it** (section 8.7):
//! the opening's answer at 4096 bytes with its newline, within
//! `ANSWER_WAIT`; a control line at `CONTROL_LINE_BOUND`; a log line at
//! `LOG_LINE_BOUND`. A line past its bound, one that ends without a newline,
//! or one that does not parse is the service's malformed answer, never read
//! further. The connector's own lines are checked against their bound before
//! a byte is sent.
//!
//! **The shapes are re-declared here, never linked**: this crate links none
//! of the agent's crates, so each message is this module's type, built to the
//! contract's text.

use crate::link::frames::Principal;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

/// **The contract version this connector opens at** (section 8.2), which the
/// service of the same install speaks.
pub const VERSION: u64 = 14;

/// **The lowest version either side of the socket still speaks** (section
/// 8.2), which moves only by an act of its own.
pub const LOWEST_VERSION: u64 = 14;

/// **The longest answer a `gate_adopt` frame carries**, 64 KiB, the bound
/// `gate-con adopt` reads its answer within (section 8.11).
pub const GATE_ANSWER_BOUND: usize = 65_536;

/// **The longest wire file a loop's frame carries**, 256 KiB, the root
/// program's bound (section 8.9).
pub const LOOP_BOUND: usize = 262_144;

/// **The longest prompt an `install_prompt` or a `prompt` answer carries**,
/// 32,768 bytes as the agent carries it (`carried_length`), on the
/// Planner's rulings of 2026-12-05: the agent carries the prompt as a JSON
/// string in one 64 KiB envelope, so a prompt near 262,144 bytes could never
/// be seated. Section 8.12's text at WeaverAgent's commit `b3ab595b` still
/// says 262,144; WeaverAgent's follow-up act (its issue 743) writes the rule
/// into it, and this pin is checked again then.
///
/// admin-con checks a prompt's raw bytes against this number. A prompt's raw
/// length never passes its carried length, so that check refuses nothing the
/// rule admits; the rule itself is the server's, before it sends
/// (`check_prompt`), and the agent judges it again.
pub const PROMPT_BOUND: usize = 32_768;

/// **The longest prompt a read carries back**, 262,144 bytes: an install
/// bound is not a read bound. A build of WeaverAgent at `b3ab595b` keeps
/// copies up to this size, and WeaverAgent's #744 reads kept copies within
/// its `PROMPT_READ_BOUND` of the same number, so a prompt the agent holds
/// is read back whole though it passes what this server installs. admin-con
/// reads a kept prompt's header and the server's door judge its bytes
/// against this.
pub const PROMPT_READ_BOUND: usize = 262_144;

/// **Why a prompt is not sent** (Spec 7.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptUnfit {
    /// The prompt is empty.
    Empty,
    /// The prompt holds a control character other than tab, line feed and
    /// carriage return: Unicode's `Cc`, U+0000 to U+001F and U+007F to
    /// U+009F. The agent refuses it as `encoding`.
    ControlCharacter,
    /// The prompt's carried length passes `PROMPT_BOUND`.
    PastBound {
        /// The carried length, in bytes.
        carried: usize,
    },
}

/// **A prompt's length as the agent carries it** (Spec 7.5): the bytes of
/// its JSON string form, the quotes excluded. A quote, a backslash, a tab, a
/// line feed and a carriage return count two bytes each, and every other
/// character its UTF-8 bytes. A browser's line break, a carriage return and
/// a line feed, counts four. Any other control character (`Cc`, U+0000 to
/// U+001F and U+007F to U+009F) is refused, never counted.
pub fn carried_length(text: &str) -> Result<usize, PromptUnfit> {
    let mut carried = 0usize;
    for c in text.chars() {
        carried += match c {
            '"' | '\\' | '\t' | '\n' | '\r' => 2,
            '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}' => {
                return Err(PromptUnfit::ControlCharacter);
            }
            c => c.len_utf8(),
        };
    }
    Ok(carried)
}

/// **A prompt the server may send** (Spec 7.5): not empty, no control
/// character but tab, line feed and carriage return, and a carried length
/// of at most `PROMPT_BOUND`. Answers the carried length.
pub fn check_prompt(text: &str) -> Result<usize, PromptUnfit> {
    if text.is_empty() {
        return Err(PromptUnfit::Empty);
    }
    let carried = carried_length(text)?;
    if carried > PROMPT_BOUND {
        return Err(PromptUnfit::PastBound { carried });
    }
    Ok(carried)
}

/// **A state's frame the server may send, or admin-con carry** (section
/// 8.16): of the frame's shape and bounds (`state_value::seed_frame`), its
/// prompt by the install's rule ([`check_prompt`]). The frame read, or the
/// first sentence it fails.
pub fn check_seed(bytes: &[u8]) -> Result<crate::state_value::SeedFrame, String> {
    let frame = crate::state_value::seed_frame(bytes).map_err(str::to_owned)?;
    match check_prompt(&frame.prompt) {
        Ok(_) => Ok(frame),
        Err(PromptUnfit::Empty) => Err("its prompt is empty".to_owned()),
        Err(PromptUnfit::ControlCharacter) => {
            Err("its prompt holds a control character".to_owned())
        }
        Err(PromptUnfit::PastBound { carried }) => Err(format!(
            "its prompt is {carried} bytes as the agent carries it, past {PROMPT_BOUND}"
        )),
    }
}

/// **The longest save point a `restore_named` names**, a published name or
/// a 64-hex digest, 255 bytes (section 8.12).
pub const SAVE_POINT_BOUND: usize = 255;

/// **How long a loop's bytes take on the socket**: the service refuses an
/// install whose bytes have not all arrived within 10 seconds of its line
/// (section 8.9), and admin-con reads a `loop` answer's bytes within the
/// same.
pub const BYTES_WAIT: Duration = Duration::from_secs(10);

/// **A `loop` answer's header, with its newline**: the service faults a
/// header past 4096 bytes (section 8.9), so admin-con reads none past it.
pub const LOOP_HEADER_BOUND: usize = 4096;

/// The opening line and the service's answer to it, each with its newline
/// (section 8.7).
pub const OPENING_BOUND: usize = 4096;

/// A connector's line on a control connection, with its newline.
pub const ASK_BOUND: usize = 4096;

/// **How long the connector waits for the opening's answer.** The service
/// answers within 10 seconds of the opening line, its log's judging and its
/// relay's dial included (section 8.7); the connector reads one second past
/// that, so a refusal sent at the service's edge still arrives, and reads
/// past it as a fault.
pub const ANSWER_WAIT: Duration = Duration::from_secs(11);

/// A line the service sends on a control connection, with its newline: a
/// 64 KiB object, 16 KiB of standard error at most 96 KiB escaped, and the
/// members (section 8.7).
pub const CONTROL_LINE_BOUND: usize = 256 * 1024;

/// **A line the service sends on a log connection, with its newline.** The
/// contract carries a log line of 8 KiB at most and names no bound for the
/// message around it; an 8 KiB line escaped as JSON is at most six times
/// that, so 64 KiB holds any message the service may send, and nothing a
/// well-formed service sends is past it.
pub const LOG_LINE_BOUND: usize = 64 * 1024;

/// What a connection is opened for (section 8.2), a closed list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Control,
    Trace,
    Log,
}

impl Purpose {
    pub fn as_str(self) -> &'static str {
        match self {
            Purpose::Control => "control",
            Purpose::Trace => "trace",
            Purpose::Log => "log",
        }
    }
}

/// **The service's refusal words** (section 8.2's table), every one.
pub mod word {
    pub const OPENING_MALFORMED: &str = "opening_malformed";
    pub const OPENING_LATE: &str = "opening_late";
    pub const VERSION_UNKNOWN: &str = "version_unknown";
    pub const PURPOSE_UNKNOWN: &str = "purpose_unknown";
    pub const NAME_REFUSED: &str = "name_refused";
    pub const LOG_UNREAD: &str = "log_unread";
    pub const RELAY_UNREACHABLE: &str = "relay_unreachable";
    pub const FULL: &str = "full";
    pub const ASK_UNKNOWN: &str = "ask_unknown";
    pub const ASK_MALFORMED: &str = "ask_malformed";
    pub const ASK_OUTSTANDING: &str = "ask_outstanding";
    pub const GRANTS_UNREAD: &str = "grants_unread";
    pub const VERB_UNKNOWN: &str = "verb_unknown";
    pub const NOT_GRANTED: &str = "not_granted";
    pub const GRANT_UNREAD: &str = "grant_unread";
    pub const BUSY: &str = "busy";
    pub const NOT_STARTED: &str = "not_started";
    pub const LOG_BEHIND: &str = "log_behind";
    /// **`trace_full`'s three words** (section 8.5.4): an agent with no
    /// entry; a `buffer` outside 33554432 to the ceiling, naming it; and a
    /// change whose line would not fit the room for the service's own.
    pub const AGENT_UNKNOWN: &str = "agent_unknown";
    pub const BUFFER_REFUSED: &str = "buffer_refused";
    pub const BUFFER_FULL: &str = "buffer_full";

    /// The words that can answer an opening, on any purpose but the two
    /// that name their own.
    pub const OPENING: [&str; 6] = [
        OPENING_MALFORMED,
        OPENING_LATE,
        VERSION_UNKNOWN,
        PURPOSE_UNKNOWN,
        NAME_REFUSED,
        FULL,
    ];
}

/// **The loop's two lines** (section 8.9), in the order a grants answer
/// lists them after the eight.
pub const LOOP_LINES: [&str; 2] = ["install-loop", "read-loop"];

/// **Gate-con's two lines** (section 8.11), listed after the loop's.
pub const GATE_LINES: [&str; 2] = ["gate-request", "gate-adopt"];

/// **The two reads of section 8.12**, listed after gate-con's. An
/// `install_prompt` is asked by `install-state`, and a `restore_named` by
/// `restore`, which stands among the eight.
pub const PROMPT_LINES: [&str; 2] = ["read-prompt", "list-save-points"];

/// **The model's check's line** (section 8.13), listed after the prompt's:
/// `check_model` is asked by it.
pub const CHECK_LINES: [&str; 1] = ["check-model"];

/// **The two lines of section 8.16**, listed after the check's: `lay_schema`
/// is asked by the first, `install_state` and `install_prompt` by the second.
pub const MOVE_LINES: [&str; 2] = ["lay-schema", "install-state"];

/// **The four lines of sections 8.17, 8.18 and 8.19**, listed after the
/// state's: a held turn's two answers, then the tables'
/// install, then a channel's conversation.
pub const HOLD_LINES: [&str; 4] = [
    "release-turn",
    "refuse-turn",
    "install-tables",
    "set-conversation",
];

/// **The loop's removal's line** (section 8.9), listed after those four:
/// `remove_loop` is asked by it. `loops` is read under `read-loop`'s grant.
pub const NAMED_LINES: [&str; 1] = ["remove-loop"];

/// **The replay's line** (section 8.21), listed after the removal's.
pub const REPLAY_LINES: [&str; 1] = ["replay"];

/// **The save points kept's line** (section 8.22), the last of a grants
/// answer's twenty-four.
pub const KEEP_LINES: [&str; 1] = ["keep-save-points"];

/// **The largest number of save points to keep** (section 8.22).
pub const KEEP_MAX: u64 = 1000;

/// **The person's own mark** (section 8.22), the one owner that is not a
/// pack.
pub const OWNER_PERSON: &str = "person";

/// **One mark** (section 8.22): the save point by its sha256, and who marked
/// it, and nothing else, so no word more is dropped in silence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavePointMark {
    pub save_point: String,
    pub owner: String,
}

/// **What `keep_save_points` asks** (section 8.22), one of three, each
/// spelled as one member of the ask: `keep`, `mark` or `unmark`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeepAsk {
    /// The number to keep.
    Keep(u64),
    Mark(SavePointMark),
    Unmark(SavePointMark),
}

impl KeepAsk {
    /// **The one ask of the three**, or none where none stands or more than
    /// one does.
    pub fn one_of(
        keep: Option<u64>,
        mark: Option<SavePointMark>,
        unmark: Option<SavePointMark>,
    ) -> Option<KeepAsk> {
        match (keep, mark, unmark) {
            (Some(number), None, None) => Some(KeepAsk::Keep(number)),
            (None, Some(mark), None) => Some(KeepAsk::Mark(mark)),
            (None, None, Some(mark)) => Some(KeepAsk::Unmark(mark)),
            _ => None,
        }
    }

    /// **Whether every value is of its shape** (section 8.22): the number 1
    /// to [`KEEP_MAX`], the save point 64 lowercase hex characters, the
    /// owner [`OWNER_PERSON`] or `tp-` and 16 lowercase hex characters. The
    /// agent's floor holds the same grammar; this crate links none of it.
    pub fn admitted(&self) -> bool {
        match self {
            KeepAsk::Keep(number) => (1..=KEEP_MAX).contains(number),
            KeepAsk::Mark(mark) | KeepAsk::Unmark(mark) => {
                is_sha256(&mark.save_point) && is_mark_owner(&mark.owner)
            }
        }
    }
}

/// **A mark's owner as the contract judges one** (section 8.22).
fn is_mark_owner(owner: &str) -> bool {
    owner == OWNER_PERSON
        || owner.strip_prefix("tp-").is_some_and(|number| {
            number.len() == 16
                && number
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        })
}

/// **The loop this connector names where the server named none** (section
/// 8.9).
pub const DEFAULT_LOOP: &str = "default";

/// **The name no loop takes** (section 8.9): the retired layout's one wire
/// file's.
pub const RETIRED_LOOP: &str = "wires";

/// **The most loops an agent lays** (section 8.9).
pub const LOOPS_BOUND: usize = 8;

/// **A loop's decode cap** (section 8.9): 1 to 63, and 8 where an install
/// names none.
pub const MAX_DECODES: std::ops::RangeInclusive<u64> = 1..=63;

/// **The largest channel a `set_conversation` names** (section 8.19), the
/// largest integer a JSON reader holds exactly.
pub const CHANNEL_MAX: u64 = 9_007_199_254_740_991;

/// **The longest conversation a `set_conversation` names**, 64 bytes
/// (section 8.19).
pub const CONVERSATION_BOUND: usize = 64;

/// **A loop's name as the contract judges one** (section 8.9): 1 to 64
/// bytes of `a` to `z`, `0` to `9` and `-`, the rule a route's `loop` is
/// judged by, and never [`RETIRED_LOOP`].
pub fn is_loop_name(name: &str) -> bool {
    crate::schema_file::fixed_rows::loop_name_admitted(name) && name != RETIRED_LOOP
}

/// **A channel's conversation as the contract judges one** (section 8.19):
/// 1 to [`CONVERSATION_BOUND`] bytes of ASCII letters, digits, `.`, `_`
/// and `-`.
pub fn is_conversation(text: &str) -> bool {
    (1..=CONVERSATION_BOUND).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// **The longest run or turn a `held_turn` names**, 256 bytes (section
/// 8.17).
pub const HELD_ID_BOUND: usize = 256;

/// **The longest frame an `install_tables` carries**, 262,144 bytes
/// (section 8.18).
pub const TABLES_BOUND: usize = 262_144;

/// **A held turn's answer** (section 8.17): `release` or `refuse`, each run
/// by the line of its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeldAnswer {
    Release,
    Refuse,
}

impl HeldAnswer {
    /// The root line the answer runs, whose grant is read for it.
    pub fn line(self) -> &'static str {
        match self {
            HeldAnswer::Release => "release-turn",
            HeldAnswer::Refuse => "refuse-turn",
        }
    }

    /// The answer a line runs, or none for any other line.
    pub fn of_line(line: &str) -> Option<Self> {
        match line {
            "release-turn" => Some(HeldAnswer::Release),
            "refuse-turn" => Some(HeldAnswer::Refuse),
            _ => None,
        }
    }
}

/// **A held turn's run or turn as the contract carries one** (section
/// 8.17): 1 to [`HELD_ID_BOUND`] bytes, no control character (Unicode's
/// `Cc`), copied from the trace's `Held` record as its envelope carries it.
pub fn is_held_id(text: &str) -> bool {
    (1..=HELD_ID_BOUND).contains(&text.len()) && !text.chars().any(char::is_control)
}

/// **The tables' frame the server may send, or admin-con carry** (section
/// 8.18): 1 to [`TABLES_BOUND`] bytes of one JSON object of exactly one
/// member, `entries`. Which tables stand in it, and every row, are judged
/// by the server before it sends and by the root program after; admin-con
/// holds no schema. The first sentence it fails.
pub fn check_tables(bytes: &[u8]) -> Result<(), String> {
    if !(1..=TABLES_BOUND).contains(&bytes.len()) {
        return Err(format!(
            "its bytes are {}, outside 1 to {TABLES_BOUND}",
            bytes.len()
        ));
    }
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| "its bytes are not one JSON value".to_owned())?;
    match value.as_object() {
        Some(object) if object.len() == 1 && object.contains_key("entries") => Ok(()),
        _ => Err("it is not one JSON object of exactly one member, `entries`".to_owned()),
    }
}

/// **The longest schema file a `lay_schema` frame carries**, 64 KiB
/// (section 8.16), the schema file's own bound.
pub const SCHEMA_BOUND: usize = crate::schema_file::FILE_BOUND;

/// **The longest `origin` a `lay_schema` frame names**, 255 bytes, each
/// printable ASCII (section 8.16; `[state-schema]`'s rule).
pub const ORIGIN_BOUND: usize = 255;

/// **The lines a grants answer may name**, twenty-four, in its order (section
/// 8.3): the eight verbs, then the root line of each other ask.
pub fn lines() -> Vec<&'static str> {
    let mut lines = VERBS.to_vec();
    lines.extend(LOOP_LINES);
    lines.extend(GATE_LINES);
    lines.extend(PROMPT_LINES);
    lines.extend(CHECK_LINES);
    lines.extend(MOVE_LINES);
    lines.extend(HOLD_LINES);
    lines.extend(NAMED_LINES);
    lines.extend(REPLAY_LINES);
    lines.extend(KEEP_LINES);
    lines
}

/// **A schema the server may send, or admin-con carry** (section 8.16): 1
/// to [`SCHEMA_BOUND`] bytes the schema file's grammar admits
/// (`schema_file::parse`), `version` from 1 to 2^63 - 1 and `origin` 1 to
/// [`ORIGIN_BOUND`] printable ASCII bytes. The first sentence it fails.
/// The grammar does not prove a named query: that is the server's, before
/// it sends (`schema_file::prove`), and the agent's member proves it again
/// at its open.
pub fn check_schema(bytes: &[u8], version: u64, origin: &str) -> Result<(), String> {
    if !(1..=SCHEMA_BOUND).contains(&bytes.len()) {
        return Err(format!(
            "its bytes are {}, outside 1 to {SCHEMA_BOUND}",
            bytes.len()
        ));
    }
    if !(1..=i64::MAX as u64).contains(&version) {
        return Err(format!("its version {version} is outside 1 to 2^63 - 1"));
    }
    if origin.is_empty()
        || origin.len() > ORIGIN_BOUND
        || !origin.bytes().all(|b| (0x20..=0x7e).contains(&b))
    {
        return Err(format!(
            "its origin is not 1 to {ORIGIN_BOUND} printable ASCII bytes"
        ));
    }
    crate::schema_file::parse(bytes)
        .map(|_| ())
        .map_err(|refused| format!("the schema file is refused: {refused}"))
}

/// The eight verbs, in the order a grants answer lists them (section 8.3).
pub const VERBS: [&str; 8] = [
    "show",
    "validate",
    "load",
    "unload",
    "stop",
    "save-point",
    "restore",
    "force-unload",
];

/// **One `refused` line** (section 8.2): its word, its detail, and the
/// members a word names beside them, `run` on `busy`, `versions` on
/// `version_unknown`, `purposes` on `purpose_unknown` and `ceiling` on
/// `buffer_refused` (section 8.5.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refused {
    pub word: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub versions: Option<Vec<u64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purposes: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ceiling: Option<u64>,
}

impl Refused {
    /// A refusal with its word and detail alone.
    pub fn new(word: &str, detail: impl Into<String>) -> Self {
        Self {
            word: word.to_owned(),
            detail: detail.into(),
            run: None,
            versions: None,
            purposes: None,
            ceiling: None,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct OpeningLine {
    pub weaver_admin: OpeningBody,
}

#[derive(Serialize, Deserialize)]
pub struct OpeningBody {
    pub version: u64,
    pub purpose: Purpose,
    pub agent: String,
}

/// The service's answer to an opening line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpeningAnswer {
    Open { version: u64, instance: String },
    Refused(Refused),
}

/// **An ask on a control connection** (sections 8.3 and 8.4), one at a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    Grants {},
    Verb {
        verb: String,
        principal: Principal,
    },
    Run {},
    /// **The full-buffer setting and the buffer's size, set or read**
    /// (section 8.5.4): either member, both or neither, the
    /// last a read. No grant names it and it runs no root line.
    TraceFull {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on_full: Option<OnFull>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        buffer: Option<u64>,
    },
    /// **The loop in** (section 8.9): the line, then exactly
    /// `length` raw bytes whose digest is `sha256`. It names the
    /// loop, and a cap where the server named one.
    InstallLoop {
        length: u64,
        sha256: String,
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_decodes: Option<u64>,
        principal: Principal,
    },
    /// **The loop read back** (section 8.9). It names the
    /// loop.
    Loop {
        name: String,
        principal: Principal,
    },
    /// **The laid loops listed** (section 8.9): a read
    /// under `read-loop`'s grant, answered by a `loops` line.
    Loops {
        principal: Principal,
    },
    /// **One laid loop removed** (section 8.9): a verb ask
    /// by `remove-loop`.
    RemoveLoop {
        name: String,
        principal: Principal,
    },
    /// **Gate-con's key and certificate request made** (section 8.11).
    GateRequest {
        principal: Principal,
    },
    /// **The console's answer adopted into gate-con's config** (section
    /// 8.11): the line, then exactly `length` raw bytes whose
    /// digest is `sha256`.
    GateAdopt {
        length: u64,
        sha256: String,
        principal: Principal,
    },
    /// **The agent's system prompt in** (section 8.12): the
    /// line, then exactly `length` raw bytes, the prompt's UTF-8 text, whose
    /// digest is `sha256`. A verb ask by `install-state` (section 8.16).
    InstallPrompt {
        length: u64,
        sha256: String,
        principal: Principal,
    },
    /// **The prompt the next load seats, read back** (section 8.12). A read by `read-prompt`.
    Prompt {
        principal: Principal,
    },
    /// **The save points a load can restore** (section 8.12).
    /// A read by `list-save-points`, answered by `ran`.
    SavePoints {
        principal: Principal,
    },
    /// **The save point the next load restores, named** (section 8.12): a published name or a 64-hex digest. A verb ask by
    /// `restore`.
    RestoreNamed {
        save_point: String,
        principal: Principal,
    },
    /// **The model's check at pairing** (section 8.13): the
    /// root program confirms the serving decode binding's base against its
    /// declared `file-type` and `sha256`, one full read of the base. A verb
    /// ask by `check-model`, answered by `ran`; nothing beside the line.
    CheckModel {
        principal: Principal,
    },
    /// **The agent's schema laid** (section 8.16): the line,
    /// then exactly `length` raw bytes, the schema file as the server wrote
    /// it, whose digest is `sha256`, with the server's `version` for it and
    /// its `origin`. A verb ask by `lay-schema`.
    LaySchema {
        length: u64,
        sha256: String,
        version: u64,
        origin: String,
        principal: Principal,
    },
    /// **The agent's state installed** (section 8.16): the line, then exactly
    /// `length` raw bytes, one JSON object of the system prompt and the
    /// entries (`state_value::seed_frame`),
    /// a table's rows an entry under the table's name. A verb ask by
    /// `install-state`.
    InstallState {
        length: u64,
        sha256: String,
        principal: Principal,
    },
    /// **A held turn released or refused** (section 8.17):
    /// the answer, and the run and turn the trace's `Held` record names. A
    /// verb ask by `release-turn` or `refuse-turn`, by its answer; nothing
    /// beside the line.
    HeldTurn {
        answer: HeldAnswer,
        run: String,
        turn: String,
        principal: Principal,
    },
    /// **The fixed tables installed alone** (section 8.18):
    /// the line, then exactly `length` raw bytes, one JSON object of one
    /// member, `entries` ([`check_tables`]), whose digest is `sha256`. A
    /// verb ask by `install-tables`.
    InstallTables {
        length: u64,
        sha256: String,
        principal: Principal,
    },
    /// **A finished run replayed** (section 8.21): the line
    /// alone, then `frames` frames, each a `{"frame":...}` line and its bytes,
    /// the first after `started` and each later one after the `fed` before
    /// it. A verb ask by `replay`.
    Replay {
        source: crate::link::replay::Source,
        session: String,
        go_on: serde_json::Value,
        elect: crate::link::replay::Elect,
        frames: u64,
        bytes: u64,
        sha256: String,
        principal: Principal,
    },
    /// **A channel's conversation set** (section 8.19): the
    /// channel, a `routes` row's `position`, and the conversation, or
    /// `null` to clear it. A verb ask by `set-conversation`; nothing beside
    /// the line.
    SetConversation {
        channel: u64,
        conversation: Option<String>,
        principal: Principal,
    },
    /// **The save points an agent keeps** (section 8.22): the
    /// number to keep, a mark put or a mark taken off, one of the three. A
    /// verb ask by `keep-save-points`; nothing beside the line.
    KeepSavePoints {
        #[serde(flatten)]
        asked: KeepAsk,
        principal: Principal,
    },
}

/// A frame's line of a series, its members in the contract's order.
#[derive(Serialize)]
struct FrameLine {
    frame: FrameSaid,
}

#[derive(Serialize)]
struct FrameSaid {
    n: u64,
    length: u64,
    sha256: String,
}

/// The empty object a `loop` answer names where none is laid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Empty {}

/// `{"none":{}}`: no loop is laid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoopNone {
    pub none: Empty,
}

/// **A `loop` answer's header** (section 8.9): the bytes that follow, their
/// digest, and when the wire file was laid, in UTC to the second, then
/// the loop's name and its decode cap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoopHeader {
    pub length: u64,
    pub sha256: String,
    pub laid: String,
    pub name: String,
    pub max_decodes: u64,
}

/// **One laid loop as `loops` lists it** (section 8.9): its name, digest,
/// byte count, when it was laid and its decode cap, and no bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListedLoop {
    pub name: String,
    pub sha256: String,
    pub bytes: u64,
    pub laid: String,
    pub max_decodes: u64,
}

/// **A UTC time to the second**, `YYYY-MM-DDTHH:MM:SSZ`, as a loop's
/// `laid` is written (section 8.9).
fn is_laid(text: &str) -> bool {
    text.len() == 20 && chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%SZ").is_ok()
}

/// **A `loops` answer as the contract states one** (section 8.9): at most
/// [`LOOPS_BOUND`] loops in name order, each name of the loop grammar, its
/// digest of the contract's shape, its byte count within the wire file's
/// bound, its `laid` a UTC time to the second and its cap within
/// [`MAX_DECODES`]. The first sentence it fails.
pub fn judge_loops(loops: &[ListedLoop]) -> Result<(), String> {
    if loops.len() > LOOPS_BOUND {
        return Err(format!(
            "it lists {} loops, more than {LOOPS_BOUND}",
            loops.len()
        ));
    }
    if loops.windows(2).any(|w| w[0].name >= w[1].name) {
        return Err("its loops are not in name order".to_owned());
    }
    for listed in loops {
        let name = &listed.name;
        if !is_loop_name(name) {
            return Err(format!(
                "it lists a loop named {name:?}, outside the grammar"
            ));
        }
        if !is_sha256(&listed.sha256) {
            return Err(format!(
                "its loop {name}'s sha256 is not 64 lowercase hex characters"
            ));
        }
        if !(1..=LOOP_BOUND as u64).contains(&listed.bytes) {
            return Err(format!(
                "its loop {name}'s bytes {} are outside 1 to {LOOP_BOUND}",
                listed.bytes
            ));
        }
        if !is_laid(&listed.laid) {
            return Err(format!(
                "its loop {name}'s laid is not a UTC time to the second"
            ));
        }
        if !MAX_DECODES.contains(&listed.max_decodes) {
            return Err(format!(
                "its loop {name}'s max_decodes {} is outside 1 to 63",
                listed.max_decodes
            ));
        }
    }
    Ok(())
}

/// **The final line of a `loop` read that the root program answered with a
/// loop or with none** (section 8.9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LoopAnswer {
    None(LoopNone),
    Laid(LoopHeader),
}

/// `{"none":{}}`: no prompt is held by the save point the next load
/// restores, or no save point stands (section 8.12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PromptNone {
    pub none: Empty,
}

/// A prompt held whose copy is not kept: its digest and its save point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unkept {
    pub sha256: String,
    pub save_point: String,
}

/// `{"unkept":{...}}`: the save point holds a prompt whose copy
/// is not kept, so no bytes follow (section 8.12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PromptUnkept {
    pub unkept: Unkept,
}

/// A save point whose manifest line names no prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unknown {
    pub save_point: String,
}

/// `{"unknown":{...}}`: the save point's manifest line carries no `prompt`
/// member, so its prompt is unknown to admin though its state may hold one
/// the next load seats (section 8.12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PromptUnknown {
    pub unknown: Unknown,
}

/// **A `prompt` answer's header** (section 8.12): the bytes that follow,
/// their digest, and the published save point that holds them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PromptHeader {
    pub length: u64,
    pub sha256: String,
    pub save_point: String,
}

/// **The final line of a `prompt` read that the root program answered**
/// (section 8.12): the prompt's header (its bytes follow), none, a prompt
/// whose copy is not kept, or a save point naming no prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PromptAnswer {
    None(PromptNone),
    Unkept(PromptUnkept),
    Unknown(PromptUnknown),
    Kept(PromptHeader),
}

/// **A save point's name as the contract carries one**: 1 to
/// `SAVE_POINT_BOUND` bytes, with no control character, so it stands on one
/// line of the root program's input and of a page.
pub fn is_save_point(text: &str) -> bool {
    (1..=SAVE_POINT_BOUND).contains(&text.len()) && !text.chars().any(char::is_control)
}

impl PromptHeader {
    /// **A header that frames bytes** (section 8.12): a `length` from 1 to
    /// `PROMPT_READ_BOUND`, a `sha256` of the contract's shape, and a save
    /// point of its shape.
    pub fn judge(&self) -> Result<usize, String> {
        let length = usize::try_from(self.length).unwrap_or(usize::MAX);
        if !(1..=PROMPT_READ_BOUND).contains(&length) {
            return Err(format!(
                "the header's length {} is outside 1 to {PROMPT_READ_BOUND}",
                self.length
            ));
        }
        if !is_sha256(&self.sha256) {
            return Err("the header's sha256 is not 64 lowercase hex characters".to_owned());
        }
        if !is_save_point(&self.save_point) {
            return Err("the header's save_point is not a save point's name".to_owned());
        }
        Ok(length)
    }
}

impl PromptAnswer {
    /// **An answer that carries no bytes, judged** (section 8.12): an
    /// `unkept` names a digest of the contract's shape and a save point, and
    /// an `unknown` a save point. A header is judged by
    /// [`PromptHeader::judge`].
    pub fn judge_bare(&self) -> Result<(), String> {
        match self {
            PromptAnswer::Unkept(PromptUnkept { unkept }) => {
                if !is_sha256(&unkept.sha256) {
                    return Err("its unkept sha256 is not 64 lowercase hex characters".to_owned());
                }
                if !is_save_point(&unkept.save_point) {
                    return Err("its unkept save_point is not a save point's name".to_owned());
                }
                Ok(())
            }
            PromptAnswer::Unknown(PromptUnknown { unknown }) => {
                if is_save_point(&unknown.save_point) {
                    Ok(())
                } else {
                    Err("its unknown save_point is not a save point's name".to_owned())
                }
            }
            PromptAnswer::None(_) | PromptAnswer::Kept(_) => Ok(()),
        }
    }
}

/// **A digest of the contract's shape**: 64 lowercase hex characters.
pub fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// **The digest of `bytes`**, as the contract writes one.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl LoopHeader {
    /// **A header that frames bytes for the loop `name`** (section 8.9):
    /// [`LoopHeader::judge`], the loop asked by name, and a cap within
    /// [`MAX_DECODES`].
    pub fn judge_for(&self, name: &str) -> Result<usize, String> {
        let length = self.judge()?;
        if self.name != name {
            return Err(format!(
                "the header names the loop {:?}, not the {name} asked",
                self.name
            ));
        }
        if !MAX_DECODES.contains(&self.max_decodes) {
            return Err(format!(
                "the header's max_decodes {} is not within 1 to 63",
                self.max_decodes
            ));
        }
        Ok(length)
    }

    /// **A header that frames bytes** (section 8.9): a `length` from 1 to
    /// `LOOP_BOUND`, a `sha256` of the contract's shape, and `laid` a UTC
    /// time to the second, `YYYY-MM-DDTHH:MM:SSZ`.
    pub fn judge(&self) -> Result<usize, String> {
        let length = usize::try_from(self.length).unwrap_or(usize::MAX);
        if !(1..=LOOP_BOUND).contains(&length) {
            return Err(format!(
                "the header's length {} is outside 1 to {LOOP_BOUND}",
                self.length
            ));
        }
        if !is_sha256(&self.sha256) {
            return Err("the header's sha256 is not 64 lowercase hex characters".to_owned());
        }
        if !is_laid(&self.laid) {
            return Err("the header's laid is not a UTC time to the second".to_owned());
        }
        Ok(length)
    }
}

/// **A run that ended with exit 0 or 1 and one object** (section 8.4): the
/// object carried untouched, a `lifecycle-answer` at 0 or a
/// `lifecycle-refusal` at 1, and standard error at most 16 KiB.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ran {
    pub run: String,
    pub verb: String,
    /// When the root program started, Unix milliseconds
    /// (section 8.15).
    pub started_ms: u64,
    /// How long the run took, milliseconds.
    pub elapsed_ms: u64,
    pub exit_code: i32,
    pub answer: serde_json::Value,
    #[serde(default)]
    pub stderr: String,
    #[serde(default)]
    pub stderr_cut: bool,
}

/// **A run that ended any other way** (section 8.4): whether it acted is read
/// with the next `show`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fault {
    pub run: String,
    pub verb: String,
    /// As [`Ran::started_ms`].
    pub started_ms: u64,
    /// As [`Ran::elapsed_ms`].
    pub elapsed_ms: u64,
    #[serde(default)]
    pub detail: String,
}

/// A run's final line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Final {
    Ran(Ran),
    Fault(Fault),
}

impl Final {
    pub fn run(&self) -> &str {
        match self {
            Final::Ran(ran) => &ran.run,
            Final::Fault(fault) => &fault.run,
        }
    }

    pub fn verb(&self) -> &str {
        match self {
            Final::Ran(ran) => &ran.verb,
            Final::Fault(fault) => &fault.verb,
        }
    }
}

/// A run standing, as a `run` answer lists it: `started_ms` null while its
/// root program has not started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    pub run: String,
    pub verb: String,
    pub started_ms: Option<u64>,
}

/// **The answer to a `run` ask** (section 8.4): the service's `instance`, the
/// agent's runs standing, a `show` excepted, and the last that ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunAnswer {
    pub instance: String,
    pub standing: Vec<Standing>,
    pub ended: Option<Final>,
}

/// **A line the service sends on a control connection.**
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlLine {
    Grants {
        verbs: Vec<String>,
    },
    Started {
        run: String,
    },
    /// **A frame of a series written to the root program** (section 8.20):
    /// the next may come.
    Fed {
        n: u64,
    },
    Ran(Ran),
    Fault(Fault),
    Run(RunAnswer),
    Loop(LoopAnswer),
    /// **The laid loops** (section 8.9).
    Loops(Vec<ListedLoop>),
    Prompt(PromptAnswer),
    /// **What stands for the agent** (section 8.5.4).
    TraceFull(TraceFull),
    Refused(Refused),
}

/// **The setting when an agent's buffer fills** (section 8.5.4): the
/// service holds its lines, or drops and counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnFull {
    Hold,
    MarkGap,
}

impl OnFull {
    pub fn as_str(self) -> &'static str {
        match self {
            OnFull::Hold => "hold",
            OnFull::MarkGap => "mark_gap",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "hold" => Some(OnFull::Hold),
            "mark_gap" => Some(OnFull::MarkGap),
            _ => None,
        }
    }
}

/// **The least buffer the service takes** (section 8.5.2): 32 MiB.
pub const BUFFER_FLOOR: u64 = 33_554_432;

/// **A `trace_full` answer** (section 8.5.4): the setting in force, the
/// size the service holds for the agent's next run, and its ceiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TraceFull {
    pub on_full: OnFull,
    pub buffer: u64,
    pub ceiling: u64,
}

impl TraceFull {
    /// **Of the contract's shape**: a ceiling at least the floor, and a
    /// size from the floor to it.
    pub fn holds(&self) -> bool {
        self.ceiling >= BUFFER_FLOOR && (BUFFER_FLOOR..=self.ceiling).contains(&self.buffer)
    }
}

/// What a truncation or a replacement of `admin.log` is sent as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Discontinuity {
    Truncated,
    Replaced,
}

/// **One message on a log connection** (section 8.6).
#[derive(Debug, Clone, PartialEq)]
pub enum LogEvent {
    /// An appended line that is one JSON object, and whether it names the
    /// service's account as its caller or peer.
    Line {
        line: serde_json::Value,
        through_service: bool,
    },
    /// An appended line that is not one JSON object.
    Text {
        text: String,
        through_service: bool,
    },
    /// A line past 8 KiB, not carried: its length.
    Oversized(u64),
    Discontinuity(Discontinuity),
}

/// A line the service sends on a log connection.
#[derive(Debug, Clone, PartialEq)]
pub enum LogLine {
    Log(LogEvent),
    Refused(Refused),
}

/// The log message's body as read, before its one shape is judged.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LogBody {
    #[serde(default)]
    line: Option<serde_json::Value>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    through_service: Option<bool>,
    #[serde(default)]
    oversized: Option<u64>,
    #[serde(default)]
    discontinuity: Option<Discontinuity>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum LogLineRaw {
    Log(LogBody),
    Refused(Refused),
}

impl LogEvent {
    /// The message as the service writes it, its newline included.
    pub fn to_line(&self) -> Vec<u8> {
        let body = match self {
            LogEvent::Line {
                line,
                through_service,
            } => serde_json::json!({"line": line, "through_service": through_service}),
            LogEvent::Text {
                text,
                through_service,
            } => serde_json::json!({"text": text, "through_service": through_service}),
            LogEvent::Oversized(length) => serde_json::json!({"oversized": length}),
            LogEvent::Discontinuity(what) => serde_json::json!({"discontinuity": what}),
        };
        to_line(&serde_json::json!({ "log": body }))
    }
}

/// **A log line's one shape**: exactly one of the four bodies, `line` an
/// object and `text` a string each with its flag, `oversized` and
/// `discontinuity` alone.
pub fn log_line(bytes: &[u8]) -> Result<LogLine, String> {
    let raw: LogLineRaw =
        serde_json::from_slice(bytes).map_err(|e| format!("a log line does not parse: {e}"))?;
    let body = match raw {
        LogLineRaw::Refused(refused) => return Ok(LogLine::Refused(refused)),
        LogLineRaw::Log(body) => body,
    };
    let event = match body {
        LogBody {
            line: Some(line),
            text: None,
            through_service: Some(through_service),
            oversized: None,
            discontinuity: None,
        } if line.is_object() => LogEvent::Line {
            line,
            through_service,
        },
        LogBody {
            line: None,
            text: Some(text),
            through_service: Some(through_service),
            oversized: None,
            discontinuity: None,
        } => LogEvent::Text {
            text,
            through_service,
        },
        LogBody {
            line: None,
            text: None,
            through_service: None,
            oversized: Some(length),
            discontinuity: None,
        } => LogEvent::Oversized(length),
        LogBody {
            line: None,
            text: None,
            through_service: None,
            oversized: None,
            discontinuity: Some(what),
        } => LogEvent::Discontinuity(what),
        _ => return Err("a log line has no one shape of the four".to_owned()),
    };
    Ok(LogLine::Log(event))
}

/// One JSON value as a line, its newline included.
pub fn to_line<T: Serialize>(value: &T) -> Vec<u8> {
    let mut line = serde_json::to_vec(value).expect("a message serializes");
    line.push(b'\n');
    line
}

/// **An `instance` or a run's id**: 16 hex digits, of either case, as the
/// contract writes "16 hex" for both and names a case only for a person's
/// id. An id is compared as it is written.
pub fn is_id(text: &str) -> bool {
    text.len() == 16 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Why a line could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineError {
    /// The line passed its bound before its newline: read no further.
    TooLong(usize),
    /// The connection ended inside a line.
    Truncated,
    /// The line does not parse as a message of its connection.
    Malformed(String),
    Io(String),
}

impl std::error::Error for LineError {}

impl std::fmt::Display for LineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LineError::TooLong(bound) => {
                write!(f, "the service sent a line past its {bound} byte bound")
            }
            LineError::Truncated => write!(f, "the service's connection ended inside a line"),
            LineError::Malformed(why) => write!(f, "the service sent a malformed line: {why}"),
            LineError::Io(e) => write!(f, "reading the service's socket: {e}"),
        }
    }
}

/// **Read one line within `bound` bytes, its newline included**: `None` where
/// the connection ended before any byte of a line. Bytes past the bound are
/// never kept: the read stops there.
pub async fn read_line<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    bound: usize,
) -> Result<Option<Vec<u8>>, LineError> {
    read_line_into(reader, &mut Vec::new(), bound).await
}

/// **One line, taken up where an earlier call stood**: `partial` holds what
/// a call dropped mid-line had already taken from the reader, so a caller
/// that bounds the read with a timeout loses no byte and the next call
/// never starts mid-line. Cancel-safe at its one await, `fill_buf`, since
/// every byte consumed is in `partial` before the next. Emptied on every
/// answer, a line or an error.
pub(crate) async fn read_line_into<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    partial: &mut Vec<u8>,
    bound: usize,
) -> Result<Option<Vec<u8>>, LineError> {
    let result = loop {
        let buf = match reader.fill_buf().await {
            Ok(buf) => buf,
            Err(e) => break Err(LineError::Io(e.to_string())),
        };
        if buf.is_empty() {
            break if partial.is_empty() {
                Ok(None)
            } else {
                Err(LineError::Truncated)
            };
        }
        let room = bound - partial.len();
        match buf.iter().take(room).position(|&b| b == b'\n') {
            Some(i) => {
                partial.extend_from_slice(&buf[..=i]);
                reader.consume(i + 1);
                break Ok(Some(std::mem::take(partial)));
            }
            None if buf.len() >= room => break Err(LineError::TooLong(bound)),
            None => {
                let n = buf.len();
                partial.extend_from_slice(buf);
                reader.consume(n);
            }
        }
    };
    if result.is_err() {
        partial.clear();
    }
    result
}

/// Why an opening came to nothing the service said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError {
    /// No service answers at the socket: it is absent, or refuses connects.
    Unreachable(String),
    /// The service closed the connection before any byte of an answer, as it
    /// closes a peer it does not admit.
    Closed,
    /// No complete answer arrived within the wait.
    Late,
    /// The answer passed its bound, ended without a newline, did not parse,
    /// or named a version or an `instance` of another shape.
    Malformed(String),
    /// The connector's own opening line would pass its bound: never sent.
    TooLong,
}

impl std::error::Error for OpenError {}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::Unreachable(e) => write!(f, "no service answers at its socket: {e}"),
            OpenError::Closed => write!(
                f,
                "the service closed the connection before answering; its own log names why"
            ),
            OpenError::Late => write!(
                f,
                "the service gave no answer to the opening within {ANSWER_WAIT:?}"
            ),
            OpenError::Malformed(why) => write!(f, "the service's answer is malformed: {why}"),
            OpenError::TooLong => write!(
                f,
                "the opening line would pass its {OPENING_BOUND} byte bound: the agent's name is too long"
            ),
        }
    }
}

/// What an opening came to.
#[derive(Debug)]
pub enum Opened {
    /// The service answered `open`: the purpose's exchange follows.
    Open(Connection),
    /// The service refused the opening with one of its words, and closed.
    Refused(Refused),
}

/// **A connection the service opened.**
#[derive(Debug)]
pub struct Connection {
    reader: BufReader<UnixStream>,
    /// What a read dropped mid-line had taken, the next read's start.
    partial: Vec<u8>,
    /// The service's start, as its `open` named it (section 8.4).
    pub instance: String,
    pub purpose: Purpose,
}

/// **Open a connection for `purpose` on `agent`** at [`VERSION`]: one opening
/// line, then one answer within `wait`, read at `OPENING_BOUND`. The connect
/// itself counts against the same wait. An `open` naming another version
/// than the one asked is malformed.
pub async fn open(
    socket: &Path,
    purpose: Purpose,
    agent: &str,
    wait: Duration,
) -> Result<Opened, OpenError> {
    let opening = to_line(&OpeningLine {
        weaver_admin: OpeningBody {
            version: VERSION,
            purpose,
            agent: agent.to_owned(),
        },
    });
    if opening.len() > OPENING_BOUND {
        return Err(OpenError::TooLong);
    }
    let until = tokio::time::Instant::now() + wait;
    let stream = match tokio::time::timeout_at(until, UnixStream::connect(socket)).await {
        Ok(Ok(stream)) => stream,
        Ok(Err(e)) => return Err(OpenError::Unreachable(format!("{}: {e}", socket.display()))),
        Err(_) => return Err(OpenError::Late),
    };
    let mut reader = BufReader::new(stream);
    // A service that refuses `full` sends before it reads the opening, and
    // closes: a write that fails then is no reason to miss its line.
    let _ = tokio::time::timeout_at(until, reader.get_mut().write_all(&opening)).await;
    let line = match tokio::time::timeout_at(until, read_line(&mut reader, OPENING_BOUND)).await {
        Err(_) => return Err(OpenError::Late),
        Ok(Ok(Some(line))) => line,
        Ok(Ok(None)) => return Err(OpenError::Closed),
        Ok(Err(LineError::TooLong(bound))) => {
            return Err(OpenError::Malformed(format!(
                "the answer passed its {bound} byte bound"
            )));
        }
        Ok(Err(LineError::Truncated)) => {
            return Err(OpenError::Malformed(
                "the answer ended without a newline".to_owned(),
            ));
        }
        Ok(Err(e)) => return Err(OpenError::Malformed(e.to_string())),
    };
    match serde_json::from_slice::<OpeningAnswer>(&line) {
        Ok(OpeningAnswer::Open { version, instance }) => {
            if version != VERSION {
                return Err(OpenError::Malformed(format!(
                    "the service opened version {version}, not the {VERSION} asked"
                )));
            }
            if !is_id(&instance) {
                return Err(OpenError::Malformed(
                    "the instance is not 16 lowercase hex digits".to_owned(),
                ));
            }
            Ok(Opened::Open(Connection {
                partial: Vec::new(),
                reader,
                instance,
                purpose,
            }))
        }
        Ok(OpeningAnswer::Refused(refused)) => Ok(Opened::Refused(refused)),
        Err(e) => Err(OpenError::Malformed(format!(
            "the answer does not parse: {e}"
        ))),
    }
}

impl Connection {
    /// **Send one ask**, checked against `ASK_BOUND` before a byte is sent.
    pub async fn ask(&mut self, ask: &Ask) -> std::io::Result<()> {
        let line = to_line(ask);
        if line.len() > ASK_BOUND {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("an ask passed its {ASK_BOUND} byte bound and was not sent"),
            ));
        }
        let stream = self.reader.get_mut();
        stream.write_all(&line).await?;
        stream.flush().await
    }

    /// **Send one frame of a series** (section 8.20): its line, then its
    /// bytes. It has no bound of its own, since the service has one and closes
    /// where it passes, and the ask's own bound stands over all.
    pub async fn frame(&mut self, n: u64, bytes: &[u8]) -> std::io::Result<()> {
        let line = to_line(&FrameLine {
            frame: FrameSaid {
                n,
                length: bytes.len() as u64,
                sha256: sha256_hex(bytes),
            },
        });
        let stream = self.reader.get_mut();
        stream.write_all(&line).await?;
        stream.write_all(bytes).await?;
        stream.flush().await
    }

    /// **Send an ask and then its raw bytes** (section 8.9), the line checked
    /// against `ASK_BOUND` before a byte is sent, and the whole write within
    /// `BYTES_WAIT`, since the service refuses an install whose bytes come
    /// later. A write that does not finish is an error: whether the service
    /// took the ask is read after, as a drop's is.
    pub async fn ask_with_bytes(&mut self, ask: &Ask, bytes: &[u8]) -> std::io::Result<()> {
        let line = to_line(ask);
        if line.len() > ASK_BOUND {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("an ask passed its {ASK_BOUND} byte bound and was not sent"),
            ));
        }
        let stream = self.reader.get_mut();
        let write = async {
            stream.write_all(&line).await?;
            stream.write_all(bytes).await?;
            stream.flush().await
        };
        match tokio::time::timeout(BYTES_WAIT, write).await {
            Ok(written) => written,
            Err(_) => Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                format!("the ask's bytes were not written within {BYTES_WAIT:?}"),
            )),
        }
    }

    /// **Exactly `length` raw bytes after a `loop` or `prompt` header, and
    /// no more** (sections 8.9 and 8.12), within `BYTES_WAIT`. A connection that ends short of
    /// the count is `Truncated`; one that has sent a byte past it by the time
    /// the count is complete, or whose bytes are late, is `Malformed`. The
    /// service sends the header and its bytes together, so a byte past the
    /// count is one it sent with them.
    pub async fn read_bytes(&mut self, length: usize) -> Result<Vec<u8>, LineError> {
        use tokio::io::AsyncReadExt;
        let mut bytes = vec![0u8; length];
        match tokio::time::timeout(BYTES_WAIT, self.reader.read_exact(&mut bytes)).await {
            Err(_) => {
                return Err(LineError::Malformed(format!(
                    "the {length} bytes the header names did not arrive within {BYTES_WAIT:?}"
                )));
            }
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                return Err(LineError::Truncated);
            }
            Ok(Err(e)) => return Err(LineError::Io(e.to_string())),
            Ok(Ok(_)) => {}
        }
        let past = !self.reader.buffer().is_empty()
            || matches!(self.reader.get_ref().try_read(&mut [0u8; 1]), Ok(n) if n > 0);
        if past {
            return Err(LineError::Malformed(format!(
                "bytes came past the {length} the header names"
            )));
        }
        Ok(bytes)
    }

    /// **The next line of a control connection**, read at
    /// `CONTROL_LINE_BOUND`: `None` where the service closed. It waits as
    /// long as the service takes, since a run's length is unbounded at the
    /// service (section 8.7); a caller bounds it.
    pub async fn next_control(&mut self) -> Result<Option<ControlLine>, LineError> {
        let Some(line) =
            read_line_into(&mut self.reader, &mut self.partial, CONTROL_LINE_BOUND).await?
        else {
            return Ok(None);
        };
        serde_json::from_slice(&line)
            .map(Some)
            .map_err(|e| LineError::Malformed(format!("a control line does not parse: {e}")))
    }

    /// **The next line of a log connection**, read at `LOG_LINE_BOUND`:
    /// `None` where the service closed.
    pub async fn next_log(&mut self) -> Result<Option<LogLine>, LineError> {
        let Some(line) =
            read_line_into(&mut self.reader, &mut self.partial, LOG_LINE_BOUND).await?
        else {
            return Ok(None);
        };
        log_line(&line).map(Some).map_err(LineError::Malformed)
    }

    /// **The stream, for the feed's wire after a trace's `open`**, with any
    /// byte already read past the answer kept in its buffer. Taken at a
    /// line's boundary: a part line a dropped read held is discarded.
    pub fn into_inner(self) -> BufReader<UnixStream> {
        self.reader
    }
}

/// **A duration as a person reads it**: seconds to two places, as
/// `1.84 s`.
pub fn seconds(elapsed_ms: u64) -> String {
    format!("{}.{:02} s", elapsed_ms / 1000, (elapsed_ms % 1000) / 10)
}
