//! **A table's `access`, held by the store** (`weaver-state-Spec` sections 3
//! and 4): no query names a hidden table by any way in, each write proves on
//! its own table alone and reaches one row, the member refuses again what the
//! parse refuses, and `read` answers no installed table. Each mark is watched
//! by itself.

use super::*;
use crate::store::{Election, QUERY_TIME_BOUND, QueryAnswer};
use weaver_types::TableAccess;

/// `secret` hidden and `secret_notes` open beside it, whose name only begins
/// like it, `plain` read only, and `library` with a search index.
const FILE: &str = r#"
[[table]]
name = "secret"
key = "id"
access = "hidden"
column = [
  { name = "id", type = "integer", required = true },
  { name = "rule", type = "text", required = true },
]

[[table]]
name = "secret_notes"
key = ["place", "name"]
access = "open"
column = [
  { name = "place", type = "text", required = true },
  { name = "name", type = "text", required = true },
  { name = "amount", type = "integer", required = false },
  { name = "turn", type = "text", required = true },
  { name = "at", type = "text", required = true },
  { name = "origin", type = "text", required = true },
]

[[table]]
name = "twin"
key = ["place", "name"]
access = "open"
column = [
  { name = "place", type = "text", required = true },
  { name = "name", type = "text", required = true },
  { name = "amount", type = "integer", required = false },
]

[[table]]
name = "plain"
key = "id"
access = "read"
column = [
  { name = "id", type = "integer", required = true },
  { name = "rule", type = "text", required = true },
]

[[table]]
name = "library"
key = "id"
access = "read"
column = [
  { name = "id", type = "integer", required = true },
  { name = "body", type = "text", required = true },
]
[table.search]
name = "library_search"
columns = ["body"]

[[write]]
name = "add_one"
does = "add"
table = "secret_notes"
takes = ["place", "name", "amount"]

[[write]]
name = "change_one"
does = "change"
table = "secret_notes"
takes = ["place", "name", "amount"]

[[write]]
name = "remove_one"
does = "remove"
table = "secret_notes"
takes = ["place", "name"]
"#;

fn laid(more: &str) -> SchemaFile {
    weaver_types::parse_schema(format!("{FILE}\n{more}").as_bytes()).expect("the schema parses")
}

fn query(sql: &str) -> String {
    format!("[[query]]\nname = \"asked\"\nsql = \"{sql}\"\n")
}

fn stands(schema: &SchemaFile) -> Result<Sqlite, SchemaRefusal> {
    let mut store = Sqlite::stand().expect("stands");
    store.stand_schema(schema).map(|()| store)
}

/// The same schema with one table's mark changed after its parse, as a file
/// the parse never judged would reach the member.
fn marked(mut schema: SchemaFile, name: &str, access: TableAccess) -> SchemaFile {
    let table = schema.table.iter_mut().find(|t| t.name == name);
    table.expect("the table is declared").access = Some(access);
    schema
}

/// Every way a statement can name a table: alone, in other letters, quoted,
/// with its schema's name, joined, in a subquery, in a later arm, in a common
/// table expression, counted with no column, and as the test of another row.
const WAYS: [&str; 11] = [
    "SELECT rule FROM TABLE",
    "SELECT rule FROM UPPER",
    "SELECT rule FROM [TABLE]",
    "SELECT rule FROM main.TABLE",
    "SELECT p.rule FROM plain p JOIN TABLE s ON s.id = p.id",
    "SELECT (SELECT max(rule) FROM TABLE) AS r FROM plain",
    "SELECT rule FROM plain UNION ALL SELECT rule FROM TABLE",
    "WITH s AS (SELECT rule FROM TABLE) SELECT rule FROM s",
    "SELECT count(*) AS n FROM TABLE",
    "SELECT rule FROM plain WHERE EXISTS (SELECT 1 FROM TABLE)",
    "SELECT rule FROM plain ORDER BY (SELECT count(*) FROM TABLE)",
];

fn way(statement: &str, table: &str) -> String {
    statement
        .replace("TABLE", table)
        .replace("UPPER", &table.to_uppercase())
}

/// Perturbation: leave the hidden table in what a query may read.
#[test]
fn no_query_names_a_hidden_table_by_any_way_in() {
    for statement in WAYS {
        let refused = stands(&laid(&query(&way(statement, "secret"))));
        match refused.map(|_| ()) {
            Err(SchemaRefusal::Query { name, fault }) => {
                assert_eq!(name, "asked");
                assert!(fault.contains("denies"), "{statement}: {fault}");
            }
            other => panic!("{statement}: {other:?}"),
        }
        // The same statement over a table that is read stands, so the mark
        // alone is what refuses it.
        stands(&laid(&query(&way(statement, "plain"))))
            .map(|_| ())
            .unwrap_or_else(|e| panic!("{statement}: {e:?}"));
    }
    let near = query("SELECT name, origin FROM secret_notes");
    stands(&laid(&near))
        .map(|_| ())
        .expect("a name alike is another table");
}

/// A table of one column is named by `IN` alone, with no `FROM`.
#[test]
fn a_hidden_table_is_not_named_after_in() {
    let lone = |word: &str| {
        let table = format!(
            "[[table]]\nname = \"lone\"\nkey = \"id\"\naccess = \"{word}\"\ncolumn = [{{ name = \"id\", type = \"integer\", required = true }}]\n"
        );
        let asked = query("SELECT rule FROM plain WHERE id IN lone");
        stands(&laid(&format!("{table}{asked}"))).map(|_| ())
    };
    assert_eq!(lone("read"), Ok(()));
    assert!(matches!(lone("hidden"), Err(SchemaRefusal::Query { .. })));
}

/// A hidden table's search index is hidden with it, its shadow tables too.
#[test]
fn a_hidden_tables_search_index_is_hidden_with_it() {
    let hidden =
        |sql: &str| stands(&marked(laid(&query(sql)), "library", TableAccess::Hidden)).map(|_| ());
    let sql = "SELECT body FROM library_search WHERE library_search MATCH 'a'";
    stands(&laid(&query(sql)))
        .map(|_| ())
        .expect("read, it is searched");
    assert!(matches!(hidden(sql), Err(SchemaRefusal::Query { .. })));
    let shadow = "SELECT count(*) AS n FROM library_search_content";
    assert!(matches!(hidden(shadow), Err(SchemaRefusal::Query { .. })));
    let schema = marked(laid(""), "library", TableAccess::Hidden);
    assert!(super::super::search::module_tables(&schema).is_empty());
}

/// **The run holds it again**: a statement that was proved before the mark
/// changed is refused when it runs, so the lock rests on no one check.
#[test]
fn a_run_refuses_what_a_proof_let_through() {
    let mut store = stands(&laid(&query("SELECT rule FROM plain"))).expect("stands");
    let ask = |store: &Sqlite| {
        store
            .query("asked", &[], std::time::Instant::now() + QUERY_TIME_BOUND)
            .expect("the store answers")
    };
    assert!(matches!(ask(&store), QueryAnswer::Answered(_)));
    store.readable = super::super::Readable::of(&marked(laid(""), "plain", TableAccess::Hidden));
    assert!(!matches!(ask(&store), QueryAnswer::Answered(_)));
}

/// Every prepared write proves, its statement the member's own, and the
/// member refuses again a write its table's mark does not take.
#[test]
fn a_write_proves_on_its_own_table_and_inside_its_mark() {
    let store = stands(&laid("")).expect("stands");
    let sql: Vec<&str> = store.writes().iter().map(|w| w.sql.as_str()).collect();
    assert_eq!(
        sql,
        [
            r#"INSERT INTO "secret_notes" ("place", "name", "amount", "turn", "at", "origin") VALUES (:place, :name, :amount, :turn, :at, :origin)"#,
            r#"UPDATE "secret_notes" SET "amount" = :amount, "turn" = :turn, "at" = :at, "origin" = :origin WHERE "place" = :place AND "name" = :name"#,
            r#"DELETE FROM "secret_notes" WHERE "place" = :place AND "name" = :name"#,
        ]
    );
    for (access, first) in [
        (TableAccess::Adds, "change_one"),
        (TableAccess::Read, "add_one"),
        (TableAccess::Hidden, "add_one"),
    ] {
        match stands(&marked(laid(""), "secret_notes", access)).map(|_| ()) {
            Err(refusal @ SchemaRefusal::Write { .. }) => {
                assert_eq!(refusal.reason(), format!("write-refused: {first}"));
            }
            other => panic!("{access:?}: {other:?}"),
        }
    }
    let mut elsewhere = laid("");
    elsewhere.write[2].table = "plain".into();
    assert!(matches!(
        stands(&elsewhere).map(|_| ()),
        Err(SchemaRefusal::Write { .. })
    ));
}

/// The proof itself allows one action on one table: each statement is refused
/// under another write's leave, and so is one that reaches a second table.
#[test]
fn a_writes_proof_admits_its_one_action() {
    let schema = laid("");
    let scratch = Sqlite::stand().expect("stands").connection;
    super::super::stand_tables(&scratch, &schema).expect("the tables stand");
    let built: Vec<_> = schema
        .write
        .iter()
        .map(|w| super::super::write_statement(&schema, w).expect("built"))
        .collect();
    let proves = |leave: usize, sql: &str| {
        let leave = built[leave].clone();
        super::super::prove_statement(&scratch, sql, move |action| leave.admits(action)).is_ok()
    };
    for (leave, _) in built.iter().enumerate() {
        for (n, each) in built.iter().enumerate() {
            assert_eq!(proves(leave, &each.sql), leave == n, "{leave} over {n}");
        }
        for sql in [
            "DELETE FROM plain WHERE id = 1",
            "DELETE FROM plain",
            "DELETE FROM twin",
            "UPDATE twin SET amount = 1",
            "INSERT INTO twin (place) VALUES ('a')",
            "UPDATE secret_notes SET name = 'x' WHERE place = 'a' AND name = 'b'",
            "UPDATE secret_notes SET amount = (SELECT max(id) FROM secret) WHERE place = 'a'",
            "DELETE FROM secret_notes WHERE amount = 1",
            "INSERT INTO secret_notes (place) SELECT rule FROM secret",
        ] {
            assert!(!proves(leave, sql), "{leave}: {sql}");
        }
    }
}

/// A change and a remove reach the one row their key names, and an add meets
/// a row that is there already as a refusal.
#[test]
fn a_write_reaches_one_row() {
    let store = stands(&laid("")).expect("stands");
    let run = |n: usize, place: &str, name: &str, amount: i64| {
        let write = &store.writes()[n];
        let mut statement = store.connection.prepare(&write.sql).expect("prepares");
        for column in &write.columns {
            let index = statement
                .parameter_index(&format!(":{column}"))
                .expect("read")
                .expect("the statement binds it");
            match column.as_str() {
                "place" => statement.raw_bind_parameter(index, place),
                "name" => statement.raw_bind_parameter(index, name),
                "amount" => statement.raw_bind_parameter(index, amount),
                _ => statement.raw_bind_parameter(index, "operator"),
            }
            .expect("binds");
        }
        statement.raw_execute()
    };
    for name in ["lamp", "rope", "map"] {
        assert_eq!(run(0, "bag", name, 1), Ok(1));
    }
    assert!(run(0, "bag", "lamp", 5).is_err(), "it is there already");
    assert_eq!(run(1, "bag", "lamp", 2), Ok(1));
    assert_eq!(run(1, "bag", "sword", 2), Ok(0), "nothing is made");
    assert_eq!(run(2, "bag", "rope", 0), Ok(1));
    let left: Vec<(String, i64)> = store
        .connection
        .prepare("SELECT name, amount FROM secret_notes ORDER BY name")
        .and_then(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .expect("read");
    assert_eq!(left, [("lamp".to_string(), 2), ("map".to_string(), 1)]);
}

/// A query over a table a write names selects its `origin`, and its answer
/// carries the rows' mark.
#[test]
fn a_query_over_a_written_table_selects_its_origin() {
    let refused = stands(&laid(&query("SELECT name FROM secret_notes"))).map(|_| ());
    assert!(
        matches!(refused, Err(SchemaRefusal::Query { .. })),
        "{refused:?}"
    );
    let store = stands(&laid(&query("SELECT name, origin FROM secret_notes"))).expect("stands");
    let asked = store
        .proven()
        .iter()
        .find(|q| q.name == "asked")
        .expect("proved");
    assert_eq!(asked.reads_appended, ["secret_notes"]);
    // By a join the engine raises no read for, too.
    let joined = "SELECT p.name FROM (SELECT 'a' AS name) p JOIN secret_notes USING (name)";
    assert!(stands(&laid(&query(joined))).is_err());

    // Its rows mark the answer, as an append's do.
    let mut store = store;
    let row = r#"[{"place":"bag","name":"lamp","turn":"t","at":"now","origin":"operator"}]"#;
    store
        .land(&install_write("r-1", 1, "secret_notes", row))
        .expect("lands");
    let image = store.image().expect("an image");
    let mut next = stands(&laid(&query("SELECT name, origin FROM secret_notes"))).expect("stands");
    next.adopt(&image, &Election::default()).expect("adopted");
    assert_eq!(
        next.marks.get("secret_notes"),
        store.marks.get("secret_notes")
    );
    assert!(next.marks.contains_key("secret_notes"));
}

/// **A declared table is read by a query and by no key.** The run that
/// installs a table reads each write back; a later load, which adopts the save
/// point, finds nothing under the table's name or a part's, whatever its mark.
/// A key that is another name is answered as it was: other letters, a name
/// that begins alike, a number that is no part's. A loop's own write under any
/// key is its own. Perturbation: answer the restored writes.
#[test]
fn an_installed_table_is_read_by_no_key_in_a_later_load() {
    let schema = laid(&query("SELECT rule FROM plain"));
    let mut store = stands(&schema).expect("stands");
    let writes = [
        ("secret", r#"[{"id":1,"rule":"a"}]"#),
        ("secret.2", r#"[{"id":2,"rule":"b"}]"#),
        ("plain", r#"[{"id":1,"rule":"c"}]"#),
        ("secretive", r#""kept""#),
        ("SECRET", r#""louder""#),
        ("secret.02", r#""no part""#),
    ];
    for (n, (key, value)) in writes.iter().enumerate() {
        store
            .land(&install_write("r-1", n as i64 + 1, key, value))
            .expect("the write lands");
        let held = store.read("s-1", key).expect("reads").expect("its own run");
        assert_eq!(held.value, *value);
    }
    assert_eq!(count(&store, "secret"), 2);
    let image = store.image().expect("an image");

    let mut next = stands(&schema).expect("stands");
    next.adopt(&image, &Election::default()).expect("adopted");
    let read = |store: &Sqlite, key: &str| {
        store
            .read("s-1", key)
            .expect("reads")
            .map(|held| held.value)
    };
    for key in ["secret", "secret.2", "plain", "library", "secret_notes"] {
        assert_eq!(read(&next, key), None, "{key}");
    }
    for (key, value) in &writes[3..] {
        assert_eq!(read(&next, key).as_deref(), Some(*value), "{key}");
    }
    let mut own = install_write("r-2", 1, "secret", r#""mine""#);
    own.turn = Some("t-1".into());
    next.land(&own).expect("the loop's write lands");
    assert_eq!(read(&next, "secret").as_deref(), Some(r#""mine""#));
    assert_eq!(count(&next, "secret"), 2, "and changes no row of the table");

    // The load after it hides the install still and answers the loop's own.
    let image = next.image().expect("an image");
    let mut third = stands(&schema).expect("stands");
    third.adopt(&image, &Election::default()).expect("adopted");
    assert_eq!(read(&third, "secret").as_deref(), Some(r#""mine""#));
    assert_eq!(read(&third, "secret.2"), None);
}

/// **A join by `USING` or `NATURAL` is a way in too**, and one the engine
/// raises no read for: it never asks the authorizer of a column such a join
/// matches. Nor does a table named by a string. Perturbation: judge by the
/// authorizer alone.
#[test]
fn a_join_the_engine_raises_no_read_for_does_not_prove() {
    let mut through = Vec::new();
    for sql in [
        "SELECT p.rule FROM (SELECT 'a' AS rule) p JOIN secret USING (rule)",
        "SELECT p.rule FROM plain p JOIN secret USING (rule)",
        "SELECT p.rule FROM plain p NATURAL JOIN secret",
        "SELECT p.rule FROM plain p LEFT JOIN secret USING (rule)",
        "SELECT p.rule FROM plain p JOIN 'secret' USING (rule)",
        "SELECT p.key FROM (SELECT 'key' AS key) p JOIN field USING (key)",
        "SELECT DISTINCT p.key FROM (SELECT 'key' AS key) p LEFT JOIN field USING (key)",
        "SELECT p.name FROM (SELECT 'field' AS name) p JOIN sqlite_schema USING (name)",
        "SELECT p.id FROM (SELECT 1 AS id) p JOIN library_search_content USING (id)",
        "SELECT p.id FROM (SELECT 1 AS id) p JOIN library_search_docsize USING (id)",
        "SELECT p.name FROM (SELECT 'a' AS name) p JOIN dbstat USING (name)",
        "SELECT p.name FROM (SELECT 'a' AS name) p JOIN pragma_table_list USING (name)",
        "SELECT p.data_version FROM (SELECT 1 AS data_version) p JOIN pragma_data_version USING (data_version)",
        "SELECT p.n FROM (SELECT 1 AS n) p JOIN measurement ON 1 NATURAL JOIN series",
        "SELECT rtreecheck('secret') AS n",
    ] {
        if stands(&laid(&query(sql))).is_ok() {
            through.push(sql);
        }
    }
    assert!(through.is_empty(), "{through:#?}");
    let index = "SELECT p.body FROM (SELECT 'a' AS body) p JOIN library_search USING (body)";
    let hidden = marked(laid(&query(index)), "library", TableAccess::Hidden);
    assert!(stands(&hidden).is_err(), "a hidden index");
    for sql in [
        "SELECT p.rule FROM plain p JOIN plain q USING (rule)",
        "SELECT p.body FROM (SELECT 'a' AS body) p JOIN library USING (body)",
        " ;; SELECT rule FROM plain",
        "SELECT p.value FROM (SELECT 1 AS value) p JOIN json_each('[1]') USING (value)",
    ] {
        stands(&laid(&query(sql))).map(|_| ()).expect(sql);
    }
}

/// The member refuses again an append its table's mark does not take, as it
/// does a write, whatever the parse let through.
#[test]
fn the_member_refuses_an_append_past_its_mark() {
    let append = r#"
[[append]]
name = "note_it"
table = "secret_notes_2"
binding = [{ column = "origin", input = "origin" }]
"#;
    let table = r#"
[[table]]
name = "secret_notes_2"
key = "id"
access = "adds"
column = [
  { name = "id", type = "integer", required = true },
  { name = "origin", type = "text", required = true },
]
"#;
    let schema = laid(&format!("{table}{append}"));
    stands(&schema).map(|_| ()).expect("it takes rows");
    for access in [TableAccess::Read, TableAccess::Hidden] {
        let refused = stands(&marked(schema.clone(), "secret_notes_2", access)).map(|_| ());
        assert!(
            matches!(refused, Err(SchemaRefusal::Append { .. })),
            "{refused:?}"
        );
    }
}

/// The same for a rule.
#[test]
fn the_member_refuses_a_rule_past_its_mark() {
    let ruled = include_str!("../../../../../../weaver-types/tests/fixtures/schema-one-rule.toml");
    let schema = weaver_types::parse_schema(ruled.as_bytes()).expect("parses");
    let name = schema.rule[0].table.clone();
    stands(&schema).map(|_| ()).expect("it takes rows");
    for access in [TableAccess::Read, TableAccess::Hidden] {
        let refused = stands(&marked(schema.clone(), &name, access)).map(|_| ());
        assert!(
            matches!(refused, Err(SchemaRefusal::Rule { .. })),
            "{refused:?}"
        );
    }
}

/// **A hidden table named as one of the engine's own tables is hidden still**,
/// and a readable one so named is read. Perturbation: leave the engine's names
/// to the engine on the second store.
#[test]
fn a_table_named_as_the_engines_own_is_held_to_its_mark() {
    for name in ["dbstat", "pragma_table_info", "fts3tokenize"] {
        let table = format!(
            "\n[[table]]\nname = \"{name}\"\nkey = \"name\"\naccess = \"read\"\ncolumn = [{{ name = \"name\", type = \"text\", required = true }}]\n"
        );
        let sql = format!("SELECT p.name FROM (SELECT 'alpha' AS name) p JOIN {name} USING (name)");
        let schema = laid(&format!("{table}{}", query(&sql)));
        stands(&schema).map(|_| ()).expect(name);
        assert!(
            stands(&marked(schema, name, TableAccess::Hidden)).is_err(),
            "{name}"
        );
    }
}

/// **A query that reaches `part` by such a join alone is marked `external`**,
/// as every query over `part` is. Perturbation: judge the mark by the tables
/// the authorizer names.
#[test]
fn a_join_over_part_marks_the_answer_external() {
    let sql = "SELECT p.text FROM (SELECT 'a' AS text) p JOIN part USING (text)";
    let store = stands(&laid(&query(sql))).expect("stands");
    assert_eq!(store.mark("asked"), Some("external"));
}

/// The member refuses again what the parse refuses of a prepared write.
#[test]
fn the_member_judges_each_write_again() {
    let schema = laid("");
    for change in [
        |w: &mut weaver_types::NamedWrite| w.table = "field".into(),
        |w: &mut weaver_types::NamedWrite| w.table = "queries".into(),
        |w: &mut weaver_types::NamedWrite| w.table = "nowhere".into(),
        |w: &mut weaver_types::NamedWrite| w.takes.push(w.takes[0].clone()),
        |w: &mut weaver_types::NamedWrite| w.takes.push("origin".into()),
        |w: &mut weaver_types::NamedWrite| w.takes.push("nothing".into()),
    ] {
        let mut schema = schema.clone();
        change(&mut schema.write[0]);
        let refused = stands(&schema).map(|_| ());
        assert!(
            matches!(refused, Err(SchemaRefusal::Write { .. })),
            "{refused:?}"
        );
    }
}
