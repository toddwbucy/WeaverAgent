//! What a renderer writes, and which of its bytes came from outside the
//! model, per `weaver-spu-Spec` section 5 and SPU-RENDER.
//!
//! **A render is one text and the spans of it that are outside text.** The
//! text is what the record carries, unchanged by any of this. The spans say
//! where a marker's spelling is content and not structure, and the tokenizer
//! reads them through [`Rendered::pieces`].
//!
//! **Nothing is escaped, dropped or added.** An outside spelling of a marker
//! is broken for the tokenizer alone: the text is tokenized in two pieces that
//! meet inside the spelling, so no piece holds the marker and the tokens still
//! spell the same characters. Where no outside text spells a marker there is
//! one piece, the whole render, tokenized in one call.
//!
//! This file holds no marker. The strings are the vocabulary's, handed in as
//! [`MarkerTexts`].

use std::ops::Range;

/// One render: its text, and the spans that came from outside the model.
///
/// **It does not dereference to its text on purpose.** A caller holding one
/// and handing its text to a tokenizer would have every marker in the outside
/// text read as a marker, so reaching the text is a call that says so.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rendered {
    text: String,
    /// In order, never empty and never overlapping. Neighbours may touch.
    outside: Vec<Range<usize>>,
}

impl Rendered {
    /// Text whose markers are markers: the template's own, or the model's.
    pub fn own(text: impl Into<String>) -> Self {
        Rendered {
            text: text.into(),
            outside: Vec::new(),
        }
    }

    /// Text that came from outside the model.
    pub fn outside(text: impl Into<String>) -> Self {
        let mut rendered = Rendered::default();
        rendered.push_outside(&text.into());
        rendered
    }

    /// Append the template's own text, or the model's.
    pub fn push_own(&mut self, text: &str) {
        self.text.push_str(text);
    }

    /// Append text that came from outside the model.
    pub fn push_outside(&mut self, text: &str) {
        let start = self.text.len();
        self.text.push_str(text);
        if !text.is_empty() {
            self.outside.push(start..self.text.len());
        }
    }

    /// Append another render, its spans kept.
    pub fn append(&mut self, other: &Rendered) {
        let start = self.text.len();
        self.text.push_str(&other.text);
        self.outside.extend(
            other
                .outside
                .iter()
                .map(|span| start + span.start..start + span.end),
        );
    }

    /// The whole text, as the record carries it.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The whole text, the spans given up. What takes it reads every marker
    /// in it as a marker.
    pub fn into_text(self) -> String {
        self.text
    }

    /// The spans of the text that came from outside the model.
    pub fn outside_spans(&self) -> &[Range<usize>] {
        &self.outside
    }

    /// **The text in the pieces the tokenizer takes, in order**: joined they
    /// are the text, and no piece holds a marker that any outside byte is part
    /// of. A marker the template or the model wrote is never cut.
    ///
    /// The cut falls after a spelling's first character. A spelling that opens
    /// in the renderer's own text and ends in outside text is cut where the
    /// outside text starts.
    pub fn pieces(&self, markers: &MarkerTexts) -> Vec<&str> {
        let bytes = self.text.as_bytes();
        let mut cuts = Vec::new();
        let mut searched = 0;
        for span in &self.outside {
            // Only the renderer's own bytes: a spelling that opens in the span
            // before is cut there.
            let reach = searched.max(span.start.saturating_sub(markers.longest));
            if (reach..span.start).any(|at| at + markers.longest_at(&bytes[at..]) > span.start) {
                cuts.push(span.start);
            }
            for at in span.clone() {
                if markers.longest_at(&bytes[at..]) > 0 {
                    // A marker opens here, so a character does.
                    let first = self.text[at..].chars().next().map_or(1, char::len_utf8);
                    cuts.push(at + first);
                }
            }
            searched = span.end;
        }
        cuts.dedup();
        let mut pieces = Vec::with_capacity(cuts.len() + 1);
        let mut from = 0;
        for cut in cuts {
            pieces.push(&self.text[from..cut]);
            from = cut;
        }
        pieces.push(&self.text[from..]);
        pieces
    }
}

/// The texts one vocabulary reads as a single special token wherever they
/// stand, sorted by their bytes.
///
/// **The vocabulary's and never a list held here**: the set is every special
/// token the loaded artifact declares, whichever of them a family renders.
#[derive(Debug, Clone, Default)]
pub struct MarkerTexts {
    sorted: Vec<String>,
    longest: usize,
}

impl MarkerTexts {
    /// The set, less what marks nothing: a text of white space alone, which
    /// some vocabularies declare for runs of spaces or line feeds, and a text
    /// of one character. Ordinary prose holds both, and a text of one
    /// character has no inside to cut.
    pub fn new(texts: impl IntoIterator<Item = String>) -> Self {
        let blank = |c: char| c.is_whitespace() || c == '\u{2581}';
        let mut sorted: Vec<String> = texts
            .into_iter()
            .filter(|text| text.chars().nth(1).is_some() && !text.chars().all(blank))
            .collect();
        sorted.sort_unstable();
        sorted.dedup();
        let longest = sorted.iter().map(String::len).max().unwrap_or(0);
        MarkerTexts { sorted, longest }
    }

    /// The length of the longest marker that opens `bytes`, or zero.
    fn longest_at(&self, bytes: &[u8]) -> usize {
        let mut longest = 0;
        self.each_at(bytes, |length| longest = length);
        longest
    }

    /// The first position at or after `from` where a marker opens, and the
    /// lengths of the markers that open there, the shortest first.
    pub(super) fn next_opening(&self, text: &str, from: usize) -> Option<(usize, Vec<usize>)> {
        let bytes = text.as_bytes();
        let at = (from..bytes.len()).find(|at| self.longest_at(&bytes[*at..]) > 0)?;
        let mut lengths = Vec::new();
        self.each_at(&bytes[at..], |length| lengths.push(length));
        Some((at, lengths))
    }

    /// The length of each marker that opens `bytes`, the shortest first.
    ///
    /// The candidates narrow one byte at a time, so a text built to look like
    /// the start of many markers costs a few comparisons a byte and not one
    /// comparison a marker.
    fn each_at(&self, bytes: &[u8], mut found: impl FnMut(usize)) {
        let mut held = self.sorted.as_slice();
        for (depth, byte) in bytes.iter().enumerate() {
            // Every text still held is longer than `depth` and agrees with
            // `bytes` before it.
            let from = held.partition_point(|text| text.as_bytes()[depth] < *byte);
            let to = held.partition_point(|text| text.as_bytes()[depth] <= *byte);
            held = &held[from..to];
            // A text that ends here sorts first among those that share it.
            if let Some((first, rest)) = held.split_first()
                && first.len() == depth + 1
            {
                found(depth + 1);
                held = rest;
            }
            if held.is_empty() {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests;
