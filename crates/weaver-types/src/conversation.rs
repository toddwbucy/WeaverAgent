//! **A channel's conversation and a held turn's answer, as they cross**
//! (`weaver-admin-Spec` section 4, `weaver-admin-operator-contract` sections
//! 8.17 and 8.19): the one line `set-conversation`, `release-turn` and
//! `refuse-turn` each read on standard input, and `conversations`, the file
//! admin keeps in the agent's territory and hands on a serving enter. Each is
//! judged here once, so admin's root lines, the service and the enter read
//! one grammar.

use serde::{Deserialize, Serialize};

/// **The most channels that hold a conversation at once**, `conversations`'
/// lines (`weaver-admin-Spec` section 4, `CONVERSATIONS_HELD`).
pub const CONVERSATIONS_HELD: usize = 64;

/// **The largest channel**: a `routes` row's `position`, bounded at the
/// largest integer a JSON reader holds exactly, 2^53 - 1.
pub const CHANNEL_MAX: u64 = 9_007_199_254_740_991;

/// **The most bytes a conversation's name holds.**
pub const NAME_BOUND: usize = 64;

/// **The most bytes `set-conversation`'s input holds**, its newline included.
pub const SETTING_INPUT_BOUND: usize = 128;

/// **The most bytes a held turn's run or turn holds.**
pub const HOLD_PART_BOUND: usize = 256;

/// **The most bytes a held turn's answer holds**, its newline included: each
/// value at its bound, every byte a quote or a backslash spelled twice, since
/// a value holds no control character to spell longer.
pub const HOLD_INPUT_BOUND: usize = r#"{"run":"","turn":""}"#.len() + 4 * HOLD_PART_BOUND + 1;

/// **One channel's conversation as admin keeps it**: the route's `position`,
/// the conversation's name and the uid sudo reported for the act that set it.
/// Spelled compact, in this member order, one per line of `conversations` and
/// one per element of the enter's `conversations`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConversationLine {
    pub channel: u64,
    pub conversation: String,
    pub uid: u32,
}

/// **A conversation's name**: 1 to [`NAME_BOUND`] bytes of ASCII letters,
/// digits, `.`, `_` and `-`.
pub fn name_admitted(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME_BOUND
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// **`set-conversation`'s line**, `input` as read to its end: exactly
/// `{"channel":P,"conversation":"<c>"}`, or `null` for `"<c>"`, with at most
/// one newline closing it, `P` the decimal spelling of an integer from 0 to
/// [`CHANNEL_MAX`] with no leading zero, and `<c>` an admitted name. Answers
/// the channel and the conversation, `None` to clear it, or why not.
pub fn read_setting(input: &[u8]) -> Result<(u64, Option<String>), &'static str> {
    if input.len() > SETTING_INPUT_BOUND {
        return Err("the input passes 128 bytes");
    }
    let line = input.strip_suffix(b"\n").unwrap_or(input);
    let rest = line
        .strip_prefix(br#"{"channel":"#)
        .ok_or("the line is not {\"channel\":P,\"conversation\":...}")?;
    let comma = rest
        .iter()
        .position(|&b| b == b',')
        .ok_or("the line is not {\"channel\":P,\"conversation\":...}")?;
    let (digits, rest) = rest.split_at(comma);
    let canonical = !digits.is_empty()
        && digits.iter().all(u8::is_ascii_digit)
        && (digits == b"0" || digits[0] != b'0');
    let channel = std::str::from_utf8(digits)
        .ok()
        .filter(|_| canonical)
        .and_then(|d| d.parse::<u64>().ok())
        .filter(|&c| c <= CHANNEL_MAX)
        .ok_or("the channel is not a decimal integer from 0 to 9007199254740991")?;
    let value = rest
        .strip_prefix(br#","conversation":"#)
        .and_then(|v| v.strip_suffix(b"}"))
        .ok_or("the line is not {\"channel\":P,\"conversation\":...}")?;
    if value == b"null" {
        return Ok((channel, None));
    }
    let name = value
        .strip_prefix(b"\"")
        .and_then(|v| v.strip_suffix(b"\""))
        .and_then(|v| std::str::from_utf8(v).ok())
        .filter(|name| name_admitted(name))
        .ok_or(
            "the conversation is not null or 1 to 64 bytes of letters, digits, '.', '_' and '-'",
        )?;
    Ok((channel, Some(name.to_string())))
}

/// **What part of a held turn's answer failed**, for its refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldFault {
    Input,
    Run,
    Turn,
}

/// **`release-turn`'s and `refuse-turn`'s line**, `input` as read to its end:
/// exactly `{"run":"<run>","turn":"<turn>"}` as a compact JSON writer spells
/// it, with at most one newline closing it, each value 1 to
/// [`HOLD_PART_BOUND`] bytes with no control character. Answers the run and
/// the turn, or which part failed and why.
pub fn read_hold(input: &[u8]) -> Result<(String, String), (HoldFault, &'static str)> {
    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Hold {
        run: String,
        turn: String,
    }
    let shape = (
        HoldFault::Input,
        "the line is not exactly {\"run\":\"<run>\",\"turn\":\"<turn>\"}",
    );
    if input.len() > HOLD_INPUT_BOUND {
        return Err((HoldFault::Input, "the input passes its bound"));
    }
    let line = input.strip_suffix(b"\n").unwrap_or(input);
    let hold: Hold = serde_json::from_slice(line).map_err(|_| shape)?;
    // **Exactly as a compact writer spells it**: member order, no space, no
    // escape a writer would not choose.
    if serde_json::to_vec(&hold).ok().as_deref() != Some(line) {
        return Err(shape);
    }
    let admitted =
        |v: &str| !v.is_empty() && v.len() <= HOLD_PART_BOUND && !v.chars().any(char::is_control);
    if !admitted(&hold.run) {
        return Err((
            HoldFault::Run,
            "the run is empty, past 256 bytes, or holds a control character",
        ));
    }
    if !admitted(&hold.turn) {
        return Err((
            HoldFault::Turn,
            "the turn is empty, past 256 bytes, or holds a control character",
        ));
    }
    Ok((hold.run, hold.turn))
}

/// **`conversations` judged**: empty, or one compact [`ConversationLine`] per
/// line, each closed by a newline, channels strictly rising, at most
/// [`CONVERSATIONS_HELD`] lines, each channel at most [`CHANNEL_MAX`] and each
/// name admitted. A file that fails refuses the load `ConfigInvalid` naming
/// `conversations` (`weaver-admin-Spec` section 4).
pub fn judge_file(bytes: &[u8]) -> Result<Vec<ConversationLine>, &'static str> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let body = bytes
        .strip_suffix(b"\n")
        .ok_or("the file's last line has no newline")?;
    let mut lines = Vec::new();
    for raw in body.split(|&b| b == b'\n') {
        if lines.len() == CONVERSATIONS_HELD {
            return Err("the file holds more than 64 lines");
        }
        let line: ConversationLine =
            serde_json::from_slice(raw).map_err(|_| "a line is not a channel's conversation")?;
        if serde_json::to_vec(&line).ok().as_deref() != Some(raw) {
            return Err("a line is not spelled compact in its member order");
        }
        if line.channel > CHANNEL_MAX || !name_admitted(&line.conversation) {
            return Err("a line's channel or conversation is out of its range");
        }
        if lines
            .last()
            .is_some_and(|last: &ConversationLine| last.channel >= line.channel)
        {
            return Err("the channels do not rise line by line");
        }
        lines.push(line);
    }
    Ok(lines)
}

/// **`conversations` spelled** from lines in `channel` order: each compact
/// and closed by a newline, nothing for none.
pub fn spell_file(lines: &[ConversationLine]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for line in lines {
        bytes.extend(serde_json::to_vec(line).expect("a line serializes"));
        bytes.push(b'\n');
    }
    bytes
}

/// **The setting applied to the lines kept**: the channel's line replaced,
/// added in `channel` order, or removed for `None`. A 65th channel answers
/// `None`, nothing changed.
pub fn apply(
    lines: &[ConversationLine],
    channel: u64,
    conversation: Option<&str>,
    uid: u32,
) -> Option<Vec<ConversationLine>> {
    let mut kept: Vec<ConversationLine> = lines
        .iter()
        .filter(|line| line.channel != channel)
        .cloned()
        .collect();
    if let Some(conversation) = conversation {
        if kept.len() == CONVERSATIONS_HELD {
            return None;
        }
        let at = kept.partition_point(|line| line.channel < channel);
        kept.insert(
            at,
            ConversationLine {
                channel,
                conversation: conversation.to_string(),
                uid,
            },
        );
    }
    Some(kept)
}

#[cfg(test)]
mod tests;
