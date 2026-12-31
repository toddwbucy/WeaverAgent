//! **How many save points an agent keeps, and which are marked to stay**
//! (`weaver-admin-Spec` section 4, the save points kept, and
//! `weaver-admin-operator-contract` section 8.22): the one line
//! `keep-save-points` reads on standard input, and `save-points.kept`, the
//! file admin keeps in the agent's territory. Each is judged here once, so
//! admin's root line and the service read one grammar.

use serde::{Deserialize, Serialize};

/// **How many save points an agent keeps until a person says otherwise**, on
/// the operator's ruling of 2026-12-29.
pub const KEEP_DEFAULT: u64 = 10;

/// **The largest number to keep.**
pub const KEEP_MAX: u64 = 1000;

/// **The most marks that stand at once**, so that a line for every marked
/// save point fits in the 64 KiB that `list-save-points` answers within.
pub const MARKS_HELD: usize = 100;

/// **The most bytes `keep-save-points`' input holds**, its newline included.
pub const KEEP_INPUT_BOUND: usize = 256;

/// **The most bytes `save-points.kept` holds**: [`MARKS_HELD`] marks at their
/// longest, 119 bytes and a comma each, and the frame around them.
pub const KEPT_FILE_BOUND: u64 = (MARKS_HELD as u64) * 128 + 64;

/// **The person's own mark**, the one owner that is not a pack.
pub const OWNER_PERSON: &str = "person";

/// **One mark**: the save point by its sha256, and who marked it. Two owners
/// of one save point are two marks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavePointMark {
    pub save_point: String,
    pub owner: String,
}

impl SavePointMark {
    /// Whether the digest and the owner are each of their shape.
    pub fn admitted(&self) -> bool {
        crate::is_sha256_hex(&self.save_point) && owner_admitted(&self.owner)
    }
}

/// **A mark's owner**: `person`, or a trace pack's number, `tp-` and 16
/// lowercase hex digits.
pub fn owner_admitted(owner: &str) -> bool {
    owner == OWNER_PERSON
        || owner.strip_prefix("tp-").is_some_and(|number| {
            number.len() == 16
                && number
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        })
}

/// **What `keep-save-points` is asked**, one of three, spelled on its input
/// as `{"keep":N}`, `{"mark":{...}}` or `{"unmark":{...}}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeepAsk {
    /// The number to keep, 1 to [`KEEP_MAX`].
    Keep(u64),
    Mark(SavePointMark),
    Unmark(SavePointMark),
}

impl KeepAsk {
    /// Whether every value is of its shape.
    pub fn admitted(&self) -> bool {
        match self {
            KeepAsk::Keep(number) => (1..=KEEP_MAX).contains(number),
            KeepAsk::Mark(mark) | KeepAsk::Unmark(mark) => mark.admitted(),
        }
    }
}

/// **`keep-save-points`' line**, `input` as read to its end: exactly one
/// [`KeepAsk`] as a compact JSON writer spells it, with at most one newline
/// closing it. Answers the ask, or why not.
pub fn read_ask(input: &[u8]) -> Result<KeepAsk, &'static str> {
    if input.len() > KEEP_INPUT_BOUND {
        return Err("the input passes 256 bytes");
    }
    let line = input.strip_suffix(b"\n").unwrap_or(input);
    let shape = "the line is not {\"keep\":N}, {\"mark\":{\"save_point\":\"...\",\"owner\":\"...\"}} or the same with \"unmark\"";
    let ask: KeepAsk = serde_json::from_slice(line).map_err(|_| shape)?;
    if serde_json::to_vec(&ask).ok().as_deref() != Some(line) {
        return Err(shape);
    }
    if !ask.admitted() {
        return Err(
            "the number is not 1 to 1000, the save point is not a sha256, or the owner is neither person nor tp- and 16 hex digits",
        );
    }
    Ok(ask)
}

/// **What the agent keeps**: the number, and every mark in the order it was
/// put.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kept {
    pub keep: u64,
    pub marks: Vec<SavePointMark>,
}

impl Default for Kept {
    /// What an agent whose file does not stand keeps.
    fn default() -> Self {
        Kept {
            keep: KEEP_DEFAULT,
            marks: Vec::new(),
        }
    }
}

impl Kept {
    /// **The ask done**, or none where it would put one mark more than
    /// [`MARKS_HELD`]. A mark that stands already, and one taken off that
    /// does not stand, change nothing.
    pub fn after(&self, ask: &KeepAsk) -> Option<Kept> {
        let mut kept = self.clone();
        match ask {
            KeepAsk::Keep(number) => kept.keep = *number,
            KeepAsk::Mark(mark) if kept.marks.contains(mark) => {}
            KeepAsk::Mark(_) if kept.marks.len() >= MARKS_HELD => return None,
            KeepAsk::Mark(mark) => kept.marks.push(mark.clone()),
            KeepAsk::Unmark(mark) => kept.marks.retain(|held| held != mark),
        }
        Some(kept)
    }

    /// Whether anyone has marked the save point.
    pub fn marked(&self, save_point: &str) -> bool {
        self.marks.iter().any(|mark| mark.save_point == save_point)
    }

    /// Who has marked the save point.
    pub fn owners(&self, save_point: &str) -> Vec<String> {
        self.marks
            .iter()
            .filter(|mark| mark.save_point == save_point)
            .map(|mark| mark.owner.clone())
            .collect()
    }

    /// **The file's bytes**: one compact line and its newline.
    pub fn spelled(&self) -> Vec<u8> {
        let mut bytes = serde_json::to_vec(self).expect("a number and strings render");
        bytes.push(b'\n');
        bytes
    }

    /// **The file read back**: exactly what [`Kept::spelled`] writes, its
    /// number and its marks of their shapes, no mark twice and at most
    /// [`MARKS_HELD`]. Anything else says why.
    pub fn read(bytes: &[u8]) -> Result<Kept, &'static str> {
        let kept: Kept =
            serde_json::from_slice(bytes).map_err(|_| "it is not the one object admin writes")?;
        if kept.spelled() != bytes {
            return Err("it is not spelled as admin writes it");
        }
        if !KeepAsk::Keep(kept.keep).admitted() {
            return Err("its number is not 1 to 1000");
        }
        if kept.marks.len() > MARKS_HELD {
            return Err("it holds more than 100 marks");
        }
        let sound = kept
            .marks
            .iter()
            .enumerate()
            .all(|(at, mark)| mark.admitted() && !kept.marks[..at].contains(mark));
        if !sound {
            return Err("one of its marks is out of shape or stands twice");
        }
        Ok(kept)
    }
}

#[cfg(test)]
mod tests;
