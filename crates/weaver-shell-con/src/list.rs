//! **The list of the folder** (`weaver-shell-con-Spec` section 11): the whole
//! folder in text, one line for each folder, file and link. One folder has one
//! text, so the text's SHA says what the folder held. `parse` takes only what
//! `write` writes, since a list is named by its bytes.

use std::collections::BTreeSet;
use std::fmt;

use sha2::{Digest, Sha256};

/// The first line of every list, with its newline.
pub const HEAD: &str = "# weaver files 1\n";

const SECOND: i128 = 1_000_000_000;

/// A SHA-256, written as 64 lower hex digits.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sha(pub [u8; 32]);

impl Sha {
    pub fn of(bytes: &[u8]) -> Sha {
        Sha(Sha256::digest(bytes).into())
    }

    /// The 64 lower hex digits and nothing else.
    pub fn parse(text: &[u8]) -> Option<Sha> {
        if text.len() != 64 {
            return None;
        }
        let digit = |byte: u8| match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            _ => None,
        };
        let mut sha = [0; 32];
        for (out, pair) in sha.iter_mut().zip(text.chunks(2)) {
            *out = digit(pair[0])? << 4 | digit(pair[1])?;
        }
        Some(Sha(sha))
    }
}

impl fmt::Display for Sha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl fmt::Debug for Sha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// One line of a list. A path is relative to the folder, its parts joined by
/// `/`, in the bytes the filesystem holds. A time is the last change in
/// nanoseconds since 1970.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Folder {
        path: Vec<u8>,
        mode: u32,
        time: i128,
    },
    File {
        path: Vec<u8>,
        sha: Sha,
        mode: u32,
        bytes: u64,
        time: i128,
    },
    Link {
        path: Vec<u8>,
        target: Vec<u8>,
        time: i128,
    },
}

impl Entry {
    pub fn path(&self) -> &[u8] {
        match self {
            Entry::Folder { path, .. } | Entry::File { path, .. } | Entry::Link { path, .. } => {
                path
            }
        }
    }
}

/// `%` and every byte outside `!` to `~` as `%XX`, and every other byte as it
/// is.
pub fn escape(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut text = String::with_capacity(bytes.len());
    for &byte in bytes {
        if plain(byte) {
            text.push(char::from(byte));
        } else {
            let _ = write!(text, "%{byte:02X}");
        }
    }
    text
}

fn plain(byte: u8) -> bool {
    byte.is_ascii_graphic() && byte != b'%'
}

/// The bytes a field names, where the field is the one spelling `escape` gives
/// them.
fn unescape(field: &[u8]) -> Option<Vec<u8>> {
    let digit = |byte: u8| match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    };
    let mut bytes = Vec::with_capacity(field.len());
    let mut rest = field;
    while let Some((&first, after)) = rest.split_first() {
        rest = after;
        if plain(first) {
            bytes.push(first);
            continue;
        }
        let [high, low, after @ ..] = rest else {
            return None;
        };
        let byte = digit(*high)? << 4 | digit(*low)?;
        if first != b'%' || plain(byte) {
            return None;
        }
        bytes.push(byte);
        rest = after;
    }
    Some(bytes)
}

/// One entry's line, with its newline.
pub fn line(entry: &Entry) -> String {
    match entry {
        Entry::Folder { path, mode, time } => {
            format!(
                "folder\t-\t{:04o}\t-\t{time}\t{}\n",
                mode & 0o777,
                escape(path)
            )
        }
        Entry::File {
            path,
            sha,
            mode,
            bytes,
            time,
        } => format!(
            "file\t{sha}\t{:04o}\t{bytes}\t{time}\t{}\n",
            mode & 0o777,
            escape(path)
        ),
        Entry::Link { path, target, time } => {
            format!("link\t{}\t-\t-\t{time}\t{}\n", escape(target), escape(path))
        }
    }
}

/// The list of these entries, its lines sorted by the bytes of the written
/// path.
pub fn write(entries: &[Entry]) -> String {
    let mut sorted: Vec<&Entry> = entries.iter().collect();
    sorted.sort_by_cached_key(|entry| escape(entry.path()));
    let mut text = String::from(HEAD);
    for entry in sorted {
        text.push_str(&line(entry));
    }
    text
}

/// A decimal with no sign and no leading zero.
fn number<T: std::str::FromStr>(field: &[u8]) -> Option<T> {
    let digits = !field.is_empty() && field.iter().all(u8::is_ascii_digit);
    if !digits || (field.len() > 1 && field[0] == b'0') {
        return None;
    }
    std::str::from_utf8(field).ok()?.parse().ok()
}

/// A time whose seconds the kernel's own count can hold.
fn time(field: &[u8]) -> Option<i128> {
    let (negative, digits) = match field.strip_prefix(b"-") {
        Some(digits) => (true, digits),
        None => (false, field),
    };
    let size: i128 = number(digits)?;
    if negative && size == 0 {
        return None;
    }
    let time = if negative { -size } else { size };
    i64::try_from(time.div_euclid(SECOND)).ok()?;
    Some(time)
}

/// Four octal digits of the permission bits alone.
fn mode(field: &[u8]) -> Option<u32> {
    let [b'0', rest @ ..] = field else {
        return None;
    };
    if rest.len() != 3 {
        return None;
    }
    rest.iter().try_fold(0, |mode, byte| match byte {
        b'0'..=b'7' => Some(mode << 3 | u32::from(byte - b'0')),
        _ => None,
    })
}

/// Parts joined by `/`, none empty, `.` or `..`, and no NUL, which no name
/// holds.
fn relative(path: &[u8]) -> bool {
    !path.contains(&0)
        && path
            .split(|&byte| byte == b'/')
            .all(|part| !matches!(part, b"" | b"." | b".."))
}

/// **Parse a list whole.** It takes only what `write` writes, and each refusal
/// names its line.
pub fn parse(text: &[u8]) -> Result<Vec<Entry>, String> {
    let Some(body) = text.strip_prefix(HEAD.as_bytes()) else {
        return Err("line 1: not the head of a list".to_string());
    };
    let mut entries = Vec::new();
    if body.is_empty() {
        return Ok(entries);
    }
    let Some(body) = body.strip_suffix(b"\n") else {
        let last = 1 + body.split(|&byte| byte == b'\n').count();
        return Err(format!("line {last}: no newline at its end"));
    };
    let mut folders: BTreeSet<&[u8]> = BTreeSet::new();
    let mut before: Option<&[u8]> = None;
    for (index, row) in body.split(|&byte| byte == b'\n').enumerate() {
        let fault = |why: &str| format!("line {}: {why}", index + 2);
        let mut fields = row.split(|&byte| byte == b'\t');
        let mut six: [&[u8]; 6] = [b""; 6];
        for field in &mut six {
            *field = fields.next().ok_or_else(|| fault("not six fields"))?;
        }
        if fields.next().is_some() {
            return Err(fault("not six fields"));
        }
        let [kind, value, bits, size, when, written] = six;
        let path = unescape(written).ok_or_else(|| fault("a path's spelling"))?;
        if !relative(&path) {
            return Err(fault("not a path beneath the folder"));
        }
        // The written path, since its order is the list's, and each path has
        // one.
        if before.is_some_and(|before| before >= written) {
            return Err(fault("out of order"));
        }
        before = Some(written);
        if let Some(slash) = written.iter().rposition(|&byte| byte == b'/')
            && !folders.contains(&written[..slash])
        {
            return Err(fault("no folder line for its parent"));
        }
        let time = time(when).ok_or_else(|| fault("a time"))?;
        let entry = match kind {
            b"folder" if value == b"-" && size == b"-" => {
                folders.insert(written);
                Entry::Folder {
                    path,
                    mode: mode(bits).ok_or_else(|| fault("a mode"))?,
                    time,
                }
            }
            b"file" => Entry::File {
                path,
                sha: Sha::parse(value).ok_or_else(|| fault("a SHA"))?,
                mode: mode(bits).ok_or_else(|| fault("a mode"))?,
                bytes: number(size).ok_or_else(|| fault("a size"))?,
                time,
            },
            b"link" if bits == b"-" && size == b"-" => {
                let target = unescape(value)
                    .filter(|target| !target.is_empty() && !target.contains(&0))
                    .ok_or_else(|| fault("a target"))?;
                Entry::Link { path, target, time }
            }
            _ => return Err(fault("not a folder, a file or a link")),
        };
        entries.push(entry);
    }
    Ok(entries)
}

#[cfg(test)]
mod tests;
