//! **The loop's write grammar, in the floor** (`weaver-types-Spec` section 4,
//! the operator's ruling of 2026-12-10 on the widened seed): the strict reading
//! of a JSON value, a key's rule, a written value's judgment and spelling
//! (`weaver-coordinator-loop-contract` section 2.2), and the canonical form of a
//! state-form seed's entries (`weaver-admin-Spec` section 4). The harness's
//! relay judges a loop's `write` with these, admin judges a seed's entries with
//! them, and the harness judges the memfd admin hands it with them, so the
//! spelling a digest is taken over is one implementation's. They are pure
//! functions over bytes and values: no digest is taken here, since the floor
//! links no hash.

use std::collections::HashSet;
use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};

/// The longest key a `write` or a `read` may carry, in bytes (the loop
/// contract's section 2.2).
pub const KEY_BYTES: usize = 255;

/// The deepest a written value's arrays and objects may nest (the loop
/// contract's section 2.2).
pub const WRITTEN_DEPTH: usize = 64;

/// The longest a written value's spelling may be, in bytes: the recorder's
/// `STATE_WRITE_VALUE_BOUND` (`weaver-trace-Spec` section 3). The trace crate
/// links no floor crate, so the number is written here and the harness, which
/// links both, pins the two equal at compile time.
pub const WRITTEN_BOUND: usize = 61440;

/// **The longest frame the tee adds a rule's pairs to**, in bytes with its
/// newline: the tee's `CARRYING_ELECTED_BOUND` (`weaver-trace-Spec` section
/// 11). A frame past it is the election's own and names no path it left out,
/// so the state member tells it by its length. The number is written here as
/// [`WRITTEN_BOUND`] is, and the harness pins the two equal.
pub const CARRYING_ELECTED_BOUND: usize = 196_608;

/// The most entries one state-form seed carries (`weaver-admin-Spec` section
/// 4): the answer names each entry's key and digest, and a verb's answer stays
/// within 64 KiB.
pub const SEED_ENTRIES_BOUND: usize = 32;

/// **The state form's frame bound** (`weaver-admin-Spec` section 4): the
/// bytes of a state-form seed, prompt and entries together, are at most this
/// many. It bounds the entries' canonical form too, which respells what the
/// frame held with no white space and no escape the strict parse requires.
pub const SEED_FRAME_BOUND: usize = 262_144;

/// **A JSON value as the contract reads it**: an integer only where it was
/// written as digits within 0 to 2^64 - 1, a negative integer kept exact apart
/// from it, every other number kept apart as a double, and every object's
/// members in order, refused where one is named twice.
#[derive(Debug, Clone, PartialEq)]
pub enum Strict {
    Null,
    Bool(bool),
    Int(u64),
    /// A negative integer, written with one minus and digits, from -2^63: no
    /// integer where a frame names one, and exact in a written value.
    Neg(i64),
    /// Every other number, as a double: `-0`, a fraction, an exponent, or an
    /// integer past 2^64 - 1 or below -2^63.
    Number(f64),
    Str(String),
    List(Vec<Strict>),
    Object(Vec<(String, Strict)>),
}

const TWICE: &str = "a member named twice in one object";

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(StrictVisitor)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Strict;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }
    fn visit_unit<E>(self) -> Result<Strict, E> {
        Ok(Strict::Null)
    }
    fn visit_none<E>(self) -> Result<Strict, E> {
        Ok(Strict::Null)
    }
    fn visit_bool<E>(self, v: bool) -> Result<Strict, E> {
        Ok(Strict::Bool(v))
    }
    // serde_json hands a literal of digits alone to `visit_u64`, a negative
    // integer from -2^63 to `visit_i64`, and `-0`, a fraction, an exponent or
    // a number past either end to `visit_f64`.
    fn visit_u64<E>(self, v: u64) -> Result<Strict, E> {
        Ok(Strict::Int(v))
    }
    fn visit_i64<E>(self, v: i64) -> Result<Strict, E> {
        Ok(Strict::Neg(v))
    }
    fn visit_f64<E>(self, v: f64) -> Result<Strict, E> {
        Ok(Strict::Number(v))
    }
    fn visit_str<E>(self, v: &str) -> Result<Strict, E> {
        Ok(Strict::Str(v.to_string()))
    }
    fn visit_string<E>(self, v: String) -> Result<Strict, E> {
        Ok(Strict::Str(v))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element::<Strict>()? {
            items.push(item);
        }
        Ok(Strict::List(items))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Strict, A::Error> {
        // A set beside the list keeps the check linear: an 8 MiB frame of
        // short members must not hold the reader's thread, whose time no
        // bound counts.
        let mut members: Vec<(String, Strict)> = Vec::new();
        let mut names: HashSet<String> = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !names.insert(key.clone()) {
                return Err(de::Error::custom(TWICE));
            }
            let value = map.next_value::<Strict>()?;
            members.push((key, value));
        }
        Ok(Strict::Object(members))
    }
}

/// **Why bytes did not read as one strict value.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseBreak {
    /// Not one JSON value.
    NotJson,
    /// An object names a member twice.
    Twice,
    /// A string holds a lone surrogate.
    Surrogate,
}

/// **Bytes read as one strict value**, or why not.
pub fn parse_strict(raw: &[u8]) -> Result<Strict, ParseBreak> {
    serde_json::from_slice(raw).map_err(|e| {
        let said = e.to_string();
        if said.contains(TWICE) {
            ParseBreak::Twice
        } else if said.contains("surrogate") || said.contains("end of hex escape") {
            // serde_json says "unexpected end of hex escape" for a leading
            // surrogate with no escape after it, and names the surrogate
            // otherwise (`read.rs`:900-960 at 1.0.151).
            ParseBreak::Surrogate
        } else {
            ParseBreak::NotJson
        }
    })
}

/// **A `write`'s or a `read`'s key**: a string of 1 to 255 bytes.
pub fn key(value: &Strict) -> Option<&str> {
    match value {
        Strict::Str(key) if !key.is_empty() && key.len() <= KEY_BYTES => Some(key),
        _ => None,
    }
}

/// **Why a written value is outside the grammar.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrittenBreak {
    /// `null` as the whole value.
    Null,
    /// A number with a fraction or an exponent, `-0`, or one past the
    /// integers' range.
    Number,
    /// Arrays and objects nested past 64 levels.
    Depth,
    /// A spelling past [`WRITTEN_BOUND`] bytes.
    Bound,
}

/// **A written value, judged and spelled** (the loop contract's section 2.2):
/// objects, arrays, strings, integers from -2^63 to 2^64 - 1, `true`, `false`
/// and `null`, `null` never the whole value, no number with a fraction or an
/// exponent and no `-0`, nesting at most 64 levels, spelled compactly with an
/// object's members in the order given and each string as `serde_json` writes
/// it, and at most [`WRITTEN_BOUND`] bytes so spelled. A member named twice and
/// a lone surrogate were refused by [`parse_strict`].
pub fn written(value: &Strict) -> Result<String, WrittenBreak> {
    if *value == Strict::Null {
        return Err(WrittenBreak::Null);
    }
    let mut spelling = String::new();
    spell(value, 0, &mut spelling)?;
    if spelling.len() > WRITTEN_BOUND {
        return Err(WrittenBreak::Bound);
    }
    Ok(spelling)
}

/// One written value's spelling onto `out`, `depth` the containers it sits in.
fn spell(value: &Strict, depth: usize, out: &mut String) -> Result<(), WrittenBreak> {
    match value {
        Strict::Null => out.push_str("null"),
        Strict::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Strict::Int(n) => out.push_str(&n.to_string()),
        Strict::Neg(n) => out.push_str(&n.to_string()),
        Strict::Number(_) => return Err(WrittenBreak::Number),
        Strict::Str(text) => out.push_str(&quoted(text)),
        Strict::List(items) => {
            if depth >= WRITTEN_DEPTH {
                return Err(WrittenBreak::Depth);
            }
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                spell(item, depth + 1, out)?;
            }
            out.push(']');
        }
        Strict::Object(members) => {
            if depth >= WRITTEN_DEPTH {
                return Err(WrittenBreak::Depth);
            }
            out.push('{');
            for (i, (name, item)) in members.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&quoted(name));
                out.push(':');
                spell(item, depth + 1, out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

/// A string as `serde_json` writes it, quotes and escapes included.
pub fn quoted(text: &str) -> String {
    serde_json::to_string(text).expect("a string renders")
}

/// **One entry of a state-form seed, judged**: its key and its value's
/// spelling, the spelling the record holds and the entry's digest is taken
/// over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedEntry {
    pub key: String,
    pub spelling: String,
}

/// **Why a seed's `entries` array is refused** (`weaver-admin-Spec` section
/// 4, the cause `entries`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntriesBreak {
    /// `entries` is not an array.
    NotArray,
    /// More than [`SEED_ENTRIES_BOUND`] entries.
    TooMany(usize),
    /// The entry at this index is not an object of exactly `key` then `value`.
    Shape(usize),
    /// The entry at this index has a key that is not a string of 1 to 255
    /// bytes.
    Key(usize),
    /// The entry at this index has a value outside the write's grammar.
    Value(usize, WrittenBreak),
    /// The entry at this index names a key an earlier entry named.
    KeyTwice(usize),
}

impl fmt::Display for EntriesBreak {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EntriesBreak::NotArray => f.write_str("entries is not an array"),
            EntriesBreak::TooMany(n) => {
                write!(f, "{n} entries, past the bound of {SEED_ENTRIES_BOUND}")
            }
            EntriesBreak::Shape(i) => {
                write!(f, "entry {i} is not an object of exactly key then value")
            }
            EntriesBreak::Key(i) => {
                write!(
                    f,
                    "entry {i}'s key is not a string of 1 to {KEY_BYTES} bytes"
                )
            }
            EntriesBreak::Value(i, cause) => {
                let why = match cause {
                    WrittenBreak::Null => "null as a whole".to_string(),
                    WrittenBreak::Number => {
                        "a number with a fraction or an exponent, -0, or one out of range"
                            .to_string()
                    }
                    WrittenBreak::Depth => format!("nested past {WRITTEN_DEPTH} levels"),
                    WrittenBreak::Bound => format!("spelled past {WRITTEN_BOUND} bytes"),
                };
                write!(f, "entry {i}'s value is {why}")
            }
            EntriesBreak::KeyTwice(i) => write!(f, "entry {i} names a key an earlier entry named"),
        }
    }
}

/// **A seed's `entries` array, judged entry by entry** (`weaver-admin-Spec`
/// section 4): at most [`SEED_ENTRIES_BOUND`] entries, each an object of
/// exactly `key` then `value`, the key by [`key`], the value by [`written`]
/// (present, and never `null` as the whole), and no key named twice. The
/// entries come back in the array's order, which is the order the run writes
/// them in.
pub fn seed_entries(entries: &Strict) -> Result<Vec<SeedEntry>, EntriesBreak> {
    let Strict::List(items) = entries else {
        return Err(EntriesBreak::NotArray);
    };
    if items.len() > SEED_ENTRIES_BOUND {
        return Err(EntriesBreak::TooMany(items.len()));
    }
    let mut judged = Vec::with_capacity(items.len());
    let mut keys: HashSet<&str> = HashSet::new();
    for (i, item) in items.iter().enumerate() {
        let Strict::Object(members) = item else {
            return Err(EntriesBreak::Shape(i));
        };
        let [(first, k), (second, v)] = members.as_slice() else {
            return Err(EntriesBreak::Shape(i));
        };
        if first != "key" || second != "value" {
            return Err(EntriesBreak::Shape(i));
        }
        let key = key(k).ok_or(EntriesBreak::Key(i))?;
        let spelling = written(v).map_err(|cause| EntriesBreak::Value(i, cause))?;
        if !keys.insert(key) {
            return Err(EntriesBreak::KeyTwice(i));
        }
        judged.push(SeedEntry {
            key: key.to_string(),
            spelling,
        });
    }
    Ok(judged)
}

/// **The entries' canonical form** (`weaver-admin-Spec` section 4): the
/// `entries` array spelled compactly, each object's members `key` then
/// `value`, the key as `serde_json` writes a string and the value in its
/// written spelling, in the order given. Its sha256 is the entries' digest,
/// and the count is the array's length.
pub fn canonical_form(entries: &[SeedEntry]) -> String {
    let mut out = String::from("[");
    for (i, entry) in entries.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"key\":");
        out.push_str(&quoted(&entry.key));
        out.push_str(",\"value\":");
        out.push_str(&entry.spelling);
        out.push('}');
    }
    out.push(']');
    out
}

/// **Bytes that must be a canonical form, read back** (`weaver-coordinator-Spec`
/// section 6.1): they parse strictly, judge as a seed's entries, and spell
/// back to exactly themselves, so a reader takes no form but the canonical
/// one. `None` where any of that fails.
pub fn read_canonical_form(bytes: &[u8]) -> Option<Vec<SeedEntry>> {
    let parsed = parse_strict(bytes).ok()?;
    let entries = seed_entries(&parsed).ok()?;
    (canonical_form(&entries).as_bytes() == bytes).then_some(entries)
}

/// **Why a state-form seed's entries are refused** (`weaver-admin-Spec`
/// section 4, step 1, the cause `entries`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateEntriesBreak {
    /// The entry at this index does not read as one strict value.
    Entry(usize, ParseBreak),
    /// The entries, judged by [`seed_entries`].
    Entries(EntriesBreak),
}

impl fmt::Display for StateEntriesBreak {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StateEntriesBreak::Entry(i, ParseBreak::Twice) => {
                write!(f, "entry {i} names a member twice in one object")
            }
            StateEntriesBreak::Entry(i, ParseBreak::Surrogate) => {
                write!(f, "entry {i} holds a lone surrogate")
            }
            StateEntriesBreak::Entry(i, ParseBreak::NotJson) => {
                write!(f, "entry {i} is not one JSON value")
            }
            StateEntriesBreak::Entries(cause) => cause.fmt(f),
        }
    }
}

/// The top-level object's members in order, each held as its raw text, so a
/// fault inside one entry is told from a fault in the object's own shape.
struct RawMembers(Vec<(String, Box<serde_json::value::RawValue>)>);

impl<'de> Deserialize<'de> for RawMembers {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Members;
        impl<'de> Visitor<'de> for Members {
            type Value = RawMembers;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("one JSON object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<RawMembers, A::Error> {
                let mut members = Vec::new();
                let mut names: HashSet<String> = HashSet::new();
                while let Some(key) = map.next_key::<String>()? {
                    if !names.insert(key.clone()) {
                        return Err(de::Error::custom(TWICE));
                    }
                    members.push((key, map.next_value()?));
                }
                Ok(RawMembers(members))
            }
        }
        deserializer.deserialize_map(Members)
    }
}

/// A state-form object read in its shape: the prompt's text, and its entries
/// judged or why not.
pub type StateForm = (String, Result<Vec<SeedEntry>, StateEntriesBreak>);

/// **A state-form seed's bytes, read** (`weaver-admin-Spec` section 4, step
/// 1). The outer refusal is the object's shape, the cause `frame`: not one
/// object, a member other than `prompt` then `entries` or either twice,
/// `prompt` not a non-empty string, or `entries` not an array. Past it the
/// prompt comes back as its text, which the caller judges as the prompt
/// form's before it looks at the entries, and the entries, each read
/// strictly on its own and the array judged by [`seed_entries`], in the
/// array's order or with the cause `entries`.
pub fn read_state_form(bytes: &[u8]) -> Result<StateForm, &'static str> {
    const SHAPE: &str = "the object does not hold exactly prompt then entries";
    let RawMembers(members) = serde_json::from_slice(bytes)
        .map_err(|_| "not one object, or one naming a member twice")?;
    let [(first, prompt), (second, entries)] = members.as_slice() else {
        return Err(SHAPE);
    };
    if first != "prompt" || second != "entries" {
        return Err(SHAPE);
    }
    let prompt: String =
        serde_json::from_str(prompt.get()).map_err(|_| "prompt is not a string")?;
    if prompt.is_empty() {
        return Err("prompt is empty");
    }
    let items: Vec<Box<serde_json::value::RawValue>> =
        serde_json::from_str(entries.get()).map_err(|_| "entries is not an array")?;
    Ok((prompt, judge_raw_entries(&items)))
}

/// **A tables-form install's bytes, read** (`weaver-admin-operator-contract`
/// section 8.18). The outer refusal is the object's shape, the cause `frame`:
/// not one object, a member other than `entries` or more than one, or
/// `entries` not an array. Past it the entries, each read strictly on its own
/// and the array judged by [`seed_entries`], in the array's order or with the
/// cause `entries`.
pub fn read_tables_form(
    bytes: &[u8],
) -> Result<Result<Vec<SeedEntry>, StateEntriesBreak>, &'static str> {
    let RawMembers(members) = serde_json::from_slice(bytes)
        .map_err(|_| "not one object, or one naming a member twice")?;
    let [(only, entries)] = members.as_slice() else {
        return Err("the object does not hold exactly entries");
    };
    if only != "entries" {
        return Err("the object does not hold exactly entries");
    }
    let items: Vec<Box<serde_json::value::RawValue>> =
        serde_json::from_str(entries.get()).map_err(|_| "entries is not an array")?;
    Ok(judge_raw_entries(&items))
}

fn judge_raw_entries(
    items: &[Box<serde_json::value::RawValue>],
) -> Result<Vec<SeedEntry>, StateEntriesBreak> {
    if items.len() > SEED_ENTRIES_BOUND {
        return Err(StateEntriesBreak::Entries(EntriesBreak::TooMany(
            items.len(),
        )));
    }
    let parsed = items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            parse_strict(item.get().as_bytes()).map_err(|cause| StateEntriesBreak::Entry(i, cause))
        })
        .collect::<Result<Vec<_>, _>>()?;
    seed_entries(&Strict::List(parsed)).map_err(StateEntriesBreak::Entries)
}

#[cfg(test)]
mod tests;
