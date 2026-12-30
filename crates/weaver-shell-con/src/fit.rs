//! **The room an answer has** (`weaver-shell-con-Spec` section 8, contract
//! section 3): the declaration's `tool-answer-bytes`, which shell-con is told
//! at its start, and every answer fits it as
//! `weaver-coordinator-gate-contract` section 2 counts. An answer's object
//! rides in the gate's message as one JSON string, and a JSON string escapes
//! what it holds, so its size is measured here as the message renders it,
//! never as raw bytes. The gate measures the same way, and takes an object
//! past its room as a loss. shell-con links no `weaver-*` crate, so the
//! measure is the gate's copied, and the three numbers are the floor's
//! copied, which `deploy/test_plans.py` compares.

/// The least bound a declaration may name. A copy of the low end of
/// `weaver-types`' `TOOL_ANSWER_BYTES`.
pub const ANSWER_LEAST: u64 = 1_024;

/// The most a declaration may name. A copy of the high end of
/// `weaver-types`' `TOOL_ANSWER_BYTES`.
pub const ANSWER_MOST: u64 = 61_440;

/// The most bytes the coordinator loop sets before any answer but a result.
/// A copy of `weaver-types`' `TOOL_ANSWER_LEAD`.
pub const ANSWER_LEAD: usize = 100;

/// The text `serde_json` writes for `c` inside a string, where that is not
/// `c` itself: a backslash and one character, or `\u00XX`.
fn escape(c: char) -> Option<([u8; 6], usize)> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let short = |letter: u8| Some(([b'\\', letter, 0, 0, 0, 0], 2));
    match c {
        '"' => short(b'"'),
        '\\' => short(b'\\'),
        '\u{8}' => short(b'b'),
        '\t' => short(b't'),
        '\n' => short(b'n'),
        '\u{c}' => short(b'f'),
        '\r' => short(b'r'),
        c if (c as u32) < 0x20 => {
            let code = c as usize;
            Some(([b'\\', b'u', b'0', b'0', HEX[code >> 4], HEX[code & 15]], 6))
        }
        _ => None,
    }
}

/// **The bytes `c` takes inside a JSON string**: its escape's, or its own
/// UTF-8 length.
pub fn cost(c: char) -> usize {
    escape(c).map_or(c.len_utf8(), |(_, length)| length)
}

/// **The bytes `c` takes inside a JSON string that is itself carried inside
/// a JSON string**, as a stream of an answer is: its escape, escaped again.
pub fn cost_twice(c: char) -> usize {
    match escape(c) {
        None => c.len_utf8(),
        Some((text, length)) => text[..length]
            .iter()
            .map(|byte| cost(char::from(*byte)))
            .sum(),
    }
}

/// The bytes `text` takes inside a JSON string.
pub fn rendered(text: &str) -> usize {
    text.chars().map(cost).sum()
}

/// **Whether `text` fits `room` as the message renders it.** A text longer
/// than the room in raw bytes cannot, since no character renders shorter
/// than itself.
pub fn fits(text: &str, room: usize) -> bool {
    text.len() <= room && rendered(text) <= room
}

/// The kinds of line shell-con writes (contract section 3): a call's four
/// answers, the two that say a lay or a save was done, and the list of changed
/// files before a call's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Result,
    Refused,
    Errored,
    Killed,
    Laid,
    Saved,
    Files,
}

impl Kind {
    /// The line's one member.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Result => "result",
            Kind::Refused => "refused",
            Kind::Errored => "errored",
            Kind::Killed => "killed",
            Kind::Laid => "laid",
            Kind::Saved => "saved",
            Kind::Files => "files",
        }
    }

    /// **The most bytes this kind's object may take as the message renders
    /// it**: the bound less the string's two quotes, and for a `refused`, an
    /// `errored` and a `killed` less the coordinator loop's own words.
    pub fn room(self, answer_bytes: u64) -> usize {
        let result = usize::try_from(answer_bytes)
            .unwrap_or(usize::MAX)
            .saturating_sub(2);
        match self {
            Kind::Result | Kind::Laid | Kind::Saved | Kind::Files => result,
            _ => result.saturating_sub(ANSWER_LEAD),
        }
    }
}

/// **One answer line, judged to fit its room.** [`Line::judged`] is its one
/// constructor, and the serve loop writes nothing else to a connection.
#[derive(Debug, PartialEq, Eq)]
pub struct Line(Vec<u8>);

impl Line {
    /// The line of `object`, a `kind`'s, where the object fits that kind's
    /// room under `answer_bytes`, and `None` where not.
    pub fn judged(kind: Kind, object: &str, answer_bytes: u64) -> Option<Line> {
        fits(object, kind.room(answer_bytes))
            .then(|| Line(format!("{{\"{}\":{object}}}\n", kind.name()).into_bytes()))
    }

    /// The line's bytes, its newline included.
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

/// What a cut keeps of one text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kept {
    /// The kept units' size, in the caller's own measure.
    pub size: usize,
    /// The bytes they take as the message renders them, with whatever the
    /// caller charges a cut beside its units.
    pub cost: usize,
    /// Whether every unit was kept.
    pub whole: bool,
}

impl Kept {
    /// A text that is empty: nothing kept, nothing cut.
    pub const NOTHING: Kept = Kept {
        size: 0,
        cost: 0,
        whole: true,
    };
}

/// **The longest run of whole units, from the first, that costs at most
/// `room`.** A unit is its cost and its size, so a caller cuts on its own
/// boundary, and a text's end is kept by handing its units from the last.
pub fn keep(units: impl Iterator<Item = (usize, usize)>, room: usize) -> Kept {
    let mut kept = Kept::NOTHING;
    for (cost, size) in units {
        if cost > room - kept.cost {
            kept.whole = false;
            break;
        }
        kept.cost += cost;
        kept.size += size;
    }
    kept
}

/// **The room stdout's start may take where two streams share `room`**:
/// each is sure of half, and stdout takes what stderr does not use. `tail` is
/// what stderr's end would keep with the whole room to itself.
pub fn head_room(room: usize, tail: &Kept) -> usize {
    let half = room / 2;
    if tail.whole && tail.cost <= room - half {
        room - tail.cost
    } else {
        half
    }
}

#[cfg(test)]
mod tests;
