use super::*;

impl GrantedTools {
    /// The tools of a run whose shell's grant stands or not, for a test that
    /// reads nothing of the shell's grant but its presence.
    /// Its turns have the most tool time a declaration may name, so each
    /// tool's own clock stands.
    fn of(shell: bool, shell_con: Option<&crate::ShellConGrant>) -> GrantedTools {
        let most = crate::TURN_TOOL_SECONDS.2;
        GrantedTools::granted_by(shell.then(shell_grant).as_ref(), shell_con, most)
    }

    /// The same tools in turns of `seconds` of tool time.
    fn in_turns_of(self, turn_seconds: u64) -> GrantedTools {
        GrantedTools {
            turn_seconds,
            ..self
        }
    }
}

/// A shell's grant at the default answer bound.
fn shell_grant() -> crate::ShellGrant {
    crate::ShellGrant {
        binary: "/nonexistent/busybox".into(),
        commands: "/nonexistent/commands".into(),
        answer_bytes: crate::TOOL_ANSWER_BYTES.0,
    }
}

/// shell-con's grant naming `tools`, its clock maximum `seconds`.
fn shell_con_grant(tools: &[&str], seconds: u64) -> crate::ShellConGrant {
    crate::ShellConGrant {
        tools: tools
            .iter()
            .map(|name| crate::ToolName((*name).to_string()))
            .collect(),
        socket: "/nonexistent/shell-con.sock".into(),
        uid: 1234,
        bash: tools.contains(&"bash").then_some(crate::BashGrant {
            address_space_bytes: 4_294_967_296,
            processes: 1_024,
            open_files: 1_024,
            file_size_bytes: 1_073_741_824,
        }),
        python: Some(crate::PythonGrant {
            interpreter: "/nonexistent/python3".into(),
            tree_sha256: "ab".repeat(32),
            address_space_bytes: 4_294_967_296,
            processes: 1_024,
            open_files: 1_024,
            file_size_bytes: 1_073_741_824,
        }),
        clock_max_seconds: seconds,
        answer_bytes: 16_384,
    }
}

/// **A tool holds a clock exactly where the enter granted it**
/// (`weaver-coordinator-Spec` section 6): the shell by its grant's presence, a
/// shell-con tool by its name in shell-con's grant's `tools`, and no other
/// name under any grant, a near match of a registered name included.
///
/// Perturbations: grant both shell-con tools wherever shell-con's grant is
/// present, and the one-tool rows fail; answer a clock for any name, and the
/// unregistered names hold one.
#[test]
fn a_tool_holds_a_clock_exactly_where_it_is_granted() {
    let both = shell_con_grant(&["run_python", "write_file"], 240);
    let run_alone = shell_con_grant(&["run_python"], 240);
    let write_alone = shell_con_grant(&["write_file"], 240);
    for (shell, shell_con, elected) in [
        (false, None, &[][..]),
        (true, None, &["sh"]),
        (false, Some(&run_alone), &["run_python"]),
        (false, Some(&write_alone), &["write_file"]),
        (false, Some(&shell_con_grant(&["bash"], 240)), &["bash"]),
        (
            false,
            Some(&shell_con_grant(&["write_file", "run_python", "bash"], 240)),
            &["bash", "run_python", "write_file"],
        ),
        (true, Some(&write_alone), &["sh", "write_file"]),
        (false, Some(&both), &["run_python", "write_file"]),
        (true, Some(&both), &["sh", "run_python", "write_file"]),
    ] {
        let granted = GrantedTools::of(shell, shell_con);
        assert_eq!(granted.elected(), elected);
        for tool in crate::REGISTERED_TOOLS {
            assert_eq!(
                granted.clock_ms(tool).is_some(),
                elected.contains(&tool),
                "{tool} under {elected:?}"
            );
        }
        for stray in ["python", "SH", "run_python ", ""] {
            assert_eq!(granted.clock_ms(stray), None, "{stray:?}");
        }
    }
    assert_eq!(
        GrantedTools::default(),
        GrantedTools::of(false, None).in_turns_of(0)
    );
}

/// **Each tool's clock, the interim rule** (`weaver-coordinator-Spec` section 6,
/// the operator's approval of 2026-12-24): the shell's is 30 s whatever the
/// shell-con declares; `run_python`'s is the declared maximum; `write_file`'s is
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
        let grant = shell_con_grant(&["run_python", "write_file"], seconds);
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
/// (`weaver-types-Spec` section 2.2): at a declared maximum of 240, of 10 and
/// of 3600, each schema's seconds are that tool's clock, so a schema never
/// states one clock where a call is killed by another.
///
/// Perturbations: render a schema's seconds from a constant, or send a
/// tool's calls on a constant, and a row disagrees.
#[test]
fn a_schema_states_the_clock_its_calls_are_sent_with() {
    for seconds in [240, 10, 3_600] {
        let grant = shell_con_grant(&["run_python", "write_file"], seconds);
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
/// (`weaver-types-Spec` section 2.2, the operator's approval of 2026-12-25):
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
        let grant = shell_con_grant(&["run_python", "write_file"], 240);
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

/// **A shell-con's schema asks for no more text than one message carries**
/// (`weaver-types-Spec` section 2.2): 60,000 bytes of code and of content.
/// The shell's states none.
///
/// Perturbation: state another number for either, and its row fails.
#[test]
fn a_shell_cons_schema_states_the_messages_text() {
    let grant = shell_con_grant(&["run_python", "write_file"], 240);
    let schemas = GrantedTools::of(true, Some(&grant)).schemas();
    assert!(!schemas[0].contains("Keep the"), "{}", schemas[0]);
    let run_python = "Keep the code to at most 60000 bytes of UTF-8.";
    assert!(schemas[1].contains(run_python), "{}", schemas[1]);
    let write_file = "Keep the content to at most 60000 bytes of UTF-8.";
    assert!(schemas[2].contains(write_file), "{}", schemas[2]);
}

/// A call's opening envelope at its longest: the last ordinal and the longest
/// clock.
fn opening_bytes(tool: &str, arguments: serde_json::Value) -> usize {
    serde_json::to_vec(&crate::OrganEnvelope {
        exchange: crate::ExchangeId {
            opener: crate::Opener::Coordinator,
            ordinal: u64::MAX,
        },
        position: crate::Position::Open,
        payload: crate::Payload::Tool(crate::ToolExecution {
            name: crate::ToolName(tool.into()),
            arguments: arguments.to_string(),
            clock_ms: 3_600_000,
        }),
    })
    .expect("the envelope renders")
    .len()
}

/// **What the schemas say of the message is the encoder's** (`weaver-types-Spec`
/// section 2.2, the review of 2026-12-24): 60,000 bytes of text that needs no
/// escaping crosses in one message beside the longest path, and a tab or a
/// line end costs 3 bytes there, a double quote or a backslash 4, and any
/// other printable character its UTF-8 length.
///
/// Perturbations: raise `MESSAGE_TEXT_BYTES` to 65,000, and the first
/// assertion fails; state another cost in the schemas, and the last does.
#[test]
fn a_message_carries_what_the_schemas_say() {
    let bound = crate::MAX_ENVELOPE_BYTES;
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
    let grant = shell_con_grant(&["run_python", "write_file"], 240);
    for schema in GrantedTools::of(false, Some(&grant)).schemas() {
        assert!(
            schema.contains(
                "a tab or a line end counts as 3 bytes and a double quote or a backslash as 4"
            ),
            "{schema}"
        );
    }
}

/// **`write_file`'s schema names shell-con's own limits on a path**
/// (`weaver-types-Spec` section 2.2, the review of 2026-12-24): no crate links
/// shell-con, so its three constants are read from its source, and the
/// schema's sentence carries each.
///
/// Perturbations: change any of this crate's three numbers, or any of the
/// shell-con's, and the sentence or the comparison fails.
#[test]
fn the_write_schema_names_the_shell_cons_path_limits() {
    const SHELL_CON: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../weaver-shell-con/src/lines.rs"
    ));
    let shell_cons = |name: &str| -> usize {
        let declared = format!("pub const {name}: usize = ");
        let mut values = SHELL_CON
            .lines()
            .filter_map(|line| line.strip_prefix(declared.as_str()));
        let value = values
            .next()
            .unwrap_or_else(|| panic!("shell-con declares {name}"));
        assert!(values.next().is_none(), "{name} is declared once");
        value
            .trim_end_matches(';')
            .replace('_', "")
            .parse()
            .unwrap()
    };
    let (bytes, names, name_bytes) = (
        shell_cons("PATH_MAX_BYTES"),
        shell_cons("PATH_MAX_COMPONENTS"),
        shell_cons("COMPONENT_MAX_BYTES"),
    );
    let grant = shell_con_grant(&["write_file"], 240);
    let schema = &GrantedTools::of(false, Some(&grant)).schemas()[0];
    let sentence = format!(
        "at most {bytes} bytes: 1 to {names} names joined by /, each of 1 to {name_bytes} ASCII \
         letters, digits, '.', '_' and '-', and none of them '.' or '..'."
    );
    assert!(schema.contains(&sentence), "{schema}");
}

/// **A schema names no tool but its own** (`weaver-types-Spec` section 2.2,
/// the review of 2026-12-24): the other shell-con tool may not be elected, and a
/// model told of it would call it and be refused.
///
/// Perturbation: name `write_file` in `run_python`'s text, or the reverse, and
/// its row fails.
#[test]
fn a_schema_names_no_other_tool() {
    let grant = shell_con_grant(&["run_python", "write_file"], 240);
    for schema in GrantedTools::of(true, Some(&grant)).schemas() {
        let value: serde_json::Value = serde_json::from_str(&schema).expect("JSON");
        for other in ["run_python", "write_file"] {
            if value["name"] != other {
                assert!(!schema.contains(other), "{other}: {schema}");
            }
        }
    }
}

/// **shell-con's schemas say what a call must fit** (`weaver-types-Spec`
/// section 2.2): each names the one message's bound, the floor's
/// `MAX_ENVELOPE_BYTES`, and the shell's text is written out here whole, at
/// 30 s and at the turn's and the answer's defaults.
///
/// Perturbation: drop the bound from a shell-con schema's text, and its row
/// fails; change a word of the shell's description, and the comparison does.
#[test]
fn the_schemas_say_what_the_tools_take() {
    let grant = shell_con_grant(&["run_python", "write_file"], 240);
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
                [[ ]], no $(( )) arithmetic, no sleep) in this agent's home, over the commands its build lists. The answer is \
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
    let bound = format!("one message of {} bytes", crate::MAX_ENVELOPE_BYTES);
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
/// (`weaver-types-Spec` section 2.2, the operator's approval of 2026-12-25),
/// at both ends of the range and at the default, the two grants' numbers
/// apart so neither tool can read the other's.
///
/// Perturbations: render a schema's number from a constant, and its rows
/// fail; render the shell's from shell-con's grant, or the reverse, and the
/// rows where the two differ fail.
#[test]
fn a_schema_states_the_answer_bound_of_its_own_grant() {
    for (shell, shell_con) in [(1_024, 61_440), (61_440, 1_024), (16_384, 16_384)] {
        let mut shell_grant = shell_grant();
        shell_grant.answer_bytes = shell;
        let mut shell_con_grant = shell_con_grant(&["run_python", "write_file"], 240);
        shell_con_grant.answer_bytes = shell_con;
        let schemas =
            GrantedTools::granted_by(Some(&shell_grant), Some(&shell_con_grant), 180).schemas();
        assert_eq!(schemas.len(), 3);
        for (schema, words) in schemas.iter().zip([
            format!("in at most {shell} bytes: a longer one keeps the start of standard output"),
            format!("The answer is at most {shell_con} bytes: a longer one keeps the start"),
            format!("in at most {shell_con} bytes."),
        ]) {
            assert!(schema.contains(&words), "{words}: {schema}");
        }
    }
}

/// Every set a declaration may elect: the shell or not, and each of
/// shell-con's three or none, whose grant is then absent, `bash` never beside
/// the shell.
fn every_set() -> Vec<(GrantedTools, Vec<&'static str>)> {
    let mut sets = Vec::new();
    for shell in [false, true] {
        for shell_con in [
            &[][..],
            &["run_python"],
            &["write_file"],
            &["write_file", "run_python"],
            &["bash"],
            &["bash", "run_python"],
            &["bash", "write_file"],
            &["write_file", "run_python", "bash"],
        ] {
            if shell && shell_con.contains(&"bash") {
                continue;
            }
            let grant = (!shell_con.is_empty()).then(|| shell_con_grant(shell_con, 240));
            let elected = crate::REGISTERED_TOOLS
                .into_iter()
                .filter(|tool| shell_con.contains(tool) || (shell && *tool == "sh"))
                .collect();
            // At the default turn's time, so the sizes printed are the Spec's.
            let granted = GrantedTools::of(shell, grant.as_ref());
            sets.push((granted.in_turns_of(crate::TURN_TOOL_SECONDS.0), elected));
        }
    }
    sets
}

/// **The text is one line a tool and nothing else** (`weaver-types-Spec`
/// section 2.2), for all twelve sets: the elected tools' schemas in the
/// registered order, one line feed between two and none at the end, each line
/// one JSON object naming its tool; and no text at all where none is granted,
/// rather than an empty one.
///
/// Perturbations: end the text with a line feed, and the split counts one
/// more; answer an empty string for no tool, and the first set fails; render
/// a schema over several lines, and a line no longer reads.
#[test]
fn the_text_is_one_line_a_tool() {
    let sets = every_set();
    assert_eq!(sets.len(), 12);
    for (granted, elected) in sets {
        let Some(text) = granted.text() else {
            assert!(elected.is_empty(), "{elected:?} has a text");
            continue;
        };
        let lines: Vec<&str> = text.split('\n').collect();
        assert_eq!(lines, granted.schemas(), "{elected:?}");
        // The sizes the Spec states, read with `--nocapture`.
        println!(
            "{elected:?}: {} bytes, {} as a prompt counts them",
            text.len(),
            crate::prompt_escaped_length(&text)
        );
        let names: Vec<String> = lines
            .iter()
            .map(|line| {
                let schema: serde_json::Value = serde_json::from_str(line).expect("JSON");
                schema["name"].as_str().expect("a name").to_owned()
            })
            .collect();
        assert_eq!(names, elected);
    }
}

/// **A prompt may hold the text as it is** (`weaver-admin-operator-contract`
/// section 8.12): at the widest numbers a declaration may name, the three
/// tools' text of either widest set, with `sh` or with `bash`, is ASCII with no
/// control character but the line feed, and counts under 4 KiB of a prompt's
/// 32768 bytes.
///
/// Perturbations: set a tab or a dash outside ASCII in a description, and the
/// characters fail; double the three descriptions, and the count does.
#[test]
fn a_prompt_may_hold_the_text() {
    let mut shell = shell_grant();
    shell.answer_bytes = crate::TOOL_ANSWER_BYTES.2;
    let mut shell_con = shell_con_grant(&["run_python", "write_file"], 3_600);
    shell_con.answer_bytes = crate::TOOL_ANSWER_BYTES.2;
    let mut with_bash = shell_con_grant(&["bash", "run_python", "write_file"], 3_600);
    with_bash.answer_bytes = crate::TOOL_ANSWER_BYTES.2;
    for (shell, shell_con) in [(Some(&shell), &shell_con), (None, &with_bash)] {
        let text = GrantedTools::granted_by(shell, Some(shell_con), crate::TURN_TOOL_SECONDS.2)
            .text()
            .expect("three tools");
        assert_eq!(text.lines().count(), 3);
        assert!(
            text.chars()
                .all(|c| c == '\n' || c.is_ascii() && !c.is_control()),
            "{text}"
        );
        assert!(text.chars().all(crate::prompt_admits));
        let counted = crate::prompt_escaped_length(&text);
        assert!(counted < 4 * 1024, "{counted}");
    }
}

/// **The shell's text, byte for byte** (`weaver-types-Spec` section 2.2): the
/// members in the order they are written and the JSON's spacing are what a
/// prompt seats, so a build that spelled them otherwise would print another
/// text for the same declaration.
///
/// Perturbation: order the members as the code names them, or space the JSON,
/// and the comparison fails.
#[test]
fn the_shells_text_is_these_bytes() {
    assert_eq!(
        GrantedTools::of(true, None)
            .in_turns_of(180)
            .text()
            .as_deref(),
        Some(concat!(
            r#"{"description":"Run one POSIX sh command line (busybox ash: no bash arrays, "#,
            r#"no [[ ]], no $(( )) arithmetic, no sleep) in this agent's home, over the commands its build lists. The answer "#,
            r#"is the command's standard output and error, with a nonzero exit status "#,
            r#"appended, in at most 16384 bytes: a longer one keeps the start of standard "#,
            r#"output and the end of standard error, and says on a line of its own what was "#,
            r#"cut. The call is killed after 30 seconds, or sooner where the 180 seconds that "#,
            r#"one turn's tool calls may take together run out first. There is no network.","#,
            r#""name":"sh","#,
            r#""parameters":{"properties":{"command":{"description":"The command line, run "#,
            r#"as sh -c","type":"string"}},"required":["command"],"type":"object"}}"#
        ))
    );
}

/// **shell-con's two texts, byte for byte** where `bash` is not granted
/// (`weaver-types-Spec` section 2.2): a tool added to the floor changes
/// nothing a prompt of an earlier declaration seats.
///
/// Perturbation: say "programs start" for "Python programs start" whatever
/// is granted, and the comparison fails.
#[test]
fn the_shell_cons_texts_are_these_bytes() {
    let grant = shell_con_grant(&["run_python", "write_file"], 240);
    assert_eq!(
        GrantedTools::of(false, Some(&grant))
            .in_turns_of(180)
            .text()
            .as_deref(),
        Some(concat!(
            r#"{"description":"Run one Python program with CPython 3.10 and the "#,
            r#"libraries pinned for this agent. The answer is a JSON object: the "#,
            r#"exit status, or the signal that ended the program, standard output "#,
            r#"and standard error, and stdout_dropped and stderr_dropped, which "#,
            r#"count the bytes of each left out of a long answer. The answer is at "#,
            r#"most 16384 bytes: a longer one keeps the start of standard output and "#,
            r#"the end of standard error. The program starts in the working folder, "#,
            r#"which keeps its files between calls. That folder is not on sys.path: "#,
            r#"add it before importing a module from it. There is no network, and no "#,
            r#"program but the Python interpreter can be started. The call is killed "#,
            r#"after 180 seconds, or sooner where the 180 seconds that one turn's "#,
            r#"tool calls may take together run out first. Keep the code to at most "#,
            r#"60000 bytes of UTF-8. The whole call must also fit one message of "#,
            r#"65536 bytes, where a tab or a line end counts as 3 bytes and a double "#,
            r#"quote or a backslash as "#,
            r#"4.","name":"run_python","parameters":{"properties":{"code":{"description":"The "#,
            r#"program's source "#,
            r#"text","type":"string"}},"required":["code"],"type":"object"}}"#,
            "\n",
            r#"{"description":"Write one UTF-8 text file in the working folder, "#,
            r#"where this agent's Python programs start, replacing the whole file. "#,
            r#"The path is relative to that folder and at most 1024 bytes: 1 to 16 "#,
            r#"names joined by /, each of 1 to 255 ASCII letters, digits, '.', '_' "#,
            r#"and '-', and none of them '.' or '..'. The answer is a JSON object "#,
            r#"naming the path, its byte count and its sha256, in at most 16384 "#,
            r#"bytes. The call is killed after 30 seconds, or sooner where the 180 "#,
            r#"seconds that one turn's tool calls may take together run out first. "#,
            r#"Keep the content to at most 60000 bytes of UTF-8. The whole call, "#,
            r#"path and content together, must also fit one message of 65536 bytes, "#,
            r#"where a tab or a line end counts as 3 bytes and a double quote or a "#,
            r#"backslash as "#,
            r#"4.","name":"write_file","parameters":{"properties":{"content":{"description":"The "#,
            r#"file's whole text","type":"string"},"path":{"description":"The file's "#,
            r#"path, relative to the working "#,
            r#"folder","type":"string"}},"required":["path","content"],"type":"object"}}"#
        ))
    );
}

/// **What the shell's text says is missing is missing from the build**: the
/// shell's own arithmetic and `sleep`. Perturbation: build one of them in.
#[test]
fn the_shells_text_names_what_its_build_leaves_out() {
    let config = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let config = std::fs::read_to_string(config.join("../../deploy/busybox.config")).unwrap();
    let text = GrantedTools::of(true, None)
        .in_turns_of(180)
        .text()
        .unwrap();
    for (said, option) in [
        ("no $(( )) arithmetic", "FEATURE_SH_MATH"),
        ("no sleep", "SLEEP"),
    ] {
        assert!(text.contains(said), "{said}");
        let left_out = format!("# CONFIG_{option} is not set");
        assert!(config.lines().any(|line| line == left_out), "{option}");
    }
}

/// **A binding's tools are its two grants', and a binding with no gate has
/// none** (`weaver-types-Spec` section 2.2): what admin prints and what the
/// harness keeps are this one reading.
///
/// Perturbations: read one grant alone, or another turn's time, and the
/// serving row fails.
#[test]
fn a_bindings_tools_are_its_grants() {
    let shell_con = shell_con_grant(&["run_python"], 240);
    let serving = EnterBinding::Serving {
        gate_instruction: crate::GateInstruction {
            access_rule: crate::AccessRule {
                allowed_uids: [1000].into(),
                allowed_gids: [].into(),
                denied_uids: [].into(),
            },
        },
        shell: Some(shell_grant()),
        shell_con: Some(shell_con.clone()),
        turn_tool_seconds: 90,
    };
    assert_eq!(
        GrantedTools::of_binding(&serving),
        GrantedTools::of(true, Some(&shell_con)).in_turns_of(90)
    );
    let seeding = EnterBinding::Seeding {
        prompt: Some("a prompt".into()),
        entries: None,
    };
    for none in [EnterBinding::Diagnostic, seeding] {
        assert_eq!(GrantedTools::of_binding(&none).text(), None);
    }
}

/// **`bash`'s schema is the Spec's words on its own terms** (`weaver-types-Spec`
/// section 2.2): the declared maximum as its clock, its grant's answer bound,
/// one member `command`, and it stands before `run_python` in the order.
///
/// Perturbations: change a word of the description; give `bash` the shell's
/// clock; order it after `run_python`.
#[test]
fn bashs_schema_says_what_it_takes() {
    let grant = shell_con_grant(&["write_file", "run_python", "bash"], 240);
    let granted = GrantedTools::of(false, Some(&grant)).in_turns_of(3_600);
    assert_eq!(granted.clock_ms("bash"), Some(240_000));
    assert_eq!(granted.elected(), ["bash", "run_python", "write_file"]);
    let schema: serde_json::Value = serde_json::from_str(&granted.schemas()[0]).expect("JSON");
    assert_eq!(
        schema,
        serde_json::json!({
            "name": "bash",
            "description": "Run one command with bash 5.3 in the working folder, which keeps \
                its files between calls. The commands are bash's own and those in the folder \
                on PATH: ls /run/bin lists them. The answer is a JSON object: the exit status, \
                or the signal that ended the command, standard output and standard error, and \
                stdout_dropped and stderr_dropped, which count the bytes of each left out of a \
                long answer. The answer is at most 16384 bytes: a longer one keeps the start \
                of standard output and the end of standard error. No file in the working \
                folder can be started by its own name: start a script with bash and its path. \
                There is no network, no /proc and no /bin/sh. The call is killed after 240 \
                seconds, or sooner where the 3600 seconds that one turn's tool calls may take \
                together run out first. Keep the command to at most 60000 bytes of UTF-8. The \
                whole call must also fit one message of 65536 bytes, where a tab or a line end \
                counts as 3 bytes and a double quote or a backslash as 4.",
            "parameters": {
                "type": "object",
                "properties": {
                    "command": {"type": "string", "description": "The command line, run as bash -c"}
                },
                "required": ["command"]
            }
        })
    );
    // One message carries what the schema asks for, as it does for the code.
    let text = "a".repeat(MESSAGE_TEXT_BYTES as usize);
    assert!(
        opening_bytes("bash", serde_json::json!({"command": text})) <= crate::MAX_ENVELOPE_BYTES
    );
}

/// **Where `bash` is granted, `write_file` says "this agent's programs"**, and
/// nothing else of its text changes, and no other tool's text does
/// (`weaver-types-Spec` section 2.2). Without `bash` the bytes are held by
/// [`the_shell_cons_texts_are_these_bytes`].
///
/// Perturbation: say "Python programs" whatever is granted.
#[test]
fn the_write_schema_names_the_agents_programs_beside_bash() {
    let without = GrantedTools::of(
        false,
        Some(&shell_con_grant(&["run_python", "write_file"], 240)),
    )
    .schemas();
    let with = GrantedTools::of(
        false,
        Some(&shell_con_grant(&["bash", "run_python", "write_file"], 240)),
    )
    .schemas();
    assert_eq!(with[1], without[0], "run_python's text is its own");
    assert!(
        with[2].contains("where this agent's programs start"),
        "{}",
        with[2]
    );
    assert_eq!(
        with[2],
        without[1].replace("agent's Python programs", "agent's programs")
    );
    for schema in &with {
        let value: serde_json::Value = serde_json::from_str(schema).expect("JSON");
        for other in ["run_python", "write_file"] {
            if value["name"] != other {
                assert!(!schema.contains(other), "{other}: {schema}");
            }
        }
    }
}
