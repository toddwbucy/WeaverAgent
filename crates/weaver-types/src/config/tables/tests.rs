//! The save-time checks, per `state-management-spec-15` sections 1 (VB-ROUTE),
//! 2, 3, 4 and 7. One set of rows passes; each test changes one thing in it and
//! reads the refusal, so a test fails where its check is removed.

use serde_json::{Value, json};

use super::*;
use crate::config::parse_schema;

const NINE: &str = include_str!("../../../tests/fixtures/schema-nine-tables.toml");

const QUERIES: &str = include_str!("../../../tests/fixtures/schema-queries.toml");

/// The nine tables and `queries`, a table taking appends, two named queries
/// and two named appends, one binding the noun.
fn schema() -> SchemaFile {
    let source = format!(
        r#"{NINE}
{QUERIES}
[[table]]
name = "ledger"
key = "id"

[[table.column]]
name = "id"
type = "integer"
required = true

[[table.column]]
name = "origin"
type = "text"
required = true

[[table.column]]
name = "body"
type = "text"
required = true

[[query]]
name = "note"
sql = "SELECT body, origin FROM ledger WHERE body = :noun"
parameters = [{{ name = "noun", type = "text" }}]

[[append]]
name = "note_it"
table = "ledger"
binding = [
  {{ column = "origin", input = "origin" }},
  {{ column = "body", input = "received" }},
]

[[append]]
name = "note_noun"
table = "ledger"
binding = [
  {{ column = "origin", input = "origin" }},
  {{ column = "body", input = "noun" }},
]
"#
    );
    parse_schema(source.as_bytes()).expect("the schema parses")
}

/// A stand-in digest: the floor links no SHA-256, and the caller hands its
/// own. Any function of the bytes serves the comparison.
fn digest(bytes: &[u8]) -> String {
    format!("{:064x}", bytes.iter().map(|b| u64::from(*b)).sum::<u64>())
}

const AGENT_UID: u32 = 1000;
const AGENT_GROUPS: [u32; 2] = [1000, 50];

fn approved(row: Value) -> Value {
    let mut row = row;
    row["approved_by"] = json!("pe-0123456789abcdef");
    row["approved_at"] = json!("2026-12-16T20:22:00Z");
    row
}

type Rows = BTreeMap<String, Vec<TableRow>>;

/// Rows that pass every check.
fn base() -> Rows {
    let scheme = "a".repeat(64);
    let tables = json!({
        "routes": [approved(json!(
            {"position": 1, "caller_kind": "uid", "caller": 2000, "loop": "ste-default"}
        ))],
        "vocabulary": [
            {"word": "remember", "part": "verb", "forms": ["remember", "remembers"],
             "sense": "keep", "rule_id": "r1", "disposition": "approved_word",
             "scheme": scheme},
            {"word": "read", "part": "verb", "forms": ["read"], "sense": "look",
             "rule_id": "r1", "disposition": "approved_word", "scheme": scheme},
            {"word": "fact", "part": "noun-kind", "forms": ["fact", "note"]},
            {"word": "file", "part": "noun-kind", "forms": ["file"]},
            {"word": "readme", "part": "name", "kind": "file", "rule_id": "r2",
             "disposition": "technical_use", "scheme": scheme},
        ],
        "gate_input": [
            {"verb": "remember", "noun_kind": "fact", "action_kind": "save",
             "action": null, "receives": "sentences", "window": 2, "saves": "facts",
             "side_effects": ["state-append"], "chains_to": []},
            {"verb": "read", "noun_kind": "file", "action_kind": "script",
             "action": "reader", "receives": "file", "window": null, "saves": null,
             "side_effects": ["external-read"],
             "chains_to": [{"verb": "read", "noun_kind": "fact"}]},
        ],
        "state_output": [
            {"verb": "read", "noun_kind": "fact", "action_kind": "named-query",
             "action": "note", "receives": "noun", "window": null, "saves": null,
             "side_effects": [], "chains_to": []},
        ],
        "model_output": [
            {"verb": "remember", "noun_kind": "file", "action_kind": "stop",
             "action": null, "receives": "none", "window": null, "saves": null,
             "side_effects": [], "chains_to": []},
        ],
        "supervisory": [
            approved(json!({"id": "r1",
             "conditions": [
                 {"side": "gate_input", "verb": "read", "noun_kind": "file"},
                 {"side": "model_output", "verb": "remember", "noun_kind": "file"}],
             "action_kind": "append", "action": "note_it", "receives": "turn",
             "saves": null, "side_effects": ["state-append"]})),
            approved(json!({"id": "r2",
             "conditions": [
                 {"side": "gate_input", "verb": "remember", "noun_kind": "fact"},
                 {"side": "state_output", "verb": "read", "noun_kind": "fact"}],
             "action_kind": "stop", "action": null, "receives": "none",
             "saves": null, "side_effects": []})),
        ],
        "risky_words": [],
        "tools": [approved(json!(
            {"name": "reader", "script": "cat", "sha256": digest(b"cat"),
             "side_effects": ["external-read"], "placement": "external",
             "translate_returns": false, "timeout_ms": 1000}
        ))],
        "settings": [{"name": "hop_budget", "value": 3}],
    });
    let Value::Object(tables) = tables else {
        unreachable!()
    };
    tables
        .into_iter()
        .map(|(name, rows)| {
            let Value::Array(rows) = rows else {
                unreachable!()
            };
            let rows = rows
                .into_iter()
                .map(|row| match row {
                    Value::Object(row) => row,
                    _ => unreachable!(),
                })
                .collect();
            (name, rows)
        })
        .collect()
}

const LAID: [&str; 2] = ["ste-default", "other"];

fn run(rows: &Rows, occasion: Occasion<'_>) -> Result<(), TablesRefused> {
    let schema = schema();
    check_tables(
        &TablesUnderCheck {
            schema: &schema,
            rows,
            agent_uid: AGENT_UID,
            agent_groups: &AGENT_GROUPS,
            occasion,
        },
        &digest,
    )
}

fn laid() -> Vec<String> {
    LAID.iter().map(|name| name.to_string()).collect()
}

/// The rows with one change, judged at the laying.
fn refusal(change: impl FnOnce(&mut Rows)) -> TablesRefused {
    let mut rows = base();
    change(&mut rows);
    run(&rows, Occasion::Laying).expect_err("refuses")
}

fn at(table: &'static str, row: usize, check: TablesCheck) -> TablesRefused {
    TablesRefused {
        table,
        row: Some(row),
        check,
    }
}

fn cell<'r>(rows: &'r mut Rows, table: &str, row: usize) -> &'r mut TableRow {
    &mut rows.get_mut(table).expect("table")[row]
}

fn set(rows: &mut Rows, table: &str, row: usize, column: &str, value: Value) {
    cell(rows, table, row).insert(column.to_string(), value);
}

fn spelled(column: &'static str) -> TablesCheck {
    TablesCheck::Spelling { column }
}

/// **The rows pass at the laying and at load**, and no row at all passes at
/// the laying.
#[test]
fn the_base_rows_pass() {
    run(&base(), Occasion::Laying).expect("the laying passes");
    let laid = laid();
    run(&base(), Occasion::Load { laid_loops: &laid }).expect("the load passes");
    run(&BTreeMap::new(), Occasion::Laying).expect("no row passes at the laying");
}

/// **VB-ROUTE: a duplicate `position`, a bad `caller_kind` or `caller`, a
/// missing or malformed approval, and a `loop` outside its grammar refuse**,
/// naming the row.
#[test]
fn a_route_row_out_of_form_refuses() {
    let second = |rows: &mut Rows| {
        let row = rows["routes"][0].clone();
        rows.get_mut("routes").unwrap().push(row);
    };
    assert_eq!(refusal(second), at("routes", 1, TablesCheck::DuplicateKey));
    assert_eq!(
        refusal(|r| set(r, "routes", 0, "caller_kind", json!("user"))),
        at("routes", 0, spelled("caller_kind"))
    );
    for position in [json!(-1), json!("1")] {
        assert_eq!(
            refusal(|r| set(r, "routes", 0, "position", position)),
            at("routes", 0, spelled("position"))
        );
    }
    let mut rows = base();
    set(&mut rows, "routes", 0, "position", json!(0));
    run(&rows, Occasion::Laying).expect("position 0 is laid");
    for caller in [json!(-1), json!(4_294_967_296_u64), json!("2000")] {
        assert_eq!(
            refusal(|r| set(r, "routes", 0, "caller", caller)),
            at("routes", 0, spelled("caller"))
        );
    }
    assert_eq!(
        refusal(|r| set(r, "routes", 0, "loop", json!("Ste_Default"))),
        at("routes", 0, spelled("loop"))
    );
    assert_eq!(
        refusal(|r| {
            cell(r, "routes", 0).remove("approved_by");
        }),
        at(
            "routes",
            0,
            TablesCheck::Approval {
                column: "approved_by"
            }
        )
    );
    assert_eq!(
        refusal(|r| set(r, "routes", 0, "approved_at", json!("2026-12-16 20:22:00"))),
        at(
            "routes",
            0,
            TablesCheck::Approval {
                column: "approved_at"
            }
        )
    );
}

/// **A route naming the agent's own uid, or a group the agent's uid holds,
/// refuses**, since the agent never dials its own door; a group it does not
/// hold is laid.
#[test]
fn a_route_naming_the_agent_refuses() {
    assert_eq!(
        refusal(|r| set(r, "routes", 0, "caller", json!(AGENT_UID))),
        at("routes", 0, TablesCheck::RouteOwnPrincipal)
    );
    let group = |gid: u32| {
        move |r: &mut Rows| {
            set(r, "routes", 0, "caller_kind", json!("group"));
            set(r, "routes", 0, "caller", json!(gid));
        }
    };
    assert_eq!(
        refusal(group(50)),
        at("routes", 0, TablesCheck::RouteOwnPrincipal)
    );
    let mut rows = base();
    group(51)(&mut rows);
    run(&rows, Occasion::Laying).expect("a group the agent does not hold is laid");
}

/// **At most 16 `group` routes**, on the operator's ruling of 2026-12-17
/// (VB-ROUTE): sixteen are laid and loaded, whatever number of `uid` rows
/// stands beside them, and a seventeenth refuses at the laying and at load,
/// naming that row. Perturbation: count every row, or let the bound pass one
/// more, and this fails.
#[test]
fn a_routes_table_holds_at_most_sixteen_group_rows() {
    let route = |position: usize, kind: &str, caller: usize| match approved(json!({
        "position": position, "caller_kind": kind, "caller": caller, "loop": "ste-default"
    })) {
        Value::Object(row) => row,
        _ => unreachable!(),
    };
    let with = |groups: usize| {
        let mut rows = base();
        let table = rows.get_mut("routes").unwrap();
        table.extend((0..groups).map(|at| route(10 + at, "group", 3000 + at)));
        table.extend((0..20).map(|at| route(100 + at, "uid", 4000 + at)));
        rows
    };
    assert_eq!(crate::GROUP_ROUTES_BOUND, 16, "the operator's number");
    let laid = laid();
    run(&with(16), Occasion::Laying).expect("sixteen group routes are laid");
    run(&with(16), Occasion::Load { laid_loops: &laid }).expect("sixteen group routes load");
    for occasion in [Occasion::Laying, Occasion::Load { laid_loops: &laid }] {
        assert_eq!(
            run(&with(17), occasion),
            Err(at("routes", 17, TablesCheck::GroupRoutes)),
            "the seventeenth group row, after the one uid row of the base"
        );
    }
}

/// **At the laying a route's `loop` is judged for its form alone; at load it
/// names a laid loop, and `routes` holds a row.**
#[test]
fn the_load_judges_the_routes_loops_and_their_number() {
    let mut rows = base();
    set(&mut rows, "routes", 0, "loop", json!("not-laid"));
    run(&rows, Occasion::Laying).expect("the laying judges the form alone");
    let laid = laid();
    assert_eq!(
        run(&rows, Occasion::Load { laid_loops: &laid }),
        Err(at("routes", 0, TablesCheck::RouteLoopNotLaid))
    );
    let mut empty = base();
    empty.get_mut("routes").unwrap().clear();
    run(&empty, Occasion::Laying).expect("the laying lays an empty routes");
    assert_eq!(
        run(&empty, Occasion::Load { laid_loops: &laid }),
        Err(TablesRefused {
            table: "routes",
            row: None,
            check: TablesCheck::RoutesEmpty
        })
    );
}

/// **VB-VOCAB: one scheme digest, each noun one kind, a `name`'s kind a
/// `noun-kind` row**, and `part` and a noun kind's `forms` in their spellings.
#[test]
fn the_vocabulary_checks() {
    assert_eq!(
        refusal(|r| set(r, "vocabulary", 1, "scheme", json!("b".repeat(64)))),
        at("vocabulary", 1, TablesCheck::SchemeDigests)
    );
    assert_eq!(
        refusal(|r| set(r, "vocabulary", 3, "forms", json!(["file", "note"]))),
        at("vocabulary", 3, TablesCheck::NounKinds)
    );
    assert_eq!(
        refusal(|r| set(r, "vocabulary", 4, "word", json!("note"))),
        at("vocabulary", 4, TablesCheck::NounKinds)
    );
    assert_eq!(
        refusal(|r| set(r, "vocabulary", 4, "kind", json!("remember"))),
        at("vocabulary", 4, TablesCheck::NameKind)
    );
    assert_eq!(
        refusal(|r| set(r, "vocabulary", 4, "kind", Value::Null)),
        at("vocabulary", 4, TablesCheck::NameKind)
    );
    assert_eq!(
        refusal(|r| set(r, "vocabulary", 0, "part", json!("adverb"))),
        at("vocabulary", 0, spelled("part"))
    );
    assert_eq!(
        refusal(|r| set(r, "vocabulary", 2, "forms", json!("fact"))),
        at("vocabulary", 2, spelled("forms"))
    );
    // A name listed in its own kind's forms still maps to one kind.
    let mut rows = base();
    set(
        &mut rows,
        "vocabulary",
        3,
        "forms",
        json!(["file", "readme"]),
    );
    run(&rows, Occasion::Laying).expect("one kind, named twice, is one kind");
}

/// **A behaviour row's pair is two `vocabulary` words of their parts.**
#[test]
fn a_behaviour_pair_is_vocabulary() {
    assert_eq!(
        refusal(|r| set(r, "model_output", 0, "verb", json!("fact"))),
        at("model_output", 0, TablesCheck::PairWord { column: "verb" })
    );
    assert_eq!(
        refusal(|r| set(r, "model_output", 0, "noun_kind", json!("readme"))),
        at(
            "model_output",
            0,
            TablesCheck::PairWord {
                column: "noun_kind"
            }
        )
    );
}

/// **VB-BEHAVIOUR: a row with no `side_effects`, a saving row without
/// `state-append`, an action that does not fit its kind or names nothing, a
/// non-script row receiving a file**, each refused naming the row.
#[test]
fn the_behaviour_row_checks() {
    assert_eq!(
        refusal(|r| {
            cell(r, "model_output", 0).remove("side_effects");
        }),
        at("model_output", 0, spelled("side_effects"))
    );
    for bad in [json!(["state-append", "state-append"]), json!(["network"])] {
        assert_eq!(
            refusal(|r| set(r, "model_output", 0, "side_effects", bad)),
            at("model_output", 0, spelled("side_effects"))
        );
    }
    assert_eq!(
        refusal(|r| set(r, "gate_input", 0, "side_effects", json!([]))),
        at("gate_input", 0, TablesCheck::SavesWithoutStateAppend)
    );
    // save: a key and no action.
    assert_eq!(
        refusal(|r| set(r, "gate_input", 0, "action", json!("note"))),
        at("gate_input", 0, TablesCheck::ActionFits)
    );
    assert_eq!(
        refusal(|r| set(r, "gate_input", 0, "saves", Value::Null)),
        at("gate_input", 0, TablesCheck::ActionFits)
    );
    // stop: no action and no saves.
    assert_eq!(
        refusal(|r| set(r, "model_output", 0, "action", json!("note"))),
        at("model_output", 0, TablesCheck::ActionFits)
    );
    // named-query: names a query of the laid schema.
    assert_eq!(
        refusal(|r| set(r, "state_output", 0, "action", json!("nope"))),
        at("state_output", 0, TablesCheck::ActionResolves)
    );
    assert_eq!(
        refusal(|r| set(r, "state_output", 0, "action", Value::Null)),
        at("state_output", 0, TablesCheck::ActionFits)
    );
    // script: names a tools row.
    assert_eq!(
        refusal(|r| set(r, "gate_input", 1, "action", json!("writer"))),
        at("gate_input", 1, TablesCheck::ActionResolves)
    );
    // file: a script row listing external-read.
    assert_eq!(
        refusal(|r| set(r, "model_output", 0, "receives", json!("file"))),
        at("model_output", 0, TablesCheck::FileReceiver)
    );
    // window: for sentences alone.
    assert_eq!(
        refusal(|r| set(r, "gate_input", 0, "window", Value::Null)),
        at("gate_input", 0, spelled("window"))
    );
    assert_eq!(
        refusal(|r| set(r, "model_output", 0, "window", json!(2))),
        at("model_output", 0, spelled("window"))
    );
    assert_eq!(
        refusal(|r| set(r, "model_output", 0, "action_kind", json!("flag"))),
        at("model_output", 0, spelled("action_kind"))
    );
}

/// **An `append` row names a named append, saves nothing and lists
/// `state-append`.**
#[test]
fn an_append_row_names_an_append() {
    let append = |r: &mut Rows| {
        set(r, "model_output", 0, "action_kind", json!("append"));
        set(r, "model_output", 0, "action", json!("note_it"));
        set(
            r,
            "model_output",
            0,
            "side_effects",
            json!(["state-append"]),
        );
    };
    let mut rows = base();
    append(&mut rows);
    run(&rows, Occasion::Laying).expect("an append row naming an append is laid");
    assert_eq!(
        refusal(|r| {
            append(r);
            set(r, "model_output", 0, "action", json!("note"));
        }),
        at("model_output", 0, TablesCheck::ActionResolves)
    );
    assert_eq!(
        refusal(|r| {
            append(r);
            set(r, "model_output", 0, "side_effects", json!([]));
        }),
        at("model_output", 0, TablesCheck::ActionFits)
    );
    assert_eq!(
        refusal(|r| {
            append(r);
            set(r, "model_output", 0, "saves", json!("facts"));
        }),
        at("model_output", 0, TablesCheck::ActionFits)
    );
}

/// **A `script` row lists every side effect its tool lists, and one naming an
/// internal tool lists none outside the agent.**
#[test]
fn a_script_row_covers_its_tool() {
    assert_eq!(
        refusal(|r| {
            set(r, "gate_input", 1, "side_effects", json!([]));
            set(r, "gate_input", 1, "receives", json!("noun"));
        }),
        at("gate_input", 1, TablesCheck::ScriptSideEffects)
    );
    assert_eq!(
        refusal(|r| {
            set(r, "tools", 0, "placement", json!("internal"));
            set(r, "tools", 0, "side_effects", json!([]));
        }),
        at("gate_input", 1, TablesCheck::InternalReach)
    );
}

/// **A `save` key is no declared table's name**, the nine among them.
#[test]
fn a_save_key_is_no_declared_table() {
    for key in ["ledger", "routes", "tools"] {
        assert_eq!(
            refusal(|r| set(r, "gate_input", 0, "saves", json!(key))),
            at("gate_input", 0, TablesCheck::SaveKeyIsTable)
        );
    }
}

/// **Only a `named-query` or `script` row chains, and each pair it names is a
/// `state_output` row**, spelled `{verb, noun_kind}`.
#[test]
fn chains_to_names_state_output_rows() {
    assert_eq!(
        refusal(|r| set(
            r,
            "model_output",
            0,
            "chains_to",
            json!([{"verb": "read", "noun_kind": "fact"}])
        )),
        at("model_output", 0, TablesCheck::ChainsTo)
    );
    assert_eq!(
        refusal(|r| set(
            r,
            "gate_input",
            1,
            "chains_to",
            json!([{"verb": "read", "noun_kind": "file"}])
        )),
        at("gate_input", 1, TablesCheck::ChainsTo)
    );
    for bad in [
        json!([["read", "fact"]]),
        json!([{"verb": "read"}]),
        json!([{"verb": "read", "noun_kind": "fact", "side": "state_output"}]),
        json!({}),
    ] {
        assert_eq!(
            refusal(|r| set(r, "gate_input", 1, "chains_to", bad)),
            at("gate_input", 1, spelled("chains_to"))
        );
    }
}

/// **The cycle check**: a `state_output` row chaining to itself, or two
/// chaining to each other, refuses; a chain without a cycle is laid.
#[test]
fn a_cycle_refuses() {
    let chain = |r: &mut Rows, row: usize, to: Value| {
        set(r, "state_output", row, "chains_to", to);
    };
    assert_eq!(
        refusal(|r| chain(r, 0, json!([{"verb": "read", "noun_kind": "fact"}]))),
        at("state_output", 0, TablesCheck::Cycle)
    );
    let second = |r: &mut Rows| {
        let mut row = r["state_output"][0].clone();
        row.insert("noun_kind".into(), json!("file"));
        r.get_mut("state_output").unwrap().push(row);
    };
    assert_eq!(
        refusal(|r| {
            second(r);
            chain(r, 0, json!([{"verb": "read", "noun_kind": "file"}]));
            chain(r, 1, json!([{"verb": "read", "noun_kind": "fact"}]));
        }),
        at("state_output", 0, TablesCheck::Cycle)
    );
    let mut rows = base();
    second(&mut rows);
    chain(&mut rows, 0, json!([{"verb": "read", "noun_kind": "file"}]));
    run(&rows, Occasion::Laying).expect("a chain without a cycle is laid");

    // **A diamond is no cycle**: read fact chains to read file and to remember
    // fact, and both chain to remember file, which is reached twice and
    // closed once. Found in review of 2026-12-16: a walk that never marks a
    // row done refuses it.
    let mut rows = base();
    for (verb, kind) in [("read", "file"), ("remember", "fact"), ("remember", "file")] {
        let mut row = rows["state_output"][0].clone();
        row.insert("verb".into(), json!(verb));
        row.insert("noun_kind".into(), json!(kind));
        rows.get_mut("state_output").unwrap().push(row);
    }
    chain(
        &mut rows,
        0,
        json!([{"verb": "read", "noun_kind": "file"}, {"verb": "remember", "noun_kind": "fact"}]),
    );
    chain(
        &mut rows,
        1,
        json!([{"verb": "remember", "noun_kind": "file"}]),
    );
    chain(
        &mut rows,
        2,
        json!([{"verb": "remember", "noun_kind": "file"}]),
    );
    run(&rows, Occasion::Laying).expect("a diamond is laid");
}

/// **VB-SUPERVISORY: two or three conditions on different sides, each naming
/// a row of its side; section 3's action checks; the approval.**
#[test]
fn the_supervisory_checks() {
    let conditions =
        |value: Value| move |r: &mut Rows| set(r, "supervisory", 1, "conditions", value);
    let gate = json!({"side": "gate_input", "verb": "remember", "noun_kind": "fact"});
    let state = json!({"side": "state_output", "verb": "read", "noun_kind": "fact"});
    let model = json!({"side": "model_output", "verb": "remember", "noun_kind": "file"});
    assert_eq!(
        refusal(conditions(json!([gate.clone()]))),
        at("supervisory", 1, TablesCheck::Conditions)
    );
    assert_eq!(
        refusal(conditions(json!([gate.clone(), gate.clone()]))),
        at("supervisory", 1, TablesCheck::Conditions)
    );
    let mut rows = base();
    conditions(json!([gate.clone(), state, model]))(&mut rows);
    run(&rows, Occasion::Laying).expect("three conditions on three sides are laid");
    assert_eq!(
        refusal(conditions(json!([
            gate.clone(),
            {"side": "state_output", "verb": "read", "noun_kind": "file"}
        ]))),
        at("supervisory", 1, TablesCheck::ConditionNamesNoRow)
    );
    assert_eq!(
        refusal(conditions(json!([
            gate,
            {"side": "elsewhere", "verb": "read", "noun_kind": "fact"}
        ]))),
        at("supervisory", 1, spelled("conditions"))
    );
    assert_eq!(
        refusal(|r| set(r, "supervisory", 1, "receives", json!("noun"))),
        at("supervisory", 1, spelled("receives"))
    );
    assert_eq!(
        refusal(|r| set(r, "supervisory", 1, "action_kind", json!("named-query"))),
        at("supervisory", 1, spelled("action_kind"))
    );
    assert_eq!(
        refusal(|r| set(r, "supervisory", 1, "saves", json!("facts"))),
        at("supervisory", 1, TablesCheck::SavesWithoutStateAppend)
    );
    assert_eq!(
        refusal(|r| {
            cell(r, "supervisory", 0).remove("approved_at");
        }),
        at(
            "supervisory",
            0,
            TablesCheck::Approval {
                column: "approved_at"
            }
        )
    );
}

/// **A rule's append binds neither the noun nor received text, but the turn's
/// where the rule receives the turn.**
#[test]
fn a_rules_append_binds_no_noun() {
    assert_eq!(
        refusal(|r| set(r, "supervisory", 0, "action", json!("note_noun"))),
        at("supervisory", 0, TablesCheck::SupervisoryAppend)
    );
    assert_eq!(
        refusal(|r| set(r, "supervisory", 0, "receives", json!("none"))),
        at("supervisory", 0, TablesCheck::SupervisoryAppend)
    );
}

/// **The gate-input side-effect check**: a `gate_input` row with side effects
/// that no rule names refuses, naming the `gate_input` row.
#[test]
fn a_side_effect_gate_input_row_needs_a_rule() {
    assert_eq!(
        refusal(|r| {
            r.get_mut("supervisory").unwrap().remove(1);
        }),
        at("gate_input", 0, TablesCheck::GateInputUnsupervised)
    );
}

/// **VB-TOOLS' rows**: placement, an internal tool's reach and switch, the
/// approval and the digest.
#[test]
fn the_tools_checks() {
    for timeout in [json!(0), json!(-5), json!("1000")] {
        assert_eq!(
            refusal(|r| set(r, "tools", 0, "timeout_ms", timeout)),
            at("tools", 0, spelled("timeout_ms"))
        );
    }
    assert_eq!(
        refusal(|r| set(r, "tools", 0, "script", json!("cat -n"))),
        at("tools", 0, TablesCheck::ToolDigest)
    );
    assert_eq!(
        refusal(|r| set(r, "tools", 0, "sha256", json!("A".repeat(64)))),
        at("tools", 0, spelled("sha256"))
    );
    assert_eq!(
        refusal(|r| {
            cell(r, "tools", 0).remove("placement");
        }),
        at("tools", 0, spelled("placement"))
    );
    assert_eq!(
        refusal(|r| set(r, "tools", 0, "placement", json!("internal"))),
        at("tools", 0, TablesCheck::ToolReach)
    );
    assert_eq!(
        refusal(|r| {
            set(r, "tools", 0, "placement", json!("internal"));
            set(r, "tools", 0, "side_effects", json!([]));
            set(r, "tools", 0, "translate_returns", json!(true));
        }),
        at("tools", 0, TablesCheck::ToolTranslatesInternal)
    );
    assert_eq!(
        refusal(|r| {
            cell(r, "tools", 0).remove("translate_returns");
        }),
        at("tools", 0, spelled("translate_returns"))
    );
    assert_eq!(
        refusal(|r| set(r, "tools", 0, "approved_by", json!("caf\u{e9}"))),
        at(
            "tools",
            0,
            TablesCheck::Approval {
                column: "approved_by"
            }
        )
    );
    let mut rows = base();
    set(&mut rows, "tools", 0, "translate_returns", json!(true));
    run(&rows, Occasion::Laying).expect("an external tool may translate its returns");
}

/// **VB-SETTINGS**: one of the six names, a positive value, once.
#[test]
fn the_settings_checks() {
    assert_eq!(
        refusal(|r| set(r, "settings", 0, "name", json!("hops"))),
        at("settings", 0, TablesCheck::SettingName)
    );
    for value in [json!(0), json!(-3), json!("3")] {
        assert_eq!(
            refusal(|r| set(r, "settings", 0, "value", value)),
            at("settings", 0, TablesCheck::SettingValue)
        );
    }
    let mut rows = base();
    set(&mut rows, "settings", 0, "value", json!(1_000_000));
    run(&rows, Occasion::Laying).expect("a value above the default is laid");
    assert_eq!(
        refusal(|r| {
            let row = r["settings"][0].clone();
            r.get_mut("settings").unwrap().push(row);
        }),
        at("settings", 1, TablesCheck::DuplicateKey)
    );
    assert_eq!(SETTING_NAMES.len(), 6);
}

/// **Every check reaches an operator by its own name** (the wire's `check`,
/// `weaver-admin-operator-contract` section 8.16): each name is the variant's
/// in snake case, no two alike, and `column` names a column exactly for the
/// checks of one column, `origin`'s being `origin`. Perturbation: give two
/// checks one name, or drop a column check's column, and this fails.
#[test]
fn every_check_has_its_own_wire_name_and_its_column() {
    use TablesCheck::*;
    let every = [
        Spelling { column: "c" },
        DuplicateKey,
        Approval {
            column: "approved_at",
        },
        RouteOwnPrincipal,
        RouteLoopNotLaid,
        RoutesEmpty,
        GroupRoutes,
        SchemeDigests,
        NounKinds,
        NameKind,
        PairWord { column: "word" },
        SavesWithoutStateAppend,
        ActionFits,
        ActionResolves,
        ScriptSideEffects,
        InternalReach,
        FileReceiver,
        SaveKeyIsTable,
        ChainsTo,
        Cycle,
        Conditions,
        ConditionNamesNoRow,
        SupervisoryAppend,
        GateInputUnsupervised,
        ToolReach,
        ToolTranslatesInternal,
        ToolDigest,
        SettingName,
        SettingValue,
        Origin,
    ];
    let names: std::collections::BTreeSet<&str> =
        every.iter().map(|check| check.wire_name()).collect();
    assert_eq!(names.len(), every.len(), "no two checks share a name");
    for check in every {
        let name = check.wire_name();
        let variant = format!("{check:?}");
        let variant = variant.split([' ', '{']).next().unwrap();
        let snake: String = variant
            .chars()
            .enumerate()
            .flat_map(|(at, c)| {
                let lower = c.to_ascii_lowercase();
                if c.is_ascii_uppercase() && at > 0 {
                    vec!['_', lower]
                } else {
                    vec![lower]
                }
            })
            .collect();
        assert_eq!(name, snake, "{variant}");
    }
    assert_eq!(Spelling { column: "c" }.column(), Some("c"));
    assert_eq!(
        Approval {
            column: "approved_at"
        }
        .column(),
        Some("approved_at")
    );
    assert_eq!(PairWord { column: "word" }.column(), Some("word"));
    assert_eq!(Origin.column(), Some("origin"));
    assert_eq!(ActionFits.column(), None);
    assert_eq!(RoutesEmpty.column(), None);
}

/// One good row of `queries`.
fn query_row(name: &str) -> TableRow {
    let Value::Object(row) = approved(json!({
        "name": name, "purpose": "the newest notes", "words": ["notes"],
        "statement": "SELECT",
        "parameters": [{"name": "most", "type": "integer"}],
        "most_rows": 5, "sql": "SELECT body, origin FROM ledger LIMIT :most",
        "translate_returns": false,
    })) else {
        unreachable!()
    };
    row
}

/// **A row of `queries` is judged by its columns** (VB-QUERIES): each change
/// refuses naming the row and the column, or the check, and a `frame` within
/// its bound, `null` or absent passes. Perturbation: drop any one judgment and
/// its line here passes the row.
#[test]
fn the_queries_rows_checks() {
    const T: &str = "queries";
    let with = |change: &dyn Fn(&mut TableRow)| {
        refusal(|rows| {
            let mut second = query_row("second");
            change(&mut second);
            rows.insert(T.into(), vec![query_row("first"), second]);
        })
    };
    for (column, value) in [
        ("name", json!("Not One")),
        ("name", json!(null)),
        ("purpose", json!(null)),
        ("words", json!("notes")),
        ("words", json!([1])),
        ("statement", json!("DELETE")),
        ("statement", json!("select")),
        ("parameters", json!({})),
        ("parameters", json!([{"name": "most"}])),
        ("parameters", json!([{"name": "most", "type": "real"}])),
        ("parameters", json!([{"name": "Most", "type": "text"}])),
        (
            "parameters",
            json!([{"name": "most", "type": "text", "about": "x"}]),
        ),
        (
            "parameters",
            json!([{"name": "most", "type": "text"}, {"name": "most", "type": "text"}]),
        ),
        ("most_rows", json!(0)),
        ("most_rows", json!(-1)),
        ("most_rows", json!(u64::MAX)),
        ("most_rows", json!(null)),
        ("sql", json!("")),
        ("sql", json!("SELECT 1\u{0}")),
        ("sql", json!("x".repeat(crate::SCHEMA_SQL_BOUND + 1))),
        ("translate_returns", json!(0)),
        ("frame", json!("")),
        ("frame", json!(["Here is what you remember."])),
        ("frame", json!("a bell \u{7}")),
        ("frame", json!("x".repeat(crate::QUERY_FRAME_BOUND + 1))),
        (
            "frame",
            json!("\n".repeat(crate::QUERY_FRAME_BOUND / 2 + 1)),
        ),
    ] {
        assert_eq!(
            with(&|row| {
                row.insert(column.into(), value.clone());
            }),
            at(T, 1, spelled(column)),
            "{column} {value}"
        );
    }
    assert_eq!(
        with(&|row| {
            row.insert("approved_by".into(), json!(""));
        }),
        at(
            T,
            1,
            TablesCheck::Approval {
                column: "approved_by"
            }
        )
    );
    assert_eq!(
        with(&|row| {
            row.insert("name".into(), json!("first"));
        }),
        at(T, 1, TablesCheck::DuplicateKey)
    );
    for taken in ["note", "query_for"] {
        assert_eq!(
            with(&|row| {
                row.insert("name".into(), json!(taken));
            }),
            at(T, 1, TablesCheck::QueryNameTaken),
            "{taken} is the schema's"
        );
    }
    for frame in [
        json!(null),
        json!("Here is what you remember about this:\n"),
        json!("\n".repeat(crate::QUERY_FRAME_BOUND / 2)),
    ] {
        let mut row = query_row("framed");
        row.insert("frame".into(), frame.clone());
        let read = row_queries(&schema(), &[row]).expect("the row reads");
        assert_eq!(read[0].frame.as_deref(), frame.as_str());
    }
    let many = |count: usize| {
        let mut rows = base();
        let held = (0..count).map(|n| query_row(&format!("q{n}"))).collect();
        rows.insert(T.into(), held);
        run(&rows, Occasion::Laying)
    };
    assert_eq!(many(crate::QUERIES_BOUND), Ok(()));
    assert_eq!(
        many(crate::QUERIES_BOUND + 1),
        Err(at(T, crate::QUERIES_BOUND, TablesCheck::QueriesBound))
    );
}

/// **A behaviour row's query is looked for in both places** (VB-QUERIES): a
/// name only a row holds resolves, and one neither holds refuses.
/// Perturbation: read the schema's names alone, and the row's refuses.
#[test]
fn a_behaviour_row_names_a_query_of_either_place() {
    let mut rows = base();
    set(&mut rows, "state_output", 0, "action", json!("newest"));
    assert_eq!(
        run(&rows, Occasion::Laying),
        Err(at("state_output", 0, TablesCheck::ActionResolves))
    );
    rows.insert("queries".into(), vec![query_row("newest")]);
    assert_eq!(run(&rows, Occasion::Laying), Ok(()));
}
