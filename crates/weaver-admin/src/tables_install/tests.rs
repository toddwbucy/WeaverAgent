//! Test-only: `install-tables`, per `weaver-admin-operator-contract` section
//! 8.18 and `weaver-admin-Spec` section 4, the nine tables.

use weaver_types::{AgentName, LifecycleRefusal, TablesInput};

use super::{answer_of, install, judge_with};
use crate::prompt_seed::{AgentPrincipal, StateEntries};
use crate::save_points::LinePrompt;
use crate::tests::log_config;

fn sha(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    format!("{:x}", sha2::Sha256::digest(bytes))
}

/// A tables-form frame of `bytes` under the digest `digest`.
fn framed(bytes: &[u8], digest: &str) -> Vec<u8> {
    let mut input = format!(
        "{{\"length\":{},\"sha256\":\"{digest}\",\"form\":\"tables\"}}\n",
        bytes.len()
    )
    .into_bytes();
    input.extend_from_slice(bytes);
    input
}

fn refused(cause: TablesInput, table: Option<&str>) -> Result<(), LifecycleRefusal> {
    Err(LifecycleRefusal::TablesRefused {
        cause,
        table: table.map(Into::into),
        row: None,
        check: None,
        column: None,
    })
}

/// **`install-tables`' input is judged before any lock** (section 8.18, step
/// 1): a line out of its form, the state form's line, no input, a count past
/// 262144, bytes short of the count, a digest that disagrees, bytes that are
/// not UTF-8 and bytes holding a NUL each refuse `TablesRefused` naming
/// `frame`, `digest` or `encoding`; so does an object that is not exactly
/// `entries` holding an array (`frame`); and no lock file is made. A frame
/// that judges goes on to the agent, whose refusal is never `TablesRefused`.
///
/// Perturbations: map `Digest` to `Frame`, and the digest case reads `frame`;
/// admit a second member beside `entries`, and its case goes on to the agent;
/// take the invocation lock before the frame, and a lock file stands.
#[test]
fn install_tables_input_is_judged_before_any_lock() {
    let (config, _base) = log_config("tables-input");
    let agent = AgentName("alpha".into());
    let listed = || -> Vec<_> {
        std::fs::read_dir(config.run_directory())
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|e| e.file_name())
                    .collect()
            })
            .unwrap_or_default()
    };
    let before = listed();
    let judged = |input: Vec<u8>| {
        let mut laid = None;
        let answered = install(&config, &agent, &input[..], &mut laid).map(|_| ());
        assert_eq!(laid, None, "nothing laid");
        answered
    };
    let body = br#"{"entries":[]}"#;
    let latin = b"{\"entries\":[\xe9]}";
    let nul = b"{\"entries\":[]}\0";
    let cases: Vec<(&str, Vec<u8>, TablesInput)> = vec![
        (
            "a line out of form",
            b"not a frame\n".to_vec(),
            TablesInput::Frame,
        ),
        ("no input", Vec::new(), TablesInput::Frame),
        (
            "the state form's line",
            {
                let mut input = format!(
                    "{{\"length\":{},\"sha256\":\"{}\",\"form\":\"state\"}}\n",
                    body.len(),
                    sha(body)
                )
                .into_bytes();
                input.extend_from_slice(body);
                input
            },
            TablesInput::Frame,
        ),
        (
            "a count past 262144",
            {
                let past = vec![b' '; 262_145];
                framed(&past, &sha(&past))
            },
            TablesInput::Frame,
        ),
        (
            "bytes short of the count",
            {
                let mut short = framed(body, &sha(body));
                short.pop();
                short
            },
            TablesInput::Frame,
        ),
        (
            "a digest that disagrees",
            framed(body, &sha(b"other")),
            TablesInput::Digest,
        ),
        (
            "bytes that are not UTF-8",
            framed(latin, &sha(latin)),
            TablesInput::Encoding,
        ),
        ("a NUL", framed(nul, &sha(nul)), TablesInput::Encoding),
    ];
    for (what, input, cause) in cases {
        assert_eq!(judged(input), refused(cause, None), "{what}");
    }
    for object in [
        &br#"{"prompt":"p","entries":[]}"#[..],
        br#"{"entries":[],"more":1}"#,
        br#"{"entries":{}}"#,
        br#"{"entries":[],"entries":[]}"#,
        b"[]",
    ] {
        assert_eq!(
            judged(framed(object, &sha(object))),
            refused(TablesInput::Frame, None),
            "{}",
            String::from_utf8_lossy(object)
        );
    }
    // A frame that judges goes on to the agent, which this scratch root does
    // not hold: its refusal is the agent's, never the frame's.
    let answered = judged(framed(body, &sha(body)));
    assert!(
        !matches!(answered, Err(LifecycleRefusal::TablesRefused { .. })),
        "{answered:?}"
    );
    assert_eq!(before, listed(), "no lock file is made");
}

/// An inventory over `schema`.
fn inventory_over(schema: Option<weaver_types::SchemaFile>) -> crate::inventory::Inventory {
    let mut inventory = crate::prompt_seed::tests::schema_inventory();
    inventory.schema = schema;
    inventory
}

fn nine() -> weaver_types::SchemaFile {
    weaver_types::parse_schema(include_bytes!(
        "../../../weaver-types/tests/fixtures/schema-nine-tables.toml"
    ))
    .expect("the nine parse")
}

/// The nine fixture's `routes` table alone of the nine, and a table that is
/// none of them.
fn routes_and_plain() -> weaver_types::SchemaFile {
    let mut schema = nine();
    schema
        .table
        .retain(|table| table.name == "routes" || weaver_types::fixed_table(&table.name).is_none());
    let plain = weaver_types::parse_schema(
        concat!(
            "[[table]]\nname = \"plain\"\nkey = \"id\"\n",
            "[[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n",
        )
        .as_bytes(),
    )
    .expect("plain parses");
    schema.table.extend(plain.table);
    schema
}

fn principal() -> Result<AgentPrincipal, LifecycleRefusal> {
    Ok(AgentPrincipal {
        uid: 4_000_000_000,
        gids: vec![4_000_000_001],
    })
}

fn entries(pairs: &[(&str, &str)]) -> StateEntries {
    StateEntries::of(
        pairs
            .iter()
            .map(|(key, spelling)| weaver_types::write_grammar::SeedEntry {
                key: (*key).into(),
                spelling: (*spelling).into(),
            })
            .collect(),
    )
}

/// **The tables' judgment** (section 8.18, step 1, and the planning seat's
/// answer of 2026-12-17): no schema, or one not declaring
/// `routes`, refuses `ConfigInvalid` naming `state-schema`; every declared
/// table of the nine standing, each an empty array, passes, as a table crossing
/// as two parts does and as `routes` alone
/// does under a schema declaring only it of the nine; a declared table of the
/// nine missing, one of the nine the schema does not declare, a part out of
/// the rules and rows out of the rules refuse `TablesRefused` naming
/// `entries` and that table; a key naming none of the nine, a declared table
/// of another name among them, refuses naming `entries` and no table; and a
/// check refuses naming its table, row and check.
///
/// Perturbations: drop the missing-table loop, and the case without `tools`
/// passes; name no table for an entry fault, and `routes.01` reads none;
/// judge keys against the declared tables alone, and `plain` passes.
#[test]
fn the_tables_are_judged_as_the_nine_the_schema_declares() {
    let all: Vec<(&str, &str)> = weaver_types::FIXED_TABLES
        .iter()
        .filter(|table| table.name != weaver_types::QUERIES_TABLE)
        .map(|table| (table.name, "[]"))
        .collect();
    let with = |extra: &[(&'static str, &'static str)], without: &str| {
        let mut pairs: Vec<(&str, &str)> = all
            .iter()
            .copied()
            .filter(|(key, _)| *key != without)
            .collect();
        pairs.extend_from_slice(extra);
        entries(&pairs)
    };
    let full = inventory_over(Some(nine()));
    let state_schema = Err(LifecycleRefusal::ConfigInvalid {
        field: Some(weaver_types::FieldName("state-schema".into())),
    });
    assert_eq!(
        judge_with(&inventory_over(None), Some(&with(&[], "")), principal),
        state_schema,
        "no schema"
    );
    let mut no_routes = nine();
    no_routes.table.retain(|table| table.name != "routes");
    assert_eq!(
        judge_with(
            &inventory_over(Some(no_routes)),
            Some(&with(&[], "")),
            principal
        ),
        state_schema,
        "a schema not declaring routes"
    );
    assert_eq!(judge_with(&full, Some(&with(&[], "")), principal), Ok(()));
    assert_eq!(
        judge_with(
            &full,
            Some(&with(
                &[("tools", r#"{"parts":2,"rows":[]}"#), ("tools.2", "[]")],
                "tools"
            )),
            principal
        ),
        Ok(()),
        "a table crossing as two parts"
    );
    let alone = inventory_over(Some(routes_and_plain()));
    assert_eq!(
        judge_with(&alone, Some(&entries(&[("routes", "[]")])), principal),
        Ok(()),
        "routes alone where the schema declares it alone of the nine"
    );
    let cases: Vec<(
        &str,
        StateEntries,
        &crate::inventory::Inventory,
        Option<&str>,
    )> = vec![
        ("tools missing", with(&[], "tools"), &full, Some("tools")),
        (
            "one of the nine undeclared",
            entries(&[("routes", "[]"), ("tools", "[]")]),
            &alone,
            Some("tools"),
        ),
        (
            "a part out of the rules",
            with(&[("routes.01", "[]")], ""),
            &full,
            Some("routes"),
        ),
        (
            "rows out of the rules",
            with(&[("settings", "\"x\"")], "settings"),
            &full,
            Some("settings"),
        ),
        (
            "a key of none of the nine",
            with(&[("plan", "1")], ""),
            &full,
            None,
        ),
        (
            "a declared table of none of the nine",
            entries(&[("routes", "[]"), ("plain", "[]")]),
            &alone,
            None,
        ),
    ];
    for (what, held, inventory, table) in cases {
        assert_eq!(
            judge_with(inventory, Some(&held), principal),
            refused(TablesInput::Entries, table),
            "{what}"
        );
    }
    let own = concat!(
        r#"[{"position":1,"caller_kind":"uid","caller":4000000000,"loop":"ste-default","#,
        r#""approved_by":"pe-1","approved_at":"2026-12-17T00:00:00Z"}]"#
    );
    assert_eq!(
        judge_with(&full, Some(&with(&[("routes", own)], "routes")), principal),
        Err(LifecycleRefusal::TablesRefused {
            cause: TablesInput::Check,
            table: Some("routes".into()),
            row: Some(0),
            check: Some("route_own_principal".into()),
            column: None,
        }),
        "a route naming the agent's own uid"
    );
}

/// **`TablesInstalled` names a save point holding the tables and the
/// restored prompt** (section 8.18, step 6): a `Left` with no save point is
/// not published; a report naming other entries or none, or a prompt that
/// is not the source line's digest or `null`, is no install (`Malformed`); a
/// source line naming no prompt (recovered) admits the prompt the run read;
/// a manifest with no line holding the entries and the prompt is no
/// publication; and the answer names the frame's sha256 and byte count and
/// the save point.
///
/// Perturbations: drop the prompt comparison, and the third case reads the
/// manifest; drop the line's prompt, and the manifest naming another prompt
/// answers.
#[test]
fn tables_installed_names_a_save_point_holding_the_tables() {
    use std::os::unix::fs::PermissionsExt;
    let (mut config, _base) = log_config("tables-answer");
    let points = config.territory.join("save-points");
    std::fs::create_dir_all(&points).unwrap();
    config.save_points = Some(crate::save_points::open_directory(&points).unwrap());
    let owner = crate::save_points::Owner {
        uid: nix::unistd::getuid().as_raw(),
        gid: nix::unistd::getgid().as_raw(),
    };
    let body = br#"{"entries":[{"key":"routes","value":[]}]}"#;
    let frame = crate::loop_folder::Frame {
        sha256: sha(body),
        bytes: body.to_vec(),
    };
    let state = entries(&[("routes", "[]")]);
    let karl = sha(b"You are Karl.");
    let report = |entries: Option<weaver_types::SeedEntries>, prompt: weaver_types::HeldPrompt| {
        weaver_types::SavePointReport {
            idle_since: None,
            save_point: "ab".into(),
            name: "ab.save-point".into(),
            run: weaver_types::RunId("r".into()),
            sequence: 1,
            turn: 0,
            event_run: weaver_types::RunId("r".into()),
            position: 4,
            prompt,
            entries,
            files: None,
        }
    };
    let manifest = |prompt: &str| {
        let line = serde_json::json!({
            "ordinal": 1,
            "digest": "ab",
            "name": "20261228T212949Z-ab.save-point",
            "stamp": {"run": "r", "sequence": 1, "turn": 0, "schema": ""},
            "taken": {"wall_ns": "0"},
            "arrived": "leave",
            "prompt": prompt,
            "entries": {"count": 1, "sha256": state.named.sha256},
        });
        let path = points.join("save-points.manifest");
        std::fs::write(&path, format!("{line}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    };
    let one = |digest: &str| weaver_types::HeldPrompt::One(digest.into());
    let digest_line = LinePrompt::Digest(karl.clone());
    let answer = |source: Option<&LinePrompt>, report| {
        answer_of(&config, owner, &frame, &state, source, report)
    };
    let not_published = Err(LifecycleRefusal::SavePointNotTaken {
        missed: weaver_types::SavePointLeg::Published,
    });
    assert_eq!(
        answer(Some(&digest_line), None),
        not_published,
        "no save point"
    );
    let other = weaver_types::SeedEntries {
        sha256: sha(b"other"),
        count: 1,
    };
    for (source, reported, what) in [
        (
            Some(&digest_line),
            report(Some(other), one(&karl)),
            "other entries",
        ),
        (Some(&digest_line), report(None, one(&karl)), "no entries"),
        (
            Some(&digest_line),
            report(Some(state.named.clone()), one(&sha(b"other"))),
            "another prompt than the source's",
        ),
        (
            Some(&LinePrompt::Null),
            report(Some(state.named.clone()), one(&karl)),
            "a prompt where the source held none",
        ),
    ] {
        assert_eq!(
            answer(source, Some(reported)),
            Err(LifecycleRefusal::Malformed),
            "{what}"
        );
    }
    manifest(&sha(b"other"));
    assert_eq!(
        answer(
            Some(&digest_line),
            Some(report(Some(state.named.clone()), one(&karl)))
        ),
        not_published,
        "the manifest's line names another prompt"
    );
    manifest(&karl);
    let installed = Ok(weaver_types::LifecycleAnswer::TablesInstalled {
        sha256: frame.sha256.clone(),
        bytes: body.len() as u64,
        save_point: "20261228T212949Z-ab.save-point".into(),
    });
    assert_eq!(
        answer(
            Some(&digest_line),
            Some(report(Some(state.named.clone()), one(&karl)))
        ),
        installed
    );
    assert_eq!(
        answer(
            Some(&LinePrompt::Absent),
            Some(report(Some(state.named.clone()), one(&karl)))
        ),
        installed,
        "a recovered source admits the prompt the run read"
    );
}

/// The nine tables' names in the floor's order.
fn nine_names() -> Vec<&'static str> {
    weaver_types::FIXED_TABLES
        .iter()
        .map(|fixed| fixed.name)
        .filter(|name| *name != weaver_types::QUERIES_TABLE)
        .collect()
}

/// A tables frame whose object holds `entries` exactly as written.
fn object_frame(entries: &str) -> Vec<u8> {
    let object = format!(r#"{{"entries":{entries}}}"#);
    framed(object.as_bytes(), &sha(object.as_bytes()))
}

/// A tables frame of the nine named in `names`, each an empty array.
fn empty_tables_frame(names: &[&str]) -> Vec<u8> {
    let entries: Vec<String> = names
        .iter()
        .map(|name| format!(r#"{{"key":"{name}","value":[]}}"#))
        .collect();
    object_frame(&format!("[{}]", entries.join(",")))
}

/// **`queries` stands in an install exactly where the schema declares it**
/// (section 8.18): missing, it refuses naming the table; carried under a
/// schema without it, it refuses as any undeclared one does; and a row out of
/// its checks refuses naming the row. Perturbation: leave it out of
/// `FIXED_TABLES`, and an install that names it refuses naming no table.
#[test]
fn an_install_carries_the_queries_the_schema_declares() {
    let mut schema = nine();
    let queries = weaver_types::parse_schema(include_bytes!(
        "../../../weaver-types/tests/fixtures/schema-queries.toml"
    ))
    .expect("the queries parse");
    schema.table.extend(queries.table);
    schema.query.extend(queries.query);
    let declaring = inventory_over(Some(schema));
    let nine_rows: Vec<(&str, &str)> = nine_names().iter().map(|name| (*name, "[]")).collect();
    let with = |rows: &'static str| {
        let mut pairs = nine_rows.clone();
        pairs.push(("queries", rows));
        entries(&pairs)
    };
    let good = concat!(
        r#"[{"name":"newest","purpose":"p","words":[],"statement":"SELECT","parameters":[],"#,
        r#""most_rows":1,"sql":"SELECT 1","translate_returns":false,"#,
        r#""approved_by":"pe-1","approved_at":"2026-12-28T00:00:00Z"}]"#
    );
    let taken = concat!(
        r#"[{"name":"query_for","purpose":"p","words":[],"statement":"SELECT","parameters":[],"#,
        r#""most_rows":1,"sql":"SELECT 1","translate_returns":false,"#,
        r#""approved_by":"pe-1","approved_at":"2026-12-28T00:00:00Z"}]"#
    );
    assert_eq!(judge_with(&declaring, Some(&with(good)), principal), Ok(()));
    assert_eq!(judge_with(&declaring, Some(&with("[]")), principal), Ok(()));
    assert_eq!(
        judge_with(&declaring, Some(&entries(&nine_rows)), principal),
        refused(TablesInput::Entries, Some("queries")),
        "missing"
    );
    assert_eq!(
        judge_with(&inventory_over(Some(nine())), Some(&with("[]")), principal),
        refused(TablesInput::Entries, Some("queries")),
        "undeclared"
    );
    assert_eq!(
        judge_with(&declaring, Some(&with(taken)), principal),
        Err(LifecycleRefusal::TablesRefused {
            cause: TablesInput::Check,
            table: Some("queries".into()),
            row: Some(0),
            check: Some("query_name_taken".into()),
            column: None,
        }),
        "a name the schema holds"
    );
}

/// Queues `inventories` for the next inventory takes, and the agent's
/// principal where `principal` holds, on this test's thread.
fn queue(inventories: Vec<crate::inventory::Inventory>, with_principal: bool) {
    crate::TEST_INVENTORIES.with(|queued| *queued.borrow_mut() = inventories);
    crate::TEST_PRINCIPAL
        .with(|held| *held.borrow_mut() = with_principal.then(|| principal().unwrap()));
}

/// The run directory's names, none where it does not stand.
fn run_directory_names(config: &crate::ServiceConfig) -> Vec<std::ffi::OsString> {
    std::fs::read_dir(config.run_directory())
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.file_name())
                .collect()
        })
        .unwrap_or_default()
}

/// **An entry the grammar refuses names the table its key names**
/// (section 8.18, step 1): a key named twice, an entry out of its shape or
/// one that does not read strictly refuse `TablesRefused` naming `entries`
/// and, where the key is one of the nine's or a part of one, that table;
/// a key naming none of them names no table. Perturbation: name no table
/// for a grammar break, and the doubled `routes` reads none.
#[test]
fn an_entry_the_grammar_refuses_names_its_table() {
    let (config, _base) = log_config("tables-grammar-table");
    let agent = AgentName("alpha".into());
    for (entries, table) in [
        (
            r#"[{"key":"routes","value":[]},{"key":"routes","value":[]}]"#,
            Some("routes"),
        ),
        (r#"[{"key":"tools.2","value":[],"more":1}]"#, Some("tools")),
        (
            r#"[{"key":"settings","value":[]},{"key":"settings.2"}]"#,
            Some("settings"),
        ),
        (
            r#"[{"key":"other","value":1},{"key":"other","value":1}]"#,
            None,
        ),
        (r#"[{"value":[],"key":"routes"}]"#, Some("routes")),
    ] {
        queue(vec![inventory_over(Some(nine()))], false);
        let mut laid = None;
        assert_eq!(
            install(&config, &agent, &object_frame(entries)[..], &mut laid).map(|_| ()),
            refused(TablesInput::Entries, table),
            "{entries}"
        );
    }
    queue(Vec::new(), false);
}

/// **The tables are judged before any lock** (section 8.18, step 1): a
/// frame that judges, whose entries lack a declared table of the nine,
/// refuses naming that table with no lock file made, so a refused install
/// takes no lock. Perturbation: drop the judgment before the invocation
/// lock, and `admin.lock` is made before the refusal.
#[test]
fn install_tables_judges_its_tables_before_any_lock() {
    let (config, _base) = log_config("tables-pre-lock");
    let agent = AgentName("alpha".into());
    let before = run_directory_names(&config);
    let eight: Vec<&str> = nine_names()
        .into_iter()
        .filter(|name| *name != "tools")
        .collect();
    queue(vec![inventory_over(Some(nine()))], true);
    let mut laid = None;
    assert_eq!(
        install(&config, &agent, &empty_tables_frame(&eight)[..], &mut laid).map(|_| ()),
        refused(TablesInput::Entries, Some("tools"))
    );
    assert_eq!(laid, None);
    assert_eq!(before, run_directory_names(&config), "no lock file is made");
    queue(Vec::new(), false);
}

/// **The tables are judged again under the run lock** (section 8.18, step
/// 2): an install whose first judgment passes, and whose inventory under
/// the run lock reads a schema that no longer declares `routes`, refuses
/// `ConfigInvalid` naming `state-schema` before the room is touched.
/// Perturbation: drop the judgment under the run lock, and the install goes
/// on to the selection.
#[test]
fn install_tables_judges_its_tables_again_under_the_run_lock() {
    let (config, _base) = log_config("tables-under-lock");
    std::fs::create_dir_all(config.run_directory()).unwrap();
    let agent = AgentName("alpha".into());
    let mut saved_since = nine();
    saved_since.table.retain(|table| table.name != "routes");
    queue(
        vec![
            inventory_over(Some(nine())),
            inventory_over(Some(saved_since)),
        ],
        true,
    );
    let mut laid = None;
    assert_eq!(
        install(
            &config,
            &agent,
            &empty_tables_frame(&nine_names())[..],
            &mut laid
        ),
        Err(LifecycleRefusal::ConfigInvalid {
            field: Some(weaver_types::FieldName("state-schema".into()))
        })
    );
    assert_eq!(laid, None);
    queue(Vec::new(), false);
}

/// **`install-tables` refuses `InvocationInFlight` and `AgentRunning`**
/// (section 8.18, step 2, as `install-state` refuses them): with the
/// invocation lock held by another verb it refuses the first, and with a run
/// holding the run lock the second, each after its tables judged.
/// Perturbations: take no invocation lock, and the first case goes on to the
/// run lock; go on past a held run lock, and the second goes on to the
/// inventory.
#[test]
fn install_tables_refuses_beside_another_invocation_or_a_run() {
    let (config, _base) = log_config("tables-locks");
    std::fs::create_dir_all(config.run_directory()).unwrap();
    let agent = AgentName("alpha".into());
    let frame = empty_tables_frame(&nine_names());
    queue(vec![inventory_over(Some(nine()))], true);
    let held = crate::tests::holding_as(&config, "load");
    let mut laid = None;
    let answered = install(&config, &agent, &frame[..], &mut laid);
    let mut held = held;
    let _ = held.kill();
    let _ = held.wait();
    assert_eq!(answered, Err(LifecycleRefusal::InvocationInFlight));
    queue(vec![inventory_over(Some(nine()))], true);
    let mut holder = crate::tests::stand_in_holder(&config);
    let answered = install(&config, &agent, &frame[..], &mut laid);
    let _ = holder.kill();
    let _ = holder.wait();
    assert_eq!(answered, Err(LifecycleRefusal::AgentRunning));
    assert_eq!(laid, None);
    queue(Vec::new(), false);
}

/// **`install-tables` names its entries for `admin.log` once its run stood,
/// and only then** (section 8.18, step 4): where the load stands, the
/// entries' digest and count are noted for the final line, whatever the
/// leave then answers; where it refuses, as beside a run, none are (the
/// case above). Perturbations: note none, and this case reads none; note
/// them before the load, and the case beside a run reads them.
#[test]
fn install_tables_names_its_entries_once_its_run_stood() {
    let (config, _base) = log_config("tables-entries-laid");
    std::fs::create_dir_all(config.run_directory()).unwrap();
    let agent = AgentName("alpha".into());
    let names = nine_names();
    let frame = empty_tables_frame(&names);
    queue(vec![inventory_over(Some(nine()))], true);
    crate::TEST_LOAD_STANDS.with(|stands| stands.set(true));
    let mut laid = None;
    let answered = install(&config, &agent, &frame[..], &mut laid);
    crate::TEST_LOAD_STANDS.with(|stands| stands.set(false));
    queue(Vec::new(), false);
    assert!(
        answered.is_err(),
        "no worker answers the leave: {answered:?}"
    );
    let pairs: Vec<(&str, &str)> = names.iter().map(|name| (*name, "[]")).collect();
    assert_eq!(
        laid,
        Some(entries(&pairs).named),
        "the canonical form's digest"
    );
    assert_eq!(laid.map(|named| named.count), Some(9));
}
