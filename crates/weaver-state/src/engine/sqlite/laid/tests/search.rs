//! **A declared table's search index**, per `weaver-state-Spec` sections 3,
//! 4 and 5: it stands with its table, Install state's rows are found through
//! it, the proof admits it by name and no shadow table, a run admits what the
//! engine's FTS5 module itself asks and nothing wider, a `MATCH` expression
//! the module cannot read answers `engine`, and an adoption rebuilds it. Each
//! is watched under the example `weaver-types-Spec` section 2.1 writes.

use std::time::Instant;

use rusqlite::hooks::AuthAction;
use weaver_types::write_grammar::Strict;

use super::super::search::rebuild;
use super::*;
use crate::store::{Election, ProvenQuery, QUERY_ANSWER_BOUND, QUERY_TIME_BOUND, QueryAnswer};

/// The Spec's example as the floor's fixture holds it: the table `docs`, its
/// index `docs_search` over `title` and `body`, and the query `find_docs`.
const EXAMPLE: &str =
    include_str!("../../../../../../weaver-types/tests/fixtures/schema-search-example.toml");

/// Laid queries the instruments add beside `find_docs`.
const QUERIES: &str = r#"
[[query]]
name = "titles"
sql = "SELECT title FROM docs_search WHERE docs_search MATCH :q"
parameters = [{ name = "q", type = "text" }]

[[query]]
name = "passages"
sql = "SELECT highlight(docs_search, 1, '[', ']') AS p FROM docs_search WHERE docs_search MATCH :q ORDER BY rowid"
parameters = [{ name = "q", type = "text" }]

[[query]]
name = "ranks"
sql = "SELECT rank FROM docs_search WHERE docs_search MATCH :q"
parameters = [{ name = "q", type = "text" }]
"#;

fn example(queries: &str) -> SchemaFile {
    weaver_types::parse_schema(format!("{EXAMPLE}\n{queries}").as_bytes())
        .expect("the schema parses")
}

fn searched() -> Sqlite {
    let mut store = Sqlite::stand().expect("stands");
    store
        .stand_schema(&example(QUERIES))
        .expect("the schema stands");
    store
}

/// One part of `docs` as Install state lands it: each `(id, title, body)` a
/// row.
fn part(sequence: i64, key: &str, rows: &[(i64, &str, &str)]) -> Distillate {
    let spelled: Vec<String> = rows
        .iter()
        .map(|(id, title, body)| {
            format!(
                "{{\"id\":{id},\"title\":{},\"body\":{}}}",
                quoted(title),
                quoted(body)
            )
        })
        .collect();
    install_write("r-1", sequence, key, &format!("[{}]", spelled.join(",")))
}

const LIBRARY: [(i64, &str, &str); 3] = [
    (
        1,
        "os.path",
        "Join one or more path components. The path separator follows the platform.",
    ),
    (
        2,
        "re",
        "Regular expression operations: match a pattern against a string.",
    ),
    (
        3,
        "pathlib",
        "Object-oriented filesystem paths, one class for each platform.",
    ),
];

/// The library's three rows landed as one Install state part.
fn library() -> Sqlite {
    let mut store = searched();
    store
        .land(&part(1, "docs", &LIBRARY))
        .expect("the rows land");
    store
}

fn ask(store: &Sqlite, name: &str, q: &str) -> QueryAnswer {
    store
        .query(
            name,
            &[("q".to_string(), Strict::Str(q.to_string()))],
            Instant::now() + QUERY_TIME_BOUND,
        )
        .expect("the store answers")
}

/// An answer's rows, each row's values as strings.
fn rows(store: &Sqlite, name: &str, q: &str) -> Vec<Vec<String>> {
    let answer = match ask(store, name, q) {
        QueryAnswer::Answered(value) => value,
        refused => panic!("{name} refused {q:?}: {refused:?}"),
    };
    let value: serde_json::Value = serde_json::from_str(&answer).expect("the answer parses");
    value["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| {
            row.as_array()
                .expect("a row")
                .iter()
                .map(|v| v.as_str().expect("a string").to_string())
                .collect()
        })
        .collect()
}

/// A statement handed to the run that never proved, answering one column.
fn unproven(sql: &str) -> ProvenQuery {
    ProvenQuery {
        name: "unproven".into(),
        sql: sql.into(),
        parameters: Vec::new(),
        types: Vec::new(),
        json_columns: vec![false],
        reads_appended: Vec::new(),
        reads_part: false,
        most_rows: None,
        frame: None,
    }
}

fn run(store: &Sqlite, sql: &str) -> QueryAnswer {
    run_query(
        &store.connection,
        &store.readable,
        &unproven(sql),
        &[],
        Instant::now() + QUERY_TIME_BOUND,
    )
    .expect("the store answers")
}

/// The module's special commands, each an `INSERT` naming the index's hidden
/// column of its own name.
const COMMANDS: [&str; 14] = [
    "INSERT INTO docs_search (docs_search) VALUES ('delete-all')",
    "INSERT INTO docs_search (docs_search) VALUES ('rebuild')",
    "INSERT INTO docs_search (docs_search) VALUES ('optimize')",
    "INSERT INTO docs_search (docs_search) VALUES ('integrity-check')",
    "INSERT INTO docs_search (docs_search, rank) VALUES ('merge', 500)",
    "INSERT INTO docs_search (docs_search, rank) VALUES ('automerge', 8)",
    "INSERT INTO docs_search (docs_search, rank) VALUES ('crisismerge', 16)",
    "INSERT INTO docs_search (docs_search, rank) VALUES ('usermerge', 4)",
    "INSERT INTO docs_search (docs_search, rank) VALUES ('pgsz', 4072)",
    "INSERT INTO docs_search (docs_search, rank) VALUES ('hashsize', 1048576)",
    "INSERT INTO docs_search (docs_search, rank) VALUES ('secure-delete', 1)",
    "INSERT INTO docs_search (docs_search, rank) VALUES ('deletemerge', 10)",
    "INSERT INTO docs_search (docs_search, rank) VALUES ('rank', 'bm25(10.0, 5.0)')",
    "INSERT INTO docs_search (docs_search, rowid, title, body) VALUES ('delete', 1, 'os.path', 'x')",
];

/// **FTS5 is in the engine the member links**, per `weaver-state-Spec`
/// section 3: the engine's own compile options name it. A build that leaves
/// it out fails here and stands no index.
#[test]
fn the_engine_is_built_with_fts5() {
    let store = Sqlite::stand().expect("stands");
    let mut statement = store
        .connection
        .prepare("PRAGMA compile_options")
        .expect("prepares");
    let options: Vec<String> = statement
        .query_map([], |row| row.get(0))
        .expect("queries")
        .collect::<Result<_, _>>()
        .expect("reads");
    assert!(
        options.iter().any(|option| option == "ENABLE_FTS5"),
        "{options:?}"
    );
}

/// **A table's search index stands with its table**, per `weaver-state-Spec`
/// section 3: the FTS5 table over the table's rows by its key, the engine's
/// four shadow tables, and the three triggers, each as the Spec spells it.
/// Perturbation: spell the index without `content` and the text differs, and
/// a fifth shadow table stands.
#[test]
fn a_search_index_stands_with_its_table() {
    let store = searched();
    let mut statement = store
        .connection
        .prepare(
            "SELECT type, name, sql FROM sqlite_master WHERE name LIKE 'docs_search%' \
             ORDER BY type, name",
        )
        .expect("prepares");
    let catalog: Vec<(String, String, String)> = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("queries")
        .collect::<Result<_, _>>()
        .expect("reads");
    let names: Vec<(&str, &str)> = catalog
        .iter()
        .map(|(kind, name, _)| (kind.as_str(), name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("table", "docs_search"),
            ("table", "docs_search_config"),
            ("table", "docs_search_data"),
            ("table", "docs_search_docsize"),
            ("table", "docs_search_idx"),
            ("trigger", "docs_search_ad"),
            ("trigger", "docs_search_ai"),
            ("trigger", "docs_search_au"),
        ]
    );
    let sql = |name: &str| -> &str {
        catalog
            .iter()
            .find(|(_, each, _)| each == name)
            .map(|(_, _, sql)| sql.as_str())
            .expect("stands")
    };
    assert_eq!(
        sql("docs_search"),
        "CREATE VIRTUAL TABLE \"docs_search\" USING fts5(\"title\", \"body\", \
         content = \"docs\", content_rowid = \"id\", tokenize = 'unicode61')"
    );
    assert_eq!(
        sql("docs_search_ai"),
        "CREATE TRIGGER \"docs_search_ai\" AFTER INSERT ON \"docs\" BEGIN \
         INSERT INTO \"docs_search\" (rowid, \"title\", \"body\") \
         VALUES (new.\"id\", new.\"title\", new.\"body\"); END"
    );
    assert_eq!(
        sql("docs_search_ad"),
        "CREATE TRIGGER \"docs_search_ad\" AFTER DELETE ON \"docs\" BEGIN \
         INSERT INTO \"docs_search\" (\"docs_search\", rowid, \"title\", \"body\") \
         VALUES ('delete', old.\"id\", old.\"title\", old.\"body\"); END"
    );
    assert_eq!(
        sql("docs_search_au"),
        "CREATE TRIGGER \"docs_search_au\" AFTER UPDATE ON \"docs\" BEGIN \
         INSERT INTO \"docs_search\" (\"docs_search\", rowid, \"title\", \"body\") \
         VALUES ('delete', old.\"id\", old.\"title\", old.\"body\"); \
         INSERT INTO \"docs_search\" (rowid, \"title\", \"body\") \
         VALUES (new.\"id\", new.\"title\", new.\"body\"); END"
    );
    let schema = store.schema().expect("reads");
    for entry in ["table docs_search\n", "trigger docs_search_ai\n"] {
        assert!(schema.contains(entry), "the catalog names {entry:?}");
    }
}

/// **As the backstop to the parse, an index whose table's key is not one
/// `integer` column refuses the schema**, naming the table, and nothing
/// stands. Perturbation: take the key's first column whatever the key is, and
/// the schema stands.
#[test]
fn an_index_over_a_table_not_keyed_by_one_integer_refuses() {
    let mut schema = example("");
    schema.table[0].key = weaver_types::TableKey::Two(["id".into(), "title".into()]);
    let mut store = Sqlite::stand().expect("stands");
    match store.stand_schema(&schema) {
        Err(SchemaRefusal::Table { name, .. }) => assert_eq!(name, "docs"),
        other => panic!("{other:?}"),
    }
    assert!(!store.schema().expect("reads").contains("docs"));
}

/// **Install state's rows are found by a search**, per `weaver-state-Spec`
/// sections 3 and 4: the example's query answers each passage a word is in,
/// the better match first, the word marked. Perturbation: leave the insert
/// trigger out, and no row is found.
#[test]
fn install_states_rows_are_found_by_a_search() {
    let store = library();
    assert_eq!(
        rows(&store, "find_docs", "path"),
        [[
            "os.path",
            "Join one or more [path] components. The [path] separator follows the platform."
        ]]
    );
    assert_eq!(
        rows(&store, "find_docs", "platform"),
        [
            [
                "pathlib",
                "Object-oriented filesystem paths, one class for each [platform]."
            ],
            [
                "os.path",
                "Join one or more path components. The path separator follows the [platform]."
            ],
        ]
    );
    // The module's own query language, over the one index: a column filter,
    // a phrase and a prefix.
    assert_eq!(rows(&store, "titles", "title: pathlib"), [["pathlib"]]);
    assert_eq!(rows(&store, "titles", "\"regular expression\""), [["re"]]);
    assert_eq!(rows(&store, "titles", "path*"), [["os.path"], ["pathlib"]]);
    assert_eq!(
        store.mark("find_docs"),
        None,
        "the rows are Install state's"
    );
}

/// **A row and its terms land in one transaction or not at all**, per
/// `weaver-state-Spec` section 3: a part whose second row the table refuses
/// rolls back whole, and its first row's words are found by no search.
/// Perturbation: commit each row of a part as it lands, and the first row
/// and its terms stand.
#[test]
fn a_part_the_table_refuses_leaves_no_term() {
    let mut store = searched();
    let refused = store.land(&install_write(
        "r-1",
        1,
        "docs",
        r#"[{"id":1,"title":"os.path","body":"Join path components."},{"id":2,"title":"re"}]"#,
    ));
    assert!(
        matches!(refused, Err(CustodyFault::LandingRefused(_))),
        "{refused:?}"
    );
    assert_eq!(count(&store, "docs"), 0);
    assert_eq!(rows(&store, "titles", "path"), Vec::<Vec<String>>::new());
}

/// **The index is a function of its table's rows under every write**, per
/// `weaver-state-Spec` section 3: a deleted row is found no longer, and an
/// updated row under its new text alone. Perturbations: leave the delete
/// trigger out, and the search for the deleted row's word fails on the row
/// the index still names; leave the update trigger out, and the old word
/// still finds the row.
#[test]
fn a_deleted_row_is_found_no_longer_and_an_updated_row_under_its_new_text() {
    let store = library();
    store
        .connection
        .execute("DELETE FROM docs WHERE id = 2", [])
        .expect("deletes");
    assert_eq!(rows(&store, "titles", "regular"), Vec::<Vec<String>>::new());
    store
        .connection
        .execute(
            "UPDATE docs SET body = 'Pure and concrete classes.' WHERE id = 3",
            [],
        )
        .expect("updates");
    assert_eq!(
        rows(&store, "titles", "filesystem"),
        Vec::<Vec<String>>::new()
    );
    assert_eq!(rows(&store, "titles", "concrete"), [["pathlib"]]);
    assert_eq!(rows(&store, "titles", "path*"), [["os.path"], ["pathlib"]]);
}

/// **The proof admits a read of an index by its name, and of no shadow
/// table**, per `weaver-state-Spec` section 3: the example's queries prove,
/// and a laid query reading a shadow table, `PRAGMA data_version` laid as a
/// query, and each special command, refuse the schema. Perturbations: admit
/// the module's tables at the proof, and the first stands; admit the pragma
/// at the proof, and the second stands.
#[test]
fn the_proof_admits_an_index_by_name_and_no_shadow_table() {
    assert_eq!(
        prove(&example(QUERIES)).expect("the example proves").len(),
        4
    );
    let laid = |sql: &str| example(&format!("[[query]]\nname = \"laid\"\nsql = \"{sql}\""));
    let denied = |sql: &str| match prove(&laid(sql)) {
        Err(SchemaRefusal::Query { name, fault }) => {
            assert_eq!(name, "laid");
            assert!(fault.contains("the proof denies"), "{sql}: {fault}");
        }
        other => panic!("{sql}: {other:?}"),
    };
    for suffix in super::super::search::MODULE_TABLES {
        denied(&format!("SELECT count(*) FROM docs_search{suffix}"));
    }
    denied("PRAGMA data_version");
    denied("SELECT data_version FROM pragma_data_version");
    for command in COMMANDS {
        denied(command);
    }
}

/// **A run admits what the module itself asks and nothing wider**, per
/// `weaver-state-Spec` section 4, judged on the judgment itself: a read of a
/// declared index's four shadow tables and `PRAGMA data_version` in its read
/// form, and no other pragma, no value, no other table's shadow tables, and
/// nothing of either where the laid schema declares no index.
/// Perturbations: admit every pragma, admit `data_version` given a value,
/// admit every read, and admit the pragma under a schema with no index, and
/// in turn each of the four refusals below answers true.
#[test]
fn a_runs_judgment_admits_the_modules_own_actions_and_nothing_wider() {
    let readable = Readable::of(&example(""));
    let admits = |action: AuthAction<'_>| run_admits(&readable.declared, &readable.module, &action);
    let read = |table_name| AuthAction::Read {
        table_name,
        column_name: "k",
    };
    let pragma = |pragma_name, pragma_value| AuthAction::Pragma {
        pragma_name,
        pragma_value,
    };
    for table in [
        "docs",
        "docs_search",
        "docs_search_data",
        "docs_search_idx",
        "docs_search_docsize",
        "docs_search_config",
    ] {
        assert!(admits(read(table)), "{table}");
    }
    assert!(admits(pragma("data_version", None)));
    assert!(!admits(pragma("user_version", None)));
    assert!(!admits(pragma("data_version", Some("5"))));
    assert!(!admits(read("other_config")));
    assert!(!admits(read("docs_search_content")));
    assert!(!admits(read("field")));
    assert!(!admits(AuthAction::Insert {
        table_name: "docs_search"
    }));
    let plain = Readable::of(&schema_with(""));
    assert!(plain.module.is_empty());
    assert!(!run_admits(
        &plain.declared,
        &plain.module,
        &pragma("data_version", None)
    ));
}

/// **The live authorizer holds a run on a searched store to the module's own
/// actions**, per `weaver-state-Spec` section 4: a statement handed to the
/// run that never proved answers `engine` for another pragma, for
/// `data_version` given a value, for a read of another index's shadow table,
/// and for each special command, and the index answers after as before.
/// Perturbation: allow every action in the run's authorizer, and the pragma
/// and the read answer rows, and `delete-all` empties the index.
#[test]
fn a_run_on_a_searched_store_refuses_what_the_module_does_not_ask() {
    let store = library();
    store
        .connection
        .execute_batch(
            "CREATE VIRTUAL TABLE other USING fts5(x); INSERT INTO other (x) VALUES ('kept');",
        )
        .expect("an index no schema declares stands");
    for sql in [
        "PRAGMA user_version",
        "PRAGMA data_version = 5",
        "PRAGMA table_info(docs)",
        "SELECT count(*) FROM other_config",
        "SELECT count(*) FROM other_content",
        "SELECT x FROM other",
    ] {
        assert_eq!(run(&store, sql), QueryAnswer::Refused("engine"), "{sql}");
    }
    for command in COMMANDS {
        assert_eq!(
            run(&store, command),
            QueryAnswer::Refused("engine"),
            "{command}"
        );
    }
    assert_eq!(
        rows(&store, "titles", "path*"),
        [["os.path"], ["pathlib"]],
        "no command reached the index"
    );
}

/// **A `MATCH` expression the module cannot read answers `engine`, and the
/// store answers on**, per `weaver-state-Spec` section 4, and the expression
/// is a parameter's text, never part of the statement's. Perturbations:
/// answer the engine's error as the store's fault, and the first ask answers
/// nothing; substitute the value into the statement's text as a quoted
/// literal, and `x' UNION SELECT title FROM docs --` answers every title.
#[test]
fn a_match_the_module_cannot_read_refuses_engine() {
    let store = library();
    for q in ["\"unterminated", "AND", "", "(", "nosuch: path", "path AND"] {
        assert_eq!(
            ask(&store, "titles", q),
            QueryAnswer::Refused("engine"),
            "{q:?}"
        );
    }
    assert_eq!(
        ask(&store, "titles", "x' UNION SELECT title FROM docs --"),
        QueryAnswer::Refused("engine")
    );
    assert_eq!(rows(&store, "titles", "regular"), [["re"]]);
}

/// **A search's rank is a real number**, per `weaver-state-Spec` section 4: a
/// query orders by it, as the example's does, and one that selects it
/// refuses `value-type`. Perturbation: render a real as a JSON number.
#[test]
fn a_query_selecting_rank_refuses_value_type() {
    let store = library();
    assert_eq!(
        ask(&store, "ranks", "path"),
        QueryAnswer::Refused("value-type")
    );
}

/// **The answer's bound cuts a search's rows at the exact byte**, per
/// `weaver-state-Spec` section 4: passages bringing the answer spelled with
/// `false` to exactly 65280 bytes answer them all, `more` false, and one byte
/// more leaves the last out, `more` true. Perturbation: judge the fit with
/// `"more":true`, and the second answers every row, one byte past the bound.
#[test]
fn a_searchs_answer_is_cut_at_the_bound() {
    // `{"columns":["p"],"rows":[` and `],"more":false}`, then three rows
    // `["[needle] <filler>"]`, each 13 bytes and its filler, and two commas.
    let frame = r#"{"columns":["p"],"rows":["#.len() + r#"],"more":false}"#.len();
    let first = 30_000;
    let last = QUERY_ANSWER_BOUND - frame - 2 * (first + 13) - 2 - 13;
    let answer = |last: usize| -> String {
        let mut store = searched();
        let bodies: Vec<String> = [first, first, last]
            .iter()
            .map(|n| format!("needle {}", "x".repeat(*n)))
            .collect();
        let library: Vec<(i64, &str, &str)> = bodies
            .iter()
            .zip(1..)
            .map(|(body, id)| (id, "t", body.as_str()))
            .collect();
        store.land(&part(1, "docs", &library)).expect("lands");
        match ask(&store, "passages", "needle") {
            QueryAnswer::Answered(value) => value,
            refused => panic!("{refused:?}"),
        }
    };
    let row_count = |answer: &str| -> usize {
        let value: serde_json::Value = serde_json::from_str(answer).expect("parses");
        value["rows"].as_array().expect("rows").len()
    };
    let exact = answer(last);
    assert_eq!(exact.len(), QUERY_ANSWER_BOUND);
    assert!(exact.ends_with(r#"],"more":false}"#));
    assert!(exact.starts_with(r#"{"columns":["p"],"rows":[["[needle] xxx"#));
    assert_eq!(row_count(&exact), 3);
    let past = answer(last + 1);
    assert!(past.ends_with(r#"],"more":true}"#));
    assert_eq!(row_count(&past), 2);
    assert!(past.len() <= QUERY_ANSWER_BOUND);
}

/// **The time bound holds a search**, per `weaver-state-Spec` section 4: a
/// search over 5,000 rows asked with its bound already passed answers
/// `interrupted`, and the next ask is answered. Perturbation: register no
/// progress handler, and it answers its rows.
#[test]
fn the_time_bound_holds_a_search() {
    let store = searched();
    store
        .connection
        .execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5000) \
             INSERT INTO docs (id, title, body) SELECT i, 't' || i, 'common words' FROM n;",
        )
        .expect("the rows land");
    let late = store
        .query(
            "titles",
            &[("q".to_string(), Strict::Str("common".into()))],
            Instant::now(),
        )
        .expect("the store answers");
    assert_eq!(late, QueryAnswer::Refused("interrupted"));
    assert_eq!(rows(&store, "titles", "common AND words").len(), 5000);
}

/// **A broad expression meets the bound as any search does**, per
/// `weaver-state-Spec` section 4: over 5,000 rows, the 26 one-letter prefixes
/// joined by `OR`, that joined to itself by `AND`, asked with a bound shorter
/// than its run, answers `interrupted` and no row, and the next ask is
/// answered. Perturbation: register no progress handler, and it answers its
/// rows.
#[test]
fn a_broad_expression_is_interrupted_at_the_bound() {
    let store = searched();
    store
        .connection
        .execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5000) \
             INSERT INTO docs (id, title, body) \
             SELECT i, 't' || i, 'an axe bend each kind of new stone' FROM n;",
        )
        .expect("the rows land");
    let letters: Vec<String> = ('a'..='z').map(|letter| format!("{letter}*")).collect();
    let broad = vec![format!("({})", letters.join(" OR ")); 16].join(" AND ");
    let answer = store
        .query(
            "titles",
            &[("q".to_string(), Strict::Str(broad))],
            Instant::now() + std::time::Duration::from_millis(5),
        )
        .expect("the store answers");
    assert_eq!(answer, QueryAnswer::Refused("interrupted"));
    assert_eq!(rows(&store, "titles", "title: t7").len(), 1);
}

/// **A search index is rebuilt at an adoption and never carried**, per
/// `weaver-state-Spec` sections 3 and 4. A save point of a store holding a
/// searched table's rows, adopted by a member standing the same schema,
/// answers every search as the store it was taken of does, and as a store
/// that landed the same rows afresh does, the three catalogs equal. The
/// adopting connection meets the module anew, so its run is where the module
/// asks for its shadow tables and its pragma. An image whose index was
/// emptied behind its rows passes the engine's check and adopts, and the
/// search finds the rows. Perturbations: leave the module's tables, and then
/// its pragma, out of the run's judgment, and the adopted store's first
/// search answers `engine`; leave the rebuild out of the adoption, and the
/// emptied index finds no row.
#[test]
fn a_search_index_is_rebuilt_at_an_adoption() {
    let searches = [
        ("find_docs", "path"),
        ("find_docs", "platform"),
        ("find_docs", "path* OR pattern"),
        ("titles", "title: re"),
        ("passages", "one"),
    ];
    let answers = |store: &Sqlite| -> Vec<QueryAnswer> {
        searches
            .iter()
            .map(|(name, q)| ask(store, name, q))
            .collect()
    };
    let taken = library();
    let image = taken.image().expect("serializes");
    let expected = answers(&taken);
    assert!(matches!(&expected[0], QueryAnswer::Answered(value) if value.contains("[path]")));

    let mut restored = searched();
    restored
        .judge_image(&image, "s-1")
        .expect("the image is judged");
    restored
        .adopt(&image, &Election::default())
        .expect("the image adopts");
    assert_eq!(answers(&restored), expected, "a restore");
    let afresh = library();
    assert_eq!(answers(&afresh), expected, "the same rows landed afresh");
    let catalog = taken.schema().expect("reads");
    assert_eq!(restored.schema().expect("reads"), catalog);
    assert_eq!(afresh.schema().expect("reads"), catalog);

    // An index emptied behind its rows: the image's own check passes it.
    let mut altered = rusqlite::Connection::open_in_memory().expect("opens");
    altered
        .deserialize_read_exact(rusqlite::MAIN_DB, &image[..], image.len(), false)
        .expect("deserializes");
    altered
        .execute(
            "INSERT INTO docs_search (docs_search) VALUES ('delete-all')",
            [],
        )
        .expect("the index is emptied");
    let found: i64 = altered
        .query_row(
            "SELECT count(*) FROM docs_search WHERE docs_search MATCH 'path'",
            [],
            |row| row.get(0),
        )
        .expect("searches");
    assert_eq!(found, 0, "the altered image's index holds no term");
    let stale = altered
        .serialize(rusqlite::MAIN_DB)
        .expect("serializes")
        .to_vec();
    let mut rebuilt = searched();
    rebuilt
        .judge_image(&stale, "s-1")
        .expect("the engine's check passes a stale index");
    rebuilt
        .adopt(&stale, &Election::default())
        .expect("the image adopts");
    assert_eq!(
        answers(&rebuilt),
        expected,
        "the adoption rebuilt the index"
    );
}

/// **An image whose index carries a setting is refused at the adoption**, per
/// `weaver-state-Spec` section 3. The member's own image holds `version` alone
/// in the index's `_config` table, after landings, a delete, an update,
/// searches and an adoption. One given a stored `rank` answers its searches in
/// the other order, passes the engine's check with the standing catalog, and
/// would keep the setting through the module's `rebuild`, so the adoption
/// refuses it and the live holdings answer as before. Any other row beside
/// `version` refuses too: another setting, and the word `version` in capitals
/// or as a blob, which the module reads as the version itself. A `version` the
/// module also reads, its secure-delete format's, is written over by the
/// rebuild. Perturbation: leave the judgment out of the adoption, and the
/// first image adopts with its order turned.
#[test]
fn an_image_whose_index_carries_a_setting_is_refused() {
    let config = |connection: &rusqlite::Connection| -> Vec<(String, i64)> {
        connection
            .prepare("SELECT k, v FROM docs_search_config")
            .expect("prepares")
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .expect("queries")
            .collect::<Result<_, _>>()
            .expect("the version alone reads as text and a number")
    };
    let version = [("version".to_string(), 4)];
    let taken = library();
    taken
        .connection
        .execute_batch(
            "DELETE FROM docs WHERE id = 2; UPDATE docs SET title = 'os.path' WHERE id = 1;",
        )
        .expect("the triggers write the index");
    let ordered = answered_titles(&taken.connection);
    assert_eq!(ordered, ["pathlib", "os.path"]);
    assert_eq!(config(&taken.connection), version);
    let image = taken.image().expect("serializes");
    let crafted = |sql: &str| -> rusqlite::Connection {
        let mut altered = rusqlite::Connection::open_in_memory().expect("opens");
        altered
            .deserialize_read_exact(rusqlite::MAIN_DB, &image[..], image.len(), false)
            .expect("deserializes");
        altered.execute_batch(sql).expect("the image is altered");
        altered
    };
    let bytes = |altered: &rusqlite::Connection| -> Vec<u8> {
        altered
            .serialize(rusqlite::MAIN_DB)
            .expect("serializes")
            .to_vec()
    };

    let turned =
        crafted("INSERT INTO docs_search (docs_search, rank) VALUES ('rank', 'bm25(1.0, -1.0)')");
    assert_eq!(
        answered_titles(&turned),
        ["os.path", "pathlib"],
        "the stored rank turns the order"
    );
    rebuild(&turned, &["docs_search".to_string()]).expect("rebuilds");
    assert_eq!(
        answered_titles(&turned),
        ["os.path", "pathlib"],
        "and the module's rebuild leaves it"
    );
    let mut live = library();
    let before = rows(&live, "find_docs", "path* OR pattern");
    for (what, altered) in [
        ("a stored rank", turned),
        (
            "a stored page size",
            crafted("INSERT INTO docs_search (docs_search, rank) VALUES ('pgsz', 64)"),
        ),
        (
            "the word in capitals",
            crafted("INSERT INTO docs_search_config VALUES ('VERSION', 4)"),
        ),
        (
            "the word as a blob",
            crafted("INSERT INTO docs_search_config VALUES (CAST('version' AS BLOB), 4)"),
        ),
    ] {
        let image = bytes(&altered);
        let facts = live
            .judge_image(&image, "s-1")
            .expect("the engine's check passes it");
        assert_eq!(facts.schema, live.schema().expect("reads"), "{what}");
        match live.adopt(&image, &Election::default()) {
            Err(CustodyFault::SavePoint(why)) => {
                assert!(why.contains("docs_search_config"), "{what}: {why}");
            }
            other => panic!("{what}: {other:?}"),
        }
        assert_eq!(
            rows(&live, "find_docs", "path* OR pattern"),
            before,
            "{what}: the live holdings stand"
        );
    }

    let mut restored = searched();
    restored
        .adopt(
            &bytes(&crafted("UPDATE docs_search_config SET v = 5")),
            &Election::default(),
        )
        .expect("a version the module reads adopts");
    assert_eq!(config(&restored.connection), version);
    assert_eq!(answered_titles(&restored.connection), ordered);
    restored
        .adopt(&image, &Election::default())
        .expect("the member's own image adopts");
    assert_eq!(config(&restored.connection), version);
    assert_eq!(answered_titles(&restored.connection), ordered);
}

/// The titles a search for `platform` answers, the better match first.
fn answered_titles(connection: &rusqlite::Connection) -> Vec<String> {
    connection
        .prepare("SELECT title FROM docs_search WHERE docs_search MATCH 'platform' ORDER BY rank")
        .expect("prepares")
        .query_map([], |row| row.get(0))
        .expect("queries")
        .collect::<Result<_, _>>()
        .expect("reads")
}
