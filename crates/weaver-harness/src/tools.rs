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
//! - its own `Refused` for a call naming a tool the enter did not grant, no
//!   exchange opened (#29).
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

/// **The tools a run's enter granted, each with its clock**
/// (`weaver-harness-Spec` sections 5 and 6, the operator's approval of
/// 2026-12-24): the one value a call's election, the clock it is sent with
/// and the schema the model is offered are all read from, so no two of them
/// can disagree. A tool the enter did not grant holds no clock, and a call
/// naming it closes `Refused` in this crate. The default holds no tool: a
/// diagnostic or `Seeding` run, and a gate whose raise refused.
///
/// **The clocks are the interim rule** until `state-management-spec-05`'s
/// TOOL-CLOCK lands the declaration's per-tool clocks: the shell's is
/// [`crate::engine::TOOL_CALL_CLOCK_MS`]; `run_python`'s is the declared
/// maximum the runner's grant carries; and `write_file`'s is the shell's
/// clock, or the declared maximum where that is lower, a write being short
/// and its cancel never sent (`weaver-gate-runner-contract` section 5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct GrantedTools {
    shell: Option<u64>,
    run_python: Option<u64>,
    write_file: Option<u64>,
}

impl GrantedTools {
    /// What the enter's two grants elect: the shell where its grant is
    /// present, and each runner tool the runner's grant names in `tools`.
    pub(crate) fn of(shell: bool, runner: Option<&weaver_types::RunnerGrant>) -> GrantedTools {
        let shell_clock = crate::engine::TOOL_CALL_CLOCK_MS;
        let maximum = |tool: &str| {
            runner
                .filter(|grant| grant.grants(tool))
                .map(|grant| grant.clock_max_seconds.saturating_mul(1000))
        };
        GrantedTools {
            shell: shell.then_some(shell_clock),
            run_python: maximum(RUN_PYTHON_TOOL),
            write_file: maximum(WRITE_FILE_TOOL).map(|maximum| maximum.min(shell_clock)),
        }
    }

    /// The registered tools in their one order, each with its clock where
    /// the enter granted it.
    fn each(&self) -> [(&'static str, Option<u64>); 3] {
        [
            (SHELL_TOOL, self.shell),
            (RUN_PYTHON_TOOL, self.run_python),
            (WRITE_FILE_TOOL, self.write_file),
        ]
    }

    /// The caller's clock for a call naming `name`, in milliseconds, and
    /// `None` for a name the enter did not grant: the election and the clock
    /// are one reading.
    pub(crate) fn clock_ms(&self, name: &str) -> Option<u64> {
        self.each()
            .into_iter()
            .find(|(tool, _)| *tool == name)
            .and_then(|(_, clock)| clock)
    }

    /// The granted tools' names, for the refusal that tells the model what it
    /// may call.
    pub(crate) fn elected(&self) -> Vec<&'static str> {
        self.each()
            .into_iter()
            .filter_map(|(tool, clock)| clock.map(|_| tool))
            .collect()
    }

    /// **One schema per granted tool, this crate's own text**
    /// (`weaver-harness-Spec` section 5), each stating the clock its calls
    /// are sent with, in the registered tools' order. Rendered from the
    /// clocks alone, so the same grants render the same bytes.
    pub(crate) fn schemas(&self) -> Vec<String> {
        self.each()
            .into_iter()
            .filter_map(|(tool, clock)| clock.map(|clock_ms| schema(tool, clock_ms / 1000)))
            .collect()
    }
}

/// The schema of one registered tool whose calls are killed after `seconds`.
fn schema(tool: &'static str, seconds: u64) -> String {
    let string =
        |description: &str| serde_json::json!({"type": "string", "description": description});
    let message = weaver_types::MAX_ENVELOPE_BYTES;
    let (description, properties, required) = match tool {
        // A POSIX `sh` command line, busybox's ash, over the build's listed
        // commands, run in the agent's home (#29).
        SHELL_TOOL => (
            format!(
                "Run one POSIX sh command line (busybox ash: no bash arrays, no [[ ]]) in this \
                 agent's home, over the commands its build lists. The answer is the command's \
                 standard output and error, with a nonzero exit status appended. The call is \
                 killed after {seconds} seconds. There is no network."
            ),
            serde_json::json!({"command": string("The command line, run as sh -c")}),
            serde_json::json!(["command"]),
        ),
        // The runner's program (`weaver-gate-runner-contract` sections 2.1,
        // 3, 6 and 9).
        RUN_PYTHON_TOOL => (
            format!(
                "Run one Python program with CPython 3.10 and the libraries pinned for this \
                 agent. The answer is a JSON object: the exit status, standard output and \
                 standard error, and stdout_dropped and stderr_dropped, which count the bytes \
                 cut from output past the capture bound. The program starts in a working \
                 folder that keeps its files between calls and is where write_file writes. \
                 That folder is not on sys.path: add it before importing a module from it. \
                 There is no network, and no program but the Python interpreter can be \
                 started. The call is killed after {seconds} seconds. The whole call must fit \
                 one message of {message} bytes: keep the code under about 60 KB, and less \
                 where it holds many quotes, backslashes or line ends, which cost up to four \
                 bytes each."
            ),
            serde_json::json!({"code": string("The program's source text")}),
            serde_json::json!(["code"]),
        ),
        // The runner's write (`weaver-gate-runner-contract` section 2.2,
        // `weaver-gate-Spec` section 8.2).
        _ => (
            format!(
                "Write one UTF-8 text file in the working folder run_python starts in, \
                 replacing the whole file. The path is relative to that folder: 1 to 16 names \
                 joined by /, each of ASCII letters, digits, '.', '_' and '-', and none of \
                 them '.' or '..'. The answer is a JSON object naming the path, its byte \
                 count and its sha256. The call is killed after {seconds} seconds. The whole \
                 call must fit one message of {message} bytes: keep the content under about \
                 60 KB, and less where it holds many quotes, backslashes or line ends, which \
                 cost up to four bytes each."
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
    /// partial, so a fragment cannot read as an answer.
    pub(crate) fn granted(outcome: &ToolOutcome) -> ToolResult {
        let content = outcome_content(outcome);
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

/// Pure presentation shared with held records; this creates no live tool grant.
pub(crate) fn outcome_content(outcome: &ToolOutcome) -> String {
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
                weaver_types::KillCause::Clock => "the command ran past the clock and was killed",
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
