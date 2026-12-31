//! **Playing on from a cut** (`weaver-admin-operator-contract` section
//! 8.21.1): the ask's member `go_on`, judged, and the second stream, the
//! state's, which follows the first one's seal in the same frames.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{Pairs, REPLAY_STREAM_BOUND, ReplayLine, ReplaySource, Seal, StreamFault, is_sha256};
use super::{decode_lines, turn_number, unread};
use crate::state_flow::decode_strict;

crate::state_flow::codec::closed_object! {
/// **What is not the source's**: the turn after the cut, by its number, and
/// the digest of the source's own message of that turn. `from_sha256` is `null`
/// where the source has no later turn, or its next one is Loop 0's own, and is
/// never left out: a sender that cannot read the message has no digest to give.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReplayChange {
    pub at: u64,
    pub what: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub from_sha256: Option<String>,
}
}

crate::state_flow::codec::closed_object! {
/// The save point that the source's run opened on, by its digest, and the size
/// and digest of the stream of the lines that the run then landed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReplayState {
    pub save_point: String,
    pub bytes: u64,
    pub sha256: String,
}
}

/// **Where the tables at the cut come from**: the save point and the lines
/// that [`ReplayState`] names, or, in a fork alone, the state member's own save
/// point and changes file (`weaver-admin-operator-contract` section 8.23),
/// spelled `{"from":"member"}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateAt {
    Member,
    Lines(ReplayState),
}

impl StateAt {
    /// What the second stream holds, or `None` where none is sent.
    pub fn lines(&self) -> Option<&ReplayState> {
        match self {
            StateAt::Member => None,
            StateAt::Lines(state) => Some(state),
        }
    }
}

impl Serialize for StateAt {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            StateAt::Member => serde_json::json!({"from": "member"}).serialize(serializer),
            StateAt::Lines(state) => state.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for StateAt {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        if value == serde_json::json!({"from": "member"}) {
            return Ok(StateAt::Member);
        }
        serde_json::from_value(value)
            .map(StateAt::Lines)
            .map_err(serde::de::Error::custom)
    }
}

crate::state_flow::codec::closed_object! {
/// **`go_on`, where it is an object.** Every member is required.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReplayGoOn {
    pub tools: String,
    pub change: ReplayChange,
    pub state: StateAt,
}
}

/// The one word that `tools` takes until tools are built into playing on.
pub const TOOLS_OFF: &str = "off";
/// The one word that `change.what` takes until another change is built.
pub const CHANGE_MESSAGE: &str = "message";

impl ReplayGoOn {
    /// **The member read and judged**, `None` where the ask is the replay
    /// alone. A word that this program does not know is refused by the same
    /// cause as a shape that it does not know, and the reason names it.
    pub fn read(line: &ReplayLine) -> Result<Option<ReplayGoOn>, String> {
        if line.go_on.is_null() {
            return Ok(None);
        }
        let read = Self::judged(line)?;
        if read.state == StateAt::Member {
            return Err("go_on: a load takes its state from no running member".into());
        }
        Ok(Some(read))
    }

    /// **A fork's**, which is always an object and may take the state from the
    /// member that runs.
    pub fn read_fork(line: &ReplayLine) -> Result<ReplayGoOn, String> {
        if line.go_on.is_null() {
            return Err("go_on: a fork is always played on".into());
        }
        Self::judged(line)
    }

    fn judged(line: &ReplayLine) -> Result<ReplayGoOn, String> {
        let read: ReplayGoOn = decode_strict(&line.go_on.to_string())
            .map_err(|why| format!("go_on is not of its shape: {why}"))?;
        let not = |what: String| Err(format!("go_on: {what}"));
        if read.tools != TOOLS_OFF {
            return not(format!(
                "tools {:?} is not built, only {TOOLS_OFF:?}",
                read.tools
            ));
        }
        let change = &read.change;
        if change.what != CHANGE_MESSAGE {
            return not(format!(
                "a change of {:?} is not built, only {CHANGE_MESSAGE:?}",
                change.what
            ));
        }
        if Some(change.at) != line.source.through.checked_add(1) {
            return not("the change is not at the turn after the cut".into());
        }
        if change
            .from_sha256
            .as_deref()
            .is_some_and(|sha256| !is_sha256(sha256))
        {
            return not("change.from_sha256 is no sha256".into());
        }
        let Some(state) = read.state.lines() else {
            return Ok(read);
        };
        if !is_sha256(&state.save_point) || !is_sha256(&state.sha256) {
            return not("state holds something that is no sha256".into());
        }
        // The first stream holds a byte too, and the ask's `bytes` counts both.
        if !(1..line.bytes.min(REPLAY_STREAM_BOUND)).contains(&state.bytes) {
            return not("state.bytes is out of its range".into());
        }
        Ok(read)
    }
}

crate::state_flow::codec::closed_object! {
/// **What the enter says of the state's stream**, which follows the first
/// one's bytes in the same sealed memfd: its size, the lines that lie between
/// its opener and its seal, and the last of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EnterState {
    pub bytes: u64,
    pub lines: u64,
    pub sequence: u64,
}
}

crate::state_flow::codec::closed_object! {
/// **What the enter carries of playing on**: the change the ask named, and
/// the state's stream. The stream is absent in a fork whose tables the state
/// member makes from its own file, and in no other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EnterGoOn {
    pub change: ReplayChange,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<EnterState>,
}
}

crate::state_flow::codec::closed_object! {
struct Opener {
    session: String,
    election: serde_json::Map<String, serde_json::Value>,
}
}

crate::state_flow::codec::closed_object! {
/// A line of the tee: its envelope, its pairs, and beside them what the
/// operator's rules read and what was left out for size.
#[allow(dead_code)]
struct Line {
    envelope: super::Envelope,
    pairs: Pairs,
    carried: Option<Pairs>,
    elided: Option<Vec<String>>,
}
}

/// **The state's stream judged whole**, by admin before it takes a lock and by
/// the worker again: an opener under the source's own session, the lines of
/// the tee, and one seal. The source's lines come last and in their order,
/// none is past the cut, and the last is the close of the cut's own turn.
/// Another run's may stand before them, a run that had died and whose changes
/// the source's load landed.
///
/// Whether they land is the state member's to say. A fault names no value of
/// the stream, as [`read_replay_stream`](super::read_replay_stream)'s.
pub fn read_state_stream(bytes: &[u8], source: &ReplaySource) -> Result<EnterState, StreamFault> {
    let fault = |why: String| StreamFault::Stream(format!("the state's stream: {why}"));
    let mut lines = decode_lines(bytes).map_err(|why| match why {
        StreamFault::Stream(why) => fault(why),
        other => other,
    })?;
    let opener: Opener = lines
        .next()
        .ok_or_else(|| fault("it holds no opener".into()))
        .and_then(|line| {
            decode_strict(line)
                .map_err(|why| fault(format!("line 1 is no opener: {}", unread(&why))))
        })?;
    if opener.session != source.session {
        return Err(fault("the opener stands under another session".into()));
    }
    if !opener.election.contains_key("all_kinds") || !opener.election.contains_key("keys") {
        return Err(fault("the opener names no rule for state".into()));
    }
    let seal = lines
        .next_back()
        .ok_or_else(|| fault("it holds no seal".into()))?;
    decode_strict::<Seal>(seal).map_err(|_| fault("the last line is no seal".into()))?;

    let mut runs = BTreeSet::new();
    let mut before: Option<(String, u64)> = None;
    let mut count = 0;
    let mut closed = None;
    for (index, line) in lines.enumerate() {
        let at = index + 2;
        let line: Line = decode_strict(line).map_err(|why| {
            fault(format!(
                "line {at} is no line of the tee's: {}",
                unread(&why)
            ))
        })?;
        let envelope = line.envelope;
        if envelope.session != source.session {
            return Err(fault(format!("line {at} stands under another session")));
        }
        let sequence: u64 = envelope
            .sequence
            .parse()
            .map_err(|_| fault(format!("line {at} has no number")))?;
        match &before {
            Some((run, last)) if *run == envelope.run => {
                if sequence <= *last {
                    return Err(fault(format!("line {at} is out of its order")));
                }
            }
            _ if !runs.insert(envelope.run.clone()) => {
                return Err(fault(format!("line {at} goes back to an earlier run")));
            }
            _ => {}
        }
        let turn = match envelope.turn.as_deref() {
            None => None,
            Some(turn) => Some(
                turn_number(turn)
                    .ok_or_else(|| fault(format!("line {at} names no turn of the form t-N")))?,
            ),
        };
        let of_source = envelope.run == source.run;
        if of_source && turn.is_some_and(|turn| turn > source.through) {
            return Err(fault(format!("line {at} is past the cut")));
        }
        closed = (of_source && envelope.kind == "turn.closed" && turn == Some(source.through))
            .then_some(sequence);
        before = Some((envelope.run, sequence));
        count += 1;
    }
    let sequence =
        closed.ok_or_else(|| fault("it does not end with the close of the cut's turn".into()))?;
    Ok(EnterState {
        bytes: bytes.len() as u64,
        lines: count,
        sequence,
    })
}

#[cfg(test)]
mod tests;
