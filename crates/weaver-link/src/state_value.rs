//! conforms: web-a-state-value-is-the-write-grammars-in-the-boards-spelling
//!
//! **A state entry's value, checked by the loop contract's write grammar**
//! (Spec 6.4, Prepare state; the operator's design of 2026-12-10). A value
//! the person or Claude Code drafts is one the agent's `write` would take:
//! objects, arrays, strings, integers from -2^63 to 2^64 - 1, true, false
//! and null, null never the whole value, no number with a fraction or an
//! exponent and no -0, nesting at most 64 levels, and at most 61,440 bytes
//! in its compact spelling. The rule is the board's `check_written`
//! (`loop-runner/weaver_board.py`), ported here so a draft is checked
//! before any record.
//!
//! **The spelling kept is the board's own**: Python's `json.dumps` with
//! `ensure_ascii=False` and no spaces, as the board's `encode` writes, its
//! object members in the order written. So the digest Weaver Web keeps of a
//! value is the digest the agent takes of what it holds. The value is parsed
//! here into an ordered tree, never through `serde_json::Value`, whose map
//! sorts its keys in this build. An object naming a key twice is refused,
//! since the board would keep one of the two and the spelling would not be
//! what the person wrote.

/// **A key's bound**, in bytes of UTF-8: 1 to this.
pub const KEY_BYTES: usize = 255;
/// **A value's bound**, in bytes of its compact spelling.
pub const WRITTEN_BOUND: usize = 61_440;
/// **The deepest a value's arrays and objects nest.**
pub const WRITTEN_DEPTH: usize = 64;
/// **The most live entries an agent declares**, the seed's count.
pub const ENTRIES_MOST: usize = 32;

/// A key that is not 1 to 255 bytes.
pub const NOT_A_KEY: &str = "A key is 1 to 255 bytes of text.";
/// A value that is not JSON.
pub const NOT_JSON: &str = "The value is not JSON.";
/// Null as the whole value.
pub const NULL_WHOLE: &str = "A written value is never null as a whole.";
/// A number the grammar refuses.
pub const NOT_AN_INTEGER: &str = "A written value holds no number with a fraction or an exponent, no -0, and no integer outside -2^63 to 2^64 - 1.";
/// Nesting past the bound.
pub const TOO_DEEP: &str = "A written value's arrays and objects nest at most 64 levels.";
/// A spelling past the bound.
pub const TOO_LONG: &str = "A written value's spelling is at most 61,440 bytes.";
/// A key named twice in one object.
pub const KEY_TWICE: &str = "A written value's object names each key once.";
/// A lone surrogate in a string.
pub const LONE_SURROGATE: &str = "A written value's strings hold no lone surrogate.";

/// **An entry's key, checked**: 1 to [`KEY_BYTES`] bytes, and no NUL, which
/// a `TEXT` column cannot hold, so it is refused here rather than by the
/// database (CodeRabbit on #416). No stored row holds one.
pub fn check_key(key: &str) -> Result<(), &'static str> {
    if key.is_empty() || key.len() > KEY_BYTES || key.contains('\0') {
        return Err(NOT_A_KEY);
    }
    Ok(())
}

/// **The shape a value is declared to take**, a closed set (the Planner's
/// answer of 2026-12-10): checked by the JSON type of the whole value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Text,
    Number,
    TrueOrFalse,
    List,
    Object,
    AnyJson,
}

impl Shape {
    /// Every shape, in the order the page offers them.
    pub const ALL: [Shape; 6] = [
        Shape::Text,
        Shape::Number,
        Shape::TrueOrFalse,
        Shape::List,
        Shape::Object,
        Shape::AnyJson,
    ];

    /// Its word, as a row and a form write it.
    pub fn word(self) -> &'static str {
        match self {
            Shape::Text => "text",
            Shape::Number => "number",
            Shape::TrueOrFalse => "true or false",
            Shape::List => "list",
            Shape::Object => "object",
            Shape::AnyJson => "any JSON",
        }
    }

    /// The shape a word names.
    pub fn of(word: &str) -> Option<Shape> {
        Shape::ALL.into_iter().find(|s| s.word() == word)
    }

    /// Whether a checked value takes this shape.
    pub fn fits(self, value: &Written) -> bool {
        matches!(
            (self, &value.top),
            (Shape::AnyJson, _)
                | (Shape::Text, Top::Text)
                | (Shape::Number, Top::Number)
                | (Shape::TrueOrFalse, Top::TrueOrFalse)
                | (Shape::List, Top::List)
                | (Shape::Object, Top::Object)
        )
    }

    /// The sentence where a value is not of this shape.
    pub fn misfit(self) -> String {
        format!("The entry's value is declared as {}.", self.word())
    }
}

/// The JSON type of a whole value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Top {
    Text,
    Number,
    TrueOrFalse,
    List,
    Object,
}

/// **A value checked by the write grammar**: its compact spelling, the
/// board's own, and its whole value's JSON type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The compact spelling, at most [`WRITTEN_BOUND`] bytes. Private, so a
    /// checked spelling is never replaced beside the top it was checked
    /// with (CodeRabbit on #416): a new value is a new [`written`].
    spelling: String,
    top: Top,
}

impl Written {
    /// The compact spelling, as checked.
    pub fn spelling(&self) -> &str {
        &self.spelling
    }

    /// The spelling's SHA-256, lower-case hex: the digest the agent takes.
    pub fn sha256(&self) -> String {
        crate::link::admin_service::sha256_hex(self.spelling.as_bytes())
    }
}

/// **A value's text, checked and spelled**: JSON of the write grammar, its
/// spelling the board's, at most [`WRITTEN_BOUND`] bytes. Each refusal is
/// one of this module's sentences.
pub fn written(text: &str) -> Result<Written, &'static str> {
    let mut p = Parser {
        s: text.as_bytes(),
        at: 0,
        out: String::with_capacity(text.len().min(WRITTEN_BOUND + 1)),
    };
    p.space();
    let top = match p.peek() {
        Some(b'n') => {
            p.word(b"null")?;
            p.space();
            if p.at != p.s.len() {
                return Err(NOT_JSON);
            }
            return Err(NULL_WHOLE);
        }
        Some(b'"') => Top::Text,
        Some(b'{') => Top::Object,
        Some(b'[') => Top::List,
        Some(b't') | Some(b'f') => Top::TrueOrFalse,
        Some(b'-' | b'0'..=b'9') => Top::Number,
        _ => return Err(NOT_JSON),
    };
    p.value(0)?;
    p.space();
    if p.at != p.s.len() {
        return Err(NOT_JSON);
    }
    if p.out.len() > WRITTEN_BOUND {
        return Err(TOO_LONG);
    }
    Ok(Written {
        spelling: p.out,
        top,
    })
}

/// **A seed's frame's bound**, 262,144 bytes: the `length` an operator
/// contract `seed_state` names at most (section 8.14, version 6).
pub const SEED_FRAME_BOUND: usize = 262_144;
/// A seed's frame not of its shape.
pub const NOT_THE_FRAME: &str =
    "A seed's frame is one JSON object of prompt then entries, each entry exactly key then value.";
/// A seed's frame naming a key twice.
pub const KEY_SEEDED_TWICE: &str = "A seed names each key once.";
/// A seed's frame past the entries a seed carries.
pub const TOO_MANY_SEEDED: &str = "A seed carries at most 32 entries.";
/// A seed's frame past its bound.
pub const FRAME_TOO_LONG: &str = "A seed's frame is at most 262,144 bytes.";

/// **A seed's frame, read** (the operator contract's section 8.14): its
/// prompt's text and each entry's key and value, in the order written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedFrame {
    pub prompt: String,
    pub entries: Vec<(String, Written)>,
}

/// **A seed's frame, written** (section 8.14): one JSON object, `prompt`
/// then `entries`, each entry `key` then `value`, in the board's compact
/// spelling with no space, the prompt and each key spelled as a value's
/// string is, each value as given. The caller gives spellings [`written`]
/// made, and reads the bytes back with [`seed_frame`] for every bound.
pub fn seed_frame_bytes<'a>(
    prompt: &str,
    entries: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Vec<u8> {
    let mut out = String::from("{\"prompt\":");
    spell_string(&mut out, prompt);
    out.push_str(",\"entries\":[");
    for (i, (key, spelling)) in entries.into_iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"key\":");
        spell_string(&mut out, key);
        out.push_str(",\"value\":");
        out.push_str(spelling);
        out.push('}');
    }
    out.push_str("]}");
    out.into_bytes()
}

/// **A seed's frame, checked as a connector checks one before it sends**
/// (section 8.14): at most [`SEED_FRAME_BOUND`] bytes of one JSON object
/// with two members, `prompt` (a string) then `entries` (a list of at most
/// [`ENTRIES_MOST`] objects, each exactly `key` then `value`); each key 1 to
/// [`KEY_BYTES`] bytes and named once; each value of the write grammar,
/// never null, at most [`WRITTEN_BOUND`] bytes in its compact spelling.
/// The prompt's own rule is the install's (`admin_service::check_prompt`),
/// which the caller applies to [`SeedFrame::prompt`]. Each refusal is one of
/// this module's sentences.
pub fn seed_frame(bytes: &[u8]) -> Result<SeedFrame, &'static str> {
    if bytes.len() > SEED_FRAME_BOUND {
        return Err(FRAME_TOO_LONG);
    }
    let mut p = Parser {
        s: bytes,
        at: 0,
        out: String::new(),
    };
    p.space();
    p.expect(b'{')?;
    p.member("prompt")?;
    if p.peek() != Some(b'"') {
        return Err(NOT_THE_FRAME);
    }
    let prompt = p.string()?;
    p.space();
    p.expect(b',')?;
    p.member("entries")?;
    p.expect(b'[')?;
    p.space();
    let mut entries: Vec<(String, Written)> = Vec::new();
    if p.peek() == Some(b']') {
        p.at += 1;
    } else {
        loop {
            if entries.len() == ENTRIES_MOST {
                return Err(TOO_MANY_SEEDED);
            }
            p.expect(b'{')?;
            p.member("key")?;
            if p.peek() != Some(b'"') {
                return Err(NOT_THE_FRAME);
            }
            let key = p.string()?;
            check_key(&key)?;
            if entries.iter().any(|(k, _)| *k == key) {
                return Err(KEY_SEEDED_TWICE);
            }
            p.space();
            p.expect(b',')?;
            p.member("value")?;
            let value = p.seeded()?;
            p.space();
            p.expect(b'}')?;
            p.space();
            entries.push((key, value));
            match p.peek() {
                Some(b',') => {
                    p.at += 1;
                    p.space();
                }
                Some(b']') => {
                    p.at += 1;
                    break;
                }
                _ => return Err(NOT_THE_FRAME),
            }
        }
    }
    p.space();
    p.expect(b'}')?;
    p.space();
    if p.at != p.s.len() {
        return Err(NOT_THE_FRAME);
    }
    Ok(SeedFrame { prompt, entries })
}

/// **A compact spelling indented**, two spaces a level, for the page to
/// show and the difference to compare line by line: each member and item
/// on its own line, `": "` after a key, an empty object or list kept as
/// `{}` or `[]`, and every string as it was spelled, so the members stand
/// in the order written. Only a spelling [`written`] made is indented
/// faithfully; it is the page's view and never kept.
pub fn indented(spelling: &str) -> String {
    let mut out = String::with_capacity(spelling.len() * 2);
    let mut depth = 0usize;
    let mut chars = spelling.chars().peekable();
    let newline = |out: &mut String, depth: usize| {
        out.push('\n');
        for _ in 0..depth {
            out.push_str("  ");
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                out.push('"');
                while let Some(c) = chars.next() {
                    out.push(c);
                    match c {
                        '\\' => {
                            if let Some(escaped) = chars.next() {
                                out.push(escaped);
                            }
                        }
                        '"' => break,
                        _ => {}
                    }
                }
            }
            '{' | '[' => {
                out.push(c);
                if matches!(chars.peek(), Some('}' | ']')) {
                    out.push(chars.next().unwrap_or(if c == '{' { '}' } else { ']' }));
                } else {
                    depth += 1;
                    newline(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                newline(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(',');
                newline(&mut out, depth);
            }
            ':' => out.push_str(": "),
            c => out.push(c),
        }
    }
    out
}

/// A parser writing the spelling as it reads.
struct Parser<'a> {
    s: &'a [u8],
    at: usize,
    out: String,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.at).copied()
    }

    /// JSON's whitespace: space, tab, line feed and carriage return.
    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn word(&mut self, w: &[u8]) -> Result<(), &'static str> {
        if self.s[self.at..].starts_with(w) {
            self.at += w.len();
            Ok(())
        } else {
            Err(NOT_JSON)
        }
    }

    /// The byte `b` next, or the frame is not of its shape.
    fn expect(&mut self, b: u8) -> Result<(), &'static str> {
        if self.peek() == Some(b) {
            self.at += 1;
            Ok(())
        } else {
            Err(NOT_THE_FRAME)
        }
    }

    /// **The member `name`'s key and its colon**, with the space about
    /// them, or the frame is not of its shape.
    fn member(&mut self, name: &str) -> Result<(), &'static str> {
        self.space();
        if self.peek() != Some(b'"') || self.string()? != name {
            return Err(NOT_THE_FRAME);
        }
        self.space();
        self.expect(b':')?;
        self.space();
        Ok(())
    }

    /// **An entry's value in a seed's frame**: a value of the write
    /// grammar as [`written`] reads one, never null, its spelling the
    /// board's.
    fn seeded(&mut self) -> Result<Written, &'static str> {
        let top = match self.peek() {
            Some(b'n') => return Err(NULL_WHOLE),
            Some(b'"') => Top::Text,
            Some(b'{') => Top::Object,
            Some(b'[') => Top::List,
            Some(b't') | Some(b'f') => Top::TrueOrFalse,
            Some(b'-' | b'0'..=b'9') => Top::Number,
            _ => return Err(NOT_JSON),
        };
        self.out.clear();
        self.value(0)?;
        if self.out.len() > WRITTEN_BOUND {
            return Err(TOO_LONG);
        }
        Ok(Written {
            spelling: std::mem::take(&mut self.out),
            top,
        })
    }

    /// The spelling past its bound stops the read: nothing longer is kept.
    fn bounded(&self) -> Result<(), &'static str> {
        if self.out.len() > WRITTEN_BOUND {
            Err(TOO_LONG)
        } else {
            Ok(())
        }
    }

    /// One value at `depth`, the number of containers it sits in.
    fn value(&mut self, depth: usize) -> Result<(), &'static str> {
        self.bounded()?;
        match self.peek() {
            Some(b'n') => {
                self.word(b"null")?;
                self.out.push_str("null");
            }
            Some(b't') => {
                self.word(b"true")?;
                self.out.push_str("true");
            }
            Some(b'f') => {
                self.word(b"false")?;
                self.out.push_str("false");
            }
            Some(b'"') => {
                let s = self.string()?;
                spell_string(&mut self.out, &s);
            }
            Some(b'-' | b'0'..=b'9') => self.number()?,
            Some(b'[') => {
                if depth >= WRITTEN_DEPTH {
                    return Err(TOO_DEEP);
                }
                self.at += 1;
                self.out.push('[');
                self.space();
                if self.peek() == Some(b']') {
                    self.at += 1;
                } else {
                    loop {
                        self.space();
                        self.value(depth + 1)?;
                        self.space();
                        match self.peek() {
                            Some(b',') => {
                                self.at += 1;
                                self.out.push(',');
                            }
                            Some(b']') => {
                                self.at += 1;
                                break;
                            }
                            _ => return Err(NOT_JSON),
                        }
                    }
                }
                self.out.push(']');
            }
            Some(b'{') => {
                if depth >= WRITTEN_DEPTH {
                    return Err(TOO_DEEP);
                }
                self.at += 1;
                self.out.push('{');
                self.space();
                let mut keys: std::collections::HashSet<String> = std::collections::HashSet::new();
                if self.peek() == Some(b'}') {
                    self.at += 1;
                } else {
                    loop {
                        self.space();
                        if self.peek() != Some(b'"') {
                            return Err(NOT_JSON);
                        }
                        let key = self.string()?;
                        if !keys.insert(key.clone()) {
                            return Err(KEY_TWICE);
                        }
                        spell_string(&mut self.out, &key);
                        self.space();
                        if self.peek() != Some(b':') {
                            return Err(NOT_JSON);
                        }
                        self.at += 1;
                        self.out.push(':');
                        self.space();
                        self.value(depth + 1)?;
                        self.space();
                        match self.peek() {
                            Some(b',') => {
                                self.at += 1;
                                self.out.push(',');
                            }
                            Some(b'}') => {
                                self.at += 1;
                                break;
                            }
                            _ => return Err(NOT_JSON),
                        }
                    }
                }
                self.out.push('}');
            }
            _ => return Err(NOT_JSON),
        }
        self.bounded()
    }

    /// A number: JSON's grammar, then the write grammar's integers alone.
    fn number(&mut self) -> Result<(), &'static str> {
        let start = self.at;
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        match self.peek() {
            Some(b'0') => self.at += 1,
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.at += 1;
                }
            }
            _ => return Err(NOT_JSON),
        }
        let mut integer = true;
        if self.peek() == Some(b'.') {
            integer = false;
            self.at += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(NOT_JSON);
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.at += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            integer = false;
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(NOT_JSON);
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.at += 1;
            }
        }
        let literal = std::str::from_utf8(&self.s[start..self.at]).map_err(|_| NOT_JSON)?;
        if !integer || literal == "-0" {
            return Err(NOT_AN_INTEGER);
        }
        let n: i128 = literal.parse().map_err(|_| NOT_AN_INTEGER)?;
        if !(-(1i128 << 63)..(1i128 << 64)).contains(&n) {
            return Err(NOT_AN_INTEGER);
        }
        self.out.push_str(literal);
        Ok(())
    }

    /// A string's text, its escapes read.
    fn string(&mut self) -> Result<String, &'static str> {
        self.at += 1;
        let mut text = String::new();
        loop {
            let start = self.at;
            while let Some(b) = self.peek() {
                if b == b'"' || b == b'\\' || b < 0x20 {
                    break;
                }
                self.at += 1;
            }
            text.push_str(std::str::from_utf8(&self.s[start..self.at]).map_err(|_| NOT_JSON)?);
            if text.len() > WRITTEN_BOUND {
                return Err(TOO_LONG);
            }
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(text);
                }
                Some(b'\\') => {
                    self.at += 1;
                    let e = self.peek().ok_or(NOT_JSON)?;
                    self.at += 1;
                    match e {
                        b'"' => text.push('"'),
                        b'\\' => text.push('\\'),
                        b'/' => text.push('/'),
                        b'b' => text.push('\u{8}'),
                        b'f' => text.push('\u{c}'),
                        b'n' => text.push('\n'),
                        b'r' => text.push('\r'),
                        b't' => text.push('\t'),
                        b'u' => {
                            let first = self.hex4()?;
                            let c = if (0xD800..0xDC00).contains(&first) {
                                if !self.s[self.at..].starts_with(b"\\u") {
                                    return Err(LONE_SURROGATE);
                                }
                                self.at += 2;
                                let second = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&second) {
                                    return Err(LONE_SURROGATE);
                                }
                                0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
                            } else if (0xDC00..0xE000).contains(&first) {
                                return Err(LONE_SURROGATE);
                            } else {
                                first
                            };
                            text.push(char::from_u32(c).ok_or(NOT_JSON)?);
                        }
                        _ => return Err(NOT_JSON),
                    }
                }
                _ => return Err(NOT_JSON),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, &'static str> {
        let digits = self.s.get(self.at..self.at + 4).ok_or(NOT_JSON)?;
        let digits = std::str::from_utf8(digits).map_err(|_| NOT_JSON)?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(NOT_JSON);
        }
        self.at += 4;
        u32::from_str_radix(digits, 16).map_err(|_| NOT_JSON)
    }
}

/// **A string as Python's `json.dumps` writes it with `ensure_ascii`
/// off**: a quote, a backslash and the control characters escaped, the
/// five with short forms by them, the rest as `\u00xx` in lower case;
/// every other character as itself.
fn spell_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// **Whether an entry's key is a laid table's, or a part's of one**
/// (the operator contract's section 8.16): a table's name, or that name, a
/// `.` and one or more digits, which the root program judges as a part of
/// the table's rows whatever follows the `.`. Install state sends each
/// table itself, and Seed sends no table's rows, so a keyed entry of
/// either shape is refused on both.
pub fn names_a_table<'a>(key: &str, tables: impl IntoIterator<Item = &'a str>) -> bool {
    tables.into_iter().any(|table| {
        key == table
            || key
                .strip_prefix(table)
                .and_then(|rest| rest.strip_prefix('.'))
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::examples::EXAMPLE_FRAME;

    /// **A value is spelled as the board's `encode` writes it**: no space,
    /// object members in the order written, escapes as Python's, a
    /// character past ASCII as itself; every spelling below is the one
    /// `json.dumps(v, ensure_ascii=False, separators=(",", ":"))` gives.
    ///
    /// Perturbation (measured 2026-12-10): spell the value again through
    /// `serde_json::Value`, whose map sorts its keys, and the first value is
    /// spelled with `a` before `b`.
    #[test]
    fn a_value_is_spelled_as_the_board_writes_it() {
        for (text, spelled) in [
            (
                "{ \"b\" : 1 , \"a\" : [ true , false , null ] }",
                r#"{"b":1,"a":[true,false,null]}"#,
            ),
            ("\"caf\\u00e9 \\/ \\u0041\"", "\"caf\u{e9} / A\""),
            (
                "\"tab\\there\\u0001\\u007f\"",
                "\"tab\\there\\u0001\u{7f}\"",
            ),
            ("\"\\ud83d\\ude00\"", "\"\u{1f600}\""),
            (
                "[18446744073709551615, -9223372036854775808, 0, -1]",
                "[18446744073709551615,-9223372036854775808,0,-1]",
            ),
            ("\n  \"verbs\"  \n", "\"verbs\""),
            ("{}", "{}"),
            ("[[]]", "[[]]"),
        ] {
            assert_eq!(
                written(text).map(|w| w.spelling),
                Ok(spelled.to_owned()),
                "{text}"
            );
        }
    }

    /// **The spelling is the board's own `encode`, byte for byte**
    /// (the Planner's word of 2026-12-10): each value below, its keys out
    /// of order, its strings holding escapes, control characters and
    /// characters past ASCII, its integers at both ends, is checked and
    /// spelled by the board that ships, `loop-runner/weaver_board.py`, under `python3 -I -B`,
    /// and the spelling here is the same bytes. A Python is needed, and the
    /// test fails without one, never passing by skipping.
    ///
    /// Perturbation (measured 2026-12-10): spell `/` as `\/`, and the
    /// first value's spelling differs from the board's.
    #[test]
    fn the_spelling_is_the_boards_encode() {
        let path = std::env::var_os("PATH").expect("the test's PATH");
        let python = std::env::split_paths(&path)
            .map(|dir| dir.join("python3"))
            .find(|p| p.is_file())
            .expect("no python3 on the test's PATH");
        let library = concat!(env!("CARGO_MANIFEST_DIR"), "/../../loop-runner");
        let script = format!(
            "import sys, json\nsys.path.insert(0, {library:?})\nimport weaver_board as b\n\
             v = json.loads(sys.stdin.read())\nb.check_written(v)\nsys.stdout.buffer.write(b.encode(v))\n"
        );
        for text in [
            r#"{"zeta": "a/b \"q\" \\ \u0007 \t\n", "alpha": [1, -2, {"y": null, "x": true}], "mid": "caf\u00e9 \ud83d\ude00 \u2028 \u007f"}"#,
            "[18446744073709551615, -9223372036854775808, false, \"\"]",
            "\"approved verbs: halt, start, stop\"",
            "{\"b\": {}, \"a\": []}",
        ] {
            let mut child = std::process::Command::new(&python)
                .args(["-I", "-B", "-c", &script])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            use std::io::Write as _;
            child
                .stdin
                .take()
                .unwrap()
                .write_all(text.as_bytes())
                .unwrap();
            let out = child.wait_with_output().unwrap();
            assert!(out.status.success(), "{text}: {out:?}");
            let ours = written(text).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert_eq!(ours.spelling.as_bytes(), out.stdout.as_slice(), "{text}");
        }
    }

    /// **A value the grammar refuses is refused with its sentence**, the
    /// board's cases: null whole, a fraction, an exponent, -0, an integer
    /// past either end, nesting at 65, a spelling past 61,440 bytes, a key
    /// twice, a lone surrogate, and text that is not JSON.
    ///
    /// Perturbation (measured 2026-12-10): let -0 through, and it is
    /// spelled.
    #[test]
    fn a_value_the_grammar_refuses_is_refused() {
        let deep = format!("{}{}", "[".repeat(65), "]".repeat(65));
        let at_bound = format!("{}{}", "[".repeat(64), "]".repeat(64));
        assert!(written(&at_bound).is_ok(), "64 levels nest");
        let long = format!("\"{}\"", "a".repeat(WRITTEN_BOUND - 1));
        let longest = format!("\"{}\"", "a".repeat(WRITTEN_BOUND - 2));
        assert!(written(&longest).is_ok(), "61,440 bytes is a value");
        for (text, why) in [
            ("null", NULL_WHOLE),
            (" null ", NULL_WHOLE),
            ("1.5", NOT_AN_INTEGER),
            ("1e3", NOT_AN_INTEGER),
            ("-0", NOT_AN_INTEGER),
            ("[-0]", NOT_AN_INTEGER),
            ("18446744073709551616", NOT_AN_INTEGER),
            ("-9223372036854775809", NOT_AN_INTEGER),
            (deep.as_str(), TOO_DEEP),
            (long.as_str(), TOO_LONG),
            ("{\"a\":1,\"a\":2}", KEY_TWICE),
            ("\"\\ud800\"", LONE_SURROGATE),
            ("\"\\udc00\"", LONE_SURROGATE),
            ("", NOT_JSON),
            ("verbs", NOT_JSON),
            ("[1,]", NOT_JSON),
            ("01", NOT_JSON),
            ("\"a\" \"b\"", NOT_JSON),
            ("\"line\nbreak\"", NOT_JSON),
        ] {
            assert_eq!(written(text), Err(why), "{text:?}");
        }
        assert!(written("[null]").is_ok(), "null within a value");
    }

    /// **A key is 1 to 255 bytes; a value's shape is its whole JSON type**.
    #[test]
    fn a_key_is_bounded_and_a_shape_is_the_values_type() {
        assert_eq!(check_key(""), Err(NOT_A_KEY));
        assert_eq!(check_key(&"k".repeat(256)), Err(NOT_A_KEY));
        assert!(check_key(&"k".repeat(255)).is_ok());
        assert!(check_key("approved verbs").is_ok());
        let fits = |shape: Shape, text: &str| shape.fits(&written(text).unwrap());
        assert!(fits(Shape::Text, "\"a\""));
        assert!(!fits(Shape::Text, "1"));
        assert!(fits(Shape::Number, "-3"));
        assert!(fits(Shape::TrueOrFalse, "false"));
        assert!(fits(Shape::List, "[1]"));
        assert!(!fits(Shape::List, "{}"));
        assert!(fits(Shape::Object, "{}"));
        assert!(fits(Shape::AnyJson, "[{}]"));
        for shape in Shape::ALL {
            assert_eq!(Shape::of(shape.word()), Some(shape));
        }
        assert_eq!(Shape::of("free text"), None);
    }

    /// **A spelling indented keeps its members in the order written and
    /// its strings as spelled**: braces, commas, colons and an escaped
    /// quote inside a string stay in it, and an empty object or list stays
    /// on its line.
    ///
    /// Perturbation (measured 2026-12-11): break lines at a comma inside a
    /// string too, and the string `"a, b"` is split.
    #[test]
    fn a_spelling_indented_keeps_its_order_and_its_strings() {
        let w = written(r#"{"b":[1,{}],"a":"x, {y}: \"z\"","c":[],"d":{"e":true}}"#).unwrap();
        assert_eq!(
            indented(&w.spelling),
            "{\n  \"b\": [\n    1,\n    {}\n  ],\n  \"a\": \"x, {y}: \\\"z\\\"\",\n  \"c\": [],\n  \"d\": {\n    \"e\": true\n  }\n}"
        );
        assert_eq!(indented(r#""a, b""#), r#""a, b""#);
        assert_eq!(indented("12"), "12");
    }

    /// **A seed's frame is written and read as the contract writes it**:
    /// the example's prompt and two entries written are its 162 bytes, of
    /// the digest the transcript names, and read back are the same prompt,
    /// keys and spellings; spaces between its tokens are read, and a seed
    /// of no entry is the prompt alone.
    ///
    /// Perturbation (measured 2026-12-11): write a space after the frame's
    /// colons, and the 162 bytes are not the example's.
    #[test]
    fn a_seeds_frame_is_written_and_read_as_the_contract_writes_it() {
        let written_frame = seed_frame_bytes(
            "You are a careful assistant.",
            [
                ("approved-verbs", r#"{"verbs":["add","check"]}"#),
                ("rules", r#""Answer in one sentence.""#),
            ],
        );
        assert_eq!(written_frame, EXAMPLE_FRAME.as_bytes());
        assert_eq!(written_frame.len(), 162);
        assert_eq!(
            crate::link::admin_service::sha256_hex(&written_frame),
            "e15cdda360dbe4582c7ffe62a86cbb8faf9831a0935676fedcfa73d80440c3ab"
        );
        let read = seed_frame(EXAMPLE_FRAME.as_bytes()).unwrap();
        assert_eq!(read.prompt, "You are a careful assistant.");
        let entries: Vec<(&str, &str)> = read
            .entries
            .iter()
            .map(|(k, w)| (k.as_str(), w.spelling.as_str()))
            .collect();
        assert_eq!(
            entries,
            [
                ("approved-verbs", r#"{"verbs":["add","check"]}"#),
                ("rules", r#""Answer in one sentence.""#)
            ]
        );
        let spaced = b" { \"prompt\" : \"p\" ,\n \"entries\" : [ { \"key\" : \"k\" , \"value\" : [ 1 , 2 ] } ] } ";
        let read = seed_frame(spaced).unwrap();
        assert_eq!(read.entries[0].1.spelling, "[1,2]");
        let alone = seed_frame_bytes("p", []);
        assert_eq!(alone, br#"{"prompt":"p","entries":[]}"#);
        assert!(seed_frame(&alone).unwrap().entries.is_empty());
    }

    /// **A seed's frame outside the contract's rules is refused, each in
    /// its sentence**: members out of order or missing or added, an entry
    /// not exactly key then value, a null value, a key twice or empty, a
    /// value the write grammar refuses, 33 entries, anything after the
    /// object, and a frame past 262,144 bytes.
    ///
    /// Perturbations (measured 2026-12-11): drop the key's repeat check,
    /// and the key twice is read; drop the entries' count, and 33 are read.
    #[test]
    fn a_seeds_frame_outside_its_rules_is_refused() {
        for (frame, said) in [
            (r#"{"entries":[],"prompt":"p"}"#, NOT_THE_FRAME),
            (r#"{"prompt":"p"}"#, NOT_THE_FRAME),
            (r#"{"prompt":"p","entries":[],"more":1}"#, NOT_THE_FRAME),
            (r#"{"prompt":1,"entries":[]}"#, NOT_THE_FRAME),
            (
                r#"{"prompt":"p","entries":[{"value":1,"key":"k"}]}"#,
                NOT_THE_FRAME,
            ),
            (r#"{"prompt":"p","entries":[{"key":"k"}]}"#, NOT_THE_FRAME),
            (
                r#"{"prompt":"p","entries":[{"key":"k","value":1,"x":2}]}"#,
                NOT_THE_FRAME,
            ),
            (
                r#"{"prompt":"p","entries":[{"key":"k","value":null}]}"#,
                NULL_WHOLE,
            ),
            (
                r#"{"prompt":"p","entries":[{"key":"k","value":1},{"key":"k","value":2}]}"#,
                KEY_SEEDED_TWICE,
            ),
            (
                r#"{"prompt":"p","entries":[{"key":"","value":1}]}"#,
                NOT_A_KEY,
            ),
            (
                r#"{"prompt":"p","entries":[{"key":"k","value":1.5}]}"#,
                NOT_AN_INTEGER,
            ),
            (r#"{"prompt":"p","entries":[]}x"#, NOT_THE_FRAME),
        ] {
            assert_eq!(seed_frame(frame.as_bytes()), Err(said), "{frame}");
        }
        let thirty_three: Vec<String> = (0..33).map(|i| format!("k{i}")).collect();
        let frame = seed_frame_bytes("p", thirty_three.iter().map(|k| (k.as_str(), "1")));
        assert_eq!(seed_frame(&frame), Err(TOO_MANY_SEEDED));
        let thirty_two =
            seed_frame_bytes("p", thirty_three[..32].iter().map(|k| (k.as_str(), "1")));
        assert_eq!(seed_frame(&thirty_two).unwrap().entries.len(), 32);
        let long = vec![b' '; SEED_FRAME_BOUND + 1];
        assert_eq!(seed_frame(&long), Err(FRAME_TOO_LONG));
    }
}
