//! **The argument vector** (`weaver-shell-con-Spec` section 2), parsed whole
//! before anything else. Admin's start step renders it from the validated
//! declaration and the root's installed values, so a vector rendered from a
//! valid declaration always parses; anything else is a fault, which the start
//! answers with the word `vector` (section 4, step 1).

use std::path::{Path, PathBuf};

use crate::config;
use crate::fit::{ANSWER_LEAST, ANSWER_MOST};
use crate::write::WRITE_FILE;

/// The binary's place beneath the prefix: `/proc/self/exe` must end so.
pub const BINARY: &str = "/bin/weaver-shell-con";

/// shell-con's own three bounded flags, each with its range, both ends
/// inclusive (`weaver-types-Spec` section 2's ranges). A config's limits are
/// its own ([`config::LIMITS`]).
pub const BOUNDS: [(&str, u64, u64); 3] = [
    ("--clock-max-seconds", 1, 3_600),
    ("--answer-bytes", ANSWER_LEAST, ANSWER_MOST),
    ("--store-bytes", 64 << 20, 1 << 40),
];

/// The vector as parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vector {
    pub clock_max_seconds: u64,
    /// The declaration's `tool-answer-bytes`, which every answer fits.
    pub answer_bytes: u64,
    /// The most the store may hold.
    pub store_bytes: u64,
    /// The values of the config of each tool that runs a program, of those
    /// the vector's tools elect.
    pub programs: Vec<config::Values>,
    /// Whether the vector's tools hold `write_file`.
    pub writes: bool,
    /// shell-con's prefix, read from its own binary.
    pub prefix: PathBuf,
    /// The uid shell-con admits, the agent's.
    pub agent_uid: u32,
}

impl Vector {
    /// **Parse the vector** (section 2): each flag at most once as `--flag
    /// value`, each number decimal ASCII with no sign, no leading zero and no
    /// space, within its range; `--tools` the shell-con tools `tool-set`
    /// elects, comma-separated, each once; a config's five options all where
    /// its tool is among them and none where it is not; `--agent-uid` neither 0
    /// nor `own_uid`. A missing, repeated or unknown flag, a stray argument or
    /// a value out of its grammar or range is a fault, and the fault names
    /// which.
    pub fn parse(args: &[String], exe: &Path, own_uid: u32) -> Result<Vector, String> {
        let mut seen: Vec<(&str, &str)> = Vec::new();
        let mut rest = args.iter();
        while let Some(flag) = rest.next() {
            let known = BOUNDS.iter().any(|(name, ..)| name == flag)
                || config::is_flag(flag)
                || flag == "--tools"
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
        let given = |flag: &str| {
            seen.iter()
                .find(|(name, _)| *name == flag)
                .map(|(_, value)| *value)
        };
        let get = |flag: &str| given(flag).ok_or_else(|| format!("{flag} is missing"));
        let mut bounded = [0u64; 3];
        for (slot, (flag, low, high)) in bounded.iter_mut().zip(BOUNDS) {
            let value = decimal(get(flag)?).ok_or_else(|| format!("{flag} is not decimal"))?;
            if !(low..=high).contains(&value) {
                return Err(format!("{flag} {value} is outside {low} to {high}"));
            }
            *slot = value;
        }
        let tools: Vec<&str> = get("--tools")?.split(',').collect();
        for (at, tool) in tools.iter().enumerate() {
            if ![config::TOOL, WRITE_FILE].contains(tool) || tools[..at].contains(tool) {
                return Err(format!("--tools names {tool:?}, unknown or twice"));
            }
        }
        let prefix = prefix_of(exe)?;
        let programs =
            config::Values::parse(given, tools.contains(&config::TOOL), &prefix, decimal)?
                .into_iter()
                .collect();
        let agent_uid = decimal(get("--agent-uid")?)
            .and_then(|uid| u32::try_from(uid).ok())
            .ok_or_else(|| "--agent-uid is not a decimal uid".to_string())?;
        if agent_uid == 0 || agent_uid == own_uid {
            return Err(format!(
                "--agent-uid {agent_uid} is root or shell-con's own"
            ));
        }
        let [clock_max_seconds, answer_bytes, store_bytes] = bounded;
        Ok(Vector {
            clock_max_seconds,
            answer_bytes,
            store_bytes,
            programs,
            writes: tools.contains(&WRITE_FILE),
            prefix,
            agent_uid,
        })
    }

    /// The clock's maximum in milliseconds, `timeout_ms`'s largest value.
    pub fn clock_max_ms(&self) -> u64 {
        self.clock_max_seconds * 1_000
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
