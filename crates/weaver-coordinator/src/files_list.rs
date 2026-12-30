//! **The list of the files a call changed**, per `weaver-coordinator-Spec`
//! section 6 and `weaver-gate-shell-con-contract` section 3: shell-con's text,
//! which the gate hands on unread. It is read here into its shape before the
//! record takes it, so a text of another shape never stands in the trace as a
//! list. No model is given it.

use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FilesList {
    id: String,
    count: u64,
    digest: String,
    files: Vec<Changed>,
    left_out: u64,
    unread: u64,
}

/// One entry that changed. A member with no value is `null`, never absent.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Changed {
    path: String,
    kind: EntryKind,
    what: What,
    #[serde(deserialize_with = "Option::deserialize")]
    bytes: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    before: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    after: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum EntryKind {
    File,
    Folder,
    Link,
    Other,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum What {
    Made,
    Changed,
    Removed,
}

fn hex(text: &str, digits: usize) -> bool {
    text.len() == digits
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// **The list of the call `id`**, or none where `text` is not one: a member
/// absent, unknown or repeated, a `sha` or a path out of its spelling, or a
/// count that is not its entries and those left out.
pub(crate) fn read(text: &str, id: &str) -> Option<FilesList> {
    let list: FilesList = serde_json::from_str(text).ok()?;
    let sha = |sha: &Option<String>| sha.as_deref().is_none_or(|sha| hex(sha, 64));
    let entry = |entry: &Changed| {
        // A path is spelled as in a list: no space, control or byte past
        // ASCII stands in it as itself.
        !entry.path.is_empty()
            && entry.path.bytes().all(|byte| byte.is_ascii_graphic())
            && sha(&entry.before)
            && sha(&entry.after)
    };
    let counted = u64::try_from(list.files.len())
        .ok()
        .and_then(|kept| kept.checked_add(list.left_out));
    (list.id == id
        && hex(&list.digest, 64)
        && counted == Some(list.count)
        && list.files.iter().all(entry))
    .then_some(list)
}

#[cfg(test)]
mod tests;
