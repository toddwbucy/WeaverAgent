//! conforms: harness-tool-result-granted-not-minted
//!
//! The granted tool result, per `weaver-coordinator-Spec` section 6 and the tool
//! workflow's opening act: the loop closes at the type level here.
//!
//! **The legacy grant is constructed through one door, at four sites in the one
//! function that closes a call** (`weaver-coordinator-Spec` section 6):
//! - the completion of the execution exchange of
//!   `weaver-coordinator-gate-contract` section 2, whichever of its four contents
//!   arrived,
//! - the harness's own `Killed { by: fault }` where the gate died with the
//!   call open,
//! - its own `Killed { by: unload }` for a call asked after the leave, never
//!   sent,
//! - its own `Refused` for a call naming a tool the enter did not grant, one
//!   too large for one message, or one asked with the turn's tool time used
//!   up, no exchange opened (#29).
//!
//! Each is a fact the model must learn, and a refusal
//! that could not author a tool-result turn would leave the conversation with
//! a hole where the answer goes.
//!
//! **Three negatives, each a compile property**, the `PeerIdentity` pattern
//! one seam over: the gate exchange supplies it and no code asserts it.
//!
//! No `Deserialize` (`harness-tool-result-granted-not-minted`): bytes never
//! mint a grant, on any seam, in any test.
//!
//! ```compile_fail,E0277
//! fn de<T: for<'de> serde::Deserialize<'de>>() {}
//! de::<weaver_coordinator::ToolResult>();
//! ```
//!
//! No public construction: the fields are private and each constructor is
//! `pub(crate)`, so the struct literal below does not compile and no public
//! function returns one from anything a consumer can supply.
//!
//! ```compile_fail,E0451
//! let fake = weaver_coordinator::ToolResult { content: String::new() };
//! ```
//!
//! No conversion from the record: the conversation's `ToolResultBlock` is a
//! serde record that grants nothing, and no `From` bridges it back.
//!
//! ```compile_fail,E0277
//! fn from<T: From<weaver_traits::ToolResultBlock>>() {}
//! from::<weaver_coordinator::ToolResult>();
//! ```

use weaver_traits::ToolResultBlock;
use weaver_types::ToolOutcome;

/// **The granted tools, their clocks and their schemas are the floor's**
/// (`weaver-types-Spec` section 2.2, the operator's ruling of 2026-12-25):
/// admin prints the same text from the same value, so this crate writes none
/// of its own.
pub(crate) use weaver_types::GrantedTools;

/// **The least clock a call is sent with**, in milliseconds
/// (`weaver-coordinator-Spec` section 6): a call asked with less than this left of
/// the turn's tool time is refused. The least a declaration may give a
/// program's clock, and the least `turn-tool-seconds`, so every declaration
/// lets a call run.
const LEAST_CALL_MS: u64 = 1_000;

/// The bottom of `turn-tool-seconds`'s range is a call's least clock.
const _: () = assert!(weaver_types::TURN_TOOL_SECONDS.1 * 1_000 == LEAST_CALL_MS);

/// **Whose bound a call's clock is** (`weaver-coordinator-Spec` section 6): the
/// call's own, or what was left of the turn's tool time where that was less.
/// Read where a kill by the clock is put in words, so the model can tell the
/// two apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClockOf {
    Call,
    Turn,
}

/// **The clock a call is sent on, and whose bound it is**, for a tool
/// whose own clock is `own_ms` in a turn of `turn_seconds` of tool time whose
/// calls have taken `spent`
/// (`weaver-coordinator-Spec` section 6): the lesser of its own and what is
/// left of the turn's. With less than [`LEAST_CALL_MS`] left there is
/// none, and the words are the refusal's.
pub(crate) fn within_the_turn(
    turn_seconds: u64,
    own_ms: u64,
    spent: std::time::Duration,
) -> Result<(u64, ClockOf), String> {
    let turn = std::time::Duration::from_secs(turn_seconds);
    // Rounded down, so no call is sent past the turn's time.
    let left = turn.saturating_sub(spent).as_millis();
    // At most 3600 s, the enter's parse having judged it.
    let left = u64::try_from(left).unwrap_or(u64::MAX);
    if left < LEAST_CALL_MS {
        return Err(format!(
            "this turn's tool time is used up: a turn's tool calls may take {} seconds \
             together, and less than {} second is left - nothing ran. No further tool call \
             runs in this turn. Answer with what you have",
            turn_seconds,
            LEAST_CALL_MS / 1_000
        ));
    }
    Ok(if left < own_ms {
        (left, ClockOf::Turn)
    } else {
        (own_ms, ClockOf::Call)
    })
}

/// How many execution rounds one turn may run before the harness stops
/// re-generating, the composition root's bound like `HEADROOM_BYTES`: a model
/// that answers every result with another call would otherwise hold the turn
/// open without limit. The bound is a refusal of further calls rather than of
/// the turn: the final generation's emission stands.
///
/// **Raised from four on 2026-08-20, against a task that measured it.** Four
/// was set where a round trip was a demonstration, and it stops a staged
/// task at its fourth step: a problem whose stages depend on each other -
/// an area, then the counts it divides into, then the prices those counts
/// carry, then the total - reaches the bound mid-derivation and the model
/// finishes from what it holds, which is where a model starts inventing
/// numbers. A bound that turns a tool user into a fabricator is measuring
/// the bound rather than the model. The number is what the ordinary
/// long-chain task needs with room over it, not a ceiling anyone should
/// reach.
///
/// **What it does not bound stays worth knowing.** A round is one
/// generation and its calls, so this counts sequential dependence and never
/// the calls inside one round: the emission of 2026-08-20 that carried
/// thirty-three identical calls spent one round for all of them and was
/// held by the turn's token cap instead. Against a runaway the real stops
/// are that cap and the session's capacity, this one guarding the shape
/// they do not, a model that answers every result with one more call.
pub(crate) const MAX_TOOL_ROUNDS: usize = 32;

/// A tool result granted by the gate exchange.
///
/// Obtainable from the completion paths in the module note. The
/// interior is deliberately not public: nobody inspects a tool result's
/// fields to know it came through the gate - holding the value is the proof,
/// which is what box granularity means.
#[derive(Debug)]
pub struct ToolResult {
    content: String,
}

impl ToolResult {
    /// Crate-private, and the type's one constructor: called at four sites,
    /// all in `Engine::execute_call`, which the manifest pins.
    ///
    /// Every outcome becomes renderable content, in words the model reasons
    /// over, whichever of the exchange's four contents arrived: a result is
    /// itself, a refusal and an error each name their speaker, and a kill
    /// names its cause and carries what drained before it - marked as
    /// partial, so a fragment cannot read as an answer. `clock` says whose
    /// bound the call was sent on, which words a kill by the clock.
    pub(crate) fn granted(outcome: &ToolOutcome, clock: ClockOf) -> ToolResult {
        let content = outcome_content(outcome, clock);
        ToolResult { content }
    }

    /// The conversation's record of this grant, minted at the author door and
    /// nowhere else: the one direction the two types convert, grant to
    /// record, never back.
    pub(crate) fn block(&self) -> ToolResultBlock {
        ToolResultBlock {
            content: self.content.clone(),
        }
    }
}

/// The most bytes a quoted name takes as a JSON string spells it, its cut's
/// marker apart: half the least `tool-answer-bytes`, so the words around it
/// fit in the other half.
const QUOTED_SPELLED_BYTES: usize = 512;

/// **The model's own text as a refusal of this crate quotes it**
/// (`weaver-coordinator-Spec` section 6): the floor's `echoed`, and a shorter
/// prefix, marked the same way, where a JSON string spells that one in more
/// than [`QUOTED_SPELLED_BYTES`]. A control character is spelled in six bytes,
/// so 256 of them alone would pass the least answer bound, which counts the
/// spelling.
pub(crate) fn quoted(text: &str) -> String {
    let mut spelled = 0;
    let end = text
        .char_indices()
        .take_while(|(_, c)| {
            // A JSON string of one character, less its two quotes.
            spelled += serde_json::Value::from(c.to_string()).to_string().len() - 2;
            spelled <= QUOTED_SPELLED_BYTES
        })
        .map(|(at, c)| at + c.len_utf8())
        .last()
        .unwrap_or(0);
    if end >= text.len().min(weaver_types::ECHO_BOUND) {
        return weaver_types::echoed(text).into_owned();
    }
    format!(
        "{}... [cut at {end} of {} octets]",
        &text[..end],
        text.len()
    )
}

/// Pure presentation shared with held records; this creates no live tool grant.
/// **The words set before an outcome's text take at most
/// `weaver_types::TOOL_ANSWER_LEAD` bytes**, which the gate leaves out of the
/// answer bound, so a longer word here fails the suite rather than the bound.
pub(crate) fn outcome_content(outcome: &ToolOutcome, clock: ClockOf) -> String {
    match outcome {
        ToolOutcome::Result { content } => content.clone(),
        ToolOutcome::Refused { reason } => {
            format!("the call was refused: {reason}")
        }
        ToolOutcome::Errored { detail } => {
            format!("the tool machinery failed: {detail}")
        }
        ToolOutcome::Killed { partial, by } => {
            let ending = match by {
                weaver_types::KillCause::Clock => match clock {
                    ClockOf::Call => "the command ran past the clock and was killed",
                    ClockOf::Turn => {
                        "the turn's total tool time ran out and the command was killed"
                    }
                },
                weaver_types::KillCause::Cancel => "the command was killed by the operator's stop",
                weaver_types::KillCause::Unload => {
                    "the command was interrupted by the agent's unload"
                }
                weaver_types::KillCause::FlowFailure => {
                    "the command was contained after the agent's state flow failed"
                }
                weaver_types::KillCause::Fault => {
                    "the gate failed with the command open, and its outcome is unknown"
                }
                weaver_types::KillCause::Memory => {
                    "the command ran out of memory and was killed; use less memory"
                }
            };
            match partial {
                Some(partial) => {
                    format!("{ending}. Partial output before the kill:\n{partial}")
                }
                None => format!("{ending}, with no output before the kill"),
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
