use super::*;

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
    assert_eq!(GrantedTools::default(), GrantedTools::of(false, None));
}

/// **Each tool's clock, the interim rule** (`weaver-harness-Spec` section 6,
/// the operator's approval of 2026-12-24): the shell's is 30 s whatever the
/// runner declares; `run_python`'s is the declared maximum; `write_file`'s is
/// 30 s, or the declared maximum where that is lower. A maximum no declaration
/// could carry saturates and never wraps.
///
/// Perturbations: give `run_python` the shell's clock, and its rows fail;
/// give `write_file` the declared maximum, and its rows past 30 s fail; give
/// it 30 s always, and its rows under 30 s fail; multiply without saturating,
/// and the last row panics in a debug build.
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
        (u64::MAX, u64::MAX, 30_000),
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
/// of 3600, each offered schema's seconds are that tool's clock, so the model
/// is never told one clock and killed by another.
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

/// **The runner's schemas say what a call must fit** (`weaver-harness-Spec`
/// section 5): each names the one message's bound, the floor's
/// `MAX_ENVELOPE_BYTES`, and the shell's text, which predates the rule, is
/// byte for byte what it was at 30 s.
///
/// Perturbation: drop the bound from a runner schema's text, and its row
/// fails; change a word of the shell's description, and the comparison does.
#[test]
fn the_schemas_say_what_the_tools_take() {
    let grant = runner_grant(&["run_python", "write_file"], 240);
    let schemas: Vec<serde_json::Value> = GrantedTools::of(true, Some(&grant))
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
                the command's standard output and error, with a nonzero exit status appended. \
                The call is killed after 30 seconds. There is no network.",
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
        assert!(description.contains("about 60 KB"), "{description}");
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
