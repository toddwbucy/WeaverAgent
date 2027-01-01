//! Complete-line codecs with duplicate-key refusal before typed interpretation.

use std::fmt;
use std::io::{self, Write};

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{DecodedStateFrame, SeedFrame, StateFrame};
pub(crate) use crate::strict::{closed_object, deserialize_object};
pub use crate::strict::{decode_strict, reject_duplicate_keys};

pub const STATE_REQUEST_LINE_BOUND: usize = 8 * 1024 * 1024;
pub const STATE_ANSWER_LINE_BOUND: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameDirection {
    Request,
    Response,
}

impl FrameDirection {
    pub fn line_bound(self) -> usize {
        match self {
            Self::Request => STATE_REQUEST_LINE_BOUND,
            Self::Response => STATE_ANSWER_LINE_BOUND,
        }
    }
}

#[derive(Debug)]
pub enum FrameCodecError {
    FrameTooLarge,
    MissingNewline,
    EmbeddedNewline,
    WrongDirection,
    Malformed(serde_json::Error),
}

impl fmt::Display for FrameCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrameTooLarge => f.write_str("frame_too_large"),
            Self::MissingNewline => f.write_str("frame lacks its final LF"),
            Self::EmbeddedNewline => f.write_str("more than one physical line in frame"),
            Self::WrongDirection => f.write_str("frame has the wrong direction"),
            Self::Malformed(error) => write!(f, "malformed frame: {error}"),
        }
    }
}

impl std::error::Error for FrameCodecError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Malformed(error) => Some(error),
            _ => None,
        }
    }
}

fn line_body(line: &[u8], direction: FrameDirection) -> Result<&str, FrameCodecError> {
    if line.len() > direction.line_bound() {
        return Err(FrameCodecError::FrameTooLarge);
    }
    let body = line
        .strip_suffix(b"\n")
        .ok_or(FrameCodecError::MissingNewline)?;
    if body.contains(&b'\n') {
        return Err(FrameCodecError::EmbeddedNewline);
    }
    std::str::from_utf8(body).map_err(|error| {
        FrameCodecError::Malformed(<serde_json::Error as serde::de::Error>::custom(error))
    })
}

/// The same strict codec, retaining its actual outer raw-buffer copy evidence.
/// Deeper Text/context decoding belongs to the caller's separate coverage audit.
pub fn decode_state_line_observed(
    line: &[u8],
    direction: FrameDirection,
) -> Result<DecodedStateFrame, FrameCodecError> {
    decode_state_line_as(line, direction, |decoded: &DecodedStateFrame| {
        &decoded.frame
    })
}

pub fn decode_state_line(
    line: &[u8],
    direction: FrameDirection,
) -> Result<StateFrame, FrameCodecError> {
    decode_state_line_as(line, direction, |frame| frame)
}

fn decode_state_line_as<T: DeserializeOwned>(
    line: &[u8],
    direction: FrameDirection,
    frame: fn(&T) -> &StateFrame,
) -> Result<T, FrameCodecError> {
    let decoded = decode_strict(line_body(line, direction)?).map_err(FrameCodecError::Malformed)?;
    if frame(&decoded).is_request() != (direction == FrameDirection::Request) {
        return Err(FrameCodecError::WrongDirection);
    }
    Ok(decoded)
}

pub fn decode_seed_line(
    line: &[u8],
    direction: FrameDirection,
) -> Result<SeedFrame, FrameCodecError> {
    let frame: SeedFrame =
        decode_strict(line_body(line, direction)?).map_err(FrameCodecError::Malformed)?;
    if frame.is_request() != (direction == FrameDirection::Request) {
        return Err(FrameCodecError::WrongDirection);
    }
    Ok(frame)
}

pub fn encode_state_line(
    frame: &StateFrame,
    direction: FrameDirection,
) -> Result<Vec<u8>, FrameCodecError> {
    if frame.is_request() != (direction == FrameDirection::Request) {
        return Err(FrameCodecError::WrongDirection);
    }
    encode_line(frame, direction.line_bound())
}

pub fn encode_seed_line(
    frame: &SeedFrame,
    direction: FrameDirection,
) -> Result<Vec<u8>, FrameCodecError> {
    if frame.is_request() != (direction == FrameDirection::Request) {
        return Err(FrameCodecError::WrongDirection);
    }
    encode_line(frame, direction.line_bound())
}

fn encode_line<T: Serialize>(value: &T, line_bound: usize) -> Result<Vec<u8>, FrameCodecError> {
    let mut writer = LimitedWriter {
        bytes: Vec::new(),
        bound: line_bound - 1,
        exceeded: false,
    };
    if let Err(error) = serde_json::to_writer(&mut writer, value) {
        return Err(if writer.exceeded {
            FrameCodecError::FrameTooLarge
        } else {
            FrameCodecError::Malformed(error)
        });
    }
    if writer.bytes.contains(&b'\n') {
        return Err(FrameCodecError::EmbeddedNewline);
    }
    let json = std::str::from_utf8(&writer.bytes).map_err(|error| {
        FrameCodecError::Malformed(<serde_json::Error as serde::de::Error>::custom(error))
    })?;
    reject_duplicate_keys(json).map_err(FrameCodecError::Malformed)?;
    writer.bytes.push(b'\n');
    Ok(writer.bytes)
}

struct LimitedWriter {
    bytes: Vec<u8>,
    bound: usize,
    exceeded: bool,
}

impl Write for LimitedWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > self.bound.saturating_sub(self.bytes.len()) {
            self.exceeded = true;
            return Err(io::Error::other("complete frame exceeds its bound"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_writer_counts_lf_and_never_returns_a_prefix() {
        assert_eq!(encode_line(&"a", 4).unwrap(), b"\"a\"\n");
        assert!(matches!(
            encode_line(&"aa", 4),
            Err(FrameCodecError::FrameTooLarge)
        ));
        assert!(matches!(
            line_body(b"{}", FrameDirection::Request),
            Err(FrameCodecError::MissingNewline)
        ));
        assert!(matches!(
            line_body(b"{}\n{}\n", FrameDirection::Request),
            Err(FrameCodecError::EmbeddedNewline)
        ));
    }
}
