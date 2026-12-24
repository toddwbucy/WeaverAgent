//! A recorded render tokenized again, its plain-text markers found from the
//! identifiers the record holds, per `weaver-spu-Spec` section 4.6.
//!
//! **The recorded identifiers steer and never feed.** The record keeps a
//! render's text and not which spans of it were outside text, so a spelled
//! marker may have been read as the marker or as plain text. The identifiers
//! say which it was: this file walks the text from marker to marker, asks the
//! tokenizer for each reading, and keeps the one whose tokens the record
//! holds next. What it answers is always the tokenizer's own output, and it
//! answers only where that output is the record's in full.
//!
//! **A recorded identifier is compared and never looked up**, so one outside
//! the vocabulary reaches no engine call.

use std::collections::HashMap;

use super::MarkerTexts;
use crate::decoder::backend::TokenId;

/// How many tokenizer calls a walk may make for each recorded identifier, and
/// how many bytes it may hand the tokenizer for each byte of the text. A walk
/// that never turns back makes three calls for a marker at most and reads the
/// text three times at most. The rest is room for one that does.
const CALLS_PER_IDENTIFIER: usize = 4;
const BYTES_PER_BYTE: usize = 8;

/// The same allowances for a text too short to earn any.
const CALLS_AT_LEAST: usize = 1024;
const BYTES_AT_LEAST: usize = 65_536;

/// One marker's spelling and the readings of it not yet tried.
struct Spelling {
    /// Where the piece in hand starts, and how many recorded identifiers the
    /// text before it accounts for.
    from: usize,
    matched: usize,
    /// Where the spelling starts, the text's end where no marker is left.
    at: usize,
    /// Whether its reading as the marker is still to try.
    untried: bool,
    /// The next cut to try inside the spelling, from its first character on.
    cut: usize,
    /// Where the longest marker that opens there ends. A shorter one that opens
    /// there needs no reading of its own: a cut at its end reads it.
    end: usize,
    /// How many cuts stood before this spelling.
    cuts: usize,
}

/// **The recorded text's tokens, where some reading of its markers gives
/// exactly the recorded identifiers**, and `None` where none was found.
///
/// `tokenize` is the engine's own call for one piece of a render, told whether
/// the piece is the text's first, and `None` from it fails the reading.
///
/// A plain spelling is cut where [`super::Rendered::pieces`] cuts it: after its
/// first character, or inside it where outside text begins there. The answer
/// is the tokens of the pieces the cuts leave, tokenized again, so the walk
/// decides only where to cut and a wrong walk can only answer `None`.
///
/// **The work is bounded** by the constants above, and one call for each
/// distinct marker stands beside them. A text whose reading is not
/// found within them answers `None`, as one with no reading does.
pub fn recover(
    text: &str,
    markers: &MarkerTexts,
    recorded: &[TokenId],
    mut tokenize: impl FnMut(bool, &str) -> Option<Vec<TokenId>>,
) -> Option<Vec<TokenId>> {
    let mut calls = CALLS_AT_LEAST.saturating_add(recorded.len() * CALLS_PER_IDENTIFIER);
    let mut bytes = BYTES_AT_LEAST.saturating_add(text.len() * BYTES_PER_BYTE);
    let mut known: HashMap<&str, Option<TokenId>> = HashMap::new();
    let mut cuts: Vec<usize> = Vec::new();
    let width = |at: usize| text[at..].chars().next().map_or(0, char::len_utf8);

    // The first spelling at or after `next`, no reading of it tried.
    let spelling = |from: usize, matched: usize, next: usize, cuts: usize| {
        let (at, end) = markers
            .next_opening(text, next)
            .unwrap_or((text.len(), text.len()));
        Spelling {
            from,
            matched,
            at,
            cut: at + width(at),
            end,
            untried: end > at,
            cuts,
        }
    };

    let mut open = vec![spelling(0, 0, 0, 0)];
    while let Some(held) = open.last_mut() {
        let (from, at, matched) = (held.from, held.at, held.matched);
        cuts.truncate(held.cuts);
        // The marker itself first. Then plain, cut after the first character,
        // then further in. Last, neither: the engine passes a spelling over
        // for a longer one that starts inside it.
        let marker = std::mem::take(&mut held.untried).then_some(held.end);
        let to = if marker.is_some() || at == text.len() {
            at
        } else if held.cut < held.end {
            let cut = held.cut;
            held.cut += width(cut);
            cut
        } else {
            let passed = held.cuts;
            open.pop();
            open.push(spelling(from, matched, at + width(at), passed));
            continue;
        };
        if at == text.len() {
            open.pop();
        }

        // The piece this reading ends must be what the record holds next.
        let mut taken = Vec::new();
        if to > from {
            calls = calls.checked_sub(1)?;
            bytes = bytes.checked_sub(to - from)?;
            match tokenize(from == 0, &text[from..to]) {
                Some(tokens) if recorded[matched..].starts_with(&tokens) => taken = tokens,
                _ => continue,
            }
        }
        let matched = matched + taken.len();

        if let Some(end) = marker {
            let spelled = &text[at..end];
            let id = *known.entry(spelled).or_insert_with(|| {
                match tokenize(at == 0, spelled)?.as_slice() {
                    [only] => Some(*only),
                    _ => None,
                }
            });
            if id.is_some() && recorded.get(matched) == id.as_ref() {
                open.push(spelling(at, matched, end, cuts.len()));
            }
        } else if at < text.len() {
            cuts.push(to);
            open.push(spelling(to, matched, to, cuts.len()));
        } else if matched == recorded.len() {
            calls = calls.checked_sub(cuts.len() + 1)?;
            bytes = bytes.checked_sub(text.len())?;
            let mut tokens = Vec::with_capacity(recorded.len());
            let mut start = 0;
            for end in cuts.iter().copied().chain([text.len()]) {
                tokens.extend(tokenize(start == 0, &text[start..end])?);
                start = end;
            }
            if tokens == recorded {
                return Some(tokens);
            }
        }
    }
    None
}

/// **A text in stretches of at most `most` markers where it can be parted**,
/// each later stretch opening at a marker, so that tokenizing them in turn
/// gives what tokenizing the text whole gives.
///
/// llama.cpp walks its list of fragments from the start for each marker it
/// finds, so its cost grows with the square of the markers in one call. A
/// special token's own bounds part the text around it for the engine too,
/// which is why a stretch may open there. A marker that another spelling
/// overlaps, from before it or from inside it, may not be the one the engine
/// takes, and the text is not parted at it.
///
/// The GGUF engine's alone: the native one takes a text of any length whole.
#[cfg_attr(not(feature = "gguf"), allow(dead_code))]
pub(crate) fn stretches<'t>(text: &'t str, markers: &MarkerTexts, most: usize) -> Vec<&'t str> {
    let mut parts = Vec::new();
    let (mut start, mut held, mut reach, mut next) = (0, 0, 0, 0);
    while let Some((at, end)) = markers.next_opening(text, next) {
        if held >= most && at >= reach && !overrun(text, markers, at, end) {
            parts.push(&text[start..at]);
            (start, held) = (at, 0);
        }
        held += 1;
        reach = reach.max(end);
        next = at + text[at..].chars().next().map_or(1, char::len_utf8);
    }
    parts.push(&text[start..]);
    parts
}

/// Whether a spelling that opens inside `at..end` runs past its end.
#[cfg_attr(not(feature = "gguf"), allow(dead_code))]
fn overrun(text: &str, markers: &MarkerTexts, at: usize, end: usize) -> bool {
    (at + 1..end).any(|inside| markers.end_of(text, inside) > end)
}

#[cfg(test)]
mod tests;
