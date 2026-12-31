//! The weaver agent adapter: dial the gate socket, send one request
//! line, read one close line. Dial-per-turn, per Spec section 7.1. gate-con
//! runs it on the agent's box (`link::gate_con`); the server never does.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

/// The request line's bound, inclusive, excluding the delimiter: 48,894
/// octets, the organ envelope's exact capacity once the frame carries the
/// dialer's groups, since the line rides the 64 KiB envelope
/// base64-encoded beside 16 groups of `u32::MAX` (`GROUP_ROUTES_BOUND`, the
/// most `group` routes an agent declares) and the dialer and the ordinal at
/// their widest, which is why it is not a round number. The number is
/// stated in `weaver-gate-Spec` section 4 (WeaverAgent's act S15-B at
/// `ea274ae2`, #829, on the operator's ruling of 2026-12-17), mirrored
/// here; the refusal is `weaver-gate-world-contract` section 5.
pub const LINE_BOUND: usize = 48_894;

/// Defensive cap on the close line we will buffer. The contract bounds
/// the request line, not the close; this is weaver-web's own guard
/// against unbounded buffer growth from a misbehaving peer.
pub const CLOSE_BOUND: usize = 1024 * 1024;

#[derive(Debug)]
pub enum GateError {
    /// Socket absent or connection refused: the agent is not loaded.
    Unloaded,
    /// The serialized request exceeded the line bound - weaver-web's
    /// own defect, never sent (Spec section 7.1).
    LineTooLong(usize),
    /// Socket-level failure mid-turn: delivery lost, not the turn
    /// (the record holds the close).
    DeliveryLost(std::io::Error),
    /// The close line did not parse as one JSON object.
    BadClose(String),
    /// The close line exceeded weaver-web's own buffer cap with no
    /// delimiter found.
    CloseTooLong(usize),
}

impl std::fmt::Display for GateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GateError::Unloaded => write!(f, "agent is not loaded (no listener)"),
            GateError::LineTooLong(n) => write!(
                f,
                "request line of {n} bytes exceeds the {LINE_BOUND} byte bound"
            ),
            GateError::DeliveryLost(e) => write!(f, "delivery lost mid-turn: {e}"),
            GateError::BadClose(s) => write!(f, "close line did not parse: {s}"),
            GateError::CloseTooLong(n) => {
                write!(
                    f,
                    "close line exceeded the {CLOSE_BOUND} byte buffer cap ({n} bytes read, no delimiter)"
                )
            }
        }
    }
}

impl std::error::Error for GateError {}

impl GateError {
    /// The error's kind as the link carries it in a turn fault (Spec 7.1):
    /// one name per variant, so the server and a surface render the kind
    /// without reading the message.
    pub fn kind(&self) -> &'static str {
        match self {
            GateError::Unloaded => "unloaded",
            GateError::LineTooLong(_) => "line_too_long",
            GateError::DeliveryLost(_) => "delivery_lost",
            GateError::BadClose(_) => "bad_close",
            GateError::CloseTooLong(_) => "close_too_long",
        }
    }
}

/// **What a request line holds** (`weaver-gate-world-contract` section 2):
/// the text, and each name that the caller gave. The gate refuses a member
/// that is `null`, so a name that was not given is left out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Request {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
}

/// The request line for a turn, its names in it, refused before any dial
/// where the whole of it passes the gate's bound: weaver-web's own defect,
/// never sent.
pub fn request_line(request: &Request) -> Result<String, GateError> {
    let line = serde_json::to_string(request).expect("string serialization cannot fail");
    if line.len() > LINE_BOUND {
        return Err(GateError::LineTooLong(line.len()));
    }
    Ok(line)
}

/// A parsed close. `kind` is the contract's; the labels are opaque and
/// stored verbatim. `text` is the response body when the close carries
/// one under that member; `raw` always holds the whole close for
/// faithful rendering until the close's field list is verified against
/// a live agent. **`kind` is one of the contract's four** (section 3):
/// `answered` with its `text`, `ended`, a clean close whose loop chose to
/// give no answer, and `stopped` and `refused` with their `reason`.
/// **`finish` is an answered close's**, `"length"` where the generation was
/// cut at the turn's token limit, `"capacity"` where it was cut because the
/// agent's context filled, and absent otherwise, so a surface renders a cut
/// answer as cut. **`reason` is what a `stopped` or `refused` close carries in
/// place of `text`** (`toddwbucy/WeaverAgent#59`, item 3), the agent's own
/// account of why no answer came. A `stopped` close may name no turn: the
/// agent stops that way when its working structure holds a hole, and it is
/// the agent's stop, not this crate's defect.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GateClose {
    pub kind: String,
    pub run: Option<String>,
    pub turn: Option<String>,
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub raw: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct GateAdapter {
    socket: PathBuf,
}

impl GateAdapter {
    pub fn new(socket: &Path) -> Self {
        Self {
            socket: socket.to_owned(),
        }
    }

    /// One turn: dial, write one line, read one line, drop.
    pub async fn turn(&self, request: &Request) -> Result<GateClose, GateError> {
        let line = request_line(request)?;

        let stream = UnixStream::connect(&self.socket)
            .await
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused => {
                    GateError::Unloaded
                }
                _ => GateError::DeliveryLost(e),
            })?;
        let (read_half, mut write_half) = stream.into_split();

        write_half
            .write_all(line.as_bytes())
            .await
            .map_err(GateError::DeliveryLost)?;
        write_half
            .write_all(b"\n")
            .await
            .map_err(GateError::DeliveryLost)?;
        write_half.flush().await.map_err(GateError::DeliveryLost)?;

        // Take-limit the read so a peer that never sends the delimiter
        // cannot grow the buffer without bound.
        use tokio::io::AsyncReadExt as _;
        let mut reader = BufReader::new(read_half.take(CLOSE_BOUND as u64 + 1));
        // Read as bytes, so a line that is not UTF-8 is a close that did
        // not parse and not a lost delivery.
        let mut close_line = Vec::new();
        let n = reader
            .read_until(b'\n', &mut close_line)
            .await
            .map_err(GateError::DeliveryLost)?;
        let delimited = close_line.last() == Some(&b'\n');
        if n > CLOSE_BOUND && !delimited {
            return Err(GateError::CloseTooLong(n));
        }
        if n == 0 {
            return Err(GateError::DeliveryLost(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "connection closed before the close line",
            )));
        }
        // A close cut before its delimiter is not a close: the contract's
        // framing ends every line with one.
        if !delimited {
            return Err(GateError::BadClose(
                "the close line ended without its delimiter".into(),
            ));
        }
        let close_line = std::str::from_utf8(&close_line)
            .map_err(|_| GateError::BadClose("the close line is not UTF-8".into()))?;

        let raw: serde_json::Value = serde_json::from_str(close_line.trim_end())
            .map_err(|e| GateError::BadClose(format!("{e}")))?;
        let get_str = |key: &str| raw.get(key).and_then(|v| v.as_str()).map(str::to_owned);
        let kind = get_str("kind")
            .ok_or_else(|| GateError::BadClose("close carries no string member 'kind'".into()))?;
        Ok(GateClose {
            kind,
            run: get_str("run"),
            turn: get_str("turn"),
            text: get_str("text"),
            finish: get_str("finish"),
            reason: get_str("reason"),
            raw,
        })
    }
}
