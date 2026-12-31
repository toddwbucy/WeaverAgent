//! **The stream of a replay from a page** (`weaver-admin-operator-contract`
//! section 8.21, `weaver-types-Spec` section 4.2): what the ask names, what
//! the enter carries of it, and the one judgment of the stream's bytes that
//! admin makes before it takes a lock and the worker makes again before it
//! feeds a token. An opener, the source's elected events and one seal, one
//! JSON object on each line.
//!
//! Nothing read here names a file, a folder or an account.

use std::collections::BTreeSet;

use serde::de::{Deserializer, MapAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::state_flow::decode_strict;

mod go_on;
pub use go_on::{
    CHANGE_MESSAGE, EnterGoOn, EnterState, ReplayChange, ReplayGoOn, ReplayState, StateAt,
    TOOLS_OFF, read_state_stream,
};

/// The most bytes a stream holds, its newlines among them.
pub const REPLAY_STREAM_BOUND: u64 = 64 * 1024 * 1024;
/// The most bytes of a source's session, or of a new one, as JSON spells it.
pub const REPLAY_SESSION_BOUND: usize = 512;
/// The most bytes of a source's run.
pub const REPLAY_RUN_BOUND: usize = 128;
/// The greatest turn a cut names: a JSON number every reader holds whole.
pub const REPLAY_TURN_MAX: u64 = (1 << 53) - 1;

crate::state_flow::codec::closed_object! {
/// The run that is replayed, and the last turn of it that is fed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReplaySource {
    pub session: String,
    pub run: String,
    pub through: u64,
}
}

/// What the name of a run that plays on ends in.
pub const PLAY_ON_SUFFIX: &str = "-play-on";

impl ReplaySource {
    /// **Whether the source itself played on** (section 8.21.1). Its trace
    /// begins after a cut, so it holds no conversation's beginning to feed. An
    /// agent's own runs end in sixteen hex digits, so no name of theirs is
    /// taken for one.
    pub fn played_on(&self) -> bool {
        self.run.ends_with(PLAY_ON_SUFFIX)
    }

    /// Whether each member is in the range section 8.21's table gives it.
    pub fn in_range(&self) -> bool {
        !self.played_on()
            && replay_session_in_range(&self.session)
            && (1..=REPLAY_RUN_BOUND).contains(&self.run.len())
            && self.run.bytes().all(|b| (0x20..0x7f).contains(&b))
            && (1..=REPLAY_TURN_MAX).contains(&self.through)
    }
}

/// Whether a session's name is one an ask may carry.
pub fn replay_session_in_range(session: &str) -> bool {
    !session.is_empty()
        && !session.chars().any(char::is_control)
        && serde_json::to_string(session).is_ok_and(|json| json.len() - 2 <= REPLAY_SESSION_BOUND)
}

/// The most frames a stream crosses in.
pub const REPLAY_FRAMES_BOUND: u64 = 256;

crate::state_flow::codec::closed_object! {
/// **What one replay writes of the model beside its tokens**: three switches
/// of this run alone, in place of the declaration's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReplayElect {
    pub readout: bool,
    pub surprisal: bool,
    /// How many candidates of each draw, or none.
    #[serde(deserialize_with = "Option::deserialize")]
    pub field: Option<u32>,
}
}

crate::state_flow::codec::closed_object! {
/// **What a replay's first line names** (section 8.21), the ask without its
/// principal. Every member is required, `null` where the table admits it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReplayLine {
    /// `replay`, the one form this line has.
    pub form: String,
    pub source: ReplaySource,
    /// The name the stream stands under, and the second trace's session.
    pub session: String,
    /// `null` is the replay alone. An object is playing on (section 8.21.1),
    /// which [`ReplayGoOn::read`] judges.
    pub go_on: serde_json::Value,
    pub elect: ReplayElect,
    pub frames: u64,
    pub bytes: u64,
    pub sha256: String,
}
}

impl ReplayLine {
    /// The line read from its JSON, no member unknown, missing or named
    /// twice, and each in its range. The reason is the operator's to read.
    pub fn read(line: &str) -> Result<ReplayLine, String> {
        let read: ReplayLine = decode_strict(line).map_err(|why| why.to_string())?;
        let out = |what: &str| Err(format!("{what} is out of its range"));
        if read.form != "replay" {
            return out("form");
        }
        if read.source.played_on() {
            return Err(
                "source.run itself played on, and its trace does not hold its beginning".into(),
            );
        }
        if !read.source.in_range() {
            return out("source");
        }
        if !replay_session_in_range(&read.session) || read.session == read.source.session {
            return out("session");
        }
        if !read.go_on.is_null() && !read.go_on.is_object() {
            return out("go_on");
        }
        if !(1..=REPLAY_FRAMES_BOUND).contains(&read.frames) {
            return out("frames");
        }
        if !(1..=REPLAY_STREAM_BOUND).contains(&read.bytes) {
            return out("bytes");
        }
        if !is_sha256(&read.sha256) {
            return out("sha256");
        }
        Ok(read)
    }
}

/// Whether `text` is a sha256 as every seam here spells one.
pub fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

crate::state_flow::codec::closed_object! {
/// **The stream the enter hands the worker**: its source, the turns it holds,
/// and its bytes and sha256. The sealed memfd that carries it holds nothing
/// else for a replay alone. **Where the run plays on, `go_on` stands**, the
/// binding is serving, and the state's stream follows in the same memfd.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EnterReplay {
    pub source: ReplaySource,
    pub turns: u64,
    pub bytes: u64,
    pub sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub go_on: Option<EnterGoOn>,
}
}

impl EnterReplay {
    /// The bytes of the memfd: the stream's, and the state's where it stands.
    pub fn handed_bytes(&self) -> u64 {
        let state = self
            .go_on
            .as_ref()
            .and_then(|go_on| go_on.state.as_ref())
            .map_or(0, |state| state.bytes);
        self.bytes.saturating_add(state)
    }
}

crate::state_flow::codec::closed_object! {
/// **Where a replay stands**, `show`'s member `replay` while its run stands:
/// the second trace's own session, by which a sender that lost the answer
/// finds its replay; the source; the turns to feed, the turns fed whole, and
/// the outcome once there is one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReplayStanding {
    pub session: String,
    pub source: ReplaySource,
    pub turns: u64,
    pub done: u64,
    pub outcome: Option<ReplayEnd>,
}
}

crate::state_flow::codec::closed_object! {
/// **Where a fork stands**, `show`'s member `fork`
/// (`weaver-admin-operator-contract` section 8.23): the side run, and the rest
/// as [`ReplayStanding`] has it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ForkStanding {
    pub run: String,
    pub source: ReplaySource,
    pub turns: u64,
    pub done: u64,
    pub outcome: Option<ReplayEnd>,
}
}

crate::state_flow::codec::closed_object! {
/// **What a leave says of the fork it cut**: the side run, and how many lines
/// of its trace were not written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ForkCut {
    pub run: String,
    pub lost: u64,
}
}

impl ReplayStanding {
    /// A replay that stands and has fed nothing yet, under the session that
    /// its run entered with.
    pub fn begun(session: &str, named: &EnterReplay) -> ReplayStanding {
        ReplayStanding {
            session: session.to_owned(),
            source: named.source.clone(),
            turns: named.turns,
            done: 0,
            outcome: None,
        }
    }
}

/// How a replay ended. `divergence` and `reason` are the second trace's own
/// `replay.closed`, carried as it spells them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReplayEnd {
    Certified,
    Diverged { divergence: serde_json::Value },
    Abandoned { reason: serde_json::Value },
    Stopped,
}

/// One event of the stream, each pair's value the raw JSON that crossed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamEvent {
    pub run: String,
    pub turn: Option<String>,
    pub kind: String,
    pub sequence: String,
    pub pairs: Vec<(String, String)>,
}

impl StreamEvent {
    fn pair(&self, key: &str) -> Option<&str> {
        let found = self.pairs.iter().find(|(held, _)| held == key)?;
        Some(&found.1)
    }

    /// A line of the prompt, which belongs to no turn.
    fn is_prompt(&self) -> bool {
        self.kind == "message.system" && self.turn.is_none()
    }
}

/// A stream that judged whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayStream {
    pub events: Vec<StreamEvent>,
    /// The number of its turns that hold a `model.request`, which are the turns
    /// that a replay feeds. A turn refused before it reached the model has none.
    pub turns: u64,
    /// Every model its `model.measurement` lines name.
    pub models: BTreeSet<String>,
    /// Every size of the context its `model.output` lines name.
    pub capacities: BTreeSet<u64>,
}

/// Why a stream is refused, by the cause the answer names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamFault {
    /// The bytes are not UTF-8.
    Encoding,
    /// They are not such a stream, and why, for the operator's standard error.
    Stream(String),
}

/// **What the opener's election must name**, each kind with the paths the
/// replay reads of it. A member never asked for cannot be told from one the
/// record lacks, so an election without one is refused and not guessed about.
pub const REPLAY_ELECTION: &[(&str, &[&str])] = &[
    ("load", &["turn_context"]),
    ("message.system", &["role", "content"]),
    ("model.request", &["rendered", "template", "sampling"]),
    (
        "model.measurement",
        &[
            "input_tokens",
            "output_tokens",
            "model",
            "weights_hash",
            "engine.backend",
            "engine.build.ggml_version",
            "engine.build.ggml_commit",
        ],
    ),
    ("model.output", &["capacity"]),
    ("flush", &["resident_before", "resident_after"]),
    (
        "elision",
        &["from", "to", "resident_before", "resident_after"],
    ),
    ("fault", &["case"]),
    ("recall", &["ask", "seated"]),
    ("loop.ask", &["ask"]),
];

crate::state_flow::codec::closed_object! {
struct Opener {
    session: String,
    election: Election,
}
}

crate::state_flow::codec::closed_object! {
struct Election {
    #[allow(dead_code)]
    all_kinds: bool,
    keys: Vec<Elected>,
}
}

crate::state_flow::codec::closed_object! {
struct Elected {
    kind: String,
    paths: Vec<String>,
}
}

crate::state_flow::codec::closed_object! {
struct Line {
    envelope: Envelope,
    pairs: Pairs,
}
}

crate::state_flow::codec::closed_object! {
struct Envelope {
    session: String,
    run: String,
    turn: Option<String>,
    kind: String,
    sequence: String,
}
}

crate::state_flow::codec::closed_object! {
struct Seal {}
}

/// The pairs in the order the line spells them, each value raw.
struct Pairs(Vec<(String, String)>);

impl<'de> Deserialize<'de> for Pairs {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Each;
        impl<'de> Visitor<'de> for Each {
            type Value = Pairs;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("an object of pairs")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Pairs, A::Error> {
                let mut pairs = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, Box<RawValue>>()? {
                    pairs.push((key, String::from(Box::<str>::from(value))));
                }
                Ok(Pairs(pairs))
            }
        }
        deserializer.deserialize_map(Each)
    }
}

/// A stream's lines without their newlines, the last one's required.
fn decode_lines(bytes: &[u8]) -> Result<std::str::Split<'_, char>, StreamFault> {
    let text = std::str::from_utf8(bytes).map_err(|_| StreamFault::Encoding)?;
    let body = text
        .strip_suffix('\n')
        .ok_or_else(|| StreamFault::Stream("the stream does not end with a newline".into()))?;
    Ok(body.split('\n'))
}

/// **Where a line stopped reading, and never what it holds**: the column and
/// the kind of the fault. serde's own text quotes the member or the value that
/// it met, and a stream holds what a person wrote and what a model answered,
/// while this goes to `admin.log`, to `worker.log` and to a page.
fn unread(error: &serde_json::Error) -> String {
    use serde_json::error::Category;
    let kind = match error.classify() {
        Category::Eof => "it ends early",
        Category::Syntax | Category::Io => "it is not JSON",
        Category::Data => "a member is unknown, missing, named twice or of another type",
    };
    format!("{kind}, at column {}", error.column())
}

/// The number of a turn spelled `t-N`, `N` with no sign and no leading zero.
fn turn_number(turn: &str) -> Option<u64> {
    let number: u64 = turn.strip_prefix("t-")?.parse().ok()?;
    (turn == format!("t-{number}")).then_some(number)
}

/// **The stream judged whole** (section 8.21): UTF-8; an opener, events and
/// one seal with nothing after it, each a line of its own; every line under
/// `session`; the opener's election naming what a replay reads; every event of
/// `source.run` but the prompt's; none past the cut, and the cut's turn there
/// with a `model.request`, without which it has nothing to feed.
///
/// It answers the models and the sizes of the context the lines name, for
/// admin to hold to the declaration, and says nothing of whether the record
/// can be replayed: that is the walk's input identity. **A fault names a line,
/// a column and a kind, and no value of the stream.**
pub fn read_replay_stream(
    bytes: &[u8],
    session: &str,
    source: &ReplaySource,
) -> Result<ReplayStream, StreamFault> {
    let fault = |why: String| StreamFault::Stream(why);
    let mut lines = decode_lines(bytes)?;
    let opener: Opener = lines
        .next()
        .ok_or_else(|| fault("the stream holds no opener".into()))
        .and_then(|line| {
            decode_strict(line)
                .map_err(|why| fault(format!("line 1 is no opener: {}", unread(&why))))
        })?;
    if opener.session != session {
        return Err(fault("the opener stands under another session".into()));
    }
    for (kind, paths) in REPLAY_ELECTION {
        for path in *paths {
            let elected =
                opener.election.keys.iter().any(|entry| {
                    entry.kind == *kind && entry.paths.iter().any(|held| held == path)
                });
            if !elected {
                return Err(fault(format!(
                    "the opener's election does not name {path} of {kind}"
                )));
            }
        }
    }
    let seal = lines
        .next_back()
        .ok_or_else(|| fault("the stream holds no seal".into()))?;
    decode_strict::<Seal>(seal).map_err(|_| fault("the last line is no seal".into()))?;

    let mut read = ReplayStream {
        events: Vec::new(),
        turns: 0,
        models: BTreeSet::new(),
        capacities: BTreeSet::new(),
    };
    let mut turns = BTreeSet::new();
    for (index, line) in lines.enumerate() {
        let at = index + 2;
        let Line { envelope, pairs } = decode_strict(line)
            .map_err(|why| fault(format!("line {at} is no event: {}", unread(&why))))?;
        if envelope.session != session {
            return Err(fault(format!("line {at} stands under another session")));
        }
        let event = StreamEvent {
            run: envelope.run,
            turn: envelope.turn,
            kind: envelope.kind,
            sequence: envelope.sequence,
            pairs: pairs.0,
        };
        if event.run != source.run && !event.is_prompt() {
            return Err(fault(format!("line {at} is an event of another run")));
        }
        if let Some(turn) = event.turn.as_deref() {
            let number = turn_number(turn)
                .ok_or_else(|| fault(format!("line {at} names no turn of the form t-N")))?;
            if number > source.through {
                return Err(fault(format!("line {at} is past the cut")));
            }
            if event.kind == "model.request" {
                turns.insert(number);
            }
        }
        match event.kind.as_str() {
            "model.measurement" => {
                let model = event
                    .pair("model")
                    .and_then(|raw| serde_json::from_str(raw).ok())
                    .ok_or_else(|| fault(format!("line {at} names no model")))?;
                read.models.insert(model);
            }
            "model.output" => {
                let capacity = event
                    .pair("capacity")
                    .and_then(|raw| serde_json::from_str(raw).ok())
                    .ok_or_else(|| fault(format!("line {at} names no size of the context")))?;
                read.capacities.insert(capacity);
            }
            _ => {}
        }
        read.events.push(event);
    }
    if !turns.contains(&source.through) {
        return Err(fault(format!(
            "the stream holds no model.request of turn {}, the cut",
            source.through
        )));
    }
    read.turns = turns.len() as u64;
    Ok(read)
}

/// **The session that the stream's own opener names.** A replay alone enters
/// under it. A run that plays on enters under the source's, so its worker reads
/// the first stream's here.
pub fn stream_session(bytes: &[u8]) -> Result<String, StreamFault> {
    let opener = decode_lines(bytes)?.next().unwrap_or_default();
    decode_strict::<Opener>(opener)
        .map(|opener| opener.session)
        .map_err(|why| StreamFault::Stream(format!("line 1 is no opener: {}", unread(&why))))
}

/// The first place where a replayed generation's tokens are not the record's.
/// A side is `None` where its list had already ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenDifference {
    /// Whether it lies in the generation's input or in what was drawn.
    pub in_input: bool,
    pub index: usize,
    pub recorded: Option<u32>,
    pub recomputed: Option<u32>,
}

/// **The one search for that place**, made by the engine's process, which
/// alone can spell a token, and by the coordinator, which closes the replay:
/// the input first, then what was drawn, each as a pair of the record's and
/// the replay's.
pub fn first_difference(
    input: (&[u32], &[u32]),
    output: (&[u32], &[u32]),
) -> Option<TokenDifference> {
    let search = |in_input: bool, (recorded, recomputed): (&[u32], &[u32])| {
        (0..recorded.len().max(recomputed.len()))
            .find(|at| recorded.get(*at) != recomputed.get(*at))
            .map(|index| TokenDifference {
                in_input,
                index,
                recorded: recorded.get(index).copied(),
                recomputed: recomputed.get(index).copied(),
            })
    };
    search(true, input).or_else(|| search(false, output))
}

#[cfg(test)]
mod tests;
