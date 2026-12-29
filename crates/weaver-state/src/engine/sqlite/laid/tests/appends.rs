//! The nine tables at open, the named append's proof and landing, the
//! answer's mark, `state.clear` and the `tables` ask (`weaver-state-Spec`
//! sections 3 and 4, `state-management-spec-15` VB-APPEND and VB-TABLES).

use super::*;
use crate::store::Election;

const NINE: &str =
    include_str!("../../../../../../weaver-types/tests/fixtures/schema-nine-tables.toml");

/// A table one named append fills: an integer key the store assigns, a
/// required `origin` and `body`, and an optional `json` column the append
/// leaves alone, whose check the insert's proof must pass.
const LEDGER: &str = r#"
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

[[table.column]]
name = "extra"
type = "json"
required = false

[[append]]
name = "note_it"
table = "ledger"
binding = [
  { column = "origin", input = "origin" },
  { column = "body", input = "received" },
]
"#;

fn ledger_schema(queries: &str) -> SchemaFile {
    weaver_types::parse_schema(format!("{NINE}\n{LEDGER}\n{queries}").as_bytes())
        .expect("the schema parses")
}

fn ledger_store(queries: &str) -> Sqlite {
    let mut store = Sqlite::stand().expect("stands");
    store
        .stand_schema(&ledger_schema(queries))
        .expect("the schema stands");
    store
}

const MARKED: &str = r#"
[[query]]
name = "notes"
sql = "SELECT origin, body FROM ledger ORDER BY id"
translate-returns = false

[[query]]
name = "routes_only"
sql = "SELECT position FROM routes"
translate-returns = false
"#;

fn append(sequence: i64, name: &str, table: &str, values: &str) -> Distillate {
    Distillate {
        carried: Vec::new(),
        elided: Vec::new(),
        past_carrying: false,
        session: "s".into(),
        run: "r".into(),
        turn: Some("t".into()),
        kind: "state.append".into(),
        sequence,
        pairs: vec![
            ("table".into(), format!("\"{table}\"")),
            ("append".into(), format!("\"{name}\"")),
            ("values".into(), values.into()),
            ("origin".into(), "\"model\"".into()),
        ],
    }
}

fn noted(sequence: i64, origin: &str) -> Distillate {
    append(
        sequence,
        "note_it",
        "ledger",
        &format!(r#"{{"origin":"{origin}","body":"b{sequence}"}}"#),
    )
}

fn events(store: &Sqlite, kind: &str) -> i64 {
    store
        .connection
        .query_row(
            "SELECT count(*) FROM event WHERE kind = ?1",
            [kind],
            |row| row.get(0),
        )
        .expect("counts")
}

fn landing_refused(result: Result<Vec<crate::filter::RuleLanding>, CustodyFault>) {
    assert!(
        matches!(result, Err(CustodyFault::LandingRefused(_))),
        "{result:?}"
    );
}

/// **The nine are checked at open, as the backstop to the parse**: a parsed
/// file whose `routes` is changed after the parse refuses naming `routes`,
/// one missing a vocabulary table refuses naming `vocabulary`, and neither
/// stands a table.
#[test]
fn the_nine_tables_are_checked_at_open() {
    let mut schema = weaver_types::parse_schema(NINE.as_bytes()).expect("parses");
    let routes = schema
        .table
        .iter_mut()
        .find(|t| t.name == "routes")
        .unwrap();
    routes.column[2].column_type = ColumnType::Text;
    let mut store = Sqlite::stand().expect("stands");
    let refusal = store
        .stand_schema(&schema)
        .expect_err("routes out of shape");
    assert_eq!(refusal.reason(), "schema-refused: routes");
    assert_eq!(count_tables(&store), 0);

    let mut schema = weaver_types::parse_schema(NINE.as_bytes()).expect("parses");
    schema.table.retain(|t| t.name != "risky_words");
    let refusal = store.stand_schema(&schema).expect_err("seven of the eight");
    assert_eq!(refusal.reason(), "schema-refused: vocabulary");
    assert_eq!(count_tables(&store), 0);

    let schema = weaver_types::parse_schema(NINE.as_bytes()).expect("parses");
    store.stand_schema(&schema).expect("the nine stand");
    assert_eq!(count_tables(&store), 9);
}

fn count_tables(store: &Sqlite) -> i64 {
    store
        .connection
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name IN \
             ('vocabulary','gate_input','state_output','model_output','supervisory',\
              'risky_words','tools','settings','routes')",
            [],
            |row| row.get(0),
        )
        .expect("counts")
}

/// **A named append proves at open as one `INSERT` built from its bindings**,
/// with no conflict clause, the key left to the store.
#[test]
fn a_named_append_proves_at_open() {
    let store = ledger_store("");
    assert_eq!(
        store.appends(),
        &[ProvenAppend {
            name: "note_it".into(),
            table: "ledger".into(),
            columns: vec!["origin".into(), "body".into()],
            fills: vec![("origin".into(), crate::store::FillInput::Origin)],
            numbered: "id".into(),
            sql: r#"INSERT INTO "ledger" ("id", "origin", "body") VALUES (:id, :origin, :body)"#
                .into(),
        }]
    );
}

/// One change to a parsed schema file.
type Change = fn(&mut SchemaFile);

fn append_refusal(change: impl FnOnce(&mut SchemaFile)) -> String {
    let mut schema = ledger_schema("");
    change(&mut schema);
    let mut store = Sqlite::stand().expect("stands");
    let refusal = store.stand_schema(&schema).expect_err("the append refuses");
    assert_eq!(refusal.reason(), "append-refused: note_it");
    assert_eq!(count_tables(&store), 0, "a refused append stands nothing");
    match refusal {
        SchemaRefusal::Append { fault, .. } => fault,
        other => panic!("{other:?}"),
    }
}

/// **The member's backstop to the parse refuses an append** naming one of the
/// nine or no declared table, binding the key, keyed by no one `integer`
/// column, leaving `origin` unbound to the input `origin`, or binding one
/// column twice (found in review, N5); each refuses the
/// open whole as `append-refused`, for its own reason.
#[test]
fn an_append_out_of_the_rules_refuses_the_open() {
    let cases: [(Change, &str); 7] = [
        (
            |s| s.append[0].table = "routes".into(),
            "is one of the nine",
        ),
        (|s| s.append[0].table = "nowhere".into(), "is not declared"),
        (
            |s| {
                s.append[0].binding.push(weaver_types::AppendBinding {
                    column: "id".into(),
                    input: weaver_types::AppendInput::Turn,
                })
            },
            "the key the store assigns",
        ),
        (
            |s| s.append[0].binding[0].input = weaver_types::AppendInput::Turn,
            "no required text origin column bound",
        ),
        (
            |s| {
                s.append[0].binding.remove(0);
            },
            "no required text origin column bound",
        ),
        (
            |s| {
                let ledger = s.table.iter_mut().find(|t| t.name == "ledger").unwrap();
                ledger.key = TableKey::One("body".into());
            },
            "key is not one integer column",
        ),
        (
            |s| {
                let body = s.append[0].binding[1].clone();
                s.append[0].binding.push(body);
            },
            "binds body twice",
        ),
    ];
    for (change, why) in cases {
        let fault = append_refusal(change);
        assert!(fault.contains(why), "{fault} names {why}");
    }
}

/// **The append's proof allows inserting into its table and nothing else**: a
/// trigger standing on the table, which no file can declare, makes the insert
/// delete, and the proof refuses it.
#[test]
fn the_appends_proof_denies_every_other_action() {
    let schema = ledger_schema("");
    let scratch = Sqlite::stand().expect("stands");
    stand_tables(&scratch.connection, &schema).expect("stands");
    prove_appends(&scratch.connection, &schema).expect("proves without the trigger");
    scratch
        .connection
        .execute_batch("CREATE TRIGGER wipe AFTER INSERT ON ledger BEGIN DELETE FROM routes; END;")
        .expect("the trigger stands");
    match prove_appends(&scratch.connection, &schema) {
        Err(SchemaRefusal::Append { name, fault }) => {
            assert_eq!(name, "note_it");
            assert!(fault.contains("denies"), "{fault}");
        }
        other => panic!("{other:?}"),
    }
}

/// **An append lands with its event row, or nothing of it lands**: the key
/// assigned by the store, two of one turn never colliding; a row the table
/// refuses, an unknown append, another table, a member no binding fills or a
/// value that is no string each refuse and leave neither row.
#[test]
fn an_append_lands_with_its_record_or_not_at_all() {
    let mut store = ledger_store("");
    store.land(&noted(1, "model")).expect("lands");
    store.land(&noted(2, "tool")).expect("lands");
    let rows: Vec<(i64, String, String)> = store
        .connection
        .prepare("SELECT id, origin, body FROM ledger ORDER BY id")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        rows,
        vec![
            (1, "model".into(), "b1".into()),
            (2, "tool".into(), "b2".into())
        ]
    );
    assert_eq!(events(&store, "state.append"), 2);
    assert_eq!(store.append_named(&noted(3, "model")), Some(true));

    for refused in [
        append(3, "note_it", "ledger", r#"{"origin":"model"}"#),
        append(
            3,
            "note_it",
            "ledger",
            r#"{"origin":"model","body":"b","id":"9"}"#,
        ),
        append(3, "note_it", "ledger", r#"{"origin":"model","body":7}"#),
        append(3, "note_it", "ledger", r#"["model","b"]"#),
        append(3, "note_it", "routes", r#"{"origin":"model","body":"b"}"#),
        append(3, "unknown", "ledger", r#"{"origin":"model","body":"b"}"#),
    ] {
        landing_refused(store.land(&refused));
    }
    assert_eq!(
        events(&store, "state.append"),
        2,
        "no refused event row stands"
    );
    assert_eq!(count(&store, "ledger"), 2, "no refused row stands");
    assert_eq!(
        store.append_named(&append(3, "unknown", "ledger", "{}")),
        Some(false)
    );
    assert_eq!(store.append_named(&install_write("r", 3, "k", "1")), None);
}

/// **A query that reads a table taking appends selects its `origin`**, and
/// the proof records the tables it reads, a subquery's included.
#[test]
fn a_query_reading_an_appended_table_selects_its_origin() {
    let refusal = {
        let mut store = Sqlite::stand().expect("stands");
        store
            .stand_schema(&ledger_schema(
                "[[query]]\nname = \"bodies\"\nsql = \"SELECT body FROM ledger\"\ntranslate-returns = false\n",
            ))
            .expect_err("selects no origin")
    };
    assert_eq!(refusal.reason(), "query-refused: bodies");

    let refusal = {
        let mut store = Sqlite::stand().expect("stands");
        store
            .stand_schema(&ledger_schema(
                "[[query]]\nname = \"hidden\"\nsql = \"SELECT word AS origin FROM vocabulary WHERE word IN (SELECT body FROM ledger)\"\ntranslate-returns = false\n",
            ))
            .expect_err("reads ledger in a subquery alone")
    };
    assert_eq!(refusal.reason(), "query-refused: hidden");

    let store = ledger_store(
        "[[query]]\nname = \"either\"\nsql = \"SELECT origin FROM ledger WHERE id IN (SELECT id FROM ledger) UNION ALL SELECT word FROM vocabulary\"\ntranslate-returns = false\n",
    );
    assert_eq!(store.proven()[0].reads_appended, vec!["ledger".to_string()]);
    let store = ledger_store(MARKED);
    assert_eq!(store.proven()[0].reads_appended, vec!["ledger".to_string()]);
    assert!(store.proven()[1].reads_appended.is_empty());
}

/// **The mark is the least trusted origin a table taking appends has held
/// since the member opened**: none before a row, lowered as rows land, never
/// raised, read again from the rows a restore stands, the least trusted of them
/// (a restore holding `tool` then `operator` reads `tool`, found in review,
/// M2), and none for a query that reads no such table.
#[test]
fn the_mark_is_the_least_trusted_origin_held_since_open() {
    let mut store = ledger_store(MARKED);
    assert_eq!(store.mark("notes"), None);
    store.land(&noted(1, "operator")).expect("lands");
    assert_eq!(store.mark("notes"), Some("operator"));
    store.land(&noted(2, "model")).expect("lands");
    assert_eq!(store.mark("notes"), Some("model"));
    store.land(&noted(3, "runtime")).expect("lands");
    assert_eq!(store.mark("notes"), Some("model"), "never raised");
    store.land(&noted(4, "no-such-origin")).expect("lands");
    assert_eq!(
        store.mark("notes"),
        Some("external"),
        "an unknown origin is external"
    );
    assert_eq!(store.mark("routes_only"), None);
    assert_eq!(store.mark("unknown"), None);

    let mut fresh = ledger_store(MARKED);
    fresh.land(&noted(1, "tool")).expect("lands");
    fresh.land(&noted(2, "operator")).expect("lands");
    let image = fresh.image().expect("images");
    let mut restored = ledger_store(MARKED);
    restored
        .adopt(&image, &Election::default())
        .expect("adopts");
    assert_eq!(
        restored.mark("notes"),
        Some("tool"),
        "read from the restored rows, the least trusted of the two"
    );
}

/// **An install's rows lower the mark of a table taking appends** as an
/// append's row does (`weaver-state-Spec` section 4, found in review, M1): a
/// `Seeding` run's rows of `ledger` with origin `tool` set the mark to `tool`,
/// and a later append of `operator` does not raise it.
///
/// Perturbation: drop the read of the laid rows' origins and the mark stays
/// `None` after the install.
#[test]
fn an_installs_rows_lower_the_mark() {
    let mut store = ledger_store(MARKED);
    assert_eq!(store.mark("notes"), None);
    store
        .land(&install_write(
            "r",
            1,
            "ledger",
            r#"[{"id":1,"origin":"tool","body":"laid"}]"#,
        ))
        .expect("lands");
    assert_eq!(count(&store, "ledger"), 1);
    assert_eq!(store.mark("notes"), Some("tool"));
    store.land(&noted(2, "operator")).expect("lands");
    assert_eq!(store.mark("notes"), Some("tool"), "never raised");
}

/// **An append's `values` naming one member twice is out of shape** (found in
/// review, N3): serde's map would keep the last, so `origin` named `external`
/// then `operator` would land `operator`. A comma, a brace or an escaped quote
/// inside a string counts no member.
///
/// Perturbation: drop the count and the doubled `origin` lands.
#[test]
fn an_appends_values_name_each_member_once() {
    let mut store = ledger_store(MARKED);
    landing_refused(store.land(&append(
        1,
        "note_it",
        "ledger",
        r#"{"origin":"external","origin":"operator","body":"b"}"#,
    )));
    assert_eq!(count(&store, "ledger"), 0);
    store
        .land(&append(
            1,
            "note_it",
            "ledger",
            r#"{ "origin" : "model" , "body" : "a\",\"b,{c}[d]\\" }"#,
        ))
        .expect("a string holding commas, braces and escapes lands");
    assert_eq!(count(&store, "ledger"), 1);
}

fn clear(sequence: i64, tables: &str) -> Distillate {
    Distillate {
        carried: Vec::new(),
        elided: Vec::new(),
        past_carrying: false,
        session: "s".into(),
        run: "r".into(),
        turn: None,
        kind: "state.clear".into(),
        sequence,
        pairs: vec![("tables".into(), tables.into())],
    }
}

const NINE_NAMES: &str = r#"["vocabulary","gate_input","state_output","model_output","supervisory","risky_words","tools","settings","routes"]"#;

const ROUTE: &str = r#"[{"position":2,"caller_kind":"uid","caller":1001,"loop":"main","approved_by":"op","approved_at":"2026-12-16T00:00:00Z"},{"position":1,"caller_kind":"group","caller":50,"loop":"main","approved_by":"op","approved_at":"2026-12-16T00:00:00Z"}]"#;

/// **A schema declaring none of the nine has nothing to clear** (found in
/// review, N4): its empty list is refused, and no event row lands.
///
/// Perturbation: drop the empty check and the empty clear lands.
#[test]
fn a_state_clear_on_a_schema_without_the_nine_is_refused() {
    let mut store = stood("");
    landing_refused(store.land(&clear(1, "[]")));
    assert_eq!(events(&store, "state.clear"), 0);
}

/// **`state.clear` deletes the nine in one transaction with its event row**,
/// naming exactly the nine the schema declares in their order, or `routes`
/// alone where it declares none of the eight; any other list is refused and
/// nothing of it lands.
#[test]
fn a_state_clear_deletes_the_tables_it_names_or_nothing() {
    let mut store = ledger_store("");
    store
        .land(&install_write("r", 1, "routes", ROUTE))
        .expect("lands");
    store
        .land(&install_write(
            "r",
            2,
            "vocabulary",
            r#"[{"word":"add","part":"verb"}]"#,
        ))
        .expect("lands");
    store.land(&noted(3, "model")).expect("lands");
    for refused in [
        r#"["routes","vocabulary","gate_input","state_output","model_output","supervisory","risky_words","tools","settings"]"#,
        r#"["routes"]"#,
        r#"["vocabulary","gate_input","state_output","model_output","supervisory","risky_words","tools","settings","routes","ledger"]"#,
        r#""routes""#,
    ] {
        landing_refused(store.land(&clear(4, refused)));
    }
    assert_eq!(events(&store, "state.clear"), 0);
    assert_eq!(count(&store, "routes"), 2);
    store.land(&clear(4, NINE_NAMES)).expect("clears");
    assert_eq!(events(&store, "state.clear"), 1);
    assert_eq!(count(&store, "routes"), 0);
    assert_eq!(count(&store, "vocabulary"), 0);
    assert_eq!(
        count(&store, "ledger"),
        1,
        "a table outside the nine stands"
    );

    let mut schema = weaver_types::parse_schema(NINE.as_bytes()).expect("parses");
    schema.table.retain(|t| t.name == "routes");
    let mut store = Sqlite::stand().expect("stands");
    store.stand_schema(&schema).expect("routes alone stands");
    store
        .land(&install_write("r", 1, "routes", ROUTE))
        .expect("lands");
    landing_refused(store.land(&clear(2, NINE_NAMES)));
    store.land(&clear(2, r#"["routes"]"#)).expect("clears");
    assert_eq!(count(&store, "routes"), 0);
}

/// **The `tables` ask answers the nine in their order, rows in key order, a
/// null column left out**; a schema declaring none of them answers an empty
/// object, and rows past the bound answer none.
#[test]
fn the_tables_ask_answers_the_nine_rows() {
    let mut store = ledger_store("");
    store
        .land(&install_write("r", 1, "routes", ROUTE))
        .expect("lands");
    store
        .land(&install_write(
            "r",
            2,
            "vocabulary",
            r#"[{"word":"add","part":"verb","forms": [ "adds" ],"sense":"a \"sum\"\n"}]"#,
        ))
        .expect("lands");
    assert_eq!(
        store.tables().expect("answers").expect("inside the bound"),
        concat!(
            r#"{"vocabulary":[{"word":"add","part":"verb","forms":[ "adds" ],"sense":"a \"sum\"\n"}],"#,
            r#""gate_input":[],"state_output":[],"model_output":[],"supervisory":[],"#,
            r#""risky_words":[],"tools":[],"settings":[],"#,
            r#""routes":[{"position":1,"caller_kind":"group","caller":50,"loop":"main","approved_by":"op","approved_at":"2026-12-16T00:00:00Z"},"#,
            r#"{"position":2,"caller_kind":"uid","caller":1001,"loop":"main","approved_by":"op","approved_at":"2026-12-16T00:00:00Z"}]}"#,
        )
    );

    assert_eq!(stood("").tables().expect("answers").as_deref(), Some("{}"));

    let filler = "x".repeat(1000);
    for n in 0..270 {
        store
            .connection
            .execute(
                "INSERT INTO vocabulary (word, part, sense) VALUES (?1, 'noun', ?2)",
                rusqlite::params![format!("w{n}"), filler],
            )
            .expect("inserts");
    }
    assert_eq!(store.tables().expect("answers"), None);
}

/// **The member's proof answers each query-origin probe as the probes
/// record** (`weaver-state-Spec` section 3, `state-management-spec-15`
/// VB-APPEND): each probe stands as the one query of the probe schema beside
/// the nine, and opens or refuses. The probes are the list admin's reading of
/// the text is measured against too (`weaver-admin-Spec` section 4), so the
/// two crates' tests together hold the reading and the proof to one record,
/// its gaps named. Perturbation: drop the check that a query reading a table
/// taking appends selects its `origin`, and every refusing probe opens.
#[test]
fn the_proof_answers_the_query_origin_probes() {
    const SCHEMA: &str =
        include_str!("../../../../../../weaver-types/tests/fixtures/schema-query-probes.toml");
    const PROBES: &str =
        include_str!("../../../../../../weaver-types/tests/fixtures/query-origin-probes.txt");
    let mut seen = 0;
    for line in PROBES
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let mut parts = line.splitn(4, '|');
        let mut next = || parts.next().expect("four parts");
        let (name, member, _admin, sql) = (next(), next(), next(), next());
        let sql = sql.replace("\\n", "\n");
        let mut quoted = String::from("\"");
        for c in sql.chars() {
            match c {
                '"' => quoted.push_str("\\\""),
                '\\' => quoted.push_str("\\\\"),
                '\n' => quoted.push_str("\\n"),
                c => quoted.push(c),
            }
        }
        quoted.push('"');
        let source = format!(
            "{NINE}\n{SCHEMA}\n[[query]]\nname = \"probe\"\nsql = {quoted}\ntranslate-returns = false\n"
        );
        let schema = weaver_types::parse_schema(source.as_bytes()).expect("the probe parses");
        let mut store = Sqlite::stand().expect("stands");
        let opened = store.stand_schema(&schema);
        match member {
            "admit" => assert!(opened.is_ok(), "{name}: {sql}: {opened:?}"),
            "refuse" => assert!(opened.is_err(), "{name}: {sql}: opened"),
            other => panic!("{name}: a verdict of {other}"),
        }
        seen += 1;
    }
    assert!(seen >= 40, "{seen} probes");
}
