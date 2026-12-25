//! conforms: harness-tool-result-granted-not-minted
//!
//! The granted tool result, per `weaver-harness-Spec` section 6 and the tool
//! workflow's opening act: the loop closes at the type level here.
//!
//! **The legacy grant is constructed through one door, at four sites in the one
//! function that closes a call** (`weaver-harness-Spec` section 6):
//! - the completion of the execution exchange of
//!   `weaver-harness-gate-contract` section 2, whichever of its four contents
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
//! ```compile_fail
//! fn de<T: for<'de> serde::Deserialize<'de>>() {}
//! de::<weaver_harness::ToolResult>();
//! ```
//!
//! No public construction: the fields are private and each constructor is
//! `pub(crate)`, so the struct literal below does not compile and no public
//! function returns one from anything a consumer can supply.
//!
//! ```compile_fail
//! let fake = weaver_harness::ToolResult { content: String::new() };
//! ```
//!
//! No conversion from the record: the conversation's `ToolResultBlock` is a
//! serde record that grants nothing, and no `From` bridges it back.
//!
//! ```compile_fail
//! fn from<T: From<weaver_traits::ToolResultBlock>>() {}
//! from::<weaver_harness::ToolResult>();
//! ```

use weaver_traits::ToolResultBlock;
use weaver_types::ToolOutcome;

/// **The shell's name**, read from the floor (`weaver_types::SHELL_TOOL`, the
/// operator's ruling of 2026-10-16 on #29).
pub(crate) const SHELL_TOOL: &str = weaver_types::SHELL_TOOL;

/// **The runner's two names**, read from the floor beside the shell's
/// (`weaver-gate-runner-contract` section 2).
pub(crate) const RUN_PYTHON_TOOL: &str = weaver_types::RUN_PYTHON_TOOL;
pub(crate) const WRITE_FILE_TOOL: &str = weaver_types::WRITE_FILE_TOOL;

/// **The most code or content a runner's schema asks for, whatever larger
/// bound is declared**, in bytes (`weaver-harness-Spec` section 5): what one
/// message of `MAX_ENVELOPE_BYTES` carries of text that needs no escaping,
/// beside its envelope, the longest path and some spacing in the arguments.
/// Escaped text costs more, which the schemas say.
const MESSAGE_TEXT_BYTES: u64 = 60_000;

/// **The limits on `write_file`'s path** (`weaver-gate-runner-contract`
/// section 2.2): the most names, the most bytes of one, and the most bytes in
/// all. The runner enforces its own constants and no crate links it, so a test
/// reads them from its source and holds these to them.
const PATH_NAMES: usize = 16;
const PATH_NAME_BYTES: usize = 255;
const PATH_BYTES: usize = 1_024;

/// What a granted tool's calls are held to, as the harness states it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Terms {
    /// The clock its calls are sent with, in milliseconds.
    clock_ms: u64,
    /// The most code or content its schema asks for, in bytes: the declared
    /// bound, or [`MESSAGE_TEXT_BYTES`] where that is lower. The shell
    /// declares no bound, and its schema states none.
    text_bytes: u64,
    /// The most bytes of one answer the model is given, the grant's
    /// `answer_bytes`: the gate cuts to it and its schema states it.
    answer_bytes: u64,
}

/// **The least clock a call is sent with**, in milliseconds
/// (`weaver-harness-Spec` section 6): a call asked with less than this left of
/// the turn's tool time is refused. The least a declaration may give a
/// program's clock, and the least `turn-tool-seconds`, so every declaration
/// lets a call run.
const LEAST_CALL_MS: u64 = 1_000;

/// The bottom of `turn-tool-seconds`'s range is a call's least clock.
const _: () = assert!(weaver_types::TURN_TOOL_SECONDS.1 * 1_000 == LEAST_CALL_MS);

/// **Whose bound a call's clock is** (`weaver-harness-Spec` section 6): the
/// call's own, or what was left of the turn's tool time where that was less.
/// Read where a kill by the clock is put in words, so the model can tell the
/// two apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClockOf {
    Call,
    Turn,
}

/// **The tools a run's enter granted, each with its clock and its bound, and
/// the tool time each turn has** (`weaver-harness-Spec` sections 5 and 6, the
/// operator's approvals of 2026-12-24 and 2026-12-25): the one value a call's
/// election, the clock it is sent with and its schema are all read from, so no
/// two of them can disagree. A tool the enter did not grant holds no clock,
/// and a call naming it closes `Refused` in this crate. The default holds no
/// tool: a diagnostic or `Seeding` run, and a gate whose raise refused.
///
/// **The clocks are the interim rule** until `state-management-spec-05`'s
/// TOOL-CLOCK lands the declaration's per-tool clocks: the shell's is
/// [`crate::engine::TOOL_CALL_CLOCK_MS`]; `run_python`'s is the declared
/// maximum the runner's grant carries; and `write_file`'s is the shell's
/// clock, or the declared maximum where that is lower, a write being short
/// and its cancel never sent (`weaver-gate-runner-contract` section 5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct GrantedTools {
    shell: Option<Terms>,
    run_python: Option<Terms>,
    write_file: Option<Terms>,
    /// The most seconds one turn's calls may take together, the enter's
    /// `turn_tool_seconds`.
    turn_seconds: u64,
}

impl GrantedTools {
    /// What the enter's two grants elect: the shell where its grant is
    /// present, and each runner tool the runner's grant names in `tools`,
    /// under the turn's `turn_seconds` of tool time.
    pub(crate) fn granted_by(
        shell: Option<&weaver_types::ShellGrant>,
        runner: Option<&weaver_types::RunnerGrant>,
        turn_seconds: u64,
    ) -> GrantedTools {
        let shell_clock = crate::engine::TOOL_CALL_CLOCK_MS;
        let granted = |tool: &str| runner.filter(|grant| grant.grants(tool));
        // At most 3600 s, the grant's parse having judged it.
        let maximum = |grant: &weaver_types::RunnerGrant| grant.clock_max_seconds * 1000;
        GrantedTools {
            shell: shell.map(|grant| Terms {
                clock_ms: shell_clock,
                text_bytes: MESSAGE_TEXT_BYTES,
                answer_bytes: grant.answer_bytes,
            }),
            run_python: granted(RUN_PYTHON_TOOL).map(|grant| Terms {
                clock_ms: maximum(grant),
                text_bytes: grant.code_bytes.min(MESSAGE_TEXT_BYTES),
                answer_bytes: grant.answer_bytes,
            }),
            write_file: granted(WRITE_FILE_TOOL).map(|grant| Terms {
                clock_ms: maximum(grant).min(shell_clock),
                text_bytes: grant.file_bytes.min(MESSAGE_TEXT_BYTES),
                answer_bytes: grant.answer_bytes,
            }),
            turn_seconds,
        }
    }

    /// The registered tools in their one order, each with its terms where
    /// the enter granted it.
    fn each(&self) -> [(&'static str, Option<Terms>); 3] {
        [
            (SHELL_TOOL, self.shell),
            (RUN_PYTHON_TOOL, self.run_python),
            (WRITE_FILE_TOOL, self.write_file),
        ]
    }

    /// The own clock of a call naming `name`, in milliseconds, and `None` for
    /// a name the enter did not grant: the election and the clock are one
    /// reading.
    pub(crate) fn clock_ms(&self, name: &str) -> Option<u64> {
        self.each()
            .into_iter()
            .find(|(tool, _)| *tool == name)
            .and_then(|(_, terms)| terms)
            .map(|terms| terms.clock_ms)
    }

    /// **The clock a call is sent on, and whose bound it is**, for a tool
    /// whose own clock is `own_ms` in a turn whose calls have taken `spent`
    /// (`weaver-harness-Spec` section 6): the lesser of its own and what is
    /// left of the turn's. With less than [`LEAST_CALL_MS`] left there is
    /// none, and the words are the refusal's.
    pub(crate) fn within_the_turn(
        &self,
        own_ms: u64,
        spent: std::time::Duration,
    ) -> Result<(u64, ClockOf), String> {
        let turn = std::time::Duration::from_secs(self.turn_seconds);
        // Rounded down, so no call is sent past the turn's time.
        let left = turn.saturating_sub(spent).as_millis();
        // At most 3600 s, the enter's parse having judged it.
        let left = u64::try_from(left).unwrap_or(u64::MAX);
        if left < LEAST_CALL_MS {
            return Err(format!(
                "this turn's tool time is used up: a turn's tool calls may take {} seconds \
                 together, and less than {} second is left - nothing ran. No further tool call \
                 runs in this turn. Answer with what you have",
                self.turn_seconds,
                LEAST_CALL_MS / 1_000
            ));
        }
        Ok(if left < own_ms {
            (left, ClockOf::Turn)
        } else {
            (own_ms, ClockOf::Call)
        })
    }

    /// The granted tools' names, for the refusal that tells the model what it
    /// may call.
    pub(crate) fn elected(&self) -> Vec<&'static str> {
        self.each()
            .into_iter()
            .filter_map(|(tool, terms)| terms.map(|_| tool))
            .collect()
    }

    /// **One schema per granted tool, this crate's own text**
    /// (`weaver-harness-Spec` section 5), each stating the clock its calls
    /// are sent with, the turn's tool time, the most of an answer the model
    /// is given and, for the runner's two, the most text a call may carry, in
    /// the registered tools' order. Rendered from the terms and the turn's
    /// time alone, so the same grants render the same bytes.
    pub(crate) fn schemas(&self) -> Vec<String> {
        self.each()
            .into_iter()
            .filter_map(|(tool, terms)| terms.map(|terms| schema(tool, terms, self.turn_seconds)))
            .collect()
    }
}

/// The schema of one registered tool on its terms, in a run whose turns have
/// `turn_seconds` of tool time. It names no other tool, which the run may not
/// elect.
fn schema(tool: &'static str, terms: Terms, turn_seconds: u64) -> String {
    // The clock's one sentence. No call outlasts the turn's time, so a longer
    // clock of its own is stated as the turn's.
    let killed = format!(
        "The call is killed after {} seconds, or sooner where the {turn_seconds} seconds that \
         one turn's tool calls may take together run out first.",
        (terms.clock_ms / 1000).min(turn_seconds)
    );
    let text_bytes = terms.text_bytes;
    let answer_bytes = terms.answer_bytes;
    let string =
        |description: &str| serde_json::json!({"type": "string", "description": description});
    // What one message costs, true of the text as escaped twice
    // (`weaver-harness-gate-contract` section 2).
    let message = format!(
        "must also fit one message of {} bytes, where a tab or a line end counts as 3 bytes and \
         a double quote or a backslash as 4",
        weaver_types::MAX_ENVELOPE_BYTES
    );
    let (description, properties, required) = match tool {
        // A POSIX `sh` command line, busybox's ash, over the build's listed
        // commands, run in the agent's home (#29).
        SHELL_TOOL => (
            format!(
                "Run one POSIX sh command line (busybox ash: no bash arrays, no [[ ]]) in this \
                 agent's home, over the commands its build lists. The answer is the command's \
                 standard output and error, with a nonzero exit status appended, in at most \
                 {answer_bytes} bytes: a longer one keeps the start of standard output and the \
                 end of standard error, and says on a line of its own what was cut. {killed} \
                 There is no network."
            ),
            serde_json::json!({"command": string("The command line, run as sh -c")}),
            serde_json::json!(["command"]),
        ),
        // The runner's program (`weaver-gate-runner-contract` sections 2.1,
        // 3, 6 and 9).
        RUN_PYTHON_TOOL => (
            format!(
                "Run one Python program with CPython 3.10 and the libraries pinned for this \
                 agent. The answer is a JSON object: the exit status, or the signal that \
                 ended the program, standard output and standard error, and stdout_dropped \
                 and stderr_dropped, which count the bytes of each left out of a long \
                 answer. The answer is at most {answer_bytes} bytes: a longer one keeps the \
                 start of standard output and the end of standard error. The program starts \
                 in the working folder, which keeps its files between calls. That folder is \
                 not on sys.path: add it before importing a module from it. There is no network, and no program but the Python \
                 interpreter can be started. {killed} \
                 Keep the code to at most {text_bytes} bytes of UTF-8. The whole call \
                 {message}."
            ),
            serde_json::json!({"code": string("The program's source text")}),
            serde_json::json!(["code"]),
        ),
        // The runner's write (`weaver-gate-runner-contract` section 2.2,
        // `weaver-gate-Spec` section 8.2).
        _ => (
            format!(
                "Write one UTF-8 text file in the working folder, where this agent's Python \
                 programs start, replacing the whole file. The path is relative to that \
                 folder and at most {PATH_BYTES} bytes: 1 to {PATH_NAMES} names joined by /, \
                 each of 1 to {PATH_NAME_BYTES} ASCII letters, digits, '.', '_' and '-', and \
                 none of them '.' or '..'. The answer is a JSON object naming the path, its \
                 byte count and its sha256, in at most {answer_bytes} bytes. {killed} Keep \
                 the content to at most {text_bytes} bytes of UTF-8. The whole call, path \
                 and content together, {message}."
            ),
            serde_json::json!({
                "path": string("The file's path, relative to the working folder"),
                "content": string("The file's whole text"),
            }),
            serde_json::json!(["path", "content"]),
        ),
    };
    serde_json::json!({
        "name": tool,
        "description": description,
        "parameters": {
            "type": "object",
            "properties": properties,
            "required": required,
        }
    })
    .to_string()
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
/// (`weaver-harness-Spec` section 6): the floor's `echoed`, and a shorter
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
mod tests;
