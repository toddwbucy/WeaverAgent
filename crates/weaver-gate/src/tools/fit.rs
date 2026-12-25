//! **The room an answer has in its message**, per `weaver-gate-Spec` sections
//! 8 and 8.2 and the operator's approval of 2026-12-24: the channel carries
//! one message of at most `MAX_ENVELOPE_BYTES`, an answer's text rides in it
//! as one JSON string, and a JSON string escapes what it holds. So the text's
//! size is measured here as the message renders it, never as raw bytes, and
//! the shell's answer and the runner's are both cut against the one room this
//! module states. Nothing here knows either tool's shape.

use weaver_types::MAX_ENVELOPE_BYTES;

/// **The bytes of the message that are not the answer's text**: the envelope
/// with an empty text, at its longest. That is the exchange with the longest
/// opener's word and a 20-digit ordinal, the longest position, the payload's
/// tag, and the `Killed` outcome with the longest `by` word, because
/// `send_answer` may rewrite `unload` to the flow failure's word after the
/// text is cut. The text's two quotes are counted here. The suite renders
/// that envelope and every other and holds this number to the longest.
pub(super) const ENVELOPE_RESERVE: usize = 180;

/// **The room**: the bytes an answer's text may take as the message renders
/// it. A text within it sends whatever exchange and outcome carry it.
pub(super) const ROOM: usize = MAX_ENVELOPE_BYTES - ENVELOPE_RESERVE;

/// The text `serde_json` writes for `c` inside a string, where that is not
/// `c` itself: a backslash and one character, or `\u00XX`. The suite reads
/// every character below `0x80` against `serde_json`'s own rendering.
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
pub(super) fn cost(c: char) -> usize {
    escape(c).map_or(c.len_utf8(), |(_, length)| length)
}

/// **The bytes `c` takes inside a JSON string that is itself carried inside
/// a JSON string**, as a stream of the runner's answer is: its escape,
/// escaped again. Derived from [`cost`] over the escape's own characters, so
/// the two cannot disagree.
pub(super) fn cost_twice(c: char) -> usize {
    match escape(c) {
        None => c.len_utf8(),
        Some((text, length)) => text[..length]
            .iter()
            .map(|byte| cost(char::from(*byte)))
            .sum(),
    }
}

/// The bytes `text` takes inside a JSON string.
pub(super) fn rendered(text: &str) -> usize {
    text.chars().map(cost).sum()
}

/// **Whether `text` fits the message as its answer's text.** A text longer
/// than the room in raw bytes cannot, since no character renders shorter
/// than itself, so a very long one is refused without a walk.
pub(super) fn fits(text: &str) -> bool {
    fits_in(text, ROOM)
}

/// [`fits`] for a room its caller names.
pub(super) fn fits_in(text: &str, room: usize) -> bool {
    text.len() <= room && rendered(text) <= room
}

/// **A text judged to fit the message.** [`Fitted::judged`] is its one
/// constructor, so a function that answers this type cannot hand on a text
/// it did not judge: the runner's rebuilt object, whose cut no room makes
/// pass, has its judgment held here by the compiler.
#[derive(Debug)]
pub(super) struct Fitted(String);

impl Fitted {
    /// `text` where it fits the room, and `None`, nothing copied, where not.
    pub(super) fn judged(text: impl AsRef<str> + Into<String>) -> Option<Self> {
        fits(text.as_ref()).then(|| Self(text.into()))
    }

    /// The text, for the answer's content.
    pub(super) fn into_text(self) -> String {
        self.0
    }
}

/// What a cut keeps of one stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Kept {
    /// The kept units' size, in the caller's own measure.
    pub(super) size: usize,
    /// The bytes they take as the message renders them, with whatever the
    /// caller charges a cut beside its units.
    pub(super) cost: usize,
    /// Whether every unit was kept.
    pub(super) whole: bool,
}

impl Kept {
    /// A stream that is absent: nothing kept, nothing cut.
    pub(super) const NOTHING: Kept = Kept {
        size: 0,
        cost: 0,
        whole: true,
    };
}

/// **The longest run of whole units, from the first, that costs at most
/// `room`.** A unit is its cost and its size, so a caller cuts on its own
/// boundary: a character, a base64 group, or a replaced byte sequence. The
/// walk stops at the first unit that does not fit, so it reads at most
/// `room` units of cost however long the stream is, and a stream's end is
/// kept by handing its units from the last.
pub(super) fn keep(units: impl Iterator<Item = (usize, usize)>, room: usize) -> Kept {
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
/// what stderr's end would keep with the whole room to itself. Stderr then
/// takes what stdout's kept start leaves, which is never less than its half.
pub(super) fn head_room(room: usize, tail: &Kept) -> usize {
    let half = room / 2;
    if tail.whole && tail.cost <= room - half {
        room - tail.cost
    } else {
        half
    }
}

// Reached by both tools' suites, which assert the guarantee on what they answer.
#[cfg(test)]
pub(super) mod tests;
