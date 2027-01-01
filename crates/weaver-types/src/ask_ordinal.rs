//! **The number an ask of the state seam carries, and its answer echoes**, so
//! that a late answer is told from the next ask's
//! (`weaver-coordinator-state-contract` section 2). Both ends write and read it
//! here: it is the frame's last member, so a frame is read without it as the
//! contract gives each ask and answer.

const NAME: &str = ",\"ordinal\":";

/// The most octets the number adds to a frame.
pub const ORDINAL_BYTES: usize = NAME.len() + 20;

/// `frame`, one JSON object and its line feed, with `ordinal` as its last
/// member.
pub fn with_ordinal(frame: &str, ordinal: u64) -> String {
    let object = frame.trim_end_matches('\n');
    let open = object.strip_suffix('}').unwrap_or(object);
    format!("{open}{NAME}{ordinal}}}\n")
}

/// A line's number, and the line without it. `None` where its last member is
/// no number of this kind.
pub fn split_ordinal(line: &str) -> Option<(u64, String)> {
    let (open, digits) = line.strip_suffix('}')?.rsplit_once(NAME)?;
    let ordinal: u64 = digits.parse().ok()?;
    // Spelled as `with_ordinal` spells it: no sign, and no zero ahead.
    (ordinal.to_string() == digits).then(|| (ordinal, format!("{open}}}")))
}

#[cfg(test)]
mod tests;
