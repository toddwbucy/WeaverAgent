//! **A replay asked over the link** (`weaver-link-Spec` section 5): what the
//! ask names, its ranges, and the parts a stream crosses in. What a replay is
//! and what admin does with one is section 8.21 of
//! `weaver-admin-operator-contract`. Nothing here reads the stream.

use crate::link::admin_service::is_sha256;
use crate::link::frames::WireBytes;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// The most bytes of a stream.
pub const STREAM_BOUND: u64 = 64 * 1024 * 1024;
/// **A part before its base64**: every part but the last is exactly this.
pub const PART_BYTES: usize = 1024 * 1024;
/// The base64 of [`PART_BYTES`].
pub const PART_BASE64: usize = 1_398_104;
/// The most bytes of one frame of the contract (its section 8.20).
pub const FRAME_BYTES: usize = 262_144;
/// The most bytes of a session's name, as JSON spells it.
pub const SESSION_BOUND: usize = 512;
/// The most bytes of a run's name.
pub const RUN_BOUND: usize = 128;
/// The greatest turn a cut names.
pub const TURN_MAX: u64 = (1 << 53) - 1;

/// **How long admin-con waits for a stream**: for each part from the
/// `replay_held` before it, and for all of them from the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Waits {
    pub part: Duration,
    pub parts: Duration,
}

impl Default for Waits {
    fn default() -> Self {
        Self {
            part: Duration::from_secs(30),
            parts: Duration::from_secs(600),
        }
    }
}

/// The run that is replayed, and the last turn of it that is fed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub session: String,
    pub run: String,
    pub through: u64,
}

/// What the replay writes of the model beside its tokens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Elect {
    pub readout: bool,
    pub surprisal: bool,
    /// How many candidates of each draw, or none. Always named.
    #[serde(deserialize_with = "Option::deserialize")]
    pub field: Option<u32>,
}

/// **The ask a stream comes with**: a finished run replayed, or an earlier turn
/// talked on from beside the run that stands (the contract's section 8.23).
/// The two name the same members and cross alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Replay,
    Fork,
}

impl Line {
    /// The root line it runs, which is also the name of its ask and its frame.
    pub fn word(self) -> &'static str {
        match self {
            Line::Replay => "replay",
            Line::Fork => "fork",
        }
    }
}

/// **What a replay's or a fork's ask names**, on the link and in the contract
/// alike, but for the id, the principal and the count of the contract's frames.
#[derive(Debug, Clone, PartialEq)]
pub struct Named {
    pub line: Line,
    pub source: Source,
    pub session: String,
    pub go_on: serde_json::Value,
    pub elect: Elect,
    pub bytes: u64,
    pub sha256: String,
}

fn is_session(text: &str) -> bool {
    !text.is_empty()
        && !text.chars().any(char::is_control)
        && serde_json::to_string(text).is_ok_and(|json| json.len() - 2 <= SESSION_BOUND)
}

impl Named {
    /// **Each member in its range**, as the contract's table has them, and
    /// `go_on` null or an object. **What the object holds is the root
    /// program's to judge**, as it is for the service, so a word that is built
    /// later needs no new admin-con. The first it fails.
    pub fn judge(&self) -> Result<(), String> {
        let out = |what: &str| Err(format!("{what} is out of its range"));
        if !is_session(&self.source.session) {
            return out("source.session");
        }
        if !(1..=RUN_BOUND).contains(&self.source.run.len())
            || !self.source.run.bytes().all(|b| (0x20..0x7f).contains(&b))
        {
            return out("source.run");
        }
        if !(1..=TURN_MAX).contains(&self.source.through) {
            return out("source.through");
        }
        if !is_session(&self.session) || self.session == self.source.session {
            return out("session");
        }
        if !self.go_on.is_null() && !self.go_on.is_object() {
            return Err("go_on is neither null nor an object".to_owned());
        }
        if self.line == Line::Fork && self.go_on.is_null() {
            return Err("a fork's go_on is null".to_owned());
        }
        if !(1..=STREAM_BOUND).contains(&self.bytes) {
            return out("bytes");
        }
        if !is_sha256(&self.sha256) {
            return out("sha256");
        }
        Ok(())
    }

    /// The number of parts the stream crosses the link in.
    pub fn parts(&self) -> u64 {
        self.bytes.div_ceil(PART_BYTES as u64)
    }

    /// The bytes of part `n`, which counts from 1.
    pub fn part_len(&self, n: u64) -> u64 {
        let before = (n - 1) * PART_BYTES as u64;
        (self.bytes - before).min(PART_BYTES as u64)
    }

    /// The number of the contract's frames the stream goes to the service in.
    pub fn frames(&self) -> u64 {
        self.bytes.div_ceil(FRAME_BYTES as u64)
    }
}

/// **A part's bytes**, exactly `length` of them, or why not. The text's length
/// is looked at first, so no more than a part is ever decoded.
pub fn decode_part(bytes: &WireBytes, length: u64) -> Result<Vec<u8>, String> {
    use base64::Engine as _;
    if bytes.0.len() > PART_BASE64 {
        return Err(format!("its bytes pass the base64 of {PART_BYTES}"));
    }
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(&bytes.0)
        .map_err(|_| "its bytes are not standard base64".to_owned())?;
    if decoded.len() as u64 != length {
        return Err(format!(
            "it holds {} bytes where {length} are due",
            decoded.len()
        ));
    }
    Ok(decoded)
}
