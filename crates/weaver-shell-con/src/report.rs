//! **The `files` line** (`weaver-shell-con-Spec` section 12, contract section
//! 3): what a call changed, sent before the answer line. It is for the trace
//! and no model, so it has a room of its own and not the answer's.

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::fit::{self, Kind, Line};
use crate::list::{self, Sha};
use crate::picture::{Change, Changes};

/// **The most bytes the line's object may take as the gate's message carries
/// it**, its quotes among them. A copy of `weaver-types`' `FILES_LINE_BOUND`,
/// which `tests/manifest.rs` holds it to.
pub const FILES_LINE_BOUND: u64 = 60_000;

/// What the answer says of the line: the two counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    pub changed: u64,
    pub unread: u64,
}

impl Tally {
    pub fn of(changes: &Changes) -> Tally {
        Tally {
            changed: changes.list.len() as u64,
            unread: changes.unread,
        }
    }

    /// The answer's members: `files_changed`, and `files_unread` where it is
    /// not 0.
    pub fn members(self) -> String {
        let mut members = format!(",\"files_changed\":{}", self.changed);
        if self.unread != 0 {
            members.push_str(&format!(",\"files_unread\":{}", self.unread));
        }
        members
    }
}

/// **The digest of every change**, those the line leaves out among them: for
/// each, in the list's order, `what`, `kind`, `bytes`, `before`, `after` and
/// `path`, tab-separated and closed by a newline, `-` for a `null`.
fn digest(changes: &[Change]) -> Sha {
    let mut all = Sha256::new();
    let or_dash = |sha: Option<Sha>| sha.map_or_else(|| "-".to_owned(), |sha| sha.to_string());
    for change in changes {
        all.update(
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\n",
                change.what.word(),
                change.kind.word(),
                change
                    .bytes
                    .map_or_else(|| "-".to_owned(), |bytes| bytes.to_string()),
                or_dash(change.before),
                or_dash(change.after),
                list::escape(&change.path),
            )
            .as_bytes(),
        );
    }
    Sha(all.finalize().into())
}

/// One change as the line carries it. A path is spelled as in a list.
fn entry(change: &Change) -> String {
    let string = |text: &str| Value::from(text).to_string();
    let sha = |sha: Option<Sha>| sha.map_or_else(|| "null".to_owned(), |sha| format!("\"{sha}\""));
    format!(
        "{{\"path\":{},\"kind\":\"{}\",\"what\":\"{}\",\"bytes\":{},\"before\":{},\"after\":{}}}",
        string(&list::escape(&change.path)),
        change.kind.word(),
        change.what.word(),
        change
            .bytes
            .map_or_else(|| "null".to_owned(), |bytes| bytes.to_string()),
        sha(change.before),
        sha(change.after),
    )
}

/// **The line of the call `id`**: as many entries as fit, in their order, with
/// the count and the digest of all of them. `None` where not even the line with
/// no entry fits, which no `id` of a request comes to.
pub fn line(id: &str, changes: &Changes) -> Option<Line> {
    let count = changes.list.len() as u64;
    let digest = digest(&changes.list);
    let object = |files: &str, left_out: u64| {
        format!(
            "{{\"id\":{},\"count\":{count},\"digest\":\"{digest}\",\"files\":[{files}],\
             \"left_out\":{left_out},\"unread\":{}}}",
            Value::from(id),
            changes.unread,
        )
    };
    // `left_out` is costed at `count`'s digits, which it never passes.
    let mut room = Kind::Files
        .room(FILES_LINE_BOUND)
        .checked_sub(fit::rendered(&object("", count)))?;
    let mut files = String::new();
    let mut kept = 0;
    for change in &changes.list {
        let entry = entry(change);
        let comma = usize::from(kept > 0);
        let cost = comma + fit::rendered(&entry);
        if cost > room {
            break;
        }
        room -= cost;
        if comma == 1 {
            files.push(',');
        }
        files.push_str(&entry);
        kept += 1;
    }
    Line::judged(Kind::Files, &object(&files, count - kept), FILES_LINE_BOUND)
}

#[cfg(test)]
mod tests;
