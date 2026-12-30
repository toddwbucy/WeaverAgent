use serde_json::json;

use super::*;

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => unreachable!("an object"),
    }
}

fn route() -> Value {
    json!({"position": 0, "caller_kind": "uid", "caller": 1001, "loop": "main"})
}

fn with(mut base: Value, column: &str, value: Value) -> Map<String, Value> {
    base[column] = value;
    object(base)
}

fn column_of(table: &str, row: Map<String, Value>) -> Option<String> {
    judge_values(table, &row).err().and_then(|r| r.column)
}

/// **A route's values**, each refused naming its column, the edges of
/// each range admitted.
#[test]
fn a_routes_values_are_judged_by_their_column() {
    assert_eq!(judge_values("routes", &object(route())), Ok(()));
    for (column, value, fits) in [
        ("position", json!(-1), false),
        ("position", json!(0), true),
        ("caller_kind", json!("user"), false),
        ("caller_kind", json!("group"), true),
        ("caller", json!(-1), false),
        ("caller", json!(4_294_967_296_i64), false),
        ("caller", json!(4_294_967_295_i64), true),
        ("caller", json!(0), true),
        ("loop", json!(""), false),
        ("loop", json!("Main"), false),
        ("loop", json!("a".repeat(65)), false),
        ("loop", json!("a".repeat(64)), true),
        ("loop", json!("turn-loop-2"), true),
    ] {
        let found = column_of("routes", with(route(), column, value.clone()));
        let want = (!fits).then(|| column.to_owned());
        assert_eq!(found, want, "{column} = {value}");
    }
}

/// **`chains_to`** is a list of exactly `verb` and `noun_kind`, on each
/// behaviour table.
#[test]
fn chains_to_is_a_list_of_pairs() {
    let row =
        |chains: Value| object(json!({"verb": "go", "noun_kind": "place", "chains_to": chains}));
    for table in BEHAVIOUR {
        assert_eq!(judge_values(table, &row(json!([]))), Ok(()));
        assert_eq!(
            judge_values(table, &row(json!([{"verb": "a", "noun_kind": "b"}]))),
            Ok(())
        );
        for bad in [
            json!({"verb": "a", "noun_kind": "b"}),
            json!(["a", "b"]),
            json!([{"verb": "a"}]),
            json!([{"verb": "a", "noun_kind": "b", "side": "x"}]),
            json!([{"verb": 1, "noun_kind": "b"}]),
        ] {
            assert_eq!(
                column_of(table, row(bad.clone())).as_deref(),
                Some("chains_to"),
                "{table}: {bad}"
            );
        }
    }
}

/// **A rule's `conditions`**: two or three, each on its own side.
#[test]
fn a_rules_conditions_are_two_or_three_on_distinct_sides() {
    let c = |side: &str| json!({"side": side, "verb": "v", "noun_kind": "k"});
    let row = |list: Value| object(json!({"id": "r1", "conditions": list}));
    assert_eq!(
        judge_values(
            "supervisory",
            &row(json!([c("gate_input"), c("model_output")]))
        ),
        Ok(())
    );
    assert_eq!(
        judge_values(
            "supervisory",
            &row(json!([
                c("gate_input"),
                c("state_output"),
                c("model_output")
            ]))
        ),
        Ok(())
    );
    for bad in [
        json!([c("gate_input")]),
        json!([c("gate_input"), c("gate_input")]),
        json!([c("gate_input"), c("tools")]),
        json!([
            c("gate_input"),
            c("state_output"),
            c("model_output"),
            c("gate_input")
        ]),
        json!([c("gate_input"), {"side": "state_output", "verb": "v"}]),
        json!([c("gate_input"), {"side": "state_output", "verb": "v", "noun_kind": "k", "x": 1}]),
        json!({"side": "gate_input"}),
    ] {
        assert_eq!(
            column_of("supervisory", row(bad.clone())).as_deref(),
            Some("conditions"),
            "{bad}"
        );
    }
}

/// **An approval's form**, and a save refusing either column typed.
#[test]
fn an_approval_is_judged_and_never_typed() {
    assert!(approved_at_admitted("2026-12-17T01:02:03Z"));
    for bad in [
        "2026-12-17T01:02:03",
        "2026-12-17T01:02:03.5Z",
        "2026-02-30T01:02:03Z",
        "2026-12-17 01:02:03Z",
        "2026-12-17T24:00:00Z",
        "+026-12-17T01:02:03Z",
        "2026-12-31T23:59:60Z",
    ] {
        assert!(!approved_at_admitted(bad), "{bad}");
    }
    assert!(approved_by_admitted("pe-0000000000000001"));
    assert!(!approved_by_admitted(""));
    assert!(!approved_by_admitted(&"a".repeat(256)));
    assert!(!approved_by_admitted("a\tb"));
    let approved = with(route(), APPROVED_BY, json!("pe-0000000000000001"));
    let mut approved = Value::Object(approved);
    approved[APPROVED_AT] = json!("2026-12-17T01:02:03Z");
    let approved = object(approved);
    assert_eq!(judge_values("routes", &approved), Ok(()));
    let refused = judge_saved("routes", false, &approved).expect_err("typed approval");
    assert_eq!(refused.column.as_deref(), Some(APPROVED_BY));
    assert_eq!(
        judge_values("tools", &object(json!({"approved_at": "yesterday"})))
            .err()
            .and_then(|r| r.column)
            .as_deref(),
        Some(APPROVED_AT)
    );
    assert_eq!(
        judge_saved("settings", false, &object(json!({"approved_by": "x"}))),
        Ok(())
    );
    assert_eq!(
        approved_at(chrono::DateTime::from_timestamp(1_797_469_323, 900_000_000).unwrap()),
        "2026-12-17T01:02:03Z"
    );
}

/// **The check across tables** finds each pair no `state_output` row
/// holds, and none where every pair is held.
#[test]
fn a_chained_pair_must_name_a_state_output_row() {
    let output = |v: &str, k: &str| {
        (
            format!("[\"{v}\",\"{k}\"]"),
            object(json!({"verb": v, "noun_kind": k, "chains_to": []})),
        )
    };
    let chaining = |pairs: Value| {
        (
            "[\"go\",\"place\"]".to_owned(),
            object(json!({"verb": "go", "noun_kind": "place", "chains_to": pairs})),
        )
    };
    let mut rows = BTreeMap::new();
    rows.insert("state_output".to_owned(), vec![output("saved", "note")]);
    rows.insert(
        "gate_input".to_owned(),
        vec![chaining(json!([{"verb": "saved", "noun_kind": "note"}]))],
    );
    assert_eq!(unchained(&rows), Vec::new());
    rows.insert(
        "model_output".to_owned(),
        vec![chaining(json!([{"verb": "lost", "noun_kind": "note"}]))],
    );
    assert_eq!(
        unchained(&rows),
        vec![Unchained {
            table: "model_output".into(),
            key: "[\"go\",\"place\"]".into(),
            verb: "lost".into(),
            noun_kind: "note".into(),
        }]
    );
}

/// Each `(column, value)` set over `base` in turn: `None` where the row is
/// admitted, else the column it is refused at.
fn judged_over(table: &str, base: &Value, cases: &[(&str, Value, Option<&str>)]) {
    assert_eq!(
        judge_values(table, &object(base.clone())),
        Ok(()),
        "{table}"
    );
    for (column, value, refused_at) in cases {
        let found = column_of(table, with(base.clone(), column, value.clone()));
        assert_eq!(found.as_deref(), *refused_at, "{table}: {column} = {value}");
    }
}

/// Several columns set over `base` at once.
fn over(base: &Value, set: Value) -> Value {
    let mut row = base.clone();
    for (column, value) in object(set) {
        row[column] = value;
    }
    row
}

/// **A behaviour row's single-row checks** (B1b section 3): what it
/// receives, its window, its side effects, its kind, `saves` with
/// `state-append`, the action fitting its kind, a file receiver and its
/// chains, on each behaviour table.
#[test]
fn a_behaviour_rows_values_are_judged() {
    let base = json!({"verb": "go", "noun_kind": "place", "action_kind": "named-query",
                      "action": "q", "receives": "sentences", "window": 3,
                      "side_effects": [], "chains_to": [{"verb": "a", "noun_kind": "b"}]});
    let save = over(
        &base,
        json!({"action_kind": "save", "action": null, "saves": "k",
               "side_effects": ["state-append"], "chains_to": []}),
    );
    let file = over(
        &base,
        json!({"action_kind": "script", "action": "t", "receives": "file", "window": null,
               "side_effects": ["external-read"]}),
    );
    for table in BEHAVIOUR {
        judged_over(
            table,
            &base,
            &[
                ("receives", json!("all"), Some("receives")),
                ("receives", json!("none"), Some("window")),
                ("window", json!(null), Some("window")),
                ("window", json!(-1), Some("window")),
                ("window", json!(0), None),
                ("side_effects", json!(["x"]), Some("side_effects")),
                (
                    "side_effects",
                    json!(["state-append", "state-append"]),
                    Some("side_effects"),
                ),
                ("side_effects", json!("state-append"), Some("side_effects")),
                ("action_kind", json!("query"), Some("action_kind")),
                ("action", json!(null), Some("action")),
                ("saves", json!("k"), Some("saves")),
                ("action_kind", json!("stop"), Some("action")),
                ("action_kind", json!("script"), None),
            ],
        );
        judged_over(
            table,
            &save,
            &[
                ("action", json!("q"), Some("action")),
                ("saves", json!(null), Some("action")),
                ("side_effects", json!([]), Some("saves")),
                (
                    "chains_to",
                    json!([{"verb": "a", "noun_kind": "b"}]),
                    Some("chains_to"),
                ),
            ],
        );
        judged_over(
            table,
            &file,
            &[
                ("side_effects", json!(["external-write"]), Some("receives")),
                ("action_kind", json!("named-query"), Some("receives")),
            ],
        );
        let append = over(
            &save,
            json!({"action_kind": "append", "action": "a", "saves": null}),
        );
        judged_over(
            table,
            &append,
            &[("side_effects", json!([]), Some("action"))],
        );
        let stop = over(
            &save,
            json!({"action_kind": "stop", "saves": null, "side_effects": []}),
        );
        judged_over(table, &stop, &[("action", json!("q"), Some("action"))]);
    }
}

/// **A rule's single-row checks** (B1b section 4): it receives `none` or
/// `turn`, its kind is one of four, and its action fits.
#[test]
fn a_rules_values_are_judged() {
    let c = |side: &str| json!({"side": side, "verb": "v", "noun_kind": "k"});
    let base = json!({"id": "r1", "conditions": [c("gate_input"), c("model_output")],
                      "action_kind": "stop", "receives": "turn", "side_effects": []});
    judged_over(
        "supervisory",
        &base,
        &[
            ("receives", json!("noun"), Some("receives")),
            ("receives", json!("none"), None),
            ("action_kind", json!("named-query"), Some("action_kind")),
            ("action", json!("q"), Some("action")),
            ("saves", json!("k"), Some("saves")),
            ("side_effects", json!(["y"]), Some("side_effects")),
        ],
    );
}

/// **A tool's single-row checks** (B1b section 4's VB-TOOLS): the digest's
/// form and its value over `script`, the side effects, the placement, the
/// timeout, and an internal tool reaching out or translating its returns.
#[test]
fn a_tools_values_are_judged() {
    assert_eq!(
        script_sha256(""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    let base = json!({"name": "t", "script": "echo", "sha256": script_sha256("echo"),
                      "side_effects": ["external-read"], "placement": "external",
                      "translate_returns": true, "timeout_ms": 1000});
    judged_over(
        "tools",
        &base,
        &[
            (
                "sha256",
                json!(script_sha256("echo").to_uppercase()),
                Some("sha256"),
            ),
            ("sha256", json!(script_sha256("echo ")), Some("sha256")),
            ("script", json!("echo "), Some("sha256")),
            ("side_effects", json!(["x"]), Some("side_effects")),
            ("placement", json!("inside"), Some("placement")),
            ("placement", json!("internal"), Some("side_effects")),
            ("timeout_ms", json!(0), Some("timeout_ms")),
            ("timeout_ms", json!(1), None),
        ],
    );
    // Without a script to digest, the digest's form is judged alone.
    judged_over(
        "tools",
        &over(&base, json!({"script": null})),
        &[(
            "sha256",
            json!(script_sha256("echo").to_uppercase()),
            Some("sha256"),
        )],
    );
    let internal = over(
        &base,
        json!({"placement": "internal", "side_effects": ["state-append"],
               "translate_returns": false}),
    );
    judged_over(
        "tools",
        &internal,
        &[
            ("translate_returns", json!(true), Some("translate_returns")),
            (
                "side_effects",
                json!(["external-write"]),
                Some("side_effects"),
            ),
        ],
    );
}

/// **A vocabulary row's part, a noun kind's forms, and a setting** (B1b
/// sections 2 and 7).
#[test]
fn a_vocabulary_row_and_a_setting_are_judged() {
    judged_over(
        "vocabulary",
        &json!({"word": "go", "part": "verb"}),
        &[
            ("part", json!("noun"), Some("part")),
            ("part", json!("name"), None),
            ("part", json!("noun-kind"), Some("forms")),
        ],
    );
    judged_over(
        "vocabulary",
        &json!({"word": "place", "part": "noun-kind", "forms": ["place", "places"]}),
        &[
            ("forms", json!([1]), Some("forms")),
            ("forms", json!("place"), Some("forms")),
            ("forms", json!([]), None),
        ],
    );
    judged_over(
        "settings",
        &json!({"name": "hop_budget", "value": 1}),
        &[
            ("name", json!("budget"), Some("name")),
            ("name", json!("hop_time_ms"), None),
            ("value", json!(0), Some("value")),
        ],
    );
}

/// **A row of an appended table holds `origin` exactly `operator`**, at a
/// save and an import (`judge_saved` with `appended`), and a table no
/// append names is left alone whatever its `origin`. Perturbation: compare
/// without case, or admit any non-empty origin, and `Operator` or `turn`
/// passes.
#[test]
fn an_appended_rows_origin_is_operator() {
    let note = |origin: Value| object(json!({"id": 1, "origin": origin, "body": "b"}));
    assert_eq!(judge_saved("note", true, &note(json!("operator"))), Ok(()));
    for origin in [json!("Operator"), json!("turn"), json!(""), Value::Null] {
        let refused = judge_saved("note", true, &note(origin.clone())).expect_err("refused");
        assert_eq!(refused.column.as_deref(), Some(ORIGIN), "{origin}");
    }
    assert!(judge_saved("note", true, &object(json!({"id": 1, "body": "b"}))).is_err());
    assert_eq!(judge_saved("note", false, &note(json!("turn"))), Ok(()));
}

/// **At most 16 `group` routes**, counted in the order given, `uid` rows
/// not counted: the 17th `group` row's place is named. Perturbation: let
/// the bound pass one more, or count every route, and the place moves.
#[test]
fn the_seventeenth_group_route_is_named() {
    let kind = |k: &str| with(route(), "caller_kind", json!(k));
    let mut rows: Vec<Map<String, Value>> = vec![kind("uid")];
    rows.extend((0..16).map(|_| kind("group")));
    assert_eq!(group_past_bound(&rows), None, "sixteen group routes pass");
    rows.push(kind("uid"));
    assert_eq!(group_past_bound(&rows), None, "a uid route is not counted");
    rows.push(kind("group"));
    assert_eq!(group_past_bound(&rows), Some(18));
}
