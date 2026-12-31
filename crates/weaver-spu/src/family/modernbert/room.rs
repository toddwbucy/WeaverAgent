//! The classifier's room on its card, per `weaver-spu-Spec` section 11: what
//! the process is started with, how long a text it takes, and what the card
//! must have free before any weight is read onto it.
//!
//! **The judgment is the decoder's own**, `judge_room_and_reach`, over the
//! same driver and the same headroom. This module supplies the need. It holds
//! no engine and compiles without the device gate.

use std::io::Read;
use std::path::Path;

use weaver_types::DeviceOrdinal;

use crate::devices::{DeviceQuery, DeviceRefusal, HEADROOM_BYTES, judge_room_and_reach};

/// The classifier works in 32-bit floats, whatever its file holds.
const FLOAT: u64 = 4;

/// What the process is started with: `<artifact> <ordinal>`, then the named
/// parameters. An unknown one, or one stated twice, refuses.
#[derive(Debug, PartialEq)]
pub struct Arguments {
    pub artifact: String,
    /// As it was written, since a wrong one is answered on the seam.
    pub device: String,
    /// The declaration's `max-tokens`, where it has one.
    pub max_tokens: Option<u64>,
    pub headroom: u64,
}

impl Arguments {
    pub fn read(mut arguments: impl Iterator<Item = String>) -> Result<Arguments, String> {
        let (Some(artifact), Some(device)) = (arguments.next(), arguments.next()) else {
            return Err("an artifact and a device are required".to_string());
        };
        let (mut max_tokens, mut headroom) = (None, None);
        while let Some(name) = arguments.next() {
            let slot = match name.as_str() {
                "--max-tokens" => &mut max_tokens,
                "--headroom-bytes" => &mut headroom,
                other => return Err(format!("unknown parameter {other}")),
            };
            let value = arguments
                .next()
                .ok_or_else(|| format!("{name} takes a value"))?;
            let parsed = value
                .parse::<u64>()
                .map_err(|_| format!("{name} wants a number, got {value}"))?;
            if slot.replace(parsed).is_some() {
                return Err(format!("{name} is stated twice"));
            }
        }
        Ok(Arguments {
            artifact,
            device,
            max_tokens,
            headroom: headroom.unwrap_or(HEADROOM_BYTES),
        })
    }
}

/// What the need is counted from, as the artifact's `config.json` names it.
#[derive(Debug, Clone, Copy)]
pub struct Shape {
    pub hidden: u64,
    pub heads: u64,
    pub intermediate: u64,
    /// The longest text the model was built for, in its own tokens.
    pub positions: u64,
}

impl Shape {
    fn read(config: &str) -> Result<Shape, String> {
        let config: serde_json::Value =
            serde_json::from_str(config).map_err(|e| format!("config unparsable: {e}"))?;
        let number = |name: &str| {
            config[name]
                .as_u64()
                .ok_or_else(|| format!("config names no {name}"))
        };
        Ok(Shape {
            hidden: number("hidden_size")?,
            heads: number("num_attention_heads")?,
            intermediate: number("intermediate_size")?,
            positions: number("max_position_embeddings")?,
        })
    }

    /// **The most that one text of this many tokens holds on the card at
    /// once**, beside the weights, counted from the engine's forward pass at
    /// the pinned revision. A layer's tables are freed before the next
    /// layer's, so the number of layers does not enter.
    ///
    /// The attention holds five tables of heads by length by length: the raw
    /// one, the masked one, and three inside its softmax. Beside them stand
    /// three masks of length by length and ten rows of the hidden width, and
    /// two rows more are counted to spare.
    /// The feed-forward part holds the masks and rows alone, and is the
    /// larger one for a short text.
    pub fn working(&self, tokens: u64) -> u64 {
        let square = tokens.saturating_mul(tokens);
        let masks = square.saturating_mul(3);
        let tables = square.saturating_mul(self.heads).saturating_mul(5);
        let attention =
            tables.saturating_add(tokens.saturating_mul(self.hidden.saturating_mul(12)));
        let forward = tokens
            .saturating_mul(self.hidden.saturating_mul(6))
            .saturating_add(tokens.saturating_mul(self.intermediate.saturating_mul(5)));
        attention
            .max(forward)
            .saturating_add(masks)
            .saturating_mul(FLOAT)
    }

    /// The sine and cosine tables of the two rotary embeddings, held for the
    /// life of the model and written in no file.
    fn rotary(&self) -> u64 {
        let width = self.hidden / self.heads.max(1);
        self.positions
            .saturating_mul(width)
            .saturating_mul(2 * FLOAT)
    }
}

/// **The longest text this load takes**: the declaration's limit where it has
/// one, and the model's own otherwise. A limit above the model's refuses, for
/// the model has no positions there and a lower one taken in silence would be
/// a number nobody wrote.
pub fn bound(limit: Option<u64>, positions: u64) -> Result<u64, String> {
    match limit {
        Some(limit) if limit > positions => Err(format!(
            "max-tokens {limit} is above the model's own limit of {positions}"
        )),
        Some(0) => Err("max-tokens 0 takes no text".to_string()),
        Some(limit) => Ok(limit),
        None => Ok(positions),
    }
}

/// The longest header of a weights file that is read, the format's own bound.
/// The length is the file's word, and a buffer of that size is made for it.
const HEADER_BOUND: u64 = 100_000_000;

/// What the weights take on the card: every tensor of the file, as 32-bit
/// floats. The file's header is read and no tensor is.
fn weights(file: &Path) -> Result<u64, String> {
    let unreadable = |e: &dyn std::fmt::Display| format!("weights unreadable: {e}");
    let mut open = std::fs::File::open(file).map_err(|e| unreadable(&e))?;
    let mut length = [0u8; 8];
    open.read_exact(&mut length).map_err(|e| unreadable(&e))?;
    let length = u64::from_le_bytes(length);
    let size = open.metadata().map_err(|e| unreadable(&e))?.len();
    // The length stands in the file's first eight bytes, before the header.
    if length > size.saturating_sub(8) {
        return Err(unreadable(&"its header is longer than the file"));
    }
    if length > HEADER_BOUND {
        return Err(unreadable(&format!(
            "its header of {length} bytes is past the bound of {HEADER_BOUND}"
        )));
    }
    let mut header = Vec::new();
    open.take(length)
        .read_to_end(&mut header)
        .map_err(|e| unreadable(&e))?;
    let entries: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(&header).map_err(|e| unreadable(&e))?;
    let mut total = 0u64;
    for (name, entry) in entries.iter().filter(|(name, _)| *name != "__metadata__") {
        let shape = entry["shape"]
            .as_array()
            .ok_or_else(|| unreadable(&format!("{name} has no shape")))?;
        let mut size = FLOAT;
        for side in shape {
            let side = side
                .as_u64()
                .ok_or_else(|| unreadable(&format!("{name} has a wrong shape")))?;
            size = size.saturating_mul(side);
        }
        total = total.saturating_add(size);
    }
    Ok(total)
}

/// **The judgment before the load**: the longest text this load takes, or why
/// it may not begin. Nothing is on the card yet.
pub fn judge(
    dir: &Path,
    device: &DeviceOrdinal,
    limit: Option<u64>,
    headroom: u64,
    query: &dyn DeviceQuery,
) -> Result<u64, String> {
    let config = std::fs::read_to_string(dir.join("config.json"))
        .map_err(|e| format!("config unreadable: {e}"))?;
    let shape = Shape::read(&config)?;
    let bound = bound(limit, shape.positions)?;
    let need = weights(&dir.join("model.safetensors"))?
        .saturating_add(shape.rotary())
        .saturating_add(shape.working(bound));
    judge_room_and_reach(std::slice::from_ref(device), &[need], headroom, query).map_err(
        |refusal| match refusal {
            DeviceRefusal::NoRoom {
                ordinal,
                free,
                needed,
                total,
            } => format!(
                "device {ordinal} has no room for a text of {bound} tokens: \
             needed {needed} bytes, free {free} of {total}"
            ),
            other => format!("device {} did not answer: {other:?}", device.0),
        },
    )?;
    Ok(bound)
}

#[cfg(test)]
mod tests;
