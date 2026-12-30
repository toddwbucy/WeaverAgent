//! **The argument vector** (`weaver-shell-con-Spec` section 2), parsed whole
//! before anything else. Admin's start step renders it from the validated
//! declaration and the root's installed values, so a vector rendered from a
//! valid declaration always parses; anything else is a fault, which the start
//! answers with the word `vector` (section 4, step 1).

use std::path::{Path, PathBuf};

use crate::fit::{ANSWER_LEAST, ANSWER_MOST};

/// The tree's place beneath shell-con's prefix, and the interpreter in it
/// (section 3). The prefix is read from shell-con's own binary, never from
/// the key.
pub const TREE: &str = "lib/weaver-shell-con-python";
pub const INTERPRETER: &str = "lib/weaver-shell-con-python/bin/python3.10";
/// The binary's place beneath the prefix: `/proc/self/exe` must end so.
pub const BINARY: &str = "/bin/weaver-shell-con";

/// The eight bounded flags, each with its range, both ends inclusive
/// (`weaver-types-Spec` section 2's ranges).
pub const BOUNDS: [(&str, u64, u64); 8] = [
    ("--code-bytes", 1_024, 4_194_304),
    ("--file-bytes", 1_024, 12_582_912),
    ("--clock-max-seconds", 1, 3_600),
    ("--address-space-bytes", 268_435_456, 68_719_476_736),
    ("--processes", 16, 4_096),
    ("--open-files", 64, 65_536),
    ("--file-size-bytes", 1_048_576, 17_179_869_184),
    ("--answer-bytes", ANSWER_LEAST, ANSWER_MOST),
];

/// The vector as parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vector {
    pub code_bytes: u64,
    pub file_bytes: u64,
    pub clock_max_seconds: u64,
    pub address_space_bytes: u64,
    pub processes: u64,
    pub open_files: u64,
    pub file_size_bytes: u64,
    /// The declaration's `tool-answer-bytes`, which every answer fits.
    pub answer_bytes: u64,
    /// The pinned interpreter's file, the fixed path under the prefix.
    pub interpreter: PathBuf,
    /// shell-con's prefix, read from its own binary.
    pub prefix: PathBuf,
    /// The uid shell-con admits, the agent's.
    pub agent_uid: u32,
}

impl Vector {
    /// **Parse the vector** (section 2): each flag exactly once as `--flag
    /// value`, each value decimal ASCII with no sign, no leading zero and no
    /// space, within its range; `--interpreter` exactly the fixed path under
    /// `exe`'s prefix (section 3); `--agent-uid` neither 0 nor `own_uid`. A
    /// missing, repeated or unknown flag, a stray argument or a value out of
    /// its grammar or range is a fault, and the fault names which.
    pub fn parse(args: &[String], exe: &Path, own_uid: u32) -> Result<Vector, String> {
        let mut seen: Vec<(&str, &str)> = Vec::new();
        let mut rest = args.iter();
        while let Some(flag) = rest.next() {
            let known = BOUNDS.iter().any(|(name, ..)| name == flag)
                || flag == "--interpreter"
                || flag == "--agent-uid";
            if !known {
                return Err(format!("an unknown flag or a stray argument: {flag:?}"));
            }
            if seen.iter().any(|(name, _)| name == flag) {
                return Err(format!("{flag} is given twice"));
            }
            let Some(value) = rest.next() else {
                return Err(format!("{flag} has no value"));
            };
            seen.push((flag.as_str(), value.as_str()));
        }
        let get = |flag: &str| -> Result<&str, String> {
            seen.iter()
                .find(|(name, _)| *name == flag)
                .map(|(_, value)| *value)
                .ok_or_else(|| format!("{flag} is missing"))
        };
        let mut bounded = [0u64; 8];
        for (slot, (flag, low, high)) in bounded.iter_mut().zip(BOUNDS) {
            let value = decimal(get(flag)?).ok_or_else(|| format!("{flag} is not decimal"))?;
            if !(low..=high).contains(&value) {
                return Err(format!("{flag} {value} is outside {low} to {high}"));
            }
            *slot = value;
        }
        let prefix = prefix_of(exe)?;
        let interpreter = PathBuf::from(get("--interpreter")?);
        let fixed = prefix.join(INTERPRETER);
        if interpreter != fixed {
            return Err(format!(
                "--interpreter {} is not {}",
                interpreter.display(),
                fixed.display()
            ));
        }
        let agent_uid = decimal(get("--agent-uid")?)
            .and_then(|uid| u32::try_from(uid).ok())
            .ok_or_else(|| "--agent-uid is not a decimal uid".to_string())?;
        if agent_uid == 0 || agent_uid == own_uid {
            return Err(format!(
                "--agent-uid {agent_uid} is root or shell-con's own"
            ));
        }
        let [
            code_bytes,
            file_bytes,
            clock_max_seconds,
            address_space_bytes,
            processes,
            open_files,
            file_size_bytes,
            answer_bytes,
        ] = bounded;
        Ok(Vector {
            code_bytes,
            file_bytes,
            clock_max_seconds,
            address_space_bytes,
            processes,
            open_files,
            file_size_bytes,
            answer_bytes,
            interpreter,
            prefix,
            agent_uid,
        })
    }

    /// **The request line's bound**, derived, never passed (contract section
    /// 4): six times the code bound or four thirds of the file bound,
    /// whichever is larger, and 64 KiB, the newline excluded.
    pub fn request_bound(&self) -> u64 {
        (self.code_bytes * 6).max(self.file_bytes.div_ceil(3) * 4) + 65_536
    }

    /// The clock's maximum in milliseconds, `timeout_ms`'s largest value.
    pub fn clock_max_ms(&self) -> u64 {
        self.clock_max_seconds * 1_000
    }

    /// The interpreter's tree, `<prefix>/lib/weaver-shell-con-python`.
    pub fn tree(&self) -> PathBuf {
        self.prefix.join(TREE)
    }
}

/// A decimal with no sign, no leading zero and no space, or nothing.
fn decimal(text: &str) -> Option<u64> {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    if bytes.len() > 1 && bytes[0] == b'0' {
        return None;
    }
    text.parse().ok()
}

/// The prefix of shell-con's own binary: `exe` less its `/bin/weaver-shell-con`
/// suffix. A binary replaced after its exec reads with ` (deleted)` appended,
/// which fails the suffix (section 3).
fn prefix_of(exe: &Path) -> Result<PathBuf, String> {
    let text = exe
        .to_str()
        .ok_or_else(|| format!("shell-con's binary {} is not UTF-8", exe.display()))?;
    match text.strip_suffix(BINARY) {
        Some(prefix) if prefix.starts_with('/') && !prefix.is_empty() => Ok(PathBuf::from(prefix)),
        _ => Err(format!("shell-con's binary {text} does not end {BINARY}")),
    }
}

#[cfg(test)]
mod tests;
