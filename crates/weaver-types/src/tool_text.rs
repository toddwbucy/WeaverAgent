//! **The granted tools' terms, and the text that tells a model of them**, per
//! `weaver-types-Spec` section 2.2 and the operator's ruling of 2026-12-25:
//! the seated system prompt carries the text, admin prints it, and the harness
//! assembles the same schemas. Neither links the other, so the text stands
//! here once.

use crate::config::{
    BASH_TOOL, RUN_PYTHON_TOOL, SHELL_TOOL, ShellConGrant, ShellGrant, WRITE_FILE_TOOL,
};
use crate::wire::{EnterBinding, MAX_ENVELOPE_BYTES};

/// **The clock of a shell call, in milliseconds**, and the ceiling on a
/// `write_file` call's (`weaver-coordinator-Spec` section 6): the harness sends it
/// on every such execution and the gate adopts it as the kill clock. It is
/// under the shell's declared maximum by construction, so the gate's refusal
/// arm is for callers less careful.
pub const SHELL_CLOCK_MS: u64 = 30_000;

/// **The most code or content a shell-con's schema asks for**, in bytes
/// (`weaver-types-Spec` section 2.2): what one message of `MAX_ENVELOPE_BYTES`
/// carries of text that needs no escaping, beside its envelope, the longest
/// path and some spacing in the arguments. Escaped text costs more, which the
/// schemas say.
const MESSAGE_TEXT_BYTES: u64 = 60_000;

/// **The limits on `write_file`'s path** (`weaver-gate-shell-con-contract`
/// section 2.2): the most names, the most bytes of one, and the most bytes in
/// all. shell-con enforces its own constants and no crate links it, so a test
/// reads them from its source and holds these to them.
const PATH_NAMES: usize = 16;
const PATH_NAME_BYTES: usize = 255;
const PATH_BYTES: usize = 1_024;

/// What a granted tool's calls are held to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Terms {
    /// The clock its calls are sent with, in milliseconds.
    clock_ms: u64,
    /// The most bytes of one answer the model is given, the grant's
    /// `answer_bytes`: the answer is held to it and its schema states it.
    answer_bytes: u64,
}

/// **The tools a run's enter grants, each with its clock and its bound, and
/// the tool time each turn has** (`weaver-types-Spec` section 2.2, the
/// operator's approvals of 2026-12-24 and 2026-12-25):
/// the one value a call's election, the clock it is sent with and its schema
/// are all read from, so no two of them can disagree. A tool the enter does
/// not grant holds no clock, and the harness closes a call naming it
/// `Refused`. The default holds no tool: a diagnostic or `Seeding` run, and a
/// gate whose raise refused.
///
/// **The clocks are the interim rule** until `state-management-spec-05`'s
/// TOOL-CLOCK lands the declaration's per-tool clocks: the shell's is
/// [`SHELL_CLOCK_MS`]; `bash`'s and `run_python`'s are the declared
/// maximum shell-con's grant carries; and `write_file`'s is the shell's
/// clock, or the declared maximum where that is lower, a write being short
/// and its cancel dropped (`weaver-gate-shell-con-contract` section 5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GrantedTools {
    shell: Option<Terms>,
    bash: Option<Terms>,
    run_python: Option<Terms>,
    write_file: Option<Terms>,
    /// The most seconds one turn's calls may take together, the enter's
    /// `turn_tool_seconds`.
    turn_seconds: u64,
}

impl GrantedTools {
    /// What the enter's two grants elect: the shell where its grant is
    /// present, and each shell-con tool shell-con's grant names in `tools`,
    /// under the turn's `turn_seconds` of tool time.
    pub fn granted_by(
        shell: Option<&ShellGrant>,
        shell_con: Option<&ShellConGrant>,
        turn_seconds: u64,
    ) -> GrantedTools {
        let granted = |tool: &str| shell_con.filter(|grant| grant.grants(tool));
        // At most 3600 s, the grant's parse having judged it.
        let maximum = |grant: &ShellConGrant| grant.clock_max_seconds * 1000;
        GrantedTools {
            shell: shell.map(|grant| Terms {
                clock_ms: SHELL_CLOCK_MS,
                answer_bytes: grant.answer_bytes,
            }),
            bash: granted(BASH_TOOL).map(|grant| Terms {
                clock_ms: maximum(grant),
                answer_bytes: grant.answer_bytes,
            }),
            run_python: granted(RUN_PYTHON_TOOL).map(|grant| Terms {
                clock_ms: maximum(grant),
                answer_bytes: grant.answer_bytes,
            }),
            write_file: granted(WRITE_FILE_TOOL).map(|grant| Terms {
                clock_ms: maximum(grant).min(SHELL_CLOCK_MS),
                answer_bytes: grant.answer_bytes,
            }),
            turn_seconds,
        }
    }

    /// **What a binding grants**: a serving one's two grants in turns of its
    /// tool time, and no tool under
    /// a diagnostic or a `Seeding` one, which stand no gate.
    pub fn of_binding(binding: &EnterBinding) -> GrantedTools {
        match binding {
            EnterBinding::Serving {
                shell,
                shell_con,
                turn_tool_seconds,
                ..
            } => GrantedTools::granted_by(shell.as_ref(), shell_con.as_ref(), *turn_tool_seconds),
            EnterBinding::Diagnostic | EnterBinding::Seeding { .. } => GrantedTools::default(),
        }
    }

    /// The registered tools in their one order, each with its terms where
    /// the enter granted it.
    fn each(&self) -> [(&'static str, Option<Terms>); 4] {
        [
            (SHELL_TOOL, self.shell),
            (BASH_TOOL, self.bash),
            (RUN_PYTHON_TOOL, self.run_python),
            (WRITE_FILE_TOOL, self.write_file),
        ]
    }

    /// The own clock of a call naming `name`, in milliseconds, and
    /// `None` for a name the enter did not grant: the election and the clock
    /// are one reading.
    pub fn clock_ms(&self, name: &str) -> Option<u64> {
        self.each()
            .into_iter()
            .find(|(tool, _)| *tool == name)
            .and_then(|(_, terms)| terms)
            .map(|terms| terms.clock_ms)
    }

    /// The most seconds one turn's tool calls may take together, which the
    /// harness holds a turn to (`weaver-coordinator-Spec` section 6).
    pub fn turn_seconds(&self) -> u64 {
        self.turn_seconds
    }

    /// The granted tools' names, for the refusal that tells the model what it
    /// may call.
    pub fn elected(&self) -> Vec<&'static str> {
        self.each()
            .into_iter()
            .filter_map(|(tool, terms)| terms.map(|_| tool))
            .collect()
    }

    /// **One schema per granted tool** (`weaver-types-Spec` section 2.2), in
    /// the registered tools' order, each one JSON object on one line stating
    /// the clock its calls are sent with, the turn's tool time, the most of an
    /// answer the model is given and, for shell-con's, the most text a call may carry.
    /// Rendered from the terms and the turn's time alone, so the same grants
    /// render the same bytes.
    pub fn schemas(&self) -> Vec<String> {
        self.each()
            .into_iter()
            .filter_map(|(tool, terms)| {
                terms.map(|terms| schema(tool, terms, self.turn_seconds, self.bash.is_some()))
            })
            .collect()
    }

    /// **The bytes a system prompt seats** (`weaver-types-Spec` section 2.2):
    /// the schemas joined by one line feed with none after the last, so one
    /// line a tool, and `None` where no tool is granted.
    pub fn text(&self) -> Option<String> {
        let schemas = self.schemas();
        (!schemas.is_empty()).then(|| schemas.join("\n"))
    }
}

/// The schema of one registered tool on its terms, in a run whose turns have
/// `turn_seconds` of tool time. It names no other tool, which the run may not
/// elect. Where `bash_granted`, the programs that start in the working folder
/// are not Python's alone, and `write_file`'s text says so.
fn schema(tool: &'static str, terms: Terms, turn_seconds: u64, bash_granted: bool) -> String {
    // The clock's one sentence. No call outlasts the turn's time, so a longer
    // clock of its own is stated as the turn's.
    let killed = format!(
        "The call is killed after {} seconds, or sooner where the {turn_seconds} seconds that \
         one turn's tool calls may take together run out first.",
        (terms.clock_ms / 1000).min(turn_seconds)
    );
    let answer_bytes = terms.answer_bytes;
    let string =
        |description: &str| serde_json::json!({"type": "string", "description": description});
    // What one message costs, true of the text as escaped twice
    // (`weaver-coordinator-gate-contract` section 2).
    let message = format!(
        "must also fit one message of {} bytes, where a tab or a line end counts as 3 bytes and \
         a double quote or a backslash as 4",
        MAX_ENVELOPE_BYTES
    );
    let programs = if bash_granted {
        "programs"
    } else {
        "Python programs"
    };
    let (description, properties, required) = match tool {
        // A POSIX `sh` command line, busybox's ash, over the build's listed
        // commands, run in the agent's home (#29).
        SHELL_TOOL => (
            format!(
                "Run one POSIX sh command line (busybox ash: no bash arrays, no [[ ]], no \
                 $(( )) arithmetic, no sleep) in this agent's home, over the commands its build lists. The answer is the command's \
                 standard output and error, with a nonzero exit status appended, in at most \
                 {answer_bytes} bytes: a longer one keeps the start of standard output and the \
                 end of standard error, and says on a line of its own what was cut. {killed} There is no network."
            ),
            serde_json::json!({"command": string("The command line, run as sh -c")}),
            serde_json::json!(["command"]),
        ),
        // shell-con's command (`weaver-gate-shell-con-contract` section 2.4).
        BASH_TOOL => (
            format!(
                "Run one command with bash 5.3 in the working folder, which keeps its \
                 files between calls. The commands are bash's own and those in the \
                 folder on PATH: ls /run/bin lists them. The answer is a JSON object: \
                 the exit status, or the signal that ended the command, standard output \
                 and standard error, and stdout_dropped and stderr_dropped, which count \
                 the bytes of each left out of a long answer. The answer is at most \
                 {answer_bytes} bytes: a longer one keeps the start of standard output \
                 and the end of standard error. No file in the working folder can be \
                 started by its own name: start a script with bash and its path. There \
                 is no network, no /proc and no /bin/sh. {killed} Keep the command to \
                 at most {MESSAGE_TEXT_BYTES} bytes of UTF-8. The whole call {message}."
            ),
            serde_json::json!({"command": string("The command line, run as bash -c")}),
            serde_json::json!(["command"]),
        ),
        // shell-con's program (`weaver-gate-shell-con-contract` sections 2.1,
        // 3, 6 and 9).
        RUN_PYTHON_TOOL => (
            format!(
                "Run one Python program with CPython 3.10 and the libraries pinned for \
                 this agent. The answer is a JSON object: the exit status, or the signal \
                 that ended the program, standard output and standard error, and \
                 stdout_dropped and stderr_dropped, which count the bytes of each left \
                 out of a long answer. The answer is at most {answer_bytes} bytes: a \
                 longer one keeps the start of standard output and the end of standard \
                 error. The program starts in the working folder, which keeps its files \
                 between calls. That folder is not on sys.path: add it before importing a \
                 module from it. There is no network, and no program but the Python \
                 interpreter can be started. {killed} \
                 Keep the code to at most {MESSAGE_TEXT_BYTES} bytes of UTF-8. The whole call \
                 {message}."
            ),
            serde_json::json!({"code": string("The program's source text")}),
            serde_json::json!(["code"]),
        ),
        // shell-con's write (`weaver-gate-shell-con-contract` section 2.2,
        // `weaver-gate-Spec` section 8.2).
        _ => (
            format!(
                "Write one UTF-8 text file in the working folder, where this agent's \
                 {programs} start, replacing the whole file. The path is relative to \
                 that folder and at most {PATH_BYTES} bytes: 1 to {PATH_NAMES} names \
                 joined by /, each of 1 to {PATH_NAME_BYTES} ASCII letters, digits, '.', \
                 '_' and '-', and none of them '.' or '..'. The answer is a JSON object \
                 naming the path, its byte count and its sha256, in at most \
                 {answer_bytes} bytes. {killed} Keep \
                 the content to at most {MESSAGE_TEXT_BYTES} bytes of UTF-8. The whole call, path \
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

#[cfg(test)]
mod tests;
