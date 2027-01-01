//! conforms: harness-restoring-open-seats-the-record
//! conforms: harness-session-opens-at-enter
//!
//! The state seam's ask end, per `weaver-coordinator-Spec` section 6: a clone
//! of the standing state channel held on the run beside the tee the enter
//! attaches, the ask written and the answer awaited on the serving thread
//! inside a bound this crate elects. Serialization on the shared channel is
//! the serving thread itself - the tee's feed and this ask both run on it,
//! so no ask can interleave a distillate's octets - and the member's
//! answers are the only traffic that ever flows toward this crate, so
//! whatever the wait reads is the answer, a snapshot-protocol frame owed to
//! a missed save-point leg or a `filtered` answer owed to a missed ask, each
//! dropped by its kind, or malformed.
//!
//! **The open itself is `lifecycle.rs`'s**, which cites `harness-session-
//! opens-at-enter` for the enter's fan-out. This unit holds the ask the open
//! makes of the member, the identity material's one rule over its two sources
//! and the parked ask's bound, and no more of that clause than those.

use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;

/// The bound on the answer wait, per the contract's missing-answer clause:
/// generous against a member whose answer is one pass over its own
/// holdings, and an expiry is the dead peer converted into the same absence
/// a missing leg serves.
pub(crate) const ANSWER_BOUND_MS: u64 = 2_000;

/// **The bound on the snapshot's answer leg**, per `weaver-coordinator-Spec`
/// section 6 on the operator's ruling of 2026-10-08: the member writes the
/// image before it answers, so the leg is waited on for 120 seconds, enough
/// to write a 1 GiB image. **The finished leg has what is left of the same
/// 120 seconds**, and never less than `ANSWER_BOUND_MS`, since the member
/// syncs its room and reads the image back before that answer. The ask leg
/// and the small asks keep `ANSWER_BOUND_MS`; `restored` and the parked asks have their
/// own bounds below.
pub(crate) const SNAPSHOT_ANSWER_BOUND_MS: u64 = 120_000;

/// **The bound on the `restored` answer**, per `weaver-coordinator-Spec` section
/// 6.1 on the operator's ruling of 2026-10-08 on #99 (N1): the member
/// restores the save point admin handed only after the opener reaches it,
/// judging and seating an image of up to the save point's 1 GiB bound, and
/// answers `restored` after that, so the ask is waited on as the snapshot's
/// answer leg is, 120 seconds, and never on the small asks' two.
pub(crate) const RESTORED_ANSWER_BOUND_MS: u64 = 120_000;

/// The bound on an ask that parks at the member until the driver seals,
/// per `weaver-coordinator-state-contract` section 2: the enter's asks under a
/// diagnostic binding wait on a preload the operator runs beside the load,
/// so the bound is the replay ask's generous one and not the two seconds a
/// member answering from holdings at rest takes. A restoring load parks
/// nothing: its save point arrives on a descriptor at the member's start,
/// and its `restored` answer has its own bound above.
pub(crate) const PARKED_ASK_BOUND_MS: u64 = 600_000;

/// The bound on the answer's size, one mebibyte per
/// `weaver-coordinator-state-contract` section 3, the one number both ends
/// hold: the member renders no answer frame past it and this end reads none
/// past it, an answer still unframed past this many octets being not the
/// seam's traffic, so the seam retires rather than growing the turn path's
/// memory on a peer's behavior. **A `Seeding` run spends it at the
/// sender**, per `weaver-coordinator-Spec` section 6.1: a prompt whose identity
/// answer would pass it refuses the enter before `load`, since a prefix the
/// member cannot answer is a prefix the next load cannot seat.
pub(crate) const ANSWER_BOUND_BYTES: usize = 1024 * 1024;

/// The bound on the `replay` answer alone, sixteen mebibytes per
/// `weaver-coordinator-state-contract` section 3, matched by the member's
/// `REPLAY_ANSWER_BOUND`. That answer is a session's elected events whole. Its
/// ask is a diagnostic load's one read, so no turn path's memory grows with it.
pub(crate) const REPLAY_ANSWER_BOUND_BYTES: usize = 16 * 1024 * 1024;

/// **The replay ask's answer**: the session's elected events, or that they
/// pass the bound, with the size and the bound the member named.
#[derive(Debug, Clone, PartialEq)]
pub enum ReplayAnswer {
    Events(Vec<Recalled>),
    PastBound { bytes: u64, bound: u64 },
}

/// What one seeded message costs in the identity answer as the member
/// renders it, per `weaver-coordinator-state-contract` section 2: the message's
/// canonical rendering as the `pairs`, the envelope naming the session, the
/// run, the kind and the sequence, and the frame's own text around the
/// list. **Every member the envelope carries is costed as its canonical
/// rendering**, the names as the JSON strings the member writes, escapes
/// included, so the sum is never under the custodian's count, the variable
/// members exact; the kind and the sequence are fixed ASCII and ride in
/// `ENVELOPE_BYTES` with the envelope's own text, a sequence of up to twenty
/// digits inside it, and `ANSWER_FRAME_BYTES` covers
/// `{"answer":{"identity":{"messages":[]}}}`, its number and the delimiter, each allowed
/// for above so the bound refuses before the seam would and never after
/// (#93 holds the exact measure as a cost with no correctness bearing).
pub(crate) const ANSWER_FRAME_BYTES: usize = 96;
pub(crate) const ENVELOPE_BYTES: usize = 128;

pub(crate) fn identity_entry_cost(rendered_message: usize, session: &str, run: &str) -> usize {
    rendered_message + rendered_name(session) + rendered_name(run) + ENVELOPE_BYTES
}

/// A name's length as the member renders it inside its quotes: the JSON
/// string's escapes counted, the two quotes themselves being the envelope's
/// text.
fn rendered_name(name: &str) -> usize {
    serde_json::to_string(name).map_or(name.len(), |json| json.len() - 2)
}

/// What one `poll` can be armed for, the system call taking milliseconds in
/// a `u16`. **It bounds one poll and never the wait**: a bound past it is
/// served by re-arming against what remains, the deadline check being the
/// only thing that ends the wait, so the replay ask's generous bound is
/// waited out rather than answered `None` at the ceiling by an arithmetic
/// the caller never asked for. Named rather than inlined so a test can
/// lower it and watch the re-arm in milliseconds instead of minutes.
#[cfg(not(test))]
const POLL_CEILING_MS: u16 = u16::MAX;
// Test-only hook kept here (#118): the test value of a ceiling the production wait reads.
#[cfg(test)]
const POLL_CEILING_MS: u16 = 50;

/// The session's shape as the member answered it, per
/// `weaver-coordinator-state-contract` section 2: the runs in the order custody
/// first saw them, each with its held event counts by kind. The counts are
/// organized envelope fact and carry no judgment - what a count means to a
/// turn is the asking loop's business.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionShape {
    pub runs: Vec<RunShape>,
}

/// One run's shape: its reference and its event counts by kind, spelled as
/// the envelope spelled them.
#[derive(Debug, Clone, PartialEq)]
pub struct RunShape {
    pub run: String,
    pub kinds: Vec<(String, u64)>,
}

/// One event off either serving answer, per the contract: the envelope's
/// facts the asking loop composes with, and the elected pairs as custody
/// kept them - the distillate's own shape served back.
///
/// **The run travels beside the turn**, per `diagnostic-replay-loop`
/// section 3, whose walk groups the answer's events by run and turn from
/// their envelopes: two events carrying one turn label in different runs
/// are different events, and a shape that dropped the run would pair them
/// into a generation that never ran. The session does not travel, being
/// constant across any answer by the contract's session-bounded clause and
/// already held by the asker that declared it.
#[derive(Debug, Clone, PartialEq)]
pub struct Recalled {
    pub kind: String,
    pub run: String,
    pub turn: Option<String>,
    pub sequence: String,
    pub pairs: Vec<(String, String)>,
}

/// **The `read` answer**, per the contract's eighth ask of 2026-12-03: the
/// newest value the session holds under the key, **carried as the raw JSON the
/// member served** and never parsed into `serde_json`'s value, which sorts an
/// object's members, so the loop reads back the bytes it wrote
/// (`weaver-coordinator-Spec` section 6), with `written`, the write the member
/// chose (#751's state half, the operator's ruling of 2026-12-09); or that the
/// session holds none.
#[derive(Debug, Clone)]
pub enum ReadAnswer {
    Found {
        value: Box<serde_json::value::RawValue>,
        written: weaver_trace::Written,
    },
    Absent,
}

/// **The `query` answer's bound**, 65280 bytes of its value's spelling, the
/// state member's `QUERY_ANSWER_BOUND` (`weaver-coordinator-loop-contract`
/// section 2.2). The harness links no organ, so the number is written here,
/// and a value past it is malformed.
pub const QUERY_ANSWER_BOUND: usize = 65_280;

/// **The `query` answer**, per the contract's ninth ask of 2026-12-12: the
/// member's refusal by its reason, or the value `{"columns":[...],"rows":
/// [...],"more":B}` **carried as the raw JSON the member served**, with the
/// answer's mark where the member named one (`weaver-state-Spec` section 4).
#[derive(Debug, Clone)]
pub enum QueryAnswer {
    Refused(&'static str),
    Answered {
        value: Box<serde_json::value::RawValue>,
        origin: Option<AnswerOrigin>,
    },
}

/// **A named query's answer's mark**, as the member spells it
/// (`weaver-state-Spec` section 4): the record's six origins and `filter`, the
/// mark of a row a trace filter rule copied (`state-management-spec-16`
/// TF-ROW), which no record carries. It has a type of its own so a `filter`
/// answer never passes for one of the six before [`AnswerOrigin::recorded`]
/// says which the record names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerOrigin {
    /// One of the six a record carries.
    Held(weaver_trace::Origin),
    /// `filter`: it follows its query's `translate_returns` switch as one
    /// marked `external` does (`state-management-spec-15` VB-ORIGIN, rule 4).
    Filter,
}

impl AnswerOrigin {
    fn parse(spelled: &str) -> Option<AnswerOrigin> {
        use weaver_trace::Origin;
        Some(AnswerOrigin::Held(match spelled {
            "external" => Origin::External,
            "filter" => return Some(AnswerOrigin::Filter),
            "tool" => Origin::Tool,
            "model" => Origin::Model,
            "loop" => Origin::Loop,
            "runtime" => Origin::Runtime,
            "operator" => Origin::Operator,
            _ => return None,
        }))
    }

    /// **The mark the query's `loop.ask` records**: its own, or `external`
    /// for `filter`, the next mark toward the least trusted
    /// (`weaver-trace-Spec` section 3), so a replay of the record never trusts
    /// the answer more than the run did.
    pub fn recorded(self) -> weaver_trace::Origin {
        match self {
            AnswerOrigin::Held(origin) => origin,
            AnswerOrigin::Filter => weaver_trace::Origin::External,
        }
    }
}

/// **The outcomes one `filtered` answer may hold**, the state member's
/// `FILTER_OUTCOME_BOUND` (`state-management-spec-16` TF-BOUND). The harness
/// links no organ, so the number is written here, and an answer past it is
/// malformed.
pub const FILTER_OUTCOME_BOUND: usize = 1024;

/// **The `filtered` ask's frame**, one line with its line feed, per the
/// contract's twelfth ask of 2026-12-17:
/// `{"ask":"filtered","run":R,"ordinal":K,"acknowledged":A}`. `ordinal` is the
/// harness's ask ordinal in the run, from 1, which the answer echoes, and
/// `acknowledged` the highest outcome number the harness has recorded, a
/// recorded gap's last included, 0 for none: the member drops what it names.
pub fn filtered_ask(run: &str, ordinal: u64, acknowledged: u64) -> String {
    format!(
        "{{\"ask\":\"filtered\",\"run\":{},\"ordinal\":{ordinal},\"acknowledged\":{acknowledged}}}\n",
        serde_json::json!(run)
    )
}

/// The `behind` ask's line, per `weaver-coordinator-state-contract` section 2:
/// `ordinal` is this seam's number of the ask, from 1, which the answer echoes.
pub fn behind_ask(ordinal: u64) -> String {
    format!("{{\"ask\":\"behind\",\"ordinal\":{ordinal}}}\n")
}

/// **Parse the `behind` answer's line**: `{"answer":{"behind":{"ordinal":K}}}`,
/// with `changes` where the member keeps a changes file. Anything else is no
/// answer of that ask.
pub fn parse_behind_answer(line: &str) -> Option<(u64, Option<weaver_types::ChangesWaiting>)> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Frame {
        answer: Answer,
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answer {
        behind: Body,
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Body {
        ordinal: u64,
        #[serde(default)]
        changes: Option<weaver_types::ChangesWaiting>,
    }
    let body = serde_json::from_str::<Frame>(line).ok()?.answer.behind;
    Some((body.ordinal, body.changes))
}

/// **What a line that carries an ask's number answers**, in words for the
/// journal: such a line is never another ask's answer, so one that comes late
/// is dropped and said. `None` where the line carries no such number.
fn numbered_answer(line: &str) -> Option<String> {
    if let Some((carried, _)) = weaver_types::ask_ordinal::split_ordinal(line) {
        Some(format!("the answer to ask {carried}"))
    } else if let Some(carried) = protocol_ordinal(line) {
        Some(format!("a snapshot-protocol answer carrying ask {carried}"))
    } else if let Some(answer) = FilteredAnswer::parse(line) {
        Some(format!("a filtered answer carrying ask {}", answer.ordinal))
    } else {
        parse_behind_answer(line)
            .map(|(carried, _)| format!("a behind answer carrying ask {carried}"))
    }
}

/// **The `filtered` answer**, per the contract's twelfth ask of 2026-12-17
/// (`state-management-spec-16` TF-RECORD): what the operator's rules landed
/// and refused, as the state member holds it. The outcomes and the gap are the
/// record's own types, so a `state.filtered` is authored from them as they
/// stand (`weaver-trace-Spec` section 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilteredAnswer {
    /// The ordinal of the ask this answers. One that is not the ask's is a
    /// late answer to an earlier ask, which its reader drops.
    pub ordinal: u64,
    /// The highest sequence the member had landed in the run, `None` where it
    /// had landed no line of the run the ask named.
    pub through: Option<weaver_trace::Sequence>,
    /// Every outcome the member still holds, in number order: those an
    /// earlier answer named and no ask has acknowledged come again.
    pub outcomes: Vec<weaver_trace::RuleOutcome>,
    /// The outcomes the member could not hold, one contiguous run of numbers.
    /// A gap no ask has acknowledged whole comes again, and may have grown.
    pub gap: Option<weaver_trace::RuleGap>,
}

impl FilteredAnswer {
    /// **Parse the answer's line**:
    /// `{"answer":{"filtered":{"ordinal":K,"through":S,"outcomes":[...],"gap":{...}}}}`
    /// and nothing else, every number a JSON number. `through` and `gap` may
    /// be absent and are never `null`. An outcome holds exactly one of `row`
    /// and `refused`, `refused` one of the five reasons, and the numbers rise
    /// from 1. A gap's counts sum to its range. Anything else is malformed and
    /// answers nothing.
    pub fn parse(line: &str) -> Option<FilteredAnswer> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Frame {
            answer: Answer,
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Answer {
            filtered: Body,
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Body {
            ordinal: u64,
            #[serde(default, deserialize_with = "present")]
            through: Option<u64>,
            outcomes: Vec<Outcome>,
            #[serde(default, deserialize_with = "present")]
            gap: Option<Gap>,
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Outcome {
            n: u64,
            sequence: u64,
            rule: String,
            #[serde(default, deserialize_with = "present")]
            row: Option<i64>,
            #[serde(default, deserialize_with = "present")]
            refused: Option<String>,
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Gap {
            from_n: u64,
            through_n: u64,
            from_sequence: u64,
            through_sequence: u64,
            landed: u64,
            refused: u64,
        }
        /// A member present is read as its type, so a `null` one is
        /// malformed: serde's own `Option` would read it as absent.
        fn present<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de>>(
            member: D,
        ) -> Result<Option<T>, D::Error> {
            T::deserialize(member).map(Some)
        }
        use weaver_trace::{RuleGap, RuleOutcome, RuleRefusal, RuleResult, Sequence};
        let frame: Frame = serde_json::from_str(line).ok()?;
        let body = frame.answer.filtered;
        if body.outcomes.len() > FILTER_OUTCOME_BOUND {
            return None;
        }
        let mut last = 0;
        let mut outcomes = Vec::with_capacity(body.outcomes.len());
        for outcome in body.outcomes {
            if outcome.n <= last {
                return None;
            }
            last = outcome.n;
            let result = match (outcome.row, outcome.refused.as_deref()) {
                (Some(row), None) => RuleResult::Row(row),
                (None, Some(reason)) => RuleResult::Refused(match reason {
                    "type-mismatch" => RuleRefusal::TypeMismatch,
                    "missing-member" => RuleRefusal::MissingMember,
                    "row-too-large" => RuleRefusal::RowTooLarge,
                    "tables-full" => RuleRefusal::TablesFull,
                    "landing-refused" => RuleRefusal::LandingRefused,
                    _ => return None,
                }),
                _ => return None,
            };
            outcomes.push(RuleOutcome {
                n: outcome.n,
                sequence: Sequence(outcome.sequence),
                rule: outcome.rule,
                result,
            });
        }
        let gap = match body.gap {
            None => None,
            Some(gap) => {
                let named = gap.landed.checked_add(gap.refused)?;
                let range = gap.through_n.checked_sub(gap.from_n)?.checked_add(1)?;
                if gap.from_n == 0 || named != range {
                    return None;
                }
                Some(RuleGap {
                    from_n: gap.from_n,
                    through_n: gap.through_n,
                    from_sequence: Sequence(gap.from_sequence),
                    through_sequence: Sequence(gap.through_sequence),
                    landed: gap.landed,
                    refused: gap.refused,
                })
            }
        };
        Some(FilteredAnswer {
            ordinal: body.ordinal,
            through: body.through.map(Sequence),
            outcomes,
            gap,
        })
    }
}

/// A save point's stamp as the member answers it, per
/// `weaver-coordinator-state-contract` section 2: the save point's digest, and
/// the trace position it covers, the run and sequence of the last distillate
/// it holds and the last turn that run holds in it. The four members the
/// enter compares with its lineage, and the load event names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavePointStamp {
    pub digest: String,
    pub run: String,
    pub sequence: u64,
    pub turn: u64,
    /// The sha256 of the list of the agent's files that the save point names
    /// (`weaver-shell-con-Spec` section 11), none where it names none.
    pub files: Option<String>,
}

/// The `snapshot` answer: the name the member wrote the save point under in
/// its own room, and its stamp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavePointTaken {
    pub name: String,
    pub stamp: SavePointStamp,
}

/// The `restored` answer, per the contract's `restored` ask: the stamp of the
/// save point the load restored, nothing where the member stood empty, or a
/// refusal naming its reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoredAnswer {
    Lineage(SavePointStamp),
    Empty,
    Refused(String),
}

/// **The queries held as rows, as the member's `restored` answer names them**
/// (`weaver-coordinator-state-contract` section 2): each one as the load event
/// names it, or the name of the first row that does not prove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowQueries {
    Proved(Vec<weaver_trace::QueryIdentity>),
    Refused(String),
}

/// **The lines of an earlier run that a load which plays on hands its state
/// member** (`weaver-coordinator-state-contract` section 2, `landing`): each as
/// the tee spells it, with its newline, and how many they are.
#[derive(Debug)]
pub(crate) struct HandedLines {
    text: String,
    pub(crate) count: u64,
}

impl HandedLines {
    /// The lines between the opener and the seal of the state's stream, which
    /// has judged whole and holds `count` of them.
    pub(crate) fn of(stream: &[u8], count: u64) -> HandedLines {
        let text = String::from_utf8_lossy(stream);
        let body = text.split_once('\n').map_or("", |(_, rest)| rest);
        let end = body
            .strip_suffix('\n')
            .and_then(|body| body.rfind('\n'))
            .map_or(0, |at| at + 1);
        HandedLines {
            text: body[..end].to_owned(),
            count,
        }
    }

    #[cfg(test)]
    pub(crate) fn text(&self) -> &str {
        &self.text
    }
}

/// The harness's end of the serve direction: the ask, the bounded wait, and
/// the parse. Held on the run, granted to the seat, mintable nowhere else.
pub struct StateSeam {
    channel: UnixStream,
    /// The serve direction retires where the member is gone, a write did not
    /// go whole, or a line is no answer of the seam's. The ingest direction
    /// is the tee's and is unaffected. **An answer that is late retires
    /// nothing** (#1120): every answer carries the number of its ask, which a
    /// late one is told by, so the seam stays alive and settles instead,
    /// below.
    dead: bool,
    /// An ask missed its bound with the member alive: whatever the member sends late, a whole line or part of one,
    /// is owed to no ask, so the next ask drains it before it is sent, per
    /// `weaver-coordinator-Spec` section 6, and the retry's answer is read as
    /// the retry's. A frame landing after the drain is dropped by the wait:
    /// by its number, or by its kind where its number counts asks of another.
    unsettled: bool,
    /// The last ask missed its bound, and nothing else was wrong.
    late: bool,
    /// The channel closed or failed, or a line passed the bound.
    broken: bool,
    /// The number of the last ask that carries it as the frame's last member.
    asks: u64,
    /// **The last replay that nobody answered in time, by its ask's number.** Its
    /// answer may still come, and up to [`REPLAY_ANSWER_BOUND_BYTES`], so until
    /// a later ask is answered a longer line is read to that size and dropped.
    replay_owed: Option<u64>,
    /// **The drain ended inside a line** (#140): the rest of that late frame
    /// is still owed to no ask, so the next line read is discarded where it
    /// is that rest, and the retry's answer is never read behind a suffix
    /// that would miss it. A line that parses whole is no rest: every frame
    /// is one JSON object on one line, and a proper suffix of an object's
    /// text either ends inside a string (it began inside one, and the quotes
    /// after it are odd in number) or ends on a closer it never opened, so
    /// the part drained was never finished and the line is the next answer.
    /// Were a line to parse here anyway, it is judged as any line: a
    /// snapshot-protocol frame of another ask is dropped by its number or
    /// kind, and anything else misses the ask it lands in, never passing as
    /// an answer the member did not send.
    discarding: bool,
    /// **The next snapshot ask's ordinal**, per residency from 1 (Codex on
    /// #94, round 10): the ask carries it, the member echoes it on the answer
    /// and the finished answer, and an answer carrying another number is a
    /// late one and is dropped by its number rather than by timing, so a
    /// slow member's answer to the ask before never passes as the retry's.
    snapshot_ordinal: u64,
    /// Bytes read past the last answered line, kept for the next await: an
    /// answer that arrived in the same read as the one before it is the next
    /// exchange's, never dropped, which the four-leg save point of A3.2
    /// depends on where the member answers ahead.
    residual: Vec<u8>,
    /// The snapshot answer leg's bound, `SNAPSHOT_ANSWER_BOUND_MS` on every
    /// seam the crate builds; a test that needs the leg to miss shortens it
    /// rather than waiting two minutes out.
    pub(crate) snapshot_answer_bound_ms: u64,
    /// The `restored` ask's bound, `RESTORED_ANSWER_BOUND_MS` on every seam
    /// the crate builds; a test that needs it to miss shortens it.
    restored_answer_bound_ms: u64,
    /// The `filtered` ask's bound, `ANSWER_BOUND_MS` on every seam the crate
    /// builds; a test that needs it to miss shortens it.
    pub(crate) filtered_answer_bound_ms: u64,
    /// What the last `restored` answer said of the queries held as rows, or
    /// none where the laid schema declares no `queries`.
    pub(crate) row_queries: Option<RowQueries>,
    /// How many `behind` asks this seam has sent.
    behind_asked: u64,
    /// What the load landed from the member's changes file, from the
    /// `restored` answer; none where nothing did.
    pub(crate) landed: Option<weaver_trace::LandedChanges>,
    /// The last answer that did not fit, until [`Self::take_past_bound`].
    past_bound: Option<PastBound>,
    /// The last ask whose bound passed, until [`Self::take_unanswered`].
    unanswered: Option<Unanswered>,
    /// Set where an ask was cut, and read by the tee, which writes on the same
    /// channel (#730).
    cut: weaver_trace::CutMark,
    /// The name of the last ask sent, which its answer carries.
    asked: String,
}

/// An answer that did not fit in one frame: the ask, and its size and the bound
/// in octets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PastBound {
    pub(crate) ask: String,
    pub(crate) bytes: u64,
    pub(crate) bound: u64,
}

/// An ask whose bound passed with the channel whole, and how long it was waited
/// for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unanswered {
    pub(crate) ask: String,
    pub(crate) waited_ms: u64,
}

/// A recall's answer: the events, and what was left out for its size.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RecallAnswer {
    pub(crate) events: Vec<Recalled>,
    pub(crate) omitted: Option<weaver_trace::RecallOmitted>,
}

impl StateSeam {
    /// An ask that got no answer. **The seam retires unless the member said
    /// that the answer does not fit, or is only late**: that member lives.
    fn missed(&mut self) {
        self.dead = self.past_bound.is_none() && !self.late;
    }

    /// The answer that did not fit, once, for the record.
    pub(crate) fn take_past_bound(&mut self) -> Option<PastBound> {
        self.past_bound.take()
    }

    /// The ask that nobody answered in time, once, for the record.
    pub(crate) fn take_unanswered(&mut self) -> Option<Unanswered> {
        self.unanswered.take()
    }

    /// Enter gives this owner the serving tee's channel clone or the whole
    /// Diagnostic channel. This constructor establishes nonblocking mode.
    pub(crate) fn new(channel: UnixStream) -> StateSeam {
        // A Diagnostic run has no tee to set the shared file description's
        // mode. Every ask owner must establish its own nonblocking writes and
        // reads before a syscall can escape the caller's answer bound.
        let dead = channel.set_nonblocking(true).is_err();
        StateSeam {
            channel,
            dead,
            unsettled: false,
            late: false,
            broken: false,
            asks: 0,
            replay_owed: None,
            discarding: false,
            snapshot_ordinal: 1,
            residual: Vec::new(),
            snapshot_answer_bound_ms: SNAPSHOT_ANSWER_BOUND_MS,
            restored_answer_bound_ms: RESTORED_ANSWER_BOUND_MS,
            filtered_answer_bound_ms: ANSWER_BOUND_MS,
            row_queries: None,
            behind_asked: 0,
            landed: None,
            past_bound: None,
            unanswered: None,
            cut: weaver_trace::CutMark::default(),
            asked: String::new(),
        }
    }

    /// The mark that the tee beside this seam reads.
    pub(crate) fn cut_mark(&self) -> weaver_trace::CutMark {
        self.cut.clone()
    }

    /// The Diagnostic opener uses the same immediate-write rule as later asks.
    /// A partial or refused write closes this sole end and grants no ask owner.
    pub(crate) fn open_diagnostic(channel: UnixStream, opener: &[u8]) -> Option<Self> {
        let mut seam = Self::new(channel);
        if seam.dead || !seam.send(opener) {
            return None;
        }
        Some(seam)
    }

    /// Whether the member's end is closed.
    pub(crate) fn hung_up(&self) -> bool {
        use std::os::fd::AsFd;
        crate::lifecycle::hung_up(self.channel.as_fd())
    }

    /// Whether the seam has retired on a failure, the member found dead.
    pub(crate) fn dead(&self) -> bool {
        self.dead
    }

    /// The shape ask: write the frame, await the answer inside the bound,
    /// parse. `None` is the contract's dead peer at the seat, whether the
    /// leg is down, the write refused, the bound expired, or the answer
    /// malformed, converted into the same absence a missing leg serves.
    /// The serve direction retires on it, here and at every ask, but where the
    /// answer is only late or too large ([`Self::missed`]).
    pub(crate) fn ask_shape(&mut self) -> Option<SessionShape> {
        if self.dead {
            return None;
        }
        let answered = self.exchange();
        if answered.is_none() {
            self.missed();
        }
        answered
    }

    fn exchange(&mut self) -> Option<SessionShape> {
        if !self.send_numbered("{\"ask\":{\"shape\":{}}}") {
            return None;
        }
        self.await_answer(ANSWER_BOUND_MS, parse_shape_answer)
    }

    /// The boundary as the store states it, per the contract's `grants` ask
    /// of 2026-09-04: asked at the enter and the leave by the seat itself,
    /// never granted to a loop, and missing on the same three grounds as
    /// every other ask.
    pub(crate) fn ask_grants(&mut self) -> Option<Vec<String>> {
        if self.dead {
            return None;
        }
        let answered = self.grants_exchange();
        if answered.is_none() {
            self.missed();
        }
        answered
    }

    fn grants_exchange(&mut self) -> Option<Vec<String>> {
        if !self.send_numbered("{\"ask\":{\"grants\":{}}}") {
            return None;
        }
        self.await_answer(ANSWER_BOUND_MS, parse_grants_answer)
    }

    /// The session's seated prefix as custody holds it, per the contract's
    /// `identity` ask of 2026-09-04: asked once at the enter before the
    /// decode open, inside the caller's bound, the parked one where the
    /// member's door stands per the contract's parking clause. An empty
    /// answer is an answer, the first load, and a miss is the one the enter
    /// does not convert.
    pub(crate) fn ask_identity_within(&mut self, bound_ms: u64) -> Option<Vec<Recalled>> {
        self.ask_identity_managed(bound_ms, &mut Self::readable_until)
    }

    /// The setup owner hears management while this same seam retains a
    /// partial identity line and its original parked-ask deadline.
    pub(crate) fn ask_identity_managed(
        &mut self,
        bound_ms: u64,
        wait: &mut dyn FnMut(std::os::fd::BorrowedFd<'_>, std::time::Instant) -> bool,
    ) -> Option<Vec<Recalled>> {
        if self.dead {
            return None;
        }
        let answered = if self.send_numbered("{\"ask\":{\"identity\":{}}}") {
            self.await_answer_managed(bound_ms, ANSWER_BOUND_BYTES, parse_identity_answer, wait)
        } else {
            None
        };
        if answered.is_none() {
            self.missed();
        }
        answered
    }

    /// The recall ask, per the contract: the conversation as custody holds
    /// it, bounded to the most recent turns where a bound is given. The
    /// same one-strike economics as the shape ask, for the same
    /// mis-attribution reason.
    pub(crate) fn ask_recall(&mut self, last_turns: Option<u64>) -> Option<RecallAnswer> {
        self.ask_recall_within(last_turns, ANSWER_BOUND_MS)
    }

    /// **The `read` ask**, per the contract's eighth ask of 2026-12-03: the
    /// newest value written under `key` in the declared session, awaited
    /// inside the harness's two seconds. `None` is the contract's dead peer,
    /// the leg down, the write refused, the bound expired or the answer
    /// malformed, converted into the absence the shape ask serves, and the
    /// serve direction retires on it as on every small ask. Written on the
    /// serving thread, behind every distillate the tee fed before it, so a
    /// write the member landed before the ask is in its view.
    pub(crate) fn ask_read(&mut self, key: &str) -> Option<ReadAnswer> {
        if self.dead {
            return None;
        }
        let answered = self.read_exchange(key);
        if answered.is_none() {
            self.missed();
        }
        answered
    }

    fn read_exchange(&mut self, key: &str) -> Option<ReadAnswer> {
        let frame = serde_json::json!({"ask": {"read": {"key": key}}}).to_string();
        if !self.send_numbered(&frame) {
            return None;
        }
        self.await_answer(ANSWER_BOUND_MS, parse_read_answer)
    }

    /// **The `query` ask**, per the contract's ninth ask of 2026-12-12: a
    /// named query of the laid schema run by the member, `params` the object
    /// the relay judged and spelled, awaited inside the harness's two
    /// seconds. `None` is the contract's dead peer, as for `read`: the leg
    /// down, the bound expired or the answer malformed, and the serve
    /// direction retires on it. A refusal is an answer and retires nothing.
    pub(crate) fn ask_query(
        &mut self,
        name: &str,
        params: &serde_json::value::RawValue,
    ) -> Option<QueryAnswer> {
        if self.dead {
            return None;
        }
        let answered = self.query_exchange(name, params);
        if answered.is_none() {
            self.missed();
        }
        answered
    }

    fn query_exchange(
        &mut self,
        name: &str,
        params: &serde_json::value::RawValue,
    ) -> Option<QueryAnswer> {
        let frame = format!(
            "{{\"ask\":\"query\",\"name\":{},\"params\":{}}}",
            weaver_types::write_grammar::quoted(name),
            params.get()
        );
        if !self.send_numbered(&frame) {
            return None;
        }
        self.await_answer(ANSWER_BOUND_MS, parse_query_answer)
    }

    /// **The `prepare` ask**, per the contract's ask of 2026-12-29: what an
    /// append or a write of the laid schema would do with `values`, judged by
    /// the member before any record of it stands. `None` is the contract's dead
    /// peer, as for `query`; a refusal is an answer and retires nothing.
    pub(crate) fn ask_prepare(
        &mut self,
        name: &str,
        values: &str,
    ) -> Option<crate::state_change::PrepareAnswer> {
        let frame = format!(
            "{{\"ask\":\"prepare\",\"name\":{},\"values\":{values}}}",
            weaver_types::write_grammar::quoted(name),
        );
        self.small_ask(&frame, crate::state_change::parse_prepare_answer)
    }

    /// **The `append` ask**, per the contract's ask of 2026-12-16: whether the
    /// change recorded at `run` and `sequence` landed. `None` is the dead peer,
    /// so the row may stand.
    pub(crate) fn ask_append(&mut self, run: &str, sequence: u64) -> Option<bool> {
        let frame = format!(
            "{{\"ask\":\"append\",\"run\":{},\"sequence\":{sequence}}}",
            weaver_types::write_grammar::quoted(run),
        );
        self.small_ask(&frame, crate::state_change::parse_append_answer)
    }

    /// One ask and its answer inside the harness's two seconds. A miss retires
    /// the serve direction, but for [`Self::missed`]'s one case.
    fn small_ask<T>(&mut self, frame: &str, parse: fn(&str) -> Option<T>) -> Option<T> {
        if self.dead {
            return None;
        }
        let answered = if self.send_numbered(frame) {
            self.await_answer(ANSWER_BOUND_MS, parse)
        } else {
            None
        };
        if answered.is_none() {
            self.missed();
        }
        answered
    }

    /// **The `filtered` ask**, per the contract's twelfth ask of 2026-12-17:
    /// what the operator's rules did, `ordinal` this ask's number in the run
    /// and `acknowledged` the highest outcome number recorded. `None` is the
    /// ask missed, which the caller records.
    ///
    /// **A miss retires nothing** (`weaver-coordinator-Spec` section 4): an answer
    /// carrying another ordinal is a late one, dropped and said, and the wait
    /// goes on inside the one bound, so the next ask reads its own answer. A
    /// write that does not send is the dead peer, and so is a line that is no
    /// answer of a numbered ask.
    pub(crate) fn ask_filtered(
        &mut self,
        run: &str,
        ordinal: u64,
        acknowledged: u64,
    ) -> Option<FilteredAnswer> {
        self.numbered_ask(
            &filtered_ask(run, ordinal, acknowledged),
            ordinal,
            self.filtered_answer_bound_ms,
            |line| FilteredAnswer::parse(line).map(|answer| (answer.ordinal, answer)),
        )
    }

    /// **The `behind` ask**: how far behind the drive is in writing state's
    /// changes. `None` is the ask missed or a member that keeps no changes
    /// file, and neither is told as a figure. A miss retires nothing, as a
    /// missed `filtered` ask does.
    pub(crate) fn ask_behind(&mut self) -> Option<weaver_types::ChangesWaiting> {
        self.behind_asked += 1;
        let ordinal = self.behind_asked;
        self.numbered_ask(
            &behind_ask(ordinal),
            ordinal,
            ANSWER_BOUND_MS,
            parse_behind_answer,
        )?
    }

    /// One numbered ask and its answer, whose miss retires nothing.
    fn numbered_ask<T>(
        &mut self,
        frame: &str,
        ordinal: u64,
        bound_ms: u64,
        parse: fn(&str) -> Option<(u64, T)>,
    ) -> Option<T> {
        if self.dead {
            return None;
        }
        if !self.send(frame.as_bytes()) {
            self.dead = true;
            return None;
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(bound_ms);
        loop {
            let Some(line) = self.await_line_until(deadline) else {
                self.unsettled = true;
                return None;
            };
            if let Some((carried, answer)) = parse(&line)
                && carried == ordinal
            {
                return Some(answer);
            }
            let Some(late) = numbered_answer(&line) else {
                self.past_bound = past_bound(&line, &self.asked);
                self.missed();
                return None;
            };
            eprintln!(
                "weaver-coordinator: the state seam dropped {late} while waiting for ask {ordinal}, a late answer to a missed ask"
            );
        }
    }

    /// **An earlier run's lines, announced and sent**, after the opener and
    /// before the `restored` ask, whose answer says what came of them. Whether
    /// every byte was taken: the member reads as it lands them, so the send
    /// waits for room, each wait within the `restored` ask's bound. One that
    /// misses it retires the seam, as a missed ask does.
    pub(crate) fn hand(&mut self, lines: &HandedLines) -> bool {
        use nix::poll::{PollFd, PollFlags, poll};
        let opening = format!("{{\"landing\":{{\"count\":{}}}}}\n", lines.count);
        for mut bytes in [opening.as_bytes(), lines.text.as_bytes()] {
            while !bytes.is_empty() && !self.dead {
                match self.channel.write(bytes) {
                    Ok(written) if written > 0 => bytes = &bytes[written..],
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        let until = std::time::Instant::now()
                            + std::time::Duration::from_millis(self.restored_answer_bound_ms);
                        let wait = crate::lifecycle::poll_timeout_until(Some(until));
                        let mut fds = [PollFd::new(self.channel.as_fd(), PollFlags::POLLOUT)];
                        self.dead = !matches!(
                            poll(&mut fds, wait),
                            Err(nix::errno::Errno::EINTR) | Ok(1..)
                        );
                    }
                    _ => self.dead = true,
                }
            }
        }
        !self.dead
    }

    /// The `restored` ask, per the contract's `restored` ask of 2026-10-02: what
    /// the load restored, asked at every serving enter after the opener and
    /// before `load` is authored. A miss is `None`, the one ask beside the
    /// diagnostic identity's that the dead-peer clause does not convert: the
    /// enter refuses on it.
    pub(crate) fn ask_restored(&mut self) -> Option<RestoredAnswer> {
        if self.dead {
            return None;
        }
        let Some((answered, queries, landed)) = self.restored_exchange() else {
            self.missed();
            return None;
        };
        self.row_queries = queries;
        self.landed = landed;
        Some(answered)
    }

    fn restored_exchange(&mut self) -> Option<Restored> {
        if !self.send_numbered("{\"ask\":{\"restored\":{}}}") {
            return None;
        }
        self.await_answer(self.restored_answer_bound_ms, parse_restored_answer)
    }

    /// **The `snapshot` ask's four legs**, per the contract's sixth ask of
    /// 2026-10-02 as amended on the operator's ruling of 2026-10-06 on #1
    /// (A3.0 item 4): the ask, the answer naming the finished name the part
    /// will take and its stamp, this end's `acknowledge` of the digest, and
    /// the member's `finished` answer, on which the caller authors the
    /// `save_point` event. Sent at every serving leave before `unload`, and
    /// on the operator's demand. **A missed leg names itself**, since the
    /// leave does not complete without its save point and the operator reads
    /// which leg missed: the member dead before the ask, the answer, or the
    /// `finished` answer; the write's own failure reaches this end as the
    /// answer missing, the member answering nothing for it. **A missed
    /// answer or finished leg retires nothing** (Codex on #94, round 4):
    /// the member is alive and the operator retries, per the Spec, so the
    /// seam marks itself unsettled and the next ask drains what arrived
    /// late before it is sent; a late frame landing after that drain is
    /// dropped by its number at a snapshot ask and by its kind at every
    /// other. **The answer leg waits `SNAPSHOT_ANSWER_BOUND_MS`**, the
    /// image being written before it, and the finished leg what is left of
    /// it, never less than the small asks' bound: the two together wait no
    /// longer than one, which is what admin's bound on a leave counts. A write
    /// that does not send is the dead peer as every send failure is. **The ask names the list of the agent's files**,
    /// `files`, and an answer that names another misses the answer leg with
    /// nothing acknowledged, so no save point is published that ties the
    /// state to files of another moment.
    pub(crate) fn ask_snapshot(
        &mut self,
        files: Option<&str>,
    ) -> Result<SavePointTaken, weaver_types::SavePointLeg> {
        use weaver_types::SavePointLeg;
        if self.dead {
            return Err(SavePointLeg::MemberDead);
        }
        let ordinal = self.snapshot_ordinal;
        self.snapshot_ordinal += 1;
        let ask = format!(
            "{}\n",
            serde_json::json!({"ask": {"snapshot": {"ask": ordinal, "files": files}}})
        );
        if !self.send(ask.as_bytes()) {
            self.dead = true;
            return Err(SavePointLeg::MemberDead);
        }
        // **An answer is read by its number**: one carrying another ordinal
        // is a late answer to an ask before, dropped and said, and the wait
        // goes on inside the one bound; a line that is no snapshot answer at
        // all misses the leg as before. The leg is the image's write, so it
        // has its own bound.
        let deadline = std::time::Instant::now()
            + std::time::Duration::from_millis(self.snapshot_answer_bound_ms);
        let Some(answered) = self.await_numbered(deadline, ordinal, parse_snapshot_answer) else {
            self.unsettled = true;
            return Err(SavePointLeg::Answer);
        };
        if answered.stamp.files.as_deref() != files {
            eprintln!(
                "weaver-coordinator: the state member's snapshot names the files {:?} where the ask named {files:?}",
                answered.stamp.files
            );
            self.unsettled = true;
            return Err(SavePointLeg::Answer);
        }
        let acknowledge = format!(
            "{}\n",
            serde_json::json!({"acknowledge": {"snapshot": {"ask": ordinal, "digest": answered.stamp.digest}}})
        );
        if !self.send(acknowledge.as_bytes()) {
            self.dead = true;
            return Err(SavePointLeg::MemberDead);
        }
        let deadline = deadline
            .max(std::time::Instant::now() + std::time::Duration::from_millis(ANSWER_BOUND_MS));
        let Some(finished) = self.await_numbered(deadline, ordinal, parse_finished_answer) else {
            self.unsettled = true;
            return Err(SavePointLeg::Finished);
        };
        if finished != answered.name {
            self.unsettled = true;
            return Err(SavePointLeg::Finished);
        }
        Ok(answered)
    }

    /// The recall ask inside a caller's bound, the parked one at the enter
    /// of a restoring load, per the contract's parking clause.
    pub(crate) fn ask_recall_within(
        &mut self,
        last_turns: Option<u64>,
        bound_ms: u64,
    ) -> Option<RecallAnswer> {
        if self.dead {
            return None;
        }
        let answered = self.recall_exchange(last_turns, bound_ms);
        if answered.is_none() {
            self.missed();
        }
        answered
    }

    /// The replay ask, per the contract and `weaver-coordinator-Spec` section
    /// 6's 2026-08-24 clause: the session's elected events whole, in
    /// landing order, as the member answered them. **The bound is the
    /// caller's to pass**, because the replay ask is the one whose answer
    /// lawfully waits, parked at an open preload until the seal, and only
    /// the asking loop knows how long a preload is worth waiting on. The
    /// same one-strike economics as the other asks: a bound that expires
    /// retires the serve direction, a late answer otherwise reading as the
    /// next ask's.
    pub(crate) fn ask_replay(&mut self, bound_ms: u64) -> Option<ReplayAnswer> {
        self.ask_replay_managed(bound_ms, &mut Self::readable_until)
    }

    /// Retain the same parked replay ask while the entered owner services
    /// management. A cancelled wait retires this direction as any other miss.
    pub(crate) fn ask_replay_managed(
        &mut self,
        bound_ms: u64,
        wait: &mut dyn FnMut(std::os::fd::BorrowedFd<'_>, std::time::Instant) -> bool,
    ) -> Option<ReplayAnswer> {
        if self.dead {
            return None;
        }
        let answered = if self.send_numbered("{\"ask\":{\"replay\":{}}}") {
            self.await_answer_managed(
                bound_ms,
                REPLAY_ANSWER_BOUND_BYTES,
                parse_replay_answer,
                wait,
            )
        } else {
            None
        };
        if answered.is_none() {
            if self.late {
                self.replay_owed = Some(self.asks);
            }
            self.missed();
        }
        answered
    }

    fn recall_exchange(&mut self, last_turns: Option<u64>, bound_ms: u64) -> Option<RecallAnswer> {
        let ask = match last_turns {
            Some(bound) => format!("{{\"ask\":{{\"recall\":{{\"last-turns\":{bound}}}}}}}"),
            None => "{\"ask\":{\"recall\":{}}}".to_string(),
        };
        if !self.send_numbered(&ask) {
            return None;
        }
        self.await_answer(bound_ms, parse_recall_answer)
    }

    /// One frame whole or nothing, the tee's own economics: the channel is
    /// nonblocking through this owner's constructor, and a peer that cannot
    /// take a frame now is not waited on.
    /// **Settle the seam before an ask**, per `weaver-coordinator-Spec` section
    /// 6: after a missed snapshot leg or `filtered` ask, whatever the member sent late is
    /// read without blocking and discarded, the residual with it, and one
    /// line says how much, so the ask that follows reads its own answer.
    fn settle(&mut self) {
        if !self.unsettled {
            return;
        }
        self.unsettled = false;
        let mut discarded = std::mem::take(&mut self.residual);
        let mut chunk = [0u8; 65536];
        loop {
            match self.channel.read(&mut chunk) {
                Ok(0) => break,
                Ok(count) => discarded.extend_from_slice(&chunk[..count]),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        if !discarded.is_empty() {
            let lines = discarded.iter().filter(|&&b| b == b'\n').count();
            let partial = usize::from(discarded.last().is_some_and(|&b| b != b'\n'));
            // A part of a line drained leaves its remainder owed to no ask.
            self.discarding = partial == 1;
            eprintln!(
                "weaver-coordinator: the state seam drained {} bytes the member sent late after a missed answer, {lines} whole lines and {partial} partial, owed to no ask",
                discarded.len()
            );
        }
    }

    /// Send an ask that carries its number as the frame's last member.
    fn send_numbered(&mut self, frame: &str) -> bool {
        self.asks += 1;
        self.send(weaver_types::ask_ordinal::with_ordinal(frame, self.asks).as_bytes())
    }

    fn send(&mut self, mut bytes: &[u8]) -> bool {
        self.past_bound = None;
        self.late = false;
        self.unanswered = None;
        self.asked = ask_name(bytes);
        self.settle();
        let whole = bytes.len();
        while !bytes.is_empty() {
            match self.channel.write(bytes) {
                Ok(written) if written > 0 => bytes = &bytes[written..],
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                _ => {
                    if bytes.len() < whole {
                        self.cut.set();
                    }
                    return false;
                }
            }
        }
        true
    }

    /// One poll's timeout out of what remains of the wait, clamped to what
    /// the system call can be armed for, per `POLL_CEILING_MS`.
    fn poll_slice(remaining: std::time::Duration) -> u16 {
        remaining.as_millis().min(u128::from(POLL_CEILING_MS)) as u16
    }

    /// **Await a small ask's answer inside the bound**, per
    /// `weaver-coordinator-Spec` section 6: the answer carries the ask's
    /// number. One that carries another, a snapshot-protocol frame, or a
    /// `filtered` or `behind` answer, is late: it is dropped and said, and the
    /// wait goes on inside the same deadline. Any other line, one with no
    /// number among them, is the ask missed and the seam retired.
    /// This owner's constructor sets the nonblocking flag, so the wait is a
    /// poll deadline rather than a read timeout.
    fn await_answer<T>(&mut self, bound_ms: u64, parse: fn(&str) -> Option<T>) -> Option<T> {
        self.await_answer_managed(
            bound_ms,
            ANSWER_BOUND_BYTES,
            parse,
            &mut Self::readable_until,
        )
    }

    fn await_answer_managed<T>(
        &mut self,
        bound_ms: u64,
        bound_bytes: usize,
        parse: fn(&str) -> Option<T>,
        wait: &mut dyn FnMut(std::os::fd::BorrowedFd<'_>, std::time::Instant) -> bool,
    ) -> Option<T> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(bound_ms);
        loop {
            let Some(line) = self.await_line_managed(deadline, bound_bytes, wait) else {
                self.late = !self.broken;
                self.unsettled |= self.late;
                self.unanswered = self.late.then(|| Unanswered {
                    ask: self.asked.clone(),
                    waited_ms: bound_ms,
                });
                return None;
            };
            let late = match weaver_types::ask_ordinal::split_ordinal(&line) {
                Some((ordinal, answer)) if ordinal == self.asks => {
                    self.replay_owed = None;
                    // The replay's own parse reads its size as an answer.
                    self.past_bound =
                        past_bound(&answer, &self.asked).filter(|past| past.ask != "replay");
                    return match self.past_bound {
                        Some(_) => None,
                        None => parse(&answer),
                    };
                }
                _ => numbered_answer(&line)?,
            };
            eprintln!(
                "weaver-coordinator: the state seam dropped {late} while waiting for another ask's answer, a late answer to a missed one"
            );
        }
    }

    /// **Await the answer numbered `ordinal`** inside the deadline: a line
    /// that is a numbered answer of the snapshot protocol, of either kind,
    /// carrying another ordinal is dropped and said, the wait going on
    /// (Codex on #94, rounds 10 and 11: a late `finished` frame of the ask
    /// before, landing after the drain while the retry's answer is awaited,
    /// is dropped by its number like a late answer); a late `filtered` answer
    /// is dropped whatever its number, which counts asks of its own; a line
    /// that is the kind awaited with this ordinal is the answer; a line that
    /// is no numbered answer of the protocol at all is the leg missed, as a
    /// malformed answer always was.
    fn await_numbered<T>(
        &mut self,
        deadline: std::time::Instant,
        ordinal: u64,
        parse: fn(&str) -> Option<(u64, T)>,
    ) -> Option<T> {
        loop {
            let line = self.await_line_until(deadline)?;
            if let Some((carried, answer)) = parse(&line)
                && carried == ordinal
            {
                return Some(answer);
            }
            let Some(carried) = protocol_ordinal(&line) else {
                let late = numbered_answer(&line)?;
                eprintln!(
                    "weaver-coordinator: the state seam dropped {late} while waiting for a snapshot's answer, a late answer to a missed one"
                );
                continue;
            };
            if carried == ordinal {
                // The right number on the other kind: the member answered
                // out of order for this very exchange, which is the leg
                // missed, never a frame to wait past.
                return None;
            }
            eprintln!(
                "weaver-coordinator: the state seam dropped a snapshot-protocol answer carrying ask {carried} while waiting for ask {ordinal}, a late answer to an ask before"
            );
        }
    }

    fn await_line_until(&mut self, deadline: std::time::Instant) -> Option<String> {
        self.await_line_managed(deadline, ANSWER_BOUND_BYTES, &mut Self::readable_until)
    }

    fn readable_until(end: std::os::fd::BorrowedFd<'_>, deadline: std::time::Instant) -> bool {
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return false;
            }
            let mut fds = [nix::poll::PollFd::new(end, nix::poll::PollFlags::POLLIN)];
            match nix::poll::poll(&mut fds, Self::poll_slice(remaining)) {
                Ok(0) | Err(nix::errno::Errno::EINTR) => (),
                Ok(_) => return true,
                Err(_) => return false,
            }
        }
    }

    fn await_line_managed(
        &mut self,
        deadline: std::time::Instant,
        bound_bytes: usize,
        wait: &mut dyn FnMut(std::os::fd::BorrowedFd<'_>, std::time::Instant) -> bool,
    ) -> Option<String> {
        let mut buffer: Vec<u8> = std::mem::take(&mut self.residual);
        // What was searched for the line's end already, so a long answer is
        // read once and not once per chunk of it.
        let mut searched = 0;
        // A late replay's line may be as long as the replay's own bound.
        let reads_to = match self.replay_owed {
            Some(_) => bound_bytes.max(REPLAY_ANSWER_BOUND_BYTES),
            None => bound_bytes,
        };
        loop {
            let end = buffer[searched..].iter().position(|&b| b == b'\n');
            if let Some(position) = end.map(|at| searched + at) {
                if std::mem::take(&mut self.discarding)
                    && serde_json::from_slice::<serde_json::Value>(&buffer[..position]).is_err()
                {
                    // The remainder of a late frame the drain cut (#140).
                    eprintln!(
                        "weaver-coordinator: the state seam discarded the {position} bytes ending a line the member sent late after a missed answer, owed to no ask"
                    );
                    buffer.drain(..=position);
                    searched = 0;
                    continue;
                }
                let line = String::from_utf8_lossy(&buffer[..position]).into_owned();
                // Past this wait's own bound, only the late replay is let by,
                // for the caller to drop by its number.
                if position > bound_bytes
                    && self.replay_owed.is_some_and(|owed| {
                        weaver_types::ask_ordinal::split_ordinal(&line)
                            .is_none_or(|(ordinal, _)| ordinal > owed)
                    })
                {
                    self.broken = true;
                    return None;
                }
                self.residual = buffer[position + 1..].to_vec();
                return Some(line);
            }
            searched = buffer.len();
            if buffer.len() > reads_to {
                self.broken = true;
                return None;
            }
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                // **What arrived of a line is kept** (#140): a part of a late
                // frame read inside a missed wait reaches the drain, which
                // then knows the rest is owed to no ask.
                self.residual = buffer;
                return None;
            }
            if !wait(self.channel.as_fd(), deadline) {
                self.residual = buffer;
                return None;
            }
            let mut chunk = [0u8; 65536];
            match self.channel.read(&mut chunk) {
                Ok(0) => {
                    self.broken = true;
                    return None;
                }
                Ok(count) => buffer.extend_from_slice(&chunk[..count]),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => {
                    self.broken = true;
                    return None;
                }
            }
        }
    }
}

/// Parse the shape answer, per the contract:
/// `{"answer":{"shape":{"runs":[{"run":...,"kinds":{...}}]}}}`. A frame
/// that does not carry the whole shape is malformed and answers nothing.
fn parse_shape_answer(line: &str) -> Option<SessionShape> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let runs = value.get("answer")?.get("shape")?.get("runs")?.as_array()?;
    let mut shaped = Vec::with_capacity(runs.len());
    for entry in runs {
        let run = entry.get("run")?.as_str()?.to_string();
        let kinds = entry
            .get("kinds")?
            .as_object()?
            .iter()
            .map(|(kind, count)| Some((kind.clone(), count.as_u64()?)))
            .collect::<Option<Vec<_>>>()?;
        shaped.push(RunShape { run, kinds });
    }
    Some(SessionShape { runs: shaped })
}

/// Parse the replay answer, per the contract:
/// `{"answer":{"replay":{"events":[{"envelope":{...},"pairs":{...}}]}}}`.
/// The recall's shape under the replay's name, or
/// `{"answer":{"replay":{"past-bound":{"bytes":n,"bound":n}}}}` where the
/// events do not fit. A frame that carries neither whole answers nothing.
fn parse_replay_answer(line: &str) -> Option<ReplayAnswer> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let answer = value.get("answer")?.get("replay")?;
    if let Some(past) = answer.get("past-bound") {
        return Some(ReplayAnswer::PastBound {
            bytes: past.get("bytes")?.as_u64()?,
            bound: past.get("bound")?.as_u64()?,
        });
    }
    parse_recalled_events(answer.get("events")?.as_array()?).map(ReplayAnswer::Events)
}

/// The identity answer's messages, or nothing where the frame is not one:
/// `{"answer":{"identity":{"messages":[...]}}}`, each event the
/// distillate's shape.
fn parse_identity_answer(line: &str) -> Option<Vec<Recalled>> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let events = value
        .get("answer")?
        .get("identity")?
        .get("messages")?
        .as_array()?;
    parse_recalled_events(events)
}

/// The six stamp members off a `snapshot` answer, whole or
/// nothing: `save-point`, `run`, `sequence`, `turn`, `digest`, `files`.
fn parse_stamped(body: &serde_json::Value) -> Option<SavePointTaken> {
    Some(SavePointTaken {
        name: body.get("save-point")?.as_str()?.to_string(),
        stamp: SavePointStamp {
            digest: body.get("digest")?.as_str()?.to_string(),
            run: body.get("run")?.as_str()?.to_string(),
            sequence: body.get("sequence")?.as_u64()?,
            turn: body.get("turn")?.as_u64()?,
            files: named_files(body)?,
        },
    })
}

/// The `files` member of a save point's stamp as the member spells it:
/// required, 64 lowercase hex or `null`. Anything else is no stamp.
fn named_files(body: &serde_json::Value) -> Option<Option<String>> {
    match body.get("files")? {
        serde_json::Value::Null => Some(None),
        serde_json::Value::String(files) if weaver_types::is_sha256_hex(files) => {
            Some(Some(files.clone()))
        }
        _ => None,
    }
}

/// Parse the snapshot answer, per the contract:
/// `{"answer":{"snapshot":{"ask":N,"save-point":..,"run":..,"sequence":..,"turn":..,"digest":..,"files":..}}}`,
/// answering the ordinal it carries beside the stamp.
fn parse_snapshot_answer(line: &str) -> Option<(u64, SavePointTaken)> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let body = value.get("answer")?.get("snapshot")?;
    Some((body.get("ask")?.as_u64()?, parse_stamped(body)?))
}
/// The ordinal any snapshot-protocol answer carries, the `snapshot` answer's
/// or the `finished` answer's, or none where the line is neither.
fn protocol_ordinal(line: &str) -> Option<u64> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let answer = value.get("answer")?;
    answer
        .get("snapshot")
        .or_else(|| answer.get("finished"))?
        .get("ask")?
        .as_u64()
}
/// Parse the finished answer, `{"answer":{"finished":{"ask":N,"save-point":..}}}`,
/// answering the ordinal it carries beside the name.
fn parse_finished_answer(line: &str) -> Option<(u64, String)> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let body = value.get("answer")?.get("finished")?;
    Some((
        body.get("ask")?.as_u64()?,
        body.get("save-point")?.as_str()?.to_string(),
    ))
}

/// Parse the restored answer: `{"answer":{"restored":{"lineage":{...}}}}`
/// with `digest`, `run`, `sequence`, `turn` and `files`, `{"answer":{"restored":{}}}`
/// where the member stood empty, or `{"answer":{"restored":{"refused":..}}}`.
/// A body that is none of the three is malformed and answers nothing.
/// **`queries` stands beside either of the first two** where the laid schema
/// declares that table: a list of objects of `name`, `sha256` and, where the
/// row holds a frame, `frame_sha256`, or `{"refused":"<name>"}`.
///
/// **`changes` stands beside either of the first two** where the load landed
/// changes no save point held: exactly `run`, `count` and `sequence`.
fn parse_restored_answer(line: &str) -> Option<Restored> {
    let mut value: serde_json::Value = serde_json::from_str(line).ok()?;
    let body = value
        .get_mut("answer")?
        .get_mut("restored")?
        .as_object_mut()?;
    let queries = match body.remove("queries") {
        None => None,
        Some(serde_json::Value::Array(rows)) => Some(RowQueries::Proved(
            rows.iter()
                .map(|row| {
                    let text = |value: &serde_json::Value| value.as_str().map(str::to_string);
                    Some(weaver_trace::QueryIdentity {
                        name: text(row.get("name")?)?,
                        sha256: text(row.get("sha256")?)?,
                        frame_sha256: match row.get("frame_sha256") {
                            None => None,
                            Some(digest) => Some(text(digest)?),
                        },
                    })
                })
                .collect::<Option<_>>()?,
        )),
        Some(refused) => Some(RowQueries::Refused(
            refused.get("refused")?.as_str()?.to_string(),
        )),
    };
    let landed = match body.remove("changes") {
        None => None,
        Some(changes) => {
            let members = changes.as_object().filter(|held| held.len() == 3)?;
            Some(weaver_trace::LandedChanges {
                run: members.get("run")?.as_str()?.to_string(),
                count: members.get("count")?.as_u64()?,
                sequence: members.get("sequence")?.as_u64()?,
            })
        }
    };
    restored_body(body).map(|answered| (answered, queries, landed))
}

/// The `restored` answer's parts: what was restored, the queries table's
/// state, and what landed over it.
type Restored = (
    RestoredAnswer,
    Option<RowQueries>,
    Option<weaver_trace::LandedChanges>,
);

/// What the load restored, from the answer's body without `queries` and
/// `changes`.
fn restored_body(body: &serde_json::Map<String, serde_json::Value>) -> Option<RestoredAnswer> {
    if let Some(reason) = body.get("refused") {
        return Some(RestoredAnswer::Refused(reason.as_str()?.to_string()));
    }
    if let Some(lineage) = body.get("lineage") {
        return Some(RestoredAnswer::Lineage(SavePointStamp {
            digest: lineage.get("digest")?.as_str()?.to_string(),
            run: lineage.get("run")?.as_str()?.to_string(),
            sequence: lineage.get("sequence")?.as_u64()?,
            turn: lineage.get("turn")?.as_u64()?,
            files: named_files(lineage)?,
        }));
    }
    if body.is_empty() {
        return Some(RestoredAnswer::Empty);
    }
    None
}

/// **The open's identity material, one source and one rule**, per
/// `weaver-coordinator-Spec` section 6.1 on the operator's ruling of 2026-10-06
/// that the system prompt is state. The member's answer is the open's
/// messages, each rebuilt from the pairs the tee carried whole, `role` and
/// `content`; an empty answer is an agent not yet seeded and opens with no
/// prefix; and a prefix that does not rebuild refuses the same way a miss
/// does, because a half-read bounding is no bounding. The miss itself is
/// the caller's to refuse, before this is reached.
pub(crate) fn identity_material(held: &[Recalled]) -> Option<Vec<weaver_traits::Message>> {
    held.iter().map(prefix_message).collect()
}

/// **The digest of each message the open seats**, in seating order, for the
/// identity recall's `seated`, per `weaver-coordinator-Spec` section 6.1 on the
/// operator's ruling of 2026-11-18 (#617): sha256 hex over the UTF-8 bytes of
/// the message's text blocks joined in order, the text the model family
/// renders for it. A seated message is a system message, the member answering
/// the identity ask with the turnless `message.system` events alone
/// (`weaver-state`'s store, the ask of 2026-09-04), and the family renders a
/// system message's text blocks and nothing else (an unrecovered call's
/// fragment renders in an assistant's turn only). This crate does not check
/// the role again.
/// Taken from the messages the open is built from, so the record names the
/// bytes seated. A prompt a `Seeding` run entered is one message of one text
/// block, so its entry is the sha256 of the prompt's text.
pub(crate) fn seated_digests(seated: &[weaver_traits::Message]) -> Vec<String> {
    use sha2::{Digest, Sha256};
    seated
        .iter()
        .map(|message| {
            let mut hasher = Sha256::new();
            for block in &message.content {
                if let weaver_traits::ContentBlock::Text { text } = block {
                    hasher.update(text.as_bytes());
                }
            }
            format!("{:x}", hasher.finalize())
        })
        .collect()
}

fn prefix_message(event: &Recalled) -> Option<weaver_traits::Message> {
    let role = event
        .pairs
        .iter()
        .find(|(key, _)| key == "role")?
        .1
        .as_str();
    let content = event
        .pairs
        .iter()
        .find(|(key, _)| key == "content")?
        .1
        .as_str();
    serde_json::from_str(&format!("{{\"role\":{role},\"content\":{content}}}")).ok()
}

/// **Parse the query answer**, per the contract's ninth ask:
/// `{"answer":{"query":V}}`, `{"answer":{"query":V,"origin":O}}` or
/// `{"answer":{"query":{"refused":R}}}`, and nothing else. `R` is one of the
/// five reasons, and a refusal carries no `origin`. `V` is exactly
/// `columns`, a list of strings, `rows`, lists of one value for each column,
/// and `more`, a boolean, in that order, holding no number that is not an
/// integer, and spelled in at most [`QUERY_ANSWER_BOUND`] bytes. `O` is one
/// of the six origins or `filter`. `V` is kept as the raw JSON that crossed.
fn parse_query_answer(line: &str) -> Option<QueryAnswer> {
    use serde_json::value::RawValue;
    use weaver_types::write_grammar::{Strict, parse_strict};
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Frame {
        answer: Answer,
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answer {
        query: Box<RawValue>,
        #[serde(default)]
        origin: Option<String>,
    }
    /// No double anywhere in the value: no frame of the seam carries one.
    fn exact(value: &Strict) -> bool {
        match value {
            Strict::Number(_) => false,
            Strict::List(items) => items.iter().all(exact),
            Strict::Object(members) => members.iter().all(|(_, member)| exact(member)),
            _ => true,
        }
    }
    // The frame read strictly first, so a member named twice is malformed,
    // and an `origin` present is a string: a `null` one is no absence.
    let Strict::Object(outer) = parse_strict(line.as_bytes()).ok()? else {
        return None;
    };
    let [(_, Strict::Object(inner))] = outer.as_slice() else {
        return None;
    };
    let frame: Frame = serde_json::from_str(line).ok()?;
    if inner.len() != 1 + usize::from(frame.answer.origin.is_some()) {
        return None;
    }
    let value = frame.answer.query;
    let Strict::Object(members) = parse_strict(value.get().as_bytes()).ok()? else {
        return None;
    };
    if let [(member, Strict::Str(reason))] = members.as_slice()
        && member == "refused"
    {
        let reason = [
            "unknown-query",
            "parameters",
            "value-type",
            "interrupted",
            "bound",
            "engine",
        ]
        .into_iter()
        .find(|each| each == reason)?;
        return frame
            .answer
            .origin
            .is_none()
            .then_some(QueryAnswer::Refused(reason));
    }
    // **`frame` stands last where a row of `queries` holds one**, a string.
    let [
        (c, Strict::List(columns)),
        (r, Strict::List(rows)),
        (m, Strict::Bool(_)),
        last @ ..,
    ] = members.as_slice()
    else {
        return None;
    };
    let framed = match last {
        [] => true,
        [(member, Strict::Str(_))] => member == "frame",
        _ => false,
    };
    let shaped = c == "columns"
        && r == "rows"
        && m == "more"
        && framed
        && columns.iter().all(|column| matches!(column, Strict::Str(_)))
        && rows.iter().all(|row| {
            matches!(row, Strict::List(values) if values.len() == columns.len() && values.iter().all(exact))
        })
        && value.get().len() <= QUERY_ANSWER_BOUND;
    if !shaped {
        return None;
    }
    let origin = match frame.answer.origin.as_deref() {
        None => None,
        Some(spelled) => Some(AnswerOrigin::parse(spelled)?),
    };
    Some(QueryAnswer::Answered { value, origin })
}

/// Parse the read answer, per the contract's eighth ask:
/// `{"answer":{"read":{"found":true,"value":V,"written":{"run":R,"sequence":N,"landed":L}}}}`
/// or `{"answer":{"read":{"found":false}}}`, and nothing else. `V` is kept as
/// the raw JSON that crossed. A found answer without its value or with a
/// `null` one (a written value holds no top-level `null`), or without
/// `written`, a value or `written` beside `found: false`, a `null` one
/// included, or any further member, `written`'s own included, is malformed and
/// answers nothing. So is a found answer whose `written` names a run outside
/// a run id's bound ([`run_id_sound`]), which the record would otherwise carry
/// whole on the read's `loop.ask`.
fn parse_read_answer(line: &str) -> Option<ReadAnswer> {
    use serde_json::value::RawValue;
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Frame {
        answer: Answer,
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answer {
        read: Body,
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Body {
        found: bool,
        // Present, a `null` included, is `Some`: serde's own `Option` would
        // read a `null` as the member's absence.
        #[serde(default, deserialize_with = "present")]
        value: Option<Box<RawValue>>,
        #[serde(default, deserialize_with = "present_written")]
        written: Option<Written>,
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        run: String,
        sequence: u64,
        landed: u64,
    }
    fn present_written<'de, D: serde::Deserializer<'de>>(
        member: D,
    ) -> Result<Option<Written>, D::Error> {
        <Written as serde::Deserialize>::deserialize(member).map(Some)
    }
    fn present<'de, D: serde::Deserializer<'de>>(
        member: D,
    ) -> Result<Option<Box<RawValue>>, D::Error> {
        <Box<RawValue> as serde::Deserialize>::deserialize(member).map(Some)
    }
    let frame: Frame = serde_json::from_str(line).ok()?;
    let body = frame.answer.read;
    match (body.found, body.value, body.written) {
        (true, Some(value), Some(written))
            if value.get() != "null" && run_id_sound(&written.run) =>
        {
            Some(ReadAnswer::Found {
                value,
                written: weaver_trace::Written {
                    run: written.run,
                    sequence: written.sequence,
                    landed: Some(written.landed),
                },
            })
        }
        (false, None, None) => Some(ReadAnswer::Absent),
        _ => None,
    }
}

/// **A run id's bound**, the one `weaver-state-Spec` section 3 sets on a save
/// point stamp's run (the operator's ruling of 2026-10-08 on #1, the custody
/// audit's G2): at most 128 bytes, each printable ASCII. A found read's
/// `written` names its write's run by the same id, so the same bound holds it
/// (`weaver-coordinator-state-contract` section 2).
fn run_id_sound(run: &str) -> bool {
    run.len() <= 128 && run.bytes().all(|b| (0x20..=0x7e).contains(&b))
}

/// The grants answer's surface, or nothing where the frame is not one:
/// `{"answer":{"grants":{"surface":["...", ...]}}}`, every entry a string.
fn parse_grants_answer(line: &str) -> Option<Vec<String>> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let surface = value
        .get("answer")?
        .get("grants")?
        .get("surface")?
        .as_array()?;
    surface
        .iter()
        .map(|entry| entry.as_str().map(str::to_string))
        .collect()
}

/// Parse the recall answer, per the contract:
/// `{"answer":{"recall":{"events":[{"envelope":{...},"pairs":{...}}]}}}`.
/// `omitted`, `{"turns":n,"events":n}`, stands beside `events` where older
/// turns did not fit. A frame that does not carry the whole shape answers
/// nothing.
fn parse_recall_answer(line: &str) -> Option<RecallAnswer> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let answer = value.get("answer")?.get("recall")?;
    let omitted = match answer.get("omitted") {
        None => None,
        Some(omitted) => Some(weaver_trace::RecallOmitted {
            turns: omitted.get("turns")?.as_u64()?,
            events: omitted.get("events")?.as_u64()?,
        }),
    };
    Some(RecallAnswer {
        events: parse_recalled_events(answer.get("events")?.as_array()?)?,
        omitted,
    })
}

/// The name of an ask's frame, `{"ask":{"<name>":...` or `{"ask":"<name>",...`.
/// Empty for a frame that asks nothing.
fn ask_name(frame: &[u8]) -> String {
    let name = frame.strip_prefix(b"{\"ask\":").unwrap_or_default();
    let name = name.strip_prefix(b"{").unwrap_or(name);
    let name = name.strip_prefix(b"\"").unwrap_or_default();
    let end = name.iter().position(|b| *b == b'"').unwrap_or_default();
    String::from_utf8_lossy(&name[..end]).into_owned()
}

/// The size of an answer to `asked` that did not fit, per the contract:
/// `{"answer":{"<ask>":{"past-bound":{"bytes":n,"bound":n}}}}` and nothing
/// beside it. Any other line is none, and so is another ask's size.
fn past_bound(line: &str, asked: &str) -> Option<PastBound> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Size {
        bytes: u64,
        bound: u64,
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "kebab-case")]
    struct Past {
        past_bound: Size,
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Frame {
        answer: std::collections::BTreeMap<String, Past>,
    }
    // Every other answer is spared the parse.
    if line.len() > 256 {
        return None;
    }
    let mut answer = serde_json::from_str::<Frame>(line).ok()?.answer;
    let (ask, past) = answer.pop_first()?;
    (answer.is_empty() && ask == asked).then_some(PastBound {
        ask,
        bytes: past.past_bound.bytes,
        bound: past.past_bound.bound,
    })
}

/// One event list off either serving answer, the distillate's shape read
/// back: envelope fields by name, pairs as raw text.
fn parse_recalled_events(events: &[serde_json::Value]) -> Option<Vec<Recalled>> {
    let mut recalled = Vec::with_capacity(events.len());
    for event in events {
        let envelope = event.get("envelope")?;
        let pairs = event
            .get("pairs")
            .and_then(|p| p.as_object())
            .map(|object| {
                object
                    .iter()
                    .map(|(key, val)| (key.clone(), val.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        recalled.push(Recalled {
            kind: envelope.get("kind")?.as_str()?.to_string(),
            run: envelope.get("run")?.as_str()?.to_string(),
            turn: envelope
                .get("turn")
                .and_then(|t| t.as_str())
                .map(str::to_string),
            sequence: envelope.get("sequence")?.as_str()?.to_string(),
            pairs,
        });
    }
    Some(recalled)
}

#[cfg(test)]
mod tests;
