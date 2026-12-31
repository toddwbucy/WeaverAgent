use super::*;
use crate::store::{CustodyFault, Distillate, Store};

use crate::engine::sqlite::Sqlite;

/// A laid schema of one table holding each of the four types, a required
/// key and an optional column of each other type.
const FOUR_TYPES: &str = r#"
[[table]]
name = "things"
key = "name"

[[table.column]]
name = "name"
type = "text"
required = true

[[table.column]]
name = "count"
type = "integer"
required = false

[[table.column]]
name = "done"
type = "boolean"
required = false

[[table.column]]
name = "body"
type = "json"
required = false

[[table]]
name = "tree"
key = "id"

[[table.column]]
name = "id"
type = "integer"
required = true

[[table.column]]
name = "parent"
type = "integer"
required = false
"#;

fn schema_with(queries: &str) -> SchemaFile {
    weaver_types::parse_schema(format!("{FOUR_TYPES}\n{queries}").as_bytes())
        .expect("the schema parses")
}

fn stood(queries: &str) -> Sqlite {
    let mut store = Sqlite::stand().expect("stands");
    store
        .stand_schema(&schema_with(queries))
        .expect("the schema stands");
    store
}

fn install_write(run: &str, sequence: i64, key: &str, value: &str) -> Distillate {
    Distillate {
        carried: Vec::new(),
        elided: Vec::new(),
        past_carrying: false,
        session: "s-1".into(),
        run: run.into(),
        turn: None,
        kind: "state.write".into(),
        sequence,
        pairs: vec![
            ("key".into(), serde_json::to_string(key).unwrap()),
            ("value".into(), value.into()),
        ],
    }
}

fn count(store: &Sqlite, table: &str) -> i64 {
    store
        .connection
        .query_row(&format!("SELECT count(*) FROM \"{table}\""), [], |row| {
            row.get(0)
        })
        .expect("counts")
}

/// **Each declared table stands as the Spec spells it**, per
/// `weaver-state-Spec` section 3: `STRICT`, the key the `PRIMARY KEY`, the
/// two checks, `required` as `NOT NULL`. Perturbation: drop `STRICT`, a
/// check or the `PRIMARY KEY` from `table_statement` and the text differs.
#[test]
fn each_declared_table_stands_strict_with_its_key_and_its_checks() {
    let store = stood("");
    let sql: String = store
        .connection
        .query_row(
            "SELECT sql FROM sqlite_master WHERE name = 'things'",
            [],
            |row| row.get(0),
        )
        .expect("the table stands");
    assert_eq!(
        sql,
        "CREATE TABLE \"things\" (\"name\" TEXT PRIMARY KEY NOT NULL, \"count\" INTEGER, \
         \"done\" INTEGER CHECK (\"done\" IN (0, 1)), \"body\" TEXT CHECK (json_valid(\"body\"))) STRICT"
    );
    assert!(store.schema().expect("reads").contains("table things"));
}

/// **A declared table enforces its column types**, per `weaver-state-Spec`
/// section 5's watch: the text `seven` bound to an `integer` column and 7
/// bound to a `boolean` column, each by a turnless `state.write`, and
/// malformed text bound to a `json` column below the member's rendering.
/// Each is refused by the table, the landing rolled back whole with its
/// event row, and the table holds no row of it. Perturbations: stand the
/// table without `STRICT` and the string lands; drop either check and the 7
/// or the malformed text lands.
#[test]
fn a_declared_table_enforces_its_column_types() {
    let mut store = stood("");
    for (label, value) in [
        (
            "a string in an integer column",
            r#"[{"name":"a","count":"seven"}]"#,
        ),
        ("7 in a boolean column", r#"[{"name":"a","done":7}]"#),
    ] {
        let refused = store.land(&install_write("r-1", 1, "things", value));
        assert!(
            matches!(refused, Err(CustodyFault::LandingRefused(_))),
            "{label}: {refused:?}"
        );
        assert_eq!(count(&store, "things"), 0, "{label}: no row stands");
        assert_eq!(
            store.held().expect("counts"),
            0,
            "{label}: nor its event row"
        );
    }
    let malformed = store.connection.execute(
        "INSERT INTO things (name, body) VALUES ('a', '{not json')",
        [],
    );
    assert!(
        malformed.is_err(),
        "malformed text in a json column is refused"
    );
    assert_eq!(count(&store, "things"), 0);
}

/// **Install state's rows land with their write or not at all**, per
/// `weaver-state-Spec` section 5: a turnless `state.write` of a declared
/// table lands its rows, and one whose second row repeats the first's key
/// leaves the table holding no row of it, and a `read` of the key finds no
/// write. Perturbation: insert the rows outside the landing's transaction
/// and the first row stands.
#[test]
fn install_states_rows_land_with_their_write_or_not_at_all() {
    let mut store = stood("");
    store
        .land(&install_write(
            "r-1",
            1,
            "things",
            r#"[{"name":"a","count":3,"done":true,"body":{"x":[1,2]}},{"name":"b"}]"#,
        ))
        .expect("the rows land");
    let row: (i64, i64, String) = store
        .connection
        .query_row(
            "SELECT count, done, body FROM things WHERE name = 'a'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .expect("the row stands");
    assert_eq!(
        row,
        (3, 1, r#"{"x":[1,2]}"#.to_string()),
        "each value as the Spec holds it"
    );
    assert_eq!(count(&store, "things"), 2);

    let mut store = stood("");
    let refused = store.land(&install_write(
        "r-1",
        1,
        "tree",
        r#"[{"id":1},{"id":1,"parent":1}]"#,
    ));
    assert!(
        matches!(refused, Err(CustodyFault::LandingRefused(_))),
        "{refused:?}"
    );
    assert_eq!(count(&store, "tree"), 0, "the first row does not stand");
    assert!(
        store.read("s-1", "tree").expect("reads").is_none(),
        "nor is the write found"
    );
}

/// **A part's rows join the rows the parts before it landed**, per
/// `weaver-state-Spec` section 3 and the operator's ruling of 2026-12-14: a
/// turnless `state.write` keyed by a declared table's name, a `.` and a
/// number from 2 lands in that table, and a `read` of the part's key finds
/// its write. A part holding a key an earlier part landed is refused whole,
/// leaving the earlier parts' rows, and the install's refusal is the run's.
/// A key admin refuses as no part's number, or a part's shape on no declared
/// table, lands in no table. Perturbation: read the key as a table's name
/// alone, and the second part lands nothing.
#[test]
fn a_tables_parts_land_after_the_parts_before_them() {
    let mut store = stood("");
    store
        .land(&install_write(
            "r-1",
            1,
            "things",
            r#"{"parts":3,"rows":[{"name":"a"},{"name":"b"}]}"#,
        ))
        .expect("the first part lands, its count stated");
    store
        .land(&install_write(
            "r-1",
            2,
            "things.2",
            r#"[{"name":"c","count":1}]"#,
        ))
        .expect("the second part lands");
    assert_eq!(count(&store, "things"), 3, "the parts' rows together");
    assert!(
        store.read("s-1", "things.2").expect("reads").is_some(),
        "a read of the part's key finds its write"
    );
    let refused = store.land(&install_write(
        "r-1",
        3,
        "things.3",
        r#"[{"name":"d"},{"name":"a"}]"#,
    ));
    assert!(
        matches!(refused, Err(CustodyFault::LandingRefused(_))),
        "{refused:?}"
    );
    assert_eq!(count(&store, "things"), 3, "the refused part stands no row");
    for key in ["things.1", "things.02", "nothing.2"] {
        store
            .land(&install_write("r-1", 4, key, r#"[{"name":"e"}]"#))
            .expect("lands as a keyed entry");
    }
    assert_eq!(count(&store, "things"), 3, "no part, no row");
}

/// **Two tables' parts land each in its own table**, interleaved in the
/// install: each part lands in the table its key names, after that table's
/// parts before it. Perturbation: land a part in the table met last, and
/// `tree.2`'s row is refused by `things`.
#[test]
fn two_tables_parts_interleaved_land_each_in_its_own_table() {
    let mut store = stood("");
    for (sequence, key, value) in [
        (1, "things", r#"{"parts":3,"rows":[{"name":"a"}]}"#),
        (2, "tree", r#"{"parts":2,"rows":[{"id":1}]}"#),
        (3, "things.2", r#"[{"name":"b"}]"#),
        (4, "tree.2", r#"[{"id":2,"parent":1}]"#),
        (5, "things.3", r#"[{"name":"c"}]"#),
    ] {
        store
            .land(&install_write("r-1", sequence, key, value))
            .unwrap_or_else(|fault| panic!("{key} lands: {fault:?}"));
    }
    assert_eq!(count(&store, "things"), 3, "things' three parts");
    assert_eq!(count(&store, "tree"), 2, "tree's two parts");
}

/// **Only a split table's first part states its count**, on the operator's
/// pick of 2026-12-15 (`weaver-state-Spec` section 3): the first part's rows
/// land from beside its count, a later part stating a count is refused whole,
/// and so is an object that is not exactly the count and the rows. Admin
/// judges the count against the parts before any lock. Perturbation: read a
/// later part's count as the first's, and the refused part lands its row.
#[test]
fn only_a_split_tables_first_part_states_its_count() {
    let mut store = stood("");
    store
        .land(&install_write(
            "r-1",
            1,
            "things",
            r#"{"parts":2,"rows":[{"name":"a"}]}"#,
        ))
        .expect("the first part lands from beside its count");
    assert_eq!(count(&store, "things"), 1, "the first part's row");
    for (sequence, key, value) in [
        (2, "things.2", r#"{"parts":2,"rows":[{"name":"b"}]}"#),
        (3, "things.2", r#"{"rows":[{"name":"b"}]}"#),
        (
            4,
            "things.2",
            r#"{"parts":2,"rows":[{"name":"b"}],"more":1}"#,
        ),
    ] {
        let refused = store.land(&install_write("r-1", sequence, key, value));
        assert!(
            matches!(refused, Err(CustodyFault::LandingRefused(_))),
            "{value}: {refused:?}"
        );
    }
    assert_eq!(count(&store, "things"), 1, "no refused part stands a row");
    store
        .land(&install_write("r-1", 5, "things.2", r#"[{"name":"b"}]"#))
        .expect("the second part lands as rows");
    assert_eq!(count(&store, "things"), 2, "both parts' rows");
}

/// **A row naming a column its table does not hold is refused**, the
/// landing rolled back whole: an entry is exactly its table's columns.
#[test]
fn a_row_naming_another_column_is_refused_whole() {
    let mut store = stood("");
    let refused = store.land(&install_write(
        "r-1",
        1,
        "things",
        r#"[{"name":"a","colour":"red"}]"#,
    ));
    assert!(
        matches!(refused, Err(CustodyFault::LandingRefused(_))),
        "{refused:?}"
    );
    assert_eq!(store.held().expect("counts"), 0);
}

/// **A row holding no key is refused whole**, an `integer` key among them:
/// such a key is the table's rowid, which the engine would assign past
/// `NOT NULL`. Both an absent key and a null one refuse, and the table
/// holds no row. Perturbation: drop the key's check from `entry_rows` and
/// the row lands under a key the engine made up.
#[test]
fn a_row_holding_no_key_is_refused_whole() {
    for value in [r#"[{"parent":1}]"#, r#"[{"id":null,"parent":1}]"#] {
        let mut store = stood("");
        let refused = store.land(&install_write("r-1", 1, "tree", value));
        assert!(
            matches!(refused, Err(CustodyFault::LandingRefused(ref why)) if why.contains("holds no key")),
            "{value}: {refused:?}"
        );
        assert_eq!(count(&store, "tree"), 0, "{value}: no row stands");
    }
}

/// **A key the rowid cannot take is refused, not failed**: an `integer` or
/// `boolean` key is the rowid, which takes an integer alone, and the engine
/// answers any other value with a type mismatch, which would read as a store
/// that failed. A string, a real or an array in an `integer` key, and a
/// string in a `boolean` key, are each refused whole before the insert, and
/// a boolean in a `boolean` key lands. Perturbation: drop the key's type
/// check and each answers `LandingFailed`.
#[test]
fn a_key_of_another_type_is_refused_whole() {
    let flags = "[[table]]\nname = \"flags\"\nkey = \"on\"\n\n[[table.column]]\nname = \"on\"\ntype = \"boolean\"\nrequired = true\n";
    for (table, value) in [
        ("tree", r#"[{"id":"a"}]"#),
        ("tree", r#"[{"id":1.5}]"#),
        ("tree", r#"[{"id":[1]}]"#),
        ("flags", r#"[{"on":"x"}]"#),
    ] {
        let mut store = stood(flags);
        let refused = store.land(&install_write("r-1", 1, table, value));
        assert!(
            matches!(refused, Err(CustodyFault::LandingRefused(ref why)) if why.contains("not its column's type")),
            "{value}: {refused:?}"
        );
        assert_eq!(count(&store, table), 0, "{value}: no row stands");
    }
    let mut store = stood(flags);
    store
        .land(&install_write("r-1", 1, "flags", r#"[{"on":true}]"#))
        .expect("a boolean key lands");
    assert_eq!(count(&store, "flags"), 1);
}

/// **A store that fails under the rows is a failure, not a refusal**: with
/// the store's pages capped so that the event and field rows fit and the
/// declared row does not, the landing answers `LandingFailed`, which the
/// member notes so no later save point is taken over the gap. Perturbation:
/// answer every engine error from the rows `LandingRefused` and this one
/// is a refusal.
#[test]
fn a_store_that_fails_under_the_rows_answers_landing_failed() {
    let mut store = stood("");
    let pages: i64 = store
        .connection
        .query_row("PRAGMA page_count", [], |row| row.get(0))
        .expect("counts");
    let body = "x".repeat(60_000);
    let value = format!(r#"[{{"name":"a","body":"{body}"}}]"#);
    store
        .connection
        .query_row(
            &format!("PRAGMA max_page_count = {}", pages + 24),
            [],
            |_| Ok(()),
        )
        .expect("caps");
    let failed = store.land(&install_write("r-1", 1, "things", &value));
    assert!(
        matches!(failed, Err(CustodyFault::LandingFailed(ref why)) if why.contains("full")),
        "{failed:?}"
    );
    assert_eq!(store.held().expect("counts"), 0, "the landing rolled back");
}

/// **A loop's write never lands in a declared table**, a cut the operator
/// approved on 2026-12-11: a `state.write` carrying its turn lands in
/// `event` and `field` alone, whatever its key names. Perturbation: drop
/// the turn's test from `rows_table` and the rows land.
#[test]
fn a_loops_write_never_lands_in_a_declared_table() {
    let mut store = stood("");
    let mut write = install_write("r-1", 1, "things", r#"[{"name":"a"}]"#);
    write.turn = Some("t-1".into());
    store.land(&write).expect("the write lands");
    assert_eq!(count(&store, "things"), 0);
    assert_eq!(store.held().expect("counts"), 1);
}

/// The proof on a fresh store's scratch, as `stand_schema` makes it.
fn prove(schema: &SchemaFile) -> Result<Vec<ProvenQuery>, SchemaRefusal> {
    let scratch = Sqlite::stand().expect("stands");
    prove_queries(&scratch.connection, schema)
}

fn refusal(queries: &str) -> SchemaRefusal {
    prove(&schema_with(queries)).expect_err("the query does not prove")
}

fn refused_named(queries: &str, name: &str) {
    match refusal(queries) {
        SchemaRefusal::Query {
            name: refused,
            fault,
        } => {
            assert_eq!(refused, name, "{fault}");
        }
        other => panic!("{other:?}"),
    }
}

/// **A named query that does not prove refuses**, per `weaver-state-Spec`
/// section 5: one that does not prepare, one holding no statement, one that
/// writes and answers columns, one naming a
/// parameter it does not declare, one holding an anonymous `?`, and one
/// holding `@key` for its declared `key`, each answering `query-refused:
/// <name>`. Perturbations: strip the prefix before comparing the names and
/// the `@key` query stands; pass over a parameter that has no name and the
/// `?` query stands; allow `SQLITE_DELETE` and drop the readonly check and
/// the writing query stands, either lifted alone leaving it refused; drop
/// the check for no statement and the comment stands.
#[test]
fn a_named_query_that_does_not_prove_refuses() {
    refused_named(
        "[[query]]\nname = \"broken\"\nsql = \"SELECT nothing FROM nowhere\"",
        "broken",
    );
    refused_named(
        "[[query]]\nname = \"writes\"\nsql = \"DELETE FROM things RETURNING name\"",
        "writes",
    );
    refused_named("[[query]]\nname = \"none\"\nsql = \"-- nothing\"", "none");
    refused_named(
        "[[query]]\nname = \"undeclared\"\nsql = \"SELECT name FROM things WHERE name = :who\"",
        "undeclared",
    );
    refused_named(
        "[[query]]\nname = \"anonymous\"\nsql = \"SELECT name FROM things WHERE name = ?\"",
        "anonymous",
    );
    refused_named(
        "[[query]]\nname = \"at\"\nsql = \"SELECT name FROM things WHERE name = @key\"\n\
         parameters = [{ name = \"key\", type = \"text\" }]",
        "at",
    );
    assert_eq!(
        refusal("[[query]]\nname = \"writes\"\nsql = \"DELETE FROM things\"").reason(),
        "query-refused: writes"
    );
}

/// **The proof admits only a `SELECT`**: an `ATTACH`, a `BEGIN`, an
/// `EXPLAIN` of a `SELECT` that proves alone and a `PRAGMA` that only reads,
/// each of which the engine reports read-only, are each refused.
/// Perturbations: an authorizer that also allows `SQLITE_ATTACH`,
/// `SQLITE_TRANSACTION` or `SQLITE_PRAGMA` and that query alone stands; drop
/// the `EXPLAIN` check and the `EXPLAIN` stands.
#[test]
fn the_proof_admits_only_a_select() {
    for (name, sql) in [
        ("attach", "ATTACH ':memory:' AS other"),
        ("begin", "BEGIN"),
        ("explain", "EXPLAIN SELECT name FROM things"),
        ("pragma", "PRAGMA user_version"),
    ] {
        refused_named(
            &format!("[[query]]\nname = \"{name}\"\nsql = \"{sql}\""),
            name,
        );
    }
    prove(&schema_with(
        "[[query]]\nname = \"alone\"\nsql = \"SELECT name FROM things\"",
    ))
    .expect("the SELECT the EXPLAIN wraps proves alone");
}

/// **The proof admits what a `SELECT` may hold**: a recursive common table
/// expression over a declared table, and a declared `json` column read
/// through `json_each`. Perturbations: deny `SQLITE_RECURSIVE` and the
/// recursive query is refused while the `json_each` one proves; allow reads
/// of the declared tables alone and the `json_each` query is refused.
#[test]
fn the_proof_admits_what_a_select_may_hold() {
    let proven = prove(&schema_with(
        "[[query]]\nname = \"walk\"\nsql = \"WITH RECURSIVE up(id) AS (SELECT :start UNION SELECT tree.parent FROM tree JOIN up ON tree.id = up.id WHERE tree.parent IS NOT NULL) SELECT id FROM up\"\n\
         parameters = [{ name = \"start\", type = \"integer\" }]\n\
         [[query]]\nname = \"each\"\nsql = \"SELECT j.value FROM things, json_each(things.body) AS j WHERE things.name = :name\"\n\
         parameters = [{ name = \"name\", type = \"text\" }]",
    ))
    .expect("both prove");
    assert_eq!(proven.len(), 2);
    assert_eq!(proven[0].parameters, vec![":start".to_string()]);
}

/// **The read allowed by name closes the `pragma_*` tables and the store's
/// own**: `SELECT name FROM pragma_table_info('event')` and, apart, `SELECT
/// key FROM field` are each refused. Perturbations: allow a read of any
/// table and both stand; also allow the store's own tables and `SELECT key
/// FROM field` stands while the `pragma_*` query is still refused.
#[test]
fn the_read_allowed_by_name_closes_the_pragma_tables_and_the_stores_own() {
    refused_named(
        "[[query]]\nname = \"pragma\"\nsql = \"SELECT name FROM pragma_table_info('event')\"",
        "pragma",
    );
    refused_named(
        "[[query]]\nname = \"field\"\nsql = \"SELECT key FROM field\"",
        "field",
    );
}

/// **Each result column's origin is found at the proof**, and a declared
/// table's `json` column read as it is is marked, so the `query` ask splices
/// its values raw. Perturbation: mark no column and the `body` column is
/// not marked.
#[test]
fn a_json_columns_origin_is_marked_at_the_proof() {
    let proven = prove(&schema_with(
        "[[query]]\nname = \"both\"\nsql = \"SELECT name, body FROM things WHERE name = :name\"\n\
         parameters = [{ name = \"name\", type = \"text\" }]",
    ))
    .expect("proves");
    assert_eq!(proven[0].json_columns, vec![false, true]);
}

/// **A schema whose query does not prove stands nothing**: the store proves
/// before it stands a table, so the refused schema's tables are absent.
/// Perturbation: stand the tables before the proof and `things` stands.
#[test]
fn a_schema_whose_query_does_not_prove_stands_nothing() {
    let mut store = Sqlite::stand().expect("stands");
    let refused = store.stand_schema(&schema_with(
        "[[query]]\nname = \"writes\"\nsql = \"DELETE FROM things\"",
    ));
    assert!(
        matches!(refused, Err(SchemaRefusal::Query { .. })),
        "{refused:?}"
    );
    assert!(!store.schema().expect("reads").contains("table things"));
}

/// **A transaction that does not open is the store's fault**: with the live
/// connection already inside a transaction, the tables' transaction cannot
/// open, and `stand_schema` answers `SchemaRefusal::Store`, never a table or
/// a query refusal with no name. Perturbation: answer it as
/// `SchemaRefusal::Table` and this fails.
#[test]
fn a_transaction_that_does_not_open_is_the_stores_fault() {
    let mut store = Sqlite::stand().expect("stands");
    store.connection.execute_batch("BEGIN").expect("begins");
    let refused = store.stand_schema(&schema_with(""));
    assert!(
        matches!(refused, Err(crate::store::SchemaRefusal::Store { ref fault }) if fault.contains("does not open")),
        "{refused:?}"
    );
}

/// **A store that fails while a table stands is the store's fault**: with the
/// live store's pages capped at what it holds, the proof on the scratch
/// passes and the first declared table cannot take a page on the live
/// connection, and `stand_schema` answers `SchemaRefusal::Store`, not the
/// table's refusal, and stands nothing. Perturbation: answer every error
/// from `CREATE TABLE` as the table's refusal and this fails.
#[test]
fn a_store_that_fails_under_a_table_is_the_stores_fault() {
    let mut store = Sqlite::stand().expect("stands");
    let pages: i64 = store
        .connection
        .query_row("PRAGMA page_count", [], |row| row.get(0))
        .expect("counts");
    store
        .connection
        .query_row(&format!("PRAGMA max_page_count = {pages}"), [], |_| Ok(()))
        .expect("caps");
    let refused = store.stand_schema(&schema_with(""));
    assert!(
        matches!(refused, Err(crate::store::SchemaRefusal::Store { ref fault }) if fault.contains("full")),
        "{refused:?}"
    );
    let tables: i64 = store
        .connection
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name IN ('things', 'tree')",
            [],
            |row| row.get(0),
        )
        .expect("counts");
    assert_eq!(tables, 0, "nothing stands");
}

/// **A key of two columns stands as `PRIMARY KEY ("<a>", "<b>")`** in the
/// order the file names them (`weaver-state-Spec` section 3), so two rows
/// sharing one column but not the other both land, and a row repeating both
/// is refused with its landing rolled back. Perturbation: stand the key on
/// the first column alone and the second row is refused.
#[test]
fn a_key_of_two_columns_stands_in_the_files_order() {
    let schema = weaver_types::parse_schema(
        br#"
[[table]]
name = "pairs"
key = ["verb", "noun_kind"]

[[table.column]]
name = "noun_kind"
type = "text"
required = true

[[table.column]]
name = "verb"
type = "text"
required = true
"#,
    )
    .expect("the schema parses");
    let mut store = Sqlite::stand().expect("stands");
    store.stand_schema(&schema).expect("the schema stands");
    let sql: String = store
        .connection
        .query_row(
            "SELECT sql FROM sqlite_master WHERE name = 'pairs'",
            [],
            |row| row.get(0),
        )
        .expect("the table stands");
    assert_eq!(
        sql,
        "CREATE TABLE \"pairs\" (\"noun_kind\" TEXT NOT NULL, \"verb\" TEXT NOT NULL, \
         PRIMARY KEY (\"verb\", \"noun_kind\")) STRICT"
    );
    store
        .land(&install_write(
            "r-1",
            1,
            "pairs",
            r#"[{"verb":"read","noun_kind":"file"},{"verb":"read","noun_kind":"log"}]"#,
        ))
        .expect("two rows sharing one key column land");
    assert_eq!(count(&store, "pairs"), 2);
    let refused = store.land(&install_write(
        "r-1",
        2,
        "pairs",
        r#"[{"verb":"read","noun_kind":"file"}]"#,
    ));
    assert!(
        matches!(refused, Err(CustodyFault::LandingRefused(_))),
        "{refused:?}"
    );
    assert_eq!(count(&store, "pairs"), 2);
}

mod appends;

mod docs_lookup;

/// **A named query reads the store's history, and no other store table**, on
/// the operator's ruling of 2026-12-16 at 18:43 UTC (`weaver-state-Spec`
/// section 3): a read of `turn`, `event`, `message` or `part` proves, a read
/// of `field`, `measurement` or `series` is refused, and only the read of
/// `part` is recorded for the mark. Perturbations: leave any of the four out
/// of `HISTORY_TABLES` and its query is refused; admit every store table and
/// `measurement` proves; record no read of `part` and its flag is false.
#[test]
fn a_named_query_reads_the_history_and_no_other_store_table() {
    let proven = prove(&schema_with(
        "[[query]]\nname = \"turns\"\nsql = \"SELECT run, turn, conversation FROM turn\"\n\
         [[query]]\nname = \"events\"\nsql = \"SELECT session, kind FROM event\"\n\
         [[query]]\nname = \"messages\"\nsql = \"SELECT role FROM message\"\n\
         [[query]]\nname = \"parts\"\nsql = \"SELECT text FROM part\"",
    ))
    .expect("the history proves");
    let flags: Vec<(&str, bool)> = proven
        .iter()
        .map(|query| (query.name.as_str(), query.reads_part))
        .collect();
    assert_eq!(
        flags,
        [
            ("turns", false),
            ("events", false),
            ("messages", false),
            ("parts", true)
        ]
    );
    for table in ["measurement", "series"] {
        refused_named(
            &format!("[[query]]\nname = \"{table}\"\nsql = \"SELECT event_id FROM {table}\""),
            table,
        );
    }
}

/// **A query that reads `part` is marked `external`** whatever else it reads
/// (`weaver-state-Spec` section 4), and one that reads only `turn` carries no
/// mark. Perturbation: drop the `part` branch from `mark` and the first
/// answers no mark.
#[test]
fn a_query_reading_part_is_marked_external() {
    let store = stood(
        "[[query]]\nname = \"spoken\"\n\
         sql = \"SELECT p.text FROM part p JOIN turn t ON t.event_id = p.event_id\"\n\
         [[query]]\nname = \"turns\"\nsql = \"SELECT run, turn FROM turn\"",
    );
    assert_eq!(store.mark("spoken"), Some("external"));
    assert_eq!(store.mark("turns"), None);
}

mod templates;

mod image;

mod query;

mod remember;

mod find;

mod lines;

mod exchange;

mod rows;

mod search;

mod access;

mod writes;
