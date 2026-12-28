//! **The `query` ask's run**, per `weaver-state-Spec` sections 4 and 5: each
//! refusal, the answer's bound and its exact boundary, the raw `json` splice,
//! the time bound, the column names inside the bound and the binding by
//! name, each watched under template 1 (`weaver-types-Spec` section 2.1).

use std::time::{Duration, Instant};

use weaver_types::write_grammar::Strict;

use super::*;
use crate::store::{
    ProvenQuery, QUERY_ANSWER_BOUND, QUERY_LENGTH_BOUND, QUERY_TIME_BOUND, QueryAnswer,
};

/// Template 1 as the floor's fixture holds it, with the laid queries the
/// instruments add beside its `entry`.
fn template_1(queries: &str) -> Sqlite {
    let file = format!(
        "{}\n{queries}",
        include_str!("../../../../../../weaver-types/tests/fixtures/schema-template-1.toml")
    );
    let schema = weaver_types::parse_schema(file.as_bytes()).expect("the schema parses");
    let mut store = Sqlite::stand().expect("stands");
    store.stand_schema(&schema).expect("the schema stands");
    store
}

/// Template 1's rows as Install state lands them: each `(key, value)` one
/// row, the value already spelled.
fn entries(store: &mut Sqlite, rows: &[(&str, &str)]) {
    let spelled: Vec<String> = rows
        .iter()
        .map(|(key, value)| format!("{{\"key\":{},\"value\":{value}}}", quoted(key)))
        .collect();
    store
        .land(&install_write(
            "r-1",
            1,
            "entries",
            &format!("[{}]", spelled.join(",")),
        ))
        .expect("the rows land");
}

/// A query's `params` as the strict reading holds them.
fn params(json: &str) -> Vec<(String, Strict)> {
    match parse_strict(json.as_bytes()).expect("strict") {
        Strict::Object(members) => members,
        other => panic!("not an object: {other:?}"),
    }
}

fn ask(store: &Sqlite, name: &str, json: &str) -> QueryAnswer {
    store
        .query(name, &params(json), Instant::now() + QUERY_TIME_BOUND)
        .expect("the store answers")
}

fn answered(store: &Sqlite, name: &str, json: &str) -> String {
    match ask(store, name, json) {
        QueryAnswer::Answered(value) => value,
        refused => panic!("{name} refused: {refused:?}"),
    }
}

/// `n` bytes of `c`, generated in the statement: `hex(zeroblob(n))` spells
/// `2n` zeros, each pair replaced by one `c`.
fn generated(n: &str, c: &str) -> String {
    format!("replace(hex(zeroblob({n})), '00', '{c}')")
}

/// **The `query` ask refuses by name, by parameters and by value type**, per
/// `weaver-state-Spec` section 4. Perturbations: answer an unknown name with
/// `columns` and `rows` empty; drop the check for an undeclared member, and
/// the query runs with it ignored; drop the type check, and the engine's own
/// conversion answers the row keyed `7`; render a real as a JSON number, a
/// blob as a string, and text that is not UTF-8 with replacement characters.
#[test]
fn the_query_ask_refuses_by_name_by_parameters_and_by_value_type() {
    let mut store = template_1(
        r#"
[[query]]
name = "real"
sql = "SELECT 1.5"

[[query]]
name = "blob"
sql = "SELECT x'00'"

[[query]]
name = "not_utf8"
sql = "SELECT CAST(x'ff' AS TEXT)"
"#,
    );
    entries(&mut store, &[("7", "1"), ("a", r#""x""#), ("b", "[2]")]);
    let refused = |name: &str, json: &str| ask(&store, name, json);
    assert_eq!(
        refused("nothing", "{}"),
        QueryAnswer::Refused("unknown-query")
    );
    for json in [
        "{}",
        r#"{"key":"7","beside":"x"}"#,
        r#"{"key":7}"#,
        r#"{"key":null}"#,
        r#"{"key":true}"#,
        r#"{"other":"7"}"#,
    ] {
        assert_eq!(
            refused("entry", json),
            QueryAnswer::Refused("parameters"),
            "{json}"
        );
    }
    for name in ["real", "blob", "not_utf8"] {
        assert_eq!(
            refused(name, "{}"),
            QueryAnswer::Refused("value-type"),
            "{name}"
        );
    }
    assert_eq!(
        answered(&store, "entry", r#"{"key":"7"}"#),
        r#"{"columns":["value"],"rows":[[1]],"more":false}"#
    );
}

/// **An `integer` parameter binds from -2^63 to 2^63 - 1, and a `boolean` one
/// as 1 or 0**, per `weaver-state-Spec` section 4. Perturbations: bind a
/// `boolean` as text, and `true` matches no row; admit an integer past 2^63 -
/// 1, and it binds wrapped.
#[test]
fn integer_and_boolean_parameters_bind_as_the_column_holds_them() {
    let mut store = stood(
        r#"
[[query]]
name = "by_count"
sql = "SELECT name FROM things WHERE count = :count"
parameters = [{ name = "count", type = "integer" }]

[[query]]
name = "by_done"
sql = "SELECT name FROM things WHERE done = :done ORDER BY name"
parameters = [{ name = "done", type = "boolean" }]
"#,
    );
    store
        .land(&install_write(
            "r-1",
            1,
            "things",
            r#"[{"name":"low","count":-9223372036854775808,"done":true},{"name":"high","count":9223372036854775807,"done":false}]"#,
        ))
        .expect("the rows land");
    assert_eq!(
        (answered(&store, "by_count", r#"{"count":-9223372036854775808}"#)),
        r#"{"columns":["name"],"rows":[["low"]],"more":false}"#
    );
    assert_eq!(
        (answered(&store, "by_count", r#"{"count":9223372036854775807}"#)),
        r#"{"columns":["name"],"rows":[["high"]],"more":false}"#
    );
    assert_eq!(
        ask(&store, "by_count", r#"{"count":9223372036854775808}"#),
        QueryAnswer::Refused("parameters")
    );
    assert_eq!(
        (answered(&store, "by_done", r#"{"done":true}"#)),
        r#"{"columns":["name"],"rows":[["low"]],"more":false}"#
    );
    assert_eq!(
        (answered(&store, "by_done", r#"{"done":false}"#)),
        r#"{"columns":["name"],"rows":[["high"]],"more":false}"#
    );
}

/// The rows of an answer value.
fn row_count(answer: &str) -> usize {
    let value: serde_json::Value = serde_json::from_str(answer).expect("the answer parses");
    value["rows"].as_array().expect("rows").len()
}

/// **The `query` answer stays inside `QUERY_ANSWER_BOUND`**, per
/// `weaver-state-Spec` section 4: rows past it answer the rows that fit and
/// `more` true, a first row past it answers `rows` empty and `more` true, and
/// a query stepped to its end answers `more` false. Perturbations: check the
/// bound after a row is added, and the answer passes 65280 bytes; answer
/// `more` false at the stop.
#[test]
fn the_query_answer_stays_inside_its_bound() {
    let mut store = template_1(
        r#"
[[query]]
name = "crossed"
sql = "SELECT a.value, b.value FROM entries a, entries b ORDER BY a.key, b.key"

[[query]]
name = "first_past"
sql = "SELECT key AS a, key AS b FROM entries WHERE length(key) = 40000"
"#,
    );
    let long = format!("\"{}\"", "v".repeat(1000));
    let keys: Vec<String> = (0..10).map(|n| format!("k{n}")).collect();
    // A `text` column of 40,000 bytes, which `first_past` selects twice.
    let wide = "w".repeat(40_000);
    let mut rows: Vec<(&str, &str)> = keys
        .iter()
        .map(|key| (key.as_str(), long.as_str()))
        .collect();
    rows.push((wide.as_str(), "1"));
    entries(&mut store, &rows);

    let crossed = answered(&store, "crossed", "{}");
    assert!(crossed.len() <= QUERY_ANSWER_BOUND, "{}", crossed.len());
    assert!(crossed.ends_with(r#"],"more":true}"#));
    // The answer spelled with `false` is one byte longer; the next row
    // `[a,b]` and its comma would have passed the bound.
    let row = 2 * long.len() + 3;
    assert!(
        crossed.len() + 1 + 1 + row > QUERY_ANSWER_BOUND,
        "the next row would have passed the bound"
    );
    assert!(row_count(&crossed) < 100);

    assert_eq!(
        answered(&store, "first_past", "{}"),
        r#"{"columns":["a","b"],"rows":[],"more":true}"#
    );
    assert_eq!(
        answered(&store, "entry", r#"{"key":"k1"}"#),
        format!(r#"{{"columns":["value"],"rows":[[{long}]],"more":false}}"#)
    );
}

/// **The fit is judged with `"more":false`, at the exact boundary**, per
/// `weaver-state-Spec` section 4: rows bringing the answer spelled with
/// `false` to exactly 65280 bytes answer them all, `more` false, and to 65281
/// answer all but the last, `more` true. Perturbation: judge the fit with
/// `"more":true`, and the second answers every row, its spelling one byte past
/// the bound.
#[test]
fn the_fit_is_judged_with_more_false_at_the_exact_boundary() {
    let store = template_1(&format!(
        r#"
[[query]]
name = "sized"
sql = "SELECT {} AS v UNION ALL SELECT {} UNION ALL SELECT {}"
parameters = [{{ name = "first", type = "integer" }}, {{ name = "last", type = "integer" }}]
"#,
        generated(":first", "x"),
        generated(":first", "y"),
        generated(":last", "z")
    ));
    // `{"columns":["v"],"rows":[` and `],"more":false}`, then three rows
    // `["..."]` of n + 4 bytes and the two commas between them.
    let frame = r#"{"columns":["v"],"rows":["#.len() + r#"],"more":false}"#.len();
    let first = 30_000;
    let last = QUERY_ANSWER_BOUND - frame - 2 * (first + 4) - 2 - 4;
    let exact = answered(
        &store,
        "sized",
        &format!(r#"{{"first":{first},"last":{last}}}"#),
    );
    assert_eq!(exact.len(), QUERY_ANSWER_BOUND);
    assert!(exact.ends_with(r#"],"more":false}"#));
    assert_eq!(row_count(&exact), 3);

    let past = answered(
        &store,
        "sized",
        &format!(r#"{{"first":{first},"last":{}}}"#, last + 1),
    );
    assert!(
        past.ends_with(r#"],"more":true}"#),
        "{}",
        &past[past.len() - 20..]
    );
    assert_eq!(row_count(&past), 2);
    assert!(past.len() <= QUERY_ANSWER_BOUND);
}

/// **A spliced value is judged in the spelling Install state stored**, member
/// order kept, per `weaver-state-Spec` section 4. Perturbation: judge by
/// parsing to a map that sorts members and spelling it again, and both
/// answers refuse `value-type`.
#[test]
fn a_spliced_value_is_judged_in_its_stored_spelling() {
    let mut store = template_1("");
    let first = r#"{"b":1,"a":2}"#;
    let second = r#"{"z":{"b":[1],"a":null}}"#;
    entries(&mut store, &[("one", first), ("two", second)]);
    for (key, value) in [("one", first), ("two", second)] {
        assert_eq!(
            answered(&store, "entry", &format!(r#"{{"key":"{key}"}}"#)),
            format!(r#"{{"columns":["value"],"rows":[[{value}]],"more":false}}"#)
        );
    }
}

/// **A declared table's `json` column answers its value raw**, per
/// `weaver-state-Spec` sections 3 and 4, and an expression over it a string; a
/// compound `SELECT`'s later arm that is not a written value in its own
/// spelling refuses `value-type`. Perturbations: mark no column at the proof,
/// and the object answers as a string; mark every text column, and a `text`
/// column's value is spliced raw; judge by `json_valid` alone, and the later
/// arms `'1.5'`, `'{"a":1,"a":2}'` and `'[ 1 ]'` are spliced.
#[test]
fn a_json_column_answers_its_value_raw() {
    let mut store = template_1(
        r#"
[[query]]
name = "extracted"
sql = "SELECT json_extract(value, '$') FROM entries"

[[query]]
name = "keys"
sql = "SELECT key FROM entries"

[[query]]
name = "arm_x"
sql = "SELECT value FROM entries UNION ALL SELECT 'x'"

[[query]]
name = "arm_real"
sql = "SELECT value FROM entries UNION ALL SELECT '1.5'"

[[query]]
name = "arm_twice"
sql = "SELECT value FROM entries UNION ALL SELECT '{\"a\":1,\"a\":2}'"

[[query]]
name = "arm_spaced"
sql = "SELECT value FROM entries UNION ALL SELECT '[ 1 ]'"
"#,
    );
    entries(&mut store, &[(r#"{"k":1}"#, r#"{"a":[1,true]}"#)]);
    assert_eq!(
        answered(&store, "entry", r#"{"key":"{\"k\":1}"}"#),
        r#"{"columns":["value"],"rows":[[{"a":[1,true]}]],"more":false}"#
    );
    assert_eq!(
        answered(&store, "extracted", "{}"),
        r#"{"columns":["json_extract(value, '$')"],"rows":[["{\"a\":[1,true]}"]],"more":false}"#
    );
    assert_eq!(
        answered(&store, "keys", "{}"),
        r#"{"columns":["key"],"rows":[["{\"k\":1}"]],"more":false}"#,
        "a text column's value is a string, though it reads as JSON"
    );
    for name in ["arm_x", "arm_real", "arm_twice", "arm_spaced"] {
        assert_eq!(
            ask(&store, name, "{}"),
            QueryAnswer::Refused("value-type"),
            "{name}"
        );
    }
}

/// **The time bound interrupts a query that does not end**, per
/// `weaver-state-Spec` section 4, within one second, twice the bound, and the
/// next ask is answered. The handler and the authorizer are the query's
/// alone: a later statement of 100,000 steps runs whole, and a read of
/// `field` prepares. Perturbations: register no progress handler, and the
/// answer is late; leave the handler registered, and the later statement is
/// interrupted; leave the authorizer registered, and `field` is denied.
#[test]
fn the_time_bound_interrupts_a_query_that_does_not_end() {
    let mut store = template_1(
        r#"
[[query]]
name = "endless"
sql = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT i FROM n WHERE i < 0"
"#,
    );
    entries(&mut store, &[("7", "1")]);
    // The test bounds its own wait: the run is on another thread, and the
    // test waits at most two seconds for it.
    let (send, receive) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let start = Instant::now();
        let answer = ask(&store, "endless", "{}");
        send.send((answer, start.elapsed())).expect("sends");
        store
    });
    let (answer, elapsed) = receive
        .recv_timeout(Duration::from_secs(2))
        .expect("the query answered inside the test's wait");
    let store = handle.join().expect("joins");
    assert_eq!(answer, QueryAnswer::Refused("interrupted"));
    assert!(elapsed < Duration::from_secs(1), "{elapsed:?}");
    assert_eq!(
        answered(&store, "entry", r#"{"key":"7"}"#),
        r#"{"columns":["value"],"rows":[[1]],"more":false}"#
    );
    std::thread::sleep(QUERY_TIME_BOUND);
    let steps: i64 = store
        .connection
        .query_row(
            "WITH RECURSIVE r(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM r WHERE i < 100000) \
             SELECT count(*) FROM r",
            [],
            |row| row.get(0),
        )
        .expect("no handler is left registered");
    assert_eq!(steps, 100_000);
    store
        .connection
        .prepare("SELECT count(*) FROM field")
        .expect("no authorizer is left registered");
}

/// **Column names count inside the answer's bound**, per `weaver-state-Spec`
/// section 4: `SELECT *` over thirty-one aliases of a declared table of 32
/// columns with 63-character names, 992 names, answers `bound` without
/// stepping the statement. Perturbation: drop the check, and the answer's
/// spelling passes 65280 bytes with `rows` empty.
#[test]
fn column_names_count_inside_the_answers_bound() {
    let names: Vec<String> = (0..32)
        .map(|n| format!("c{n:02}{}", "n".repeat(60)))
        .collect();
    let mut file = format!("[[table]]\nname = \"wide\"\nkey = \"{}\"\n", names[0]);
    for (n, name) in names.iter().enumerate() {
        file.push_str(&format!(
            "\n[[table.column]]\nname = \"{name}\"\ntype = \"text\"\nrequired = {}\n",
            n == 0
        ));
    }
    let aliases: Vec<String> = (1..=31).map(|n| format!("wide AS w{n}")).collect();
    file.push_str(&format!(
        "\n[[query]]\nname = \"every\"\nsql = \"SELECT * FROM {}\"\n",
        aliases.join(", ")
    ));
    let schema = weaver_types::parse_schema(file.as_bytes()).expect("the schema parses");
    let mut store = Sqlite::stand().expect("stands");
    store.stand_schema(&schema).expect("the schema stands");
    assert_eq!(names[0].len(), 63);
    assert_eq!(ask(&store, "every", "{}"), QueryAnswer::Refused("bound"));
}

/// **The `query` ask binds its parameters by name and never into the
/// statement's text**, per `weaver-state-Spec` section 4. Perturbations:
/// substitute each value into the text as a quoted literal before the
/// prepare, and `' OR '1'='1` answers every row; bind by declared position,
/// and the values swap.
#[test]
fn the_query_ask_binds_its_parameters_by_name() {
    let mut store = template_1(
        r#"
[[query]]
name = "swapped"
sql = "SELECT :second AS s, :first AS f"
parameters = [{ name = "first", type = "text" }, { name = "second", type = "text" }]
"#,
    );
    entries(&mut store, &[("7", "1"), ("a", "2")]);
    assert_eq!(
        answered(&store, "entry", r#"{"key":"' OR '1'='1"}"#),
        r#"{"columns":["value"],"rows":[],"more":false}"#
    );
    assert_eq!(
        answered(&store, "swapped", r#"{"first":"1","second":"2"}"#),
        r#"{"columns":["s","f"],"rows":[["2","1"]],"more":false}"#
    );
}

/// **An error the engine raises while a query runs answers `engine`, and the
/// store answers on** (`weaver-state-Spec` section 4, the planning seat's
/// ruling of 2026-12-17, found in review): `json(:t)` over a text that is not
/// JSON and `abs(:n)` at -2^63 each refuse `engine`, and the next query is
/// answered. Perturbation: answer the engine's error as the store's fault and
/// the first assertion fails.
#[test]
fn an_engine_error_while_a_query_runs_refuses_engine_and_the_store_answers_on() {
    let mut store = template_1(
        r#"
[[query]]
name = "parsed"
sql = "SELECT json(:t) AS v"
parameters = [{ name = "t", type = "text" }]

[[query]]
name = "absolute"
sql = "SELECT abs(:n) AS v"
parameters = [{ name = "n", type = "integer" }]
"#,
    );
    entries(&mut store, &[("7", "1")]);
    assert_eq!(
        ask(&store, "parsed", r#"{"t":"{"}"#),
        QueryAnswer::Refused("engine")
    );
    assert_eq!(
        ask(&store, "absolute", r#"{"n":-9223372036854775808}"#),
        QueryAnswer::Refused("engine")
    );
    assert_eq!(
        answered(&store, "entry", r#"{"key":"7"}"#),
        r#"{"columns":["value"],"rows":[[1]],"more":false}"#
    );
}

/// **A call growing a value past the run's length limit fails at once**
/// (`weaver-state-Spec` section 4): `SQLITE_LIMIT_LENGTH` stands at
/// `QUERY_LENGTH_BOUND` for the run, so a probe asking for 200,000,000 bytes
/// refuses `engine` well inside the time bound, which cannot interrupt one
/// call, and the connection's own limit is back after. Perturbations: set no
/// limit and the probe runs past the time bound; leave it set and the last
/// assertion fails.
#[test]
fn a_call_past_the_length_limit_refuses_engine_at_once() {
    let mut store = template_1(
        r#"
[[query]]
name = "heavy"
sql = "SELECT length(replace(hex(zeroblob(:n)), '00', 'ab')) AS v"
parameters = [{ name = "n", type = "integer" }]
"#,
    );
    entries(&mut store, &[("7", "1")]);
    let limit = rusqlite::limits::Limit::SQLITE_LIMIT_LENGTH;
    let held = store.connection.limit(limit).expect("reads");
    assert!(
        held > QUERY_LENGTH_BOUND,
        "the connection's own limit is wider"
    );
    let start = Instant::now();
    assert_eq!(
        ask(&store, "heavy", r#"{"n":200000000}"#),
        QueryAnswer::Refused("engine")
    );
    assert!(start.elapsed() < QUERY_TIME_BOUND, "{:?}", start.elapsed());
    assert_eq!(
        answered(&store, "heavy", r#"{"n":1000}"#),
        r#"{"columns":["v"],"rows":[[2000]],"more":false}"#
    );
    assert_eq!(store.connection.limit(limit).expect("reads"), held);
}

/// **A query calling a function the live connection refuses does not
/// prove** (`weaver-state-Spec` section 3): `load_extension`, never enabled on
/// the store's connection, would otherwise stand at open and fail on every
/// call. Perturbation: admit every function at the proof and the schema
/// stands.
#[test]
fn a_query_calling_a_refused_function_does_not_prove() {
    let schema = weaver_types::parse_schema(
        format!(
            "{}\n[[query]]\nname = \"loads\"\nsql = \"SELECT load_extension('/x') AS v\"\n",
            include_str!("../../../../../../weaver-types/tests/fixtures/schema-template-1.toml")
        )
        .as_bytes(),
    )
    .expect("the schema parses");
    let mut store = Sqlite::stand().expect("stands");
    let refused = store.stand_schema(&schema);
    assert!(
        matches!(&refused, Err(SchemaRefusal::Query { name, .. }) if name == "loads"),
        "{refused:?}"
    );
}

/// **The live authorizer holds a run to what the proof admits**
/// (`weaver-state-Spec` section 4): a statement handed to the run that never
/// proved, reading `field`, is refused at its prepare and answers `engine`,
/// never a row of the closed table. Perturbation: allow every action in the
/// run's authorizer and the run answers `field`'s rows.
#[test]
fn the_live_authorizer_holds_a_run_to_what_the_proof_admits() {
    let mut store = template_1("");
    entries(&mut store, &[("7", "1")]);
    let unproven = ProvenQuery {
        name: "unproven".into(),
        sql: "SELECT count(*) AS n FROM field".into(),
        parameters: Vec::new(),
        types: Vec::new(),
        json_columns: vec![false],
        reads_appended: Vec::new(),
        reads_part: false,
        most_rows: None,
        frame: None,
    };
    let readable = store.readable.clone();
    assert_eq!(
        run_query(
            &store.connection,
            &readable,
            &unproven,
            &[],
            Instant::now() + QUERY_TIME_BOUND
        )
        .expect("the store answers"),
        QueryAnswer::Refused("engine")
    );
}
