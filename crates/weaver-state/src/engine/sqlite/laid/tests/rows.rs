//! **The queries held as rows** (`weaver-state-Spec` sections 3 and 4,
//! `state-management-spec-15` VB-QUERIES): their proof as they land and as a
//! save point is restored, what a row that does not prove leaves, and the ask
//! that runs one.

use std::time::Instant;

use serde_json::{Value, json};
use weaver_types::write_grammar::{Strict, parse_strict};

use super::*;
use crate::store::{
    Election, QUERY_ANSWER_BOUND, QUERY_TIME_BOUND, QueryAnswer, RowIdentity, RowQueries,
};

const NINE: &str =
    include_str!("../../../../../../weaver-types/tests/fixtures/schema-nine-tables.toml");
const QUERIES: &str =
    include_str!("../../../../../../weaver-types/tests/fixtures/schema-queries.toml");

fn standing() -> Sqlite {
    let mut store = Sqlite::stand().expect("stands");
    let schema = weaver_types::parse_schema(format!("{NINE}\n{QUERIES}").as_bytes())
        .expect("the schema parses");
    store.stand_schema(&schema).expect("the schema stands");
    store
}

/// One row of `queries`, `sql` its text and `parameters` its blanks.
fn row(name: &str, sql: &str, parameters: Value) -> Value {
    json!({
        "name": name, "purpose": "p", "words": [], "statement": "SELECT",
        "parameters": parameters, "most_rows": 2, "sql": sql, "translate_returns": false,
        "approved_by": "pe-1", "approved_at": "2026-12-28T00:00:00Z",
    })
}

fn install(store: &mut Sqlite, sequence: i64, table: &str, rows: &Value) {
    store
        .land(&install_write("r", sequence, table, &rows.to_string()))
        .expect("the rows land");
}

fn sha(text: &str) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn identity(name: &str, sql: &str, frame: Option<&str>) -> RowIdentity {
    RowIdentity {
        name: name.into(),
        sha256: sha(sql),
        frame_sha256: frame.map(sha),
    }
}

fn refused(store: &Sqlite) -> (String, String) {
    match store.row_queries() {
        RowQueries::Refused(row) => (row.name, row.fault),
        other => panic!("refused: {other:?}"),
    }
}

fn ask(store: &Sqlite, name: &str, parameters: &str) -> QueryAnswer {
    let Strict::Object(parameters) = parse_strict(parameters.as_bytes()).expect("strict") else {
        panic!("not an object")
    };
    store
        .query(name, &parameters, Instant::now() + QUERY_TIME_BOUND)
        .expect("the store answers")
}

const POSITIONS: &str = "SELECT value AS n FROM json_each(:list)";

/// **A row runs as a query of the schema does, and answers its most rows**:
/// its parameters judged, `more` true only where a row past the most stood,
/// and the fixed query names it from a verb and a noun kind. Perturbations:
/// drop the most, and three rows answer; look for the name in the schema
/// alone, and the row is unknown.
#[test]
fn a_query_held_as_a_row_runs() {
    let mut store = standing();
    assert_eq!(store.row_queries(), RowQueries::Proved(Vec::new()));
    let list = json!([{"name": "list", "type": "text"}]);
    install(
        &mut store,
        1,
        "queries",
        &json!([
            row("zeta", "SELECT 1 AS one", json!([])),
            row("count_off", POSITIONS, list)
        ]),
    );
    assert_eq!(
        store.row_queries(),
        RowQueries::Proved(vec![
            identity("count_off", POSITIONS, None),
            identity("zeta", "SELECT 1 AS one", None),
        ]),
        "in name order, each with its text's digest"
    );
    for (list, answer) in [
        (
            "[7,8,9]",
            r#"{"columns":["n"],"rows":[[7],[8]],"more":true}"#,
        ),
        (
            "[7,8]",
            r#"{"columns":["n"],"rows":[[7],[8]],"more":false}"#,
        ),
        ("[]", r#"{"columns":["n"],"rows":[],"more":false}"#),
    ] {
        assert_eq!(
            ask(&store, "count_off", &json!({"list": list}).to_string()),
            QueryAnswer::Answered(answer.into())
        );
    }
    assert_eq!(
        ask(&store, "count_off", "{}"),
        QueryAnswer::Refused("parameters")
    );
    assert_eq!(
        ask(&store, "other", "{}"),
        QueryAnswer::Refused("unknown-query")
    );
    install(
        &mut store,
        2,
        "gate_input",
        &json!([{
            "verb": "count", "noun_kind": "list", "action_kind": "named-query",
            "action": "count_off", "receives": "noun", "side_effects": [], "chains_to": [],
        }]),
    );
    assert_eq!(
        ask(&store, "query_for", r#"{"verb":"count","noun_kind":"list"}"#),
        QueryAnswer::Answered(
            r#"{"columns":["name","parameters"],"rows":[["count_off",[{"name":"list","type":"text"}]]],"more":false}"#
                .into()
        )
    );
}

/// **A row's `frame` closes its answer and has a digest of its own**
/// (VB-QUERIES): it stands with no rows and with more, never on a refusal, it
/// counts inside the answer's bound, and a changed frame changes its digest and
/// not the text's. Perturbations: leave its length out of the bound, and the
/// full answer passes it; digest the text for it, and the digests agree.
#[test]
fn a_rows_frame_closes_its_answer() {
    let mut store = standing();
    let list = json!([{"name": "list", "type": "text"}]);
    let framed = |sql: &str, most: u64, frame: Value| {
        let mut row = row("recall", sql, list.clone());
        row["most_rows"] = json!(most);
        row["frame"] = frame;
        json!([row])
    };
    let said = "You remember \"this\":\n";
    install(&mut store, 1, "queries", &framed(POSITIONS, 2, json!(said)));
    assert_eq!(
        store.row_queries(),
        RowQueries::Proved(vec![identity("recall", POSITIONS, Some(said))])
    );
    for (list, answer) in [
        (
            "[7,8,9]",
            r#"{"columns":["n"],"rows":[[7],[8]],"more":true,"frame":"You remember \"this\":\n"}"#,
        ),
        (
            "[]",
            r#"{"columns":["n"],"rows":[],"more":false,"frame":"You remember \"this\":\n"}"#,
        ),
    ] {
        assert_eq!(
            ask(&store, "recall", &json!({"list": list}).to_string()),
            QueryAnswer::Answered(answer.into())
        );
    }
    assert_eq!(
        ask(&store, "recall", "{}"),
        QueryAnswer::Refused("parameters")
    );
    // The most a frame may hold, over rows that fill the answer.
    let most = "\n".repeat(weaver_types::QUERY_FRAME_BOUND / 2);
    let nine = "json_each('[1,2,3,4,5,6,7,8,9]')";
    let long = format!(
        "SELECT l.value AS n FROM json_each(:list) AS l, {nine} AS a, {nine} AS b, {nine} AS c"
    );
    let many = json!({"list": json!(["x".repeat(97)]).to_string()}).to_string();
    let mut lengths = Vec::new();
    for frame in [json!(null), json!(most)] {
        let mut store = standing();
        install(&mut store, 1, "queries", &framed(&long, 100_000, frame));
        let QueryAnswer::Answered(answer) = ask(&store, "recall", &many) else {
            panic!("answered")
        };
        assert!(answer.len() <= QUERY_ANSWER_BOUND, "{}", answer.len());
        let read: Value = serde_json::from_str(&answer).expect("one value");
        assert_eq!(read["more"], true);
        lengths.push(read["rows"].as_array().expect("rows").len());
    }
    assert!(lengths[1] < lengths[0], "{lengths:?}: the frame takes room");
}

/// **A row can do nothing a query of the schema cannot**: each of these lands
/// and does not prove, the refusal names its row whatever stands beside it,
/// and then no row is asked, the good one neither. Perturbation: prove the
/// first row alone, and the bad second proves.
#[test]
fn a_row_that_does_not_prove_is_named_and_none_runs() {
    let none = json!([]);
    for (sql, parameters) in [
        ("DELETE FROM routes", none.clone()),
        ("INSERT INTO queries SELECT * FROM queries", none.clone()),
        ("UPDATE queries SET sql = 'x' RETURNING name", none.clone()),
        (
            "REPLACE INTO settings VALUES ('hop_budget', 9)",
            none.clone(),
        ),
        ("DROP TABLE queries", none.clone()),
        ("CREATE TABLE x (a)", none.clone()),
        ("ATTACH ':memory:' AS other", none.clone()),
        ("PRAGMA query_only", none.clone()),
        ("VACUUM", none.clone()),
        ("BEGIN", none.clone()),
        ("EXPLAIN SELECT 1", none.clone()),
        ("SELECT 1; SELECT 2", none.clone()),
        ("SELECT 1; DELETE FROM routes", none.clone()),
        ("-- nothing", none.clone()),
        ("SELECT value FROM field", none.clone()),
        ("SELECT sql FROM sqlite_schema", none.clone()),
        ("SELECT name FROM pragma_table_list", none.clone()),
        ("SELECT load_extension('x')", none.clone()),
        ("SELECT gone FROM routes", none.clone()),
        ("SELECT 1 FROM absent", none.clone()),
        ("SELECT :other AS a", none.clone()),
        ("SELECT ?1 AS a", json!([{"name": "a", "type": "text"}])),
        ("SELECT 1 AS a", json!([{"name": "unused", "type": "text"}])),
    ] {
        let mut store = standing();
        install(
            &mut store,
            1,
            "queries",
            &json!([
                row("alpha", "SELECT 1 AS one", none.clone()),
                row("bad", sql, parameters),
                row("omega", "SELECT 1 AS one", none.clone()),
            ]),
        );
        assert_eq!(refused(&store).0, "bad", "{sql}");
        for name in ["alpha", "bad", "omega"] {
            assert_eq!(
                ask(&store, name, "{}"),
                QueryAnswer::Refused("unknown-query")
            );
        }
        assert_eq!(
            count(&store, "queries"),
            3,
            "the proof changed no row: {sql}"
        );
    }
}

/// **The floor's rule judges the rows the store holds**, so a row that reached
/// it past admin is refused too: one with the name of a query of the schema,
/// and one whose name is no identifier, which is named by its place.
#[test]
fn the_rows_are_judged_by_the_floors_rule_again() {
    let mut store = standing();
    install(
        &mut store,
        1,
        "queries",
        &json!([row("query_for", "SELECT 1", json!([]))]),
    );
    assert_eq!(
        refused(&store),
        ("query_for".into(), "query_name_taken".into())
    );
    let mut store = standing();
    install(
        &mut store,
        1,
        "queries",
        &json!([
            row("a", "SELECT 1", json!([])),
            row("Not one", "SELECT 1", json!([]))
        ]),
    );
    assert_eq!(
        refused(&store),
        ("row.0".into(), "spelling name".into()),
        "capitals sort first"
    );
}

/// **A clear and new rows put a refused table right, and a part is proved as
/// it lands.** Perturbation: prove nothing at the clear, and the refusal
/// stands over an empty table.
#[test]
fn a_clear_and_new_rows_repair_the_queries() {
    let mut store = standing();
    install(
        &mut store,
        1,
        "queries",
        &json!([row("bad", "DELETE FROM routes", json!([]))]),
    );
    refused(&store);
    let names: Vec<&str> = weaver_types::FIXED_TABLES.iter().map(|t| t.name).collect();
    let clear = |names: &[&str]| Distillate {
        kind: "state.clear".into(),
        pairs: vec![("tables".into(), json!(names).to_string())],
        ..install_write("r", 2, "", "null")
    };
    assert!(
        store.land(&clear(&names[..9])).is_err(),
        "the ten stand and nine are named"
    );
    store.land(&clear(&names)).expect("clears");
    assert_eq!(store.row_queries(), RowQueries::Proved(Vec::new()));
    let good = row("good", "SELECT 1 AS one", json!([]));
    install(
        &mut store,
        3,
        "queries",
        &json!({"parts": 2, "rows": [good]}),
    );
    install(
        &mut store,
        4,
        "queries.2",
        &json!([row("late", "VACUUM", json!([]))]),
    );
    assert_eq!(refused(&store).0, "late");
}

/// **The rows are proved again at each load, from the save point's own**: a
/// good set answers after the restore, and a set holding a bad row is adopted
/// whole and refused by name, so a run that replaces the rows can stand over
/// it. Perturbation: prove nothing at the adoption, and both answer none.
#[test]
fn a_restore_proves_the_rows_it_brings() {
    for (sql, proves) in [("SELECT 1 AS one", true), ("DELETE FROM routes", false)] {
        let mut before = standing();
        install(
            &mut before,
            1,
            "queries",
            &json!([row("held", sql, json!([]))]),
        );
        let image = before.image().expect("the image");
        let mut after = standing();
        after.adopt(&image, &Election::default()).expect("adopted");
        assert_eq!(count(&after, "queries"), 1);
        match after.row_queries() {
            RowQueries::Proved(held) => {
                assert!(proves);
                assert_eq!(held, [identity("held", sql, None)]);
                assert!(matches!(
                    ask(&after, "held", "{}"),
                    QueryAnswer::Answered(_)
                ));
            }
            RowQueries::Refused(row) => assert!(!proves && row.name == "held"),
            RowQueries::Undeclared => panic!("the schema declares queries"),
        }
    }
}

/// **A loop's write never lands in `queries`** (`weaver-state-Spec` section
/// 3): one that carries its turn stands as an event under that key and leaves
/// the table as it was.
#[test]
fn a_loops_write_reaches_no_row() {
    let mut store = standing();
    let rows = json!([row("mine", "SELECT 1 AS one", json!([]))]).to_string();
    let mut write = install_write("r", 1, "queries", &rows);
    write.turn = Some("t-1".into());
    store.land(&write).expect("it lands as an event");
    assert_eq!(count(&store, "queries"), 0);
    assert_eq!(store.row_queries(), RowQueries::Proved(Vec::new()));
}

/// **A row's answer is marked as a query's of the schema is**: one that reads
/// a message's text is `external`. Perturbation: read the mark from the
/// schema's queries alone.
#[test]
fn a_rows_answer_carries_its_mark() {
    let mut store = standing();
    install(
        &mut store,
        1,
        "queries",
        &json!([
            row("said", "SELECT text FROM part", json!([])),
            row("plain", "SELECT position FROM routes", json!([])),
        ]),
    );
    assert_eq!(store.mark("said"), Some("external"));
    assert_eq!(store.mark("plain"), None);
}

/// **A schema without the table proves none and says so.**
#[test]
fn a_schema_without_queries_is_undeclared() {
    assert_eq!(stood("").row_queries(), RowQueries::Undeclared);
}
