use super::*;

impl GrantedTools {
    /// The tools of a run whose shell's grant stands or not, for a test that
    /// reads nothing of the shell's grant but its presence.
    /// Its turns have the most tool time a declaration may name, so each
    /// tool's own clock stands.
    pub(crate) fn of(shell: bool, runner: Option<&weaver_types::RunnerGrant>) -> GrantedTools {
        let most = weaver_types::TURN_TOOL_SECONDS.2;
        GrantedTools::granted_by(shell.then(shell_grant).as_ref(), runner, most)
    }

    /// The same tools in turns of `seconds` of tool time.
    pub(crate) fn in_turns_of(self, turn_seconds: u64) -> GrantedTools {
        GrantedTools {
            turn_seconds,
            ..self
        }
    }
}

/// A shell's grant at the default answer bound.
fn shell_grant() -> weaver_types::ShellGrant {
    weaver_types::ShellGrant {
        binary: "/nonexistent/busybox".into(),
        commands: "/nonexistent/commands".into(),
        answer_bytes: weaver_types::TOOL_ANSWER_BYTES.0,
    }
}

/// A runner's grant naming `tools`, its clock maximum `seconds`.
fn runner_grant(tools: &[&str], seconds: u64) -> weaver_types::RunnerGrant {
    weaver_types::RunnerGrant {
        tools: tools
            .iter()
            .map(|name| weaver_types::ToolName((*name).to_string()))
            .collect(),
        socket: "/nonexistent/runner.sock".into(),
        uid: 1234,
        interpreter: "/nonexistent/python3".into(),
        tree_sha256: "ab".repeat(32),
        capture_bytes: 65536,
        clock_max_seconds: seconds,
        code_bytes: 1_048_576,
        file_bytes: 8_388_608,
        answer_bytes: 16_384,
    }
}

/// **A tool holds a clock exactly where the enter granted it**
/// (`weaver-harness-Spec` section 6): the shell by its grant's presence, a
/// runner tool by its name in the runner's grant's `tools`, and no other
/// name under any grant, a near match of a registered name included.
///
/// Perturbations: grant both runner tools wherever a runner's grant is
/// present, and the one-tool rows fail; answer a clock for any name, and the
/// unregistered names hold one.
#[test]
fn a_tool_holds_a_clock_exactly_where_it_is_granted() {
    let both = runner_grant(&["run_python", "write_file"], 240);
    let run_alone = runner_grant(&["run_python"], 240);
    let write_alone = runner_grant(&["write_file"], 240);
    for (shell, runner, elected) in [
        (false, None, &[][..]),
        (true, None, &["sh"]),
        (false, Some(&run_alone), &["run_python"]),
        (false, Some(&write_alone), &["write_file"]),
        (true, Some(&write_alone), &["sh", "write_file"]),
        (false, Some(&both), &["run_python", "write_file"]),
        (true, Some(&both), &["sh", "run_python", "write_file"]),
    ] {
        let granted = GrantedTools::of(shell, runner);
        assert_eq!(granted.elected(), elected);
        for tool in weaver_types::REGISTERED_TOOLS {
            assert_eq!(
                granted.clock_ms(tool).is_some(),
                elected.contains(&tool),
                "{tool} under {elected:?}"
            );
        }
        for stray in ["bash", "python", "SH", "run_python ", ""] {
            assert_eq!(granted.clock_ms(stray), None, "{stray:?}");
        }
    }
    assert_eq!(
        GrantedTools::default(),
        GrantedTools::of(false, None).in_turns_of(0)
    );
}

/// **Each tool's clock, the interim rule** (`weaver-harness-Spec` section 6,
/// the operator's approval of 2026-12-24): the shell's is 30 s whatever the
/// runner declares; `run_python`'s is the declared maximum; `write_file`'s is
/// 30 s, or the declared maximum where that is lower. The rows span the range
/// a grant parses with, 1 to 3600 (`weaver-types-Spec` section 2), so no
/// clock is 0 and none overflows.
///
/// Perturbations: give `run_python` the shell's clock, and its rows fail;
/// give `write_file` the declared maximum, and its rows past 30 s fail; give
/// it 30 s always, and its rows under 30 s fail.
#[test]
fn each_tool_has_its_own_clock() {
    for (seconds, run_python, write_file) in [
        (1, 1_000, 1_000),
        (10, 10_000, 10_000),
        (29, 29_000, 29_000),
        (30, 30_000, 30_000),
        (31, 31_000, 30_000),
        (240, 240_000, 30_000),
        (3_600, 3_600_000, 30_000),
    ] {
        let grant = runner_grant(&["run_python", "write_file"], seconds);
        let granted = GrantedTools::of(true, Some(&grant));
        assert_eq!(granted.clock_ms("sh"), Some(30_000), "{seconds}");
        assert_eq!(granted.clock_ms("run_python"), Some(run_python));
        assert_eq!(granted.clock_ms("write_file"), Some(write_file));
    }
}

/// The seconds a schema says its calls are killed after.
fn stated_seconds(schema: &serde_json::Value) -> u64 {
    let description = schema["description"].as_str().expect("a description");
    let after = description
        .split("The call is killed after ")
        .nth(1)
        .unwrap_or_else(|| panic!("the schema states its clock: {description}"));
    after
        .split(" seconds")
        .next()
        .and_then(|seconds| seconds.parse().ok())
        .unwrap_or_else(|| panic!("the clock is a number of seconds: {description}"))
}

/// **A schema states the clock its tool's calls are sent with**
/// (`weaver-harness-Spec` section 5): at a declared maximum of 240, of 10 and
/// of 3600, each schema's seconds are that tool's clock, so a schema never
/// states one clock where a call is killed by another.
///
/// Perturbations: render a schema's seconds from a constant, or send a
/// tool's calls on a constant, and a row disagrees.
#[test]
fn a_schema_states_the_clock_its_calls_are_sent_with() {
    for seconds in [240, 10, 3_600] {
        let grant = runner_grant(&["run_python", "write_file"], seconds);
        let granted = GrantedTools::of(true, Some(&grant));
        let schemas = granted.schemas();
        assert_eq!(schemas.len(), 3);
        for schema in &schemas {
            let schema: serde_json::Value = serde_json::from_str(schema).expect("JSON");
            let tool = schema["name"].as_str().expect("a name");
            assert_eq!(
                Some(stated_seconds(&schema) * 1_000),
                granted.clock_ms(tool),
                "{tool} at a maximum of {seconds}"
            );
        }
    }
}

/// **A schema states the turn's tool time beside the call's own clock**
/// (`weaver-harness-Spec` section 5, the operator's approval of 2026-12-25):
/// the call's own seconds, or the turn's where they are fewer, which no call
/// outlasts, and the turn's. The numbers are the Spec's at the defaults, 240
/// for a program and 180 for a turn.
///
/// Perturbations: state the call's own clock whatever the turn's is, and
/// `run_python`'s first row reads 240; state a constant for the turn's, and
/// the rows at 600 fail.
#[test]
fn a_schema_states_the_turns_tool_time() {
    for (turn, sh, run_python, write_file) in
        [(180, 30, 180, 30), (600, 30, 240, 30), (20, 20, 20, 20)]
    {
        let grant = runner_grant(&["run_python", "write_file"], 240);
        let schemas = GrantedTools::of(true, Some(&grant))
            .in_turns_of(turn)
            .schemas();
        for (schema, own) in schemas.iter().zip([sh, run_python, write_file]) {
            let words = format!(
                "The call is killed after {own} seconds, or sooner where the {turn} seconds that \
                 one turn's tool calls may take together run out first."
            );
            assert!(schema.contains(&words), "{words}: {schema}");
        }
    }
}

/// **A call is sent on the lesser of its own clock and the turn's remainder**
/// (`weaver-harness-Spec` section 6), whole milliseconds rounded down, and on
/// none with less than a second left, at both ends of the range a declaration
/// has. The refusal names the turn's seconds and is under the least answer
/// bound.
///
/// Perturbations: take the greater, and the first rows fail; round up, and
/// the row a microsecond into the turn reads 180000; refuse at a second, and
/// the rows at exactly one fail.
#[test]
fn a_call_is_sent_on_the_lesser_clock() {
    use std::time::Duration;
    let within = |turn, own, spent| {
        GrantedTools::default()
            .in_turns_of(turn)
            .within_the_turn(own, spent)
    };
    for (turn, own, spent, sent) in [
        (180, 240_000, Duration::ZERO, (180_000, ClockOf::Turn)),
        (180, 30_000, Duration::ZERO, (30_000, ClockOf::Call)),
        (180, 180_000, Duration::ZERO, (180_000, ClockOf::Call)),
        (
            180,
            240_000,
            Duration::from_micros(1),
            (179_999, ClockOf::Turn),
        ),
        (
            180,
            30_000,
            Duration::from_secs(150),
            (30_000, ClockOf::Call),
        ),
        (
            180,
            30_000,
            Duration::from_millis(150_001),
            (29_999, ClockOf::Turn),
        ),
        (
            180,
            30_000,
            Duration::from_secs(179),
            (1_000, ClockOf::Turn),
        ),
        (1, 1_000, Duration::ZERO, (1_000, ClockOf::Call)),
        (3_600, 3_600_000, Duration::ZERO, (3_600_000, ClockOf::Call)),
    ] {
        assert_eq!(within(turn, own, spent), Ok(sent), "{turn} {own} {spent:?}");
    }
    for (turn, spent) in [
        (180, Duration::from_micros(179_000_001)),
        (180, Duration::from_secs(180)),
        (180, Duration::from_secs(211)),
        (1, Duration::from_millis(1)),
        (3_600, Duration::from_secs(3_600)),
    ] {
        let refused = within(turn, 30_000, spent).expect_err("no time is left");
        assert!(refused.contains(&format!("may take {turn} seconds together")));
        assert!(refused.contains("nothing ran"), "{refused}");
        assert!(refused.len() < 512, "{refused}");
    }
}

/// **A schema states the smaller of the declared bound and what a message
/// carries** (`weaver-harness-Spec` section 5, the review of 2026-12-24):
/// `run_python`'s from the grant's code bound and `write_file`'s from its file
/// bound, each its own and not the other's, on both sides of 60,000 bytes and
/// at the ends of the declared ranges. The shell's states none.
///
/// Perturbations: state 60,000 always, and the rows under it fail; state the
/// declared bound always, and the rows past it fail; exchange the two bounds,
/// and the rows that differ fail.
#[test]
fn a_schema_states_the_declared_bound_or_the_messages() {
    for (code, file, stated_code, stated_file) in [
        (1_024, 4_194_304, 1_024, 60_000),
        (4_194_304, 1_024, 60_000, 1_024),
        (2_048, 4_096, 2_048, 4_096),
        (59_999, 60_001, 59_999, 60_000),
        (60_001, 60_000, 60_000, 60_000),
        (1_048_576, 8_388_608, 60_000, 60_000),
    ] {
        let mut grant = runner_grant(&["run_python", "write_file"], 240);
        grant.code_bytes = code;
        grant.file_bytes = file;
        let schemas = GrantedTools::of(true, Some(&grant)).schemas();
        assert!(!schemas[0].contains("Keep the"), "{}", schemas[0]);
        let run_python = format!("Keep the code to at most {stated_code} bytes of UTF-8.");
        assert!(schemas[1].contains(&run_python), "{}", schemas[1]);
        let write_file = format!("Keep the content to at most {stated_file} bytes of UTF-8.");
        assert!(schemas[2].contains(&write_file), "{}", schemas[2]);
    }
}

/// A call's opening envelope at its longest: the last ordinal and the longest
/// clock.
fn opening_bytes(tool: &str, arguments: serde_json::Value) -> usize {
    serde_json::to_vec(&weaver_types::OrganEnvelope {
        exchange: weaver_types::ExchangeId {
            opener: weaver_types::Opener::Harness,
            ordinal: u64::MAX,
        },
        position: weaver_types::Position::Open,
        payload: weaver_types::Payload::Tool(weaver_types::ToolExecution {
            name: weaver_types::ToolName(tool.into()),
            arguments: arguments.to_string(),
            clock_ms: 3_600_000,
        }),
    })
    .expect("the envelope renders")
    .len()
}

/// **What the schemas say of the message is the encoder's** (`weaver-harness-Spec`
/// section 5, the review of 2026-12-24): 60,000 bytes of text that needs no
/// escaping crosses in one message beside the longest path, and a tab or a
/// line end costs 3 bytes there, a double quote or a backslash 4, and any
/// other printable character its UTF-8 length.
///
/// Perturbations: raise `MESSAGE_TEXT_BYTES` to 65,000, and the first
/// assertion fails; state another cost in the schemas, and the last does.
#[test]
fn a_message_carries_what_the_schemas_say() {
    let bound = weaver_types::MAX_ENVELOPE_BYTES;
    let text = "x".repeat(usize::try_from(MESSAGE_TEXT_BYTES).unwrap());
    let path = "p".repeat(PATH_BYTES);
    let write = serde_json::json!({"path": path, "content": text});
    assert!(opening_bytes("write_file", write) <= bound);
    assert!(opening_bytes("run_python", serde_json::json!({"code": text})) <= bound);

    let cost = |text: &str| {
        opening_bytes("run_python", serde_json::json!({"code": text}))
            - opening_bytes("run_python", serde_json::json!({"code": ""}))
    };
    for (text, bytes) in [
        ("\t", 3),
        ("\n", 3),
        ("\r", 3),
        ("\"", 4),
        ("\\", 4),
        ("'", 1),
        ("x", 1),
        ("\u{e9}", 2),
        ("\u{4e2d}", 3),
    ] {
        assert_eq!(cost(text), bytes, "{text:?}");
    }
    let grant = runner_grant(&["run_python", "write_file"], 240);
    for schema in GrantedTools::of(false, Some(&grant)).schemas() {
        assert!(
            schema.contains(
                "a tab or a line end counts as 3 bytes and a double quote or a backslash as 4"
            ),
            "{schema}"
        );
    }
}

/// **`write_file`'s schema names the runner's own limits on a path**
/// (`weaver-harness-Spec` section 5, the review of 2026-12-24): no crate links
/// the runner, so its three constants are read from its source, and the
/// schema's sentence carries each.
///
/// Perturbations: change any of this crate's three numbers, or any of the
/// runner's, and the sentence or the comparison fails.
#[test]
fn the_write_schema_names_the_runners_path_limits() {
    const RUNNER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../weaver-runner/src/lines.rs"
    ));
    let runners = |name: &str| -> usize {
        let declared = format!("pub const {name}: usize = ");
        let mut values = RUNNER
            .lines()
            .filter_map(|line| line.strip_prefix(declared.as_str()));
        let value = values
            .next()
            .unwrap_or_else(|| panic!("the runner declares {name}"));
        assert!(values.next().is_none(), "{name} is declared once");
        value
            .trim_end_matches(';')
            .replace('_', "")
            .parse()
            .unwrap()
    };
    let (bytes, names, name_bytes) = (
        runners("PATH_MAX_BYTES"),
        runners("PATH_MAX_COMPONENTS"),
        runners("COMPONENT_MAX_BYTES"),
    );
    let grant = runner_grant(&["write_file"], 240);
    let schema = &GrantedTools::of(false, Some(&grant)).schemas()[0];
    let sentence = format!(
        "at most {bytes} bytes: 1 to {names} names joined by /, each of 1 to {name_bytes} ASCII \
         letters, digits, '.', '_' and '-', and none of them '.' or '..'."
    );
    assert!(schema.contains(&sentence), "{schema}");
}

/// **A schema names no tool but its own** (`weaver-harness-Spec` section 5,
/// the review of 2026-12-24): the other runner tool may not be elected, and a
/// model told of it would call it and be refused.
///
/// Perturbation: name `write_file` in `run_python`'s text, or the reverse, and
/// its row fails.
#[test]
fn a_schema_names_no_other_tool() {
    let grant = runner_grant(&["run_python", "write_file"], 240);
    for schema in GrantedTools::of(true, Some(&grant)).schemas() {
        let value: serde_json::Value = serde_json::from_str(&schema).expect("JSON");
        for other in ["run_python", "write_file"] {
            if value["name"] != other {
                assert!(!schema.contains(other), "{other}: {schema}");
            }
        }
    }
}

/// **The runner's schemas say what a call must fit** (`weaver-harness-Spec`
/// section 5): each names the one message's bound, the floor's
/// `MAX_ENVELOPE_BYTES`, and the shell's text is written out here whole, at
/// 30 s and at the turn's and the answer's defaults.
///
/// Perturbation: drop the bound from a runner schema's text, and its row
/// fails; change a word of the shell's description, and the comparison does.
#[test]
fn the_schemas_say_what_the_tools_take() {
    let grant = runner_grant(&["run_python", "write_file"], 240);
    let schemas: Vec<serde_json::Value> = GrantedTools::of(true, Some(&grant))
        .in_turns_of(180)
        .schemas()
        .iter()
        .map(|schema| serde_json::from_str(schema).expect("JSON"))
        .collect();
    assert_eq!(
        schemas[0],
        serde_json::json!({
            "name": "sh",
            "description": "Run one POSIX sh command line (busybox ash: no bash arrays, no \
                [[ ]]) in this agent's home, over the commands its build lists. The answer is \
                the command's standard output and error, with a nonzero exit status appended, \
                in at most 16384 bytes: a longer one keeps the start of standard output and the \
                end of standard error, and says on a line of its own what was cut. The call is \
                killed after 30 seconds, or sooner where the 180 seconds that one turn's tool \
                calls may take together run out first. There is no network.",
            "parameters": {
                "type": "object",
                "properties": {
                    "command": {
                        "type": "string",
                        "description": "The command line, run as sh -c"
                    }
                },
                "required": ["command"]
            }
        })
    );
    let bound = format!("one message of {} bytes", weaver_types::MAX_ENVELOPE_BYTES);
    for schema in &schemas[1..] {
        let description = schema["description"].as_str().expect("a description");
        assert!(description.contains(&bound), "{description}");
    }
    let run_python = schemas[1]["description"].as_str().unwrap();
    for fact in ["CPython 3.10", "sys.path", "no network", "stdout_dropped"] {
        assert!(run_python.contains(fact), "{fact}: {run_python}");
    }
    let write_file = schemas[2]["description"].as_str().unwrap();
    for fact in ["UTF-8", "replacing the whole file", "relative"] {
        assert!(write_file.contains(fact), "{fact}: {write_file}");
    }
}

/// **Each schema states the answer bound its own grant carries**
/// (`weaver-harness-Spec` section 5, the operator's approval of 2026-12-25),
/// at both ends of the range and at the default, the two grants' numbers
/// apart so neither tool can read the other's.
///
/// Perturbations: render a schema's number from a constant, and its rows
/// fail; render the shell's from the runner's grant, or the reverse, and the
/// rows where the two differ fail.
#[test]
fn a_schema_states_the_answer_bound_of_its_own_grant() {
    for (shell, runner) in [(1_024, 61_440), (61_440, 1_024), (16_384, 16_384)] {
        let mut shell_grant = shell_grant();
        shell_grant.answer_bytes = shell;
        let mut runner_grant = runner_grant(&["run_python", "write_file"], 240);
        runner_grant.answer_bytes = runner;
        let schemas =
            GrantedTools::granted_by(Some(&shell_grant), Some(&runner_grant), 180).schemas();
        assert_eq!(schemas.len(), 3);
        for (schema, words) in schemas.iter().zip([
            format!("in at most {shell} bytes: a longer one keeps the start of standard output"),
            format!("The answer is at most {runner} bytes: a longer one keeps the start"),
            format!("in at most {runner} bytes."),
        ]) {
            assert!(schema.contains(&words), "{words}: {schema}");
        }
    }
}

/// **The refusal for the turn's time keeps to the least answer bound**
/// (`weaver-harness-Spec` section 6, the operator's approval of 2026-12-25),
/// counted as the JSON string the model is given it in, the lead words
/// included, at both ends of `turn-tool-seconds`'s range: no gate cuts it, so
/// its words must fit.
///
/// Perturbation: write the refusal in more words than the number holds, and
/// both rows fail.
#[test]
fn the_refusal_for_the_turns_time_keeps_to_the_least_answer_bound() {
    let (_, low, high) = weaver_types::TURN_TOOL_SECONDS;
    for seconds in [low, high] {
        let reason = GrantedTools::of(true, None)
            .in_turns_of(seconds)
            .within_the_turn(30_000, std::time::Duration::from_secs(seconds))
            .expect_err("the turn's time is used up");
        let content = outcome_content(&ToolOutcome::Refused { reason }, ClockOf::Call);
        assert!(
            content.contains(&format!("may take {seconds} seconds")),
            "{content}"
        );
        let counted = serde_json::to_string(&content).expect("a string").len();
        assert!(
            counted <= usize::try_from(weaver_types::TOOL_ANSWER_BYTES.1).unwrap(),
            "{counted}: {content}"
        );
    }
}

/// **The words set before an outcome's text take at most the floor's
/// `TOOL_ANSWER_LEAD`**, spelled as the answer is counted
/// (`weaver-harness-Spec` section 6): for every outcome and cause that
/// carries the gate's text, whether or not the gate sends that pair, and the
/// longest takes all of them. A result gains none.
///
/// Perturbation: lengthen any of the words, and a row passes the number;
/// raise the number alone, and no row reaches it.
#[test]
fn the_words_before_an_answer_take_what_the_gate_leaves_them() {
    let text = "the gate's text";
    let words = |outcome: &ToolOutcome, clock| {
        let content = outcome_content(outcome, clock);
        let before = content.strip_suffix(text).expect("the text ends it");
        serde_json::to_string(before).expect("a string").len() - 2
    };
    // The longer of the two a clock's kill is worded in, every other outcome
    // reading alike under both.
    let lead =
        |outcome: &ToolOutcome| words(outcome, ClockOf::Call).max(words(outcome, ClockOf::Turn));
    let mut leads = vec![
        lead(&ToolOutcome::Refused {
            reason: text.into(),
        }),
        lead(&ToolOutcome::Errored {
            detail: text.into(),
        }),
    ];
    for by in [
        weaver_types::KillCause::Clock,
        weaver_types::KillCause::Cancel,
        weaver_types::KillCause::Unload,
        weaver_types::KillCause::FlowFailure,
        weaver_types::KillCause::Fault,
    ] {
        leads.push(lead(&ToolOutcome::Killed {
            partial: Some(text.into()),
            by,
        }));
        // With no partial there is no gate's text: the whole is this crate's.
        for clock in [ClockOf::Call, ClockOf::Turn] {
            let alone = outcome_content(&ToolOutcome::Killed { partial: None, by }, clock);
            let spelled = serde_json::to_string(&alone).expect("a string").len();
            assert!(
                spelled <= usize::try_from(weaver_types::TOOL_ANSWER_BYTES.1).unwrap(),
                "{alone}"
            );
        }
    }
    assert_eq!(
        leads.iter().max(),
        Some(&weaver_types::TOOL_ANSWER_LEAD),
        "{leads:?}"
    );
    assert_eq!(
        lead(&ToolOutcome::Result {
            content: text.into()
        }),
        0
    );
}
