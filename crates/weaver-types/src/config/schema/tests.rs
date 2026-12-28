//! The schema file's parse, per `weaver-types-Spec` sections 2.1 and 10. Each
//! refusal is asked of a file that parses but for the one change, so a test
//! fails where its rule is removed.

use super::*;
use crate::config::{ConfigErrorKind, FieldName};

const TEMPLATE_1: &str = include_str!("../../../tests/fixtures/schema-template-1.toml");

/// A small file that parses, each test changing one thing in it.
const BASE: &str = r#"
[[table]]
name = "notes"
key = "id"

[[table.column]]
name = "id"
type = "integer"
required = true

[[table.column]]
name = "body"
type = "text"
required = false

[[query]]
name = "note"
sql = "SELECT body FROM notes WHERE id = :id"
parameters = [{ name = "id", type = "integer" }]
"#;

fn refusal(source: &str) -> (ConfigErrorKind, Option<String>) {
    let error = parse_schema(source.as_bytes()).expect_err("refuses");
    (error.kind, error.field.map(|FieldName(name)| name))
}

fn bad(source: &str, field: &str) {
    assert_eq!(
        refusal(source),
        (ConfigErrorKind::BadValue, Some(field.to_string())),
        "{source}"
    );
}

#[test]
fn the_base_parses() {
    let file = parse_schema(BASE.as_bytes()).expect("parses");
    assert_eq!(file.table.len(), 1);
    assert_eq!(file.table[0].column[1].column_type, ColumnType::Text);
    assert!(!file.table[0].column[1].required);
    assert_eq!(
        file.query[0].parameters[0].parameter_type,
        ParameterType::Integer
    );
    assert_eq!(file.election, None);
}

/// **Template 1 parses, and the fixture is the Spec's file byte for byte**, so
/// the test reads what `weaver-types-Spec` section 2.1 writes and not a copy
/// that drifted.
#[test]
fn template_1_parses_and_is_the_specs() {
    let file = parse_schema(TEMPLATE_1.as_bytes()).expect("template 1 parses");
    assert_eq!(file.table.len(), 1);
    let entries = &file.table[0];
    assert_eq!(entries.name, "entries");
    assert_eq!(entries.key, TableKey::One("key".into()));
    assert_eq!(entries.column[1].column_type, ColumnType::Json);
    let election = file.election.expect("template 1 elects");
    assert!(election.all_kinds);
    assert_eq!(election.keys.len(), 2);
    assert_eq!(file.query[0].name, "entry");

    let spec = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/crates/weaver-types/weaver-types-Spec.md"
    ))
    .expect("the Spec reads");
    let start = spec
        .find("about = \"Template 1: one entries table")
        .expect("the Spec holds template 1");
    let end = start + spec[start..].find("\n```").expect("its block ends");
    assert_eq!(
        &spec[start..=end],
        TEMPLATE_1,
        "the fixture is the Spec's file"
    );
}

/// **The bound and the encoding are judged before the grammar**: past 65536
/// bytes, not UTF-8 or not TOML refuses `Malformed` naming no field.
#[test]
fn bound_encoding_and_syntax_refuse_malformed() {
    let mut long = BASE.to_string();
    long.push_str(&"#".repeat(SCHEMA_FILE_BOUND - long.len()));
    parse_schema(long.as_bytes()).expect("65536 bytes parse");
    long.push('#');
    assert_eq!(refusal(&long), (ConfigErrorKind::Malformed, None));
    let mut bytes = BASE.as_bytes().to_vec();
    bytes.extend_from_slice(b"# \xff\n");
    assert_eq!(
        parse_schema(&bytes).expect_err("refuses").kind,
        ConfigErrorKind::Malformed
    );
    assert_eq!(refusal("[[table]\n"), (ConfigErrorKind::Malformed, None));
}

/// **A key no member names refuses `UnknownField` naming it**, at every
/// level, by index inside a list.
#[test]
fn an_unknown_key_refuses_by_its_place() {
    for (extra, field) in [
        ("extra = 1\n", "extra"),
        (
            "[[table]]\nname = \"t2\"\nkey = \"k\"\ncheck = \"x\"\n",
            "table.1.check",
        ),
    ] {
        let source = format!("{extra}{BASE}");
        let source = if field == "extra" {
            source
        } else {
            format!("{BASE}{extra}")
        };
        assert_eq!(
            refusal(&source),
            (ConfigErrorKind::UnknownField, Some(field.to_string())),
            "{source}"
        );
    }
    let column = BASE.replacen("type = \"text\"\n", "type = \"text\"\ndefault = \"\"\n", 1);
    assert_eq!(
        refusal(&column),
        (
            ConfigErrorKind::UnknownField,
            Some("table.0.column.1.default".into())
        )
    );
    let parameter = BASE.replace(
        "{ name = \"id\", type = \"integer\" }",
        "{ name = \"id\", type = \"integer\", default = 1 }",
    );
    assert_eq!(
        refusal(&parameter),
        (
            ConfigErrorKind::UnknownField,
            Some("query.0.parameters.0.default".into())
        )
    );
    let election = format!("{BASE}\n[election]\nall-kinds = true\nkeys = []\nextra = 1\n");
    assert_eq!(
        refusal(&election),
        (ConfigErrorKind::UnknownField, Some("election.extra".into()))
    );
}

/// **A name is an identifier**: every table, column, query and parameter name.
#[test]
fn a_name_outside_the_identifier_rule_refuses() {
    assert!(is_identifier("a"));
    assert!(is_identifier(&format!("a{}", "b".repeat(62))));
    assert!(!is_identifier(&format!("a{}", "b".repeat(63))));
    for name in ["", "Notes", "1st", "_x", "a-b", "a b", "\u{e9}"] {
        assert!(!is_identifier(name), "{name:?}");
    }
    bad(
        &BASE.replacen("name = \"notes\"", "name = \"Notes\"", 1),
        "table.0.name",
    );
    bad(
        &BASE.replacen("name = \"body\"", "name = \"Body\"", 1),
        "table.0.column.1.name",
    );
    bad(
        &BASE.replacen("name = \"note\"", "name = \"no-te\"", 1),
        "query.0.name",
    );
    bad(
        &BASE.replace("{ name = \"id\", type", "{ name = \"ID\", type"),
        "query.0.parameters.0.name",
    );
}

/// **A second use of a name refuses naming the second**, in its own scope.
#[test]
fn a_second_use_of_a_name_refuses_naming_the_second() {
    let twice = format!("{BASE}{}", &BASE[..BASE.find("[[query]]").unwrap()]);
    bad(&twice, "table.1.name");
    bad(
        &BASE.replacen("name = \"body\"", "name = \"id\"", 1),
        "table.0.column.1.name",
    );
    let queries = format!("{BASE}\n[[query]]\nname = \"note\"\nsql = \"SELECT 1\"\n");
    bad(&queries, "query.1.name");
    let parameters = BASE.replace(
        "[{ name = \"id\", type = \"integer\" }]",
        "[{ name = \"id\", type = \"integer\" }, { name = \"id\", type = \"text\" }]",
    );
    bad(&parameters, "query.0.parameters.1.name");
    // A column may share its name with another table's column, a query with a
    // table: each name is unique in its own scope.
    let shared = format!(
        "{BASE}\n[[table]]\nname = \"note\"\nkey = \"id\"\n[[table.column]]\nname = \"id\"\ntype = \"text\"\nrequired = true\n"
    );
    parse_schema(shared.as_bytes()).expect("scopes are apart");
}

/// **A table never takes a reserved name**: the store's, the engine's, the
/// election's indexes', the table-valued functions', the cutover's, and
/// `file`, which the member's refusal of the file names.
#[test]
fn a_reserved_table_name_refuses() {
    for name in [
        "file",
        "event",
        "field",
        "turn",
        "series_event",
        "json_each",
        "json_tree",
        "store_meta",
        "plan_one_active",
        "governing_current",
        "sqlite_master",
        "sqlite_x",
        "field_elected_message",
    ] {
        bad(
            &BASE.replacen("name = \"notes\"", &format!("name = \"{name}\""), 1),
            "table.0.name",
        );
    }
    // A column may take such a name: the rule is the table namespace's.
    parse_schema(
        BASE.replacen("name = \"body\"", "name = \"event\"", 1)
            .as_bytes(),
    )
    .expect("a column named event parses");
    // A name only near a reserved one is admitted.
    parse_schema(
        BASE.replacen("name = \"notes\"", "name = \"events\"", 1)
            .as_bytes(),
    )
    .expect("events parses");
}

/// **A column's type is one of four, its `required` a required flag.**
#[test]
fn a_column_refuses_an_unknown_type_or_a_missing_flag() {
    bad(
        &BASE.replacen("type = \"text\"", "type = \"real\"", 1),
        "table.0.column.1.type",
    );
    bad(
        &BASE.replacen("type = \"text\"", "type = 1", 1),
        "table.0.column.1.type",
    );
    assert_eq!(
        refusal(&BASE.replacen("required = false\n", "", 1)),
        (
            ConfigErrorKind::MissingField,
            Some("table.0.column.1.required".into())
        )
    );
    bad(
        &BASE.replacen("required = false", "required = \"no\"", 1),
        "table.0.column.1.required",
    );
    for kind in ["text", "integer", "boolean", "json"] {
        parse_schema(
            BASE.replacen("type = \"text\"", &format!("type = \"{kind}\""), 1)
                .as_bytes(),
        )
        .expect(kind);
    }
}

/// **`key` names one required column of the table**: a missing column, an
/// optional one or a list holding an optional one refuses naming
/// `table.<n>.key`.
#[test]
fn the_key_names_one_required_column() {
    bad(
        &BASE.replacen("key = \"id\"", "key = \"nope\"", 1),
        "table.0.key",
    );
    bad(
        &BASE.replacen("key = \"id\"", "key = \"body\"", 1),
        "table.0.key",
    );
    bad(
        &BASE.replacen("key = \"id\"", "key = [\"id\", \"body\"]", 1),
        "table.0.key",
    );
    assert_eq!(
        refusal(&BASE.replacen("key = \"id\"\n", "", 1)),
        (ConfigErrorKind::MissingField, Some("table.0.key".into()))
    );
}

/// **The bounds**: 0 to 32 tables, 1 to 32 columns a table, 0 to 32 queries,
/// a statement of 1 to 8192 bytes, each refusing naming its list or member.
#[test]
fn the_bounds_refuse_naming_their_list() {
    let table = |n: usize| {
        format!(
            "[[table]]\nname = \"t{n}\"\nkey = \"k\"\n[[table.column]]\nname = \"k\"\ntype = \"text\"\nrequired = true\n"
        )
    };
    let at = |count: usize| (0..count).map(table).collect::<String>();
    parse_schema(at(SCHEMA_TABLE_BOUND).as_bytes()).expect("32 tables");
    bad(&at(SCHEMA_TABLE_BOUND + 1), "table");
    parse_schema(b"").expect("no table");

    let columns = |count: usize| {
        let mut source = "[[table]]\nname = \"t\"\nkey = \"c0\"\n".to_string();
        for m in 0..count {
            source.push_str(&format!(
                "[[table.column]]\nname = \"c{m}\"\ntype = \"text\"\nrequired = true\n"
            ));
        }
        source
    };
    parse_schema(columns(SCHEMA_COLUMN_BOUND).as_bytes()).expect("32 columns");
    bad(&columns(SCHEMA_COLUMN_BOUND + 1), "table.0.column");
    bad(
        "[[table]]\nname = \"t\"\nkey = \"k\"\ncolumn = []\n",
        "table.0.column",
    );
    assert_eq!(
        refusal("[[table]]\nname = \"t\"\nkey = \"k\"\n"),
        (ConfigErrorKind::MissingField, Some("table.0.column".into()))
    );

    let queries = |count: usize| {
        (0..count)
            .map(|n| format!("[[query]]\nname = \"q{n}\"\nsql = \"SELECT 1\"\n"))
            .collect::<String>()
    };
    parse_schema(queries(SCHEMA_QUERY_BOUND).as_bytes()).expect("32 queries");
    bad(&queries(SCHEMA_QUERY_BOUND + 1), "query");

    let sql = |len: usize| format!("[[query]]\nname = \"q\"\nsql = \"{}\"\n", "x".repeat(len));
    parse_schema(sql(SCHEMA_SQL_BOUND).as_bytes()).expect("8192 bytes");
    bad(&sql(SCHEMA_SQL_BOUND + 1), "query.0.sql");
    bad(&sql(0), "query.0.sql");
}

/// **A statement holds no control character but tab, line feed and carriage
/// return.**
#[test]
fn a_statement_with_a_control_character_refuses() {
    parse_schema(b"[[query]]\nname = \"q\"\nsql = \"SELECT\\t1\\r\\nFROM x\"\n").expect("parses");
    bad(
        "[[query]]\nname = \"q\"\nsql = \"SELECT 1\\u0000\"\n",
        "query.0.sql",
    );
    bad(
        "[[query]]\nname = \"q\"\nsql = \"SELECT 1\\u001b\"\n",
        "query.0.sql",
    );
    bad(
        "[[query]]\nname = \"q\"\nsql = \"SELECT 1\\u0085\"\n",
        "query.0.sql",
    );
}

/// **A parameter's type is one of three**, and `parameters` absent is the
/// empty list.
#[test]
fn a_parameter_type_is_one_of_three() {
    bad(
        &BASE.replace("type = \"integer\" }", "type = \"json\" }"),
        "query.0.parameters.0.type",
    );
    let file = parse_schema(b"[[query]]\nname = \"q\"\nsql = \"SELECT 1\"\n").expect("parses");
    assert!(file.query[0].parameters.is_empty());
}

/// **`[election]` is `[state-election]`'s grammar**: both members required
/// where it stands, and absent meaning the default, resolved by admin.
#[test]
fn the_election_takes_the_declarations_grammar() {
    assert_eq!(
        refusal(&format!("{BASE}\n[election]\nkeys = []\n")),
        (
            ConfigErrorKind::MissingField,
            Some("election.all-kinds".into())
        )
    );
    assert_eq!(
        refusal(&format!("{BASE}\n[election]\nall-kinds = true\n")),
        (ConfigErrorKind::MissingField, Some("election.keys".into()))
    );
    assert_eq!(
        refusal(&format!(
            "{BASE}\n[election]\nall-kinds = true\nkeys = [{{ kind = \"load\" }}]\n"
        )),
        (
            ConfigErrorKind::MissingField,
            Some("election.keys.0.paths".into())
        )
    );
    bad(&format!("election = 1\n{BASE}"), "election");
    let file = parse_schema(
        format!("{BASE}\n[election]\nall-kinds = false\nkeys = [{{ kind = \"load\", paths = [\"a.b\"] }}]\n")
            .as_bytes(),
    )
    .expect("parses");
    let election = file.election.expect("present");
    assert!(!election.all_kinds);
    assert_eq!(election.keys[0].paths, vec!["a.b".to_string()]);
}

/// **`[election]` renders in at most `SCHEMA_ELECTION_BOUND` bytes**
/// (section 2.1): the enter carries it under the 64 KiB envelope and a laid
/// schema is never replaced, so an election rendering at the bound parses
/// and one a byte past it refuses `BadValue` naming `election`, though the
/// file is far inside its own bound. **The table is measured as its own two
/// members**, written out here as the enter spelled them before the election
/// held `carried`, so a file that laid then lays still: the empty `carried`
/// the enter now writes beside them counts against no file that lays no rule.
///
/// Perturbations: drop the bound, and the wide one parses; measure the
/// election with its empty `carried`, or judge the rules' rendering where
/// the file lays no rule, and the one at the bound refuses.
#[test]
fn the_election_is_bounded_by_its_rendering() {
    let with_path = |path: &str| {
        format!(
            "{BASE}\n[election]\nall-kinds = false\nkeys = [{{ kind = \"load\", paths = [\"{path}\"] }}]\n"
        )
    };
    let rendered = |path: &str| {
        format!(r#"{{"all-kinds":false,"keys":[{{"kind":"load","paths":["{path}"]}}]}}"#).len()
    };
    let at_bound = "a".repeat(SCHEMA_ELECTION_BOUND - rendered(""));
    assert_eq!(rendered(&at_bound), SCHEMA_ELECTION_BOUND);
    let file =
        parse_schema(with_path(&at_bound).as_bytes()).expect("an election at the bound parses");
    assert!(file.rule.is_empty());
    assert_eq!(
        serde_json::to_vec(&file.election.unwrap()).unwrap().len(),
        SCHEMA_ELECTION_BOUND + r#","carried":[]"#.len(),
        "the enter writes the empty `carried` beside it, which no bound counts"
    );
    let past = "a".repeat(SCHEMA_ELECTION_BOUND - rendered("") + 1);
    assert!(with_path(&past).len() < SCHEMA_FILE_BOUND);
    bad(&with_path(&past), "election");
}

/// **Every `about` is a string and nothing more**, and kept.
#[test]
fn an_about_is_a_string() {
    bad(&format!("about = 1\n{BASE}"), "about");
    bad(
        &BASE.replacen("key = \"id\"", "key = \"id\"\nabout = []", 1),
        "table.0.about",
    );
    let file = parse_schema(format!("about = \"a file\"\n{BASE}").as_bytes()).expect("parses");
    assert_eq!(file.about.as_deref(), Some("a file"));
}

/// **`[state-schema]`'s rules**, shared with the lay's frame.
#[test]
fn the_bindings_rules() {
    assert!(sha256_admitted(&"a".repeat(64)));
    for sha in [
        "A".repeat(64),
        "a".repeat(63),
        "a".repeat(65),
        "g".repeat(64),
    ] {
        assert!(!sha256_admitted(&sha), "{sha}");
    }
    assert!(schema_version_admitted(1));
    assert!(schema_version_admitted(i64::MAX as u64));
    assert!(!schema_version_admitted(0));
    assert!(!schema_version_admitted(i64::MAX as u64 + 1));
    assert!(origin_admitted(" "));
    assert!(origin_admitted(&"~".repeat(255)));
    for origin in [
        "".to_string(),
        "x".repeat(256),
        "a\tb".into(),
        "\u{e9}".into(),
    ] {
        assert!(!origin_admitted(&origin), "{origin:?}");
    }
}

/// **A key read as a declared table's part** (`weaver-admin-Spec` section 4,
/// step 2, the operator's ruling of 2026-12-14): the table's name is part 1,
/// its name, a `.` and a number from 2 with no leading zero a further part,
/// any other number on a declared name malformed, and every other key none.
#[test]
fn a_key_reads_as_a_declared_tables_part() {
    let declared = |name: &str| matches!(name, "notes" | "rules");
    let part = |table, number| TablePart::Part { table, number };
    for (key, read) in [
        ("notes", part("notes", 1)),
        ("notes.2", part("notes", 2)),
        ("notes.32", part("notes", 32)),
        ("rules.4294967295", part("rules", u32::MAX)),
        ("notes.1", TablePart::Malformed { table: "notes" }),
        ("notes.0", TablePart::Malformed { table: "notes" }),
        ("notes.02", TablePart::Malformed { table: "notes" }),
        ("notes.4294967296", TablePart::Malformed { table: "notes" }),
        ("notes.", TablePart::None),
        ("notes.x", TablePart::None),
        ("notes.2x", TablePart::None),
        ("notes.-2", TablePart::None),
        ("notes.+2", TablePart::None),
        ("notes.2.3", TablePart::None),
        ("other.2", TablePart::None),
        ("other", TablePart::None),
        (".2", TablePart::None),
        ("Notes.2", TablePart::None),
    ] {
        assert_eq!(table_part(key, declared), read, "{key:?}");
    }
}

/// **A part's value read for its count**, on the operator's pick of
/// 2026-12-15: an object of exactly `parts` and `rows` states its count and
/// its rows as written, any other value is its rows alone, and an object of
/// any other shape is refused. Perturbation: read every value as rows, and
/// the counted part answers no count.
#[test]
fn a_parts_value_states_its_count_or_is_its_rows() {
    for (spelling, read) in [
        (
            r#"{"parts":3,"rows":[{"key":"a"}]}"#,
            PartSpelling {
                parts: Some(3),
                rows: r#"[{"key":"a"}]"#,
            },
        ),
        (
            r#"{"rows":[],"parts":2}"#,
            PartSpelling {
                parts: Some(2),
                rows: "[]",
            },
        ),
        (
            r#"[{"key":"a"}]"#,
            PartSpelling {
                parts: None,
                rows: r#"[{"key":"a"}]"#,
            },
        ),
        (
            r#""a note""#,
            PartSpelling {
                parts: None,
                rows: r#""a note""#,
            },
        ),
    ] {
        assert_eq!(part_spelling(spelling), Ok(read), "{spelling}");
    }
    for refused in [
        r#"{"rows":[]}"#,
        r#"{"parts":2}"#,
        r#"{"parts":2,"rows":[],"more":1}"#,
        r#"{"parts":-2,"rows":[]}"#,
        r#"{"parts":2.5,"rows":[]}"#,
        r#"{"parts":"2","rows":[]}"#,
        r#"{"parts":2,"parts":3,"rows":[]}"#,
    ] {
        assert!(part_spelling(refused).is_err(), "{refused}");
    }
}

const NINE: &str = include_str!("../../../tests/fixtures/schema-nine-tables.toml");

/// **A key of two columns** reads as a list of exactly two required columns,
/// in the file's order; any other list, or one column twice, refuses naming
/// `table.<n>.key`.
#[test]
fn a_key_of_two_columns() {
    let two = BASE.replacen("required = false", "required = true", 1);
    let file = parse_schema(
        two.replacen("key = \"id\"", "key = [\"body\", \"id\"]", 1)
            .as_bytes(),
    )
    .expect("a key of two required columns parses");
    assert_eq!(
        file.table[0].key,
        TableKey::Two(["body".into(), "id".into()])
    );
    assert_eq!(file.table[0].key.columns(), ["body", "id"]);
    for key in [
        "[\"id\"]",
        "[\"id\", \"body\", \"id\"]",
        "[\"id\", \"id\"]",
        "[\"id\", 1]",
        "[]",
        "1",
    ] {
        bad(
            &two.replacen("key = \"id\"", &format!("key = {key}"), 1),
            "table.0.key",
        );
    }
}

/// **`translate-returns` is a boolean, `false` where the query does not state
/// it.**
#[test]
fn a_query_states_translate_returns_or_not() {
    let file = parse_schema(BASE.as_bytes()).expect("base");
    assert!(!file.query[0].translate_returns);
    let stated = BASE.replacen(
        "parameters = [",
        "translate-returns = true\nparameters = [",
        1,
    );
    assert!(parse_schema(stated.as_bytes()).expect("stated").query[0].translate_returns);
    bad(
        &BASE.replacen("parameters = [", "translate-returns = 1\nparameters = [", 1),
        "query.0.translate-returns",
    );
}

/// A table an append may name: an integer key the store assigns, a required
/// `origin` and a required `body`.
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
name = "count"
type = "integer"
required = false

[[append]]
name = "note_it"
table = "ledger"
binding = [
  { column = "origin", input = "origin" },
  { column = "body", input = "received" },
]
"#;

fn ledger(from: &str, to: &str) -> String {
    let source = format!("{BASE}{LEDGER}");
    assert!(source.contains(from), "{from}");
    source.replacen(from, to, 1)
}

/// **A named append** parses with its table and bindings, and each of its
/// rules refuses by its place when broken.
#[test]
fn a_named_append_and_its_rules() {
    let file = parse_schema(format!("{BASE}{LEDGER}").as_bytes()).expect("the append parses");
    assert_eq!(file.append.len(), 1);
    assert_eq!(file.append[0].table, "ledger");
    assert_eq!(
        file.append[0].binding[1],
        AppendBinding {
            column: "body".into(),
            input: AppendInput::Received
        }
    );
    // The table: declared, not one of the nine, keyed by one integer column.
    bad(
        &ledger("table = \"ledger\"", "table = \"nope\""),
        "append.0.table",
    );
    bad(
        &ledger(
            "name = \"id\"\ntype = \"integer\"\nrequired = true\n\n[[table.column]]\nname = \"origin\"",
            "name = \"id\"\ntype = \"text\"\nrequired = true\n\n[[table.column]]\nname = \"origin\"",
        ),
        "append.0.table",
    );
    bad(
        &ledger(
            "name = \"ledger\"\nkey = \"id\"",
            "name = \"ledger\"\nkey = [\"id\", \"body\"]",
        ),
        "append.0.table",
    );
    // A binding: a text column of the table, bound once, never the key.
    bad(
        &ledger(
            "{ column = \"body\", input = \"received\" }",
            "{ column = \"count\", input = \"received\" }",
        ),
        "append.0.binding.1.column",
    );
    bad(
        &ledger(
            "{ column = \"body\", input = \"received\" }",
            "{ column = \"nope\", input = \"received\" }",
        ),
        "append.0.binding.1.column",
    );
    bad(
        &ledger(
            "{ column = \"body\", input = \"received\" }",
            "{ column = \"origin\", input = \"received\" }",
        ),
        "append.0.binding.1.column",
    );
    bad(
        &ledger(
            "{ column = \"body\", input = \"received\" }",
            "{ column = \"body\", input = \"later\" }",
        ),
        "append.0.binding.1.input",
    );
    // The key is an integer column, so a binding naming it is no text column.
    bad(
        &ledger(
            "{ column = \"body\", input = \"received\" }",
            "{ column = \"id\", input = \"received\" }",
        ),
        "append.0.binding.1.column",
    );
    // `origin` a required column, bound to the input `origin`, and every other
    // required column bound.
    bad(
        &ledger(
            "name = \"origin\"\ntype = \"text\"\nrequired = true",
            "name = \"origin\"\ntype = \"text\"\nrequired = false",
        ),
        "append.0.binding",
    );
    bad(
        &ledger(
            "{ column = \"origin\", input = \"origin\" }",
            "{ column = \"origin\", input = \"turn\" }",
        ),
        "append.0.binding",
    );
    bad(
        &ledger("  { column = \"body\", input = \"received\" },\n", ""),
        "append.0.binding",
    );
    // A query and an append share one namespace.
    bad(
        &ledger("name = \"note_it\"", "name = \"note\""),
        "append.0.name",
    );
}

/// **An append never names one of the nine tables.**
#[test]
fn an_append_names_none_of_the_nine() {
    let source = format!("{NINE}\n[[append]]\nname = \"a\"\ntable = \"routes\"\nbinding = []\n");
    bad(&source, "append.0.table");
}

const QUERIES: &str = include_str!("../../../tests/fixtures/schema-queries.toml");

/// **`queries` stands in its one shape, beside the nine, `routes` or
/// neither**, and never counts among the eight; any other shape refuses.
/// Perturbations: leave it out of `FIXED_TABLES` and the renamed column
/// parses; count it in `vocabulary_tables` and `queries` alone refuses.
#[test]
fn the_queries_table_has_one_shape_and_stands_alone() {
    let whole = format!("{NINE}\n{QUERIES}");
    assert_eq!(
        parse_schema(whole.as_bytes()).expect("parses").table.len(),
        10
    );
    let alone = &QUERIES[..QUERIES.find("[[query]]").expect("the query")];
    let file = parse_schema(alone.as_bytes()).expect("alone it parses");
    assert_eq!(fixed_tables_refusal(&file), None);
    bad(
        &alone.replace("name = \"purpose\"", "name = \"why\""),
        "table.0.column.1.name",
    );
    bad(
        &alone.replacen("type = \"json\"", "type = \"text\"", 1),
        "table.0.column.2.type",
    );
}

/// **No append and no rule writes `queries`.** Its key is no integer besides,
/// so a table of that shape under another name is what the rule is told from:
/// the refusal here is the name's.
#[test]
fn an_append_names_no_queries() {
    let alone = &QUERIES[..QUERIES.find("[[query]]").expect("the query")];
    bad(
        &format!("{alone}\n[[append]]\nname = \"a\"\ntable = \"queries\"\nbinding = []\n"),
        "append.0.table",
    );
}

/// **At most 32 appends a file.**
#[test]
fn the_appends_are_bounded() {
    let mut source = format!("{BASE}{LEDGER}");
    for n in 1..SCHEMA_APPEND_BOUND {
        source.push_str(&format!(
            "\n[[append]]\nname = \"a{n}\"\ntable = \"ledger\"\nbinding = [{{ column = \"origin\", input = \"origin\" }}, {{ column = \"body\", input = \"turn\" }}]\n"
        ));
    }
    parse_schema(source.as_bytes()).expect("32 appends parse");
    source.push_str(
        "\n[[append]]\nname = \"a99\"\ntable = \"ledger\"\nbinding = [{ column = \"origin\", input = \"origin\" }, { column = \"body\", input = \"turn\" }]\n",
    );
    bad(&source, "append");
}

/// **The nine tables in their one shape parse, and `routes` is declared.**
#[test]
fn the_nine_tables_parse_in_their_shape() {
    let file = parse_schema(NINE.as_bytes()).expect("the nine parse");
    assert_eq!(file.table.len(), 9);
    assert!(file.declares_routes());
    assert!(
        !parse_schema(BASE.as_bytes())
            .expect("base")
            .declares_routes()
    );
    assert_eq!(FIXED_TABLES.len(), 10, "the nine and queries");
    for table in &file.table {
        let fixed = fixed_table(&table.name).expect("one of the nine");
        assert_eq!(table.key.columns(), fixed.key, "{}", table.name);
    }
}

/// The file with `table`'s `n`th occurrence of `from` replaced.
fn nine(from: &str, to: &str) -> String {
    assert!(NINE.contains(from), "{from}");
    NINE.replacen(from, to, 1)
}

/// **Any other column, type, flag or key refuses**, naming the member that
/// differs, and a missing column names `column`.
#[test]
fn a_fixed_table_out_of_shape_refuses() {
    // routes is the ninth table, index 8; its columns in the file's order.
    bad(
        &nine(
            "name = \"caller\"\ntype = \"integer\"",
            "name = \"caller\"\ntype = \"text\"",
        ),
        "table.8.column.2.type",
    );
    bad(
        &nine(
            "name = \"loop\"\ntype = \"text\"\nrequired = true",
            "name = \"loop\"\ntype = \"text\"\nrequired = false",
        ),
        "table.8.column.3.required",
    );
    bad(
        &nine(
            "name = \"loop\"\ntype = \"text\"",
            "name = \"route_loop\"\ntype = \"text\"",
        ),
        "table.8.column.3.name",
    );
    bad(
        &nine(
            "[[table.column]]\nname = \"approved_at\"\ntype = \"text\"\nrequired = true\n\n[[table]]\nname = \"settings\"",
            "[[table]]\nname = \"settings\"",
        ),
        "table.6.column",
    );
    // The key's order is the table's: risky_words keys word, then risky_verb.
    bad(
        &nine(
            "key = [\"word\", \"risky_verb\"]",
            "key = [\"risky_verb\", \"word\"]",
        ),
        "table.5.key",
    );
    bad(
        &nine(
            "name = \"routes\"\nkey = \"position\"",
            "name = \"routes\"\nkey = \"caller\"",
        ),
        "table.8.key",
    );
}

/// **The eight vocabulary tables stand together or not at all**; `routes`
/// alone, or none of them, reads.
#[test]
fn the_vocabulary_tables_stand_together() {
    let without_settings = nine(
        "[[table]]\nname = \"settings\"\nkey = \"name\"\n\n[[table.column]]\nname = \"name\"\ntype = \"text\"\nrequired = true\n\n[[table.column]]\nname = \"value\"\ntype = \"integer\"\nrequired = true\n",
        "",
    );
    bad(&without_settings, "table");
    parse_schema(BASE.as_bytes()).expect("none of them reads");
    let routes = &NINE[NINE.find("[[table]]\nname = \"routes\"").expect("routes")..];
    let file = parse_schema(routes.as_bytes()).expect("routes alone reads");
    assert!(file.declares_routes());
}

/// **A loop's name, its cap, and an approval's two members.**
#[test]
fn loop_names_caps_and_approvals() {
    for name in ["a", "ste-default", "0", &"a".repeat(64)] {
        assert!(loop_name_admitted(name), "{name}");
    }
    for name in ["", "A", "a_b", "a.b", "a b", &"a".repeat(65)] {
        assert!(!loop_name_admitted(name), "{name}");
    }
    assert_eq!((*MAX_DECODES.start(), *MAX_DECODES.end()), (1, 63));
    assert!(MAX_DECODES.contains(&MAX_DECODES_DEFAULT));
    assert_eq!(LOOPS_LAID, 8);
    for at in [
        "2026-12-16T20:22:00Z",
        "2024-02-29T23:59:59Z",
        "0001-01-01T00:00:00Z",
    ] {
        assert!(approved_at_admitted(at), "{at}");
    }
    for at in [
        "2026-12-16T20:22:00",
        "2026-12-16 20:22:00Z",
        "2026-12-16T20:22:00.5Z",
        "2026-12-16T20:22:00+00:00",
        "2026-13-16T20:22:00Z",
        "2026-02-29T20:22:00Z",
        "2100-02-29T20:22:00Z",
        "2026-12-00T20:22:00Z",
        "2026-12-16T24:00:00Z",
        "2026-12-16T20:60:00Z",
        "2026-12-16T20:22:60Z",
        "2026-12-1aT20:22:00Z",
        "",
    ] {
        assert!(!approved_at_admitted(at), "{at}");
    }
    assert!(approved_by_admitted("pe-0123456789abcdef"));
    assert!(approved_by_admitted(&"a".repeat(255)));
    for by in ["", "\u{7f}", "caf\u{e9}", "a\tb", &"a".repeat(256)] {
        assert!(!approved_by_admitted(by), "{by:?}");
    }
}

/// **The nine's shape is judged again on a parsed file**, the state member's
/// backstop: a parsed `routes` changed after the parse names `routes`, seven
/// of the eight vocabulary tables name `vocabulary`, the nine in shape name
/// nothing.
#[test]
fn the_nines_shape_is_judged_again_on_a_parsed_file() {
    let mut file = parse_schema(NINE.as_bytes()).expect("the nine parse");
    assert_eq!(fixed_tables_refusal(&file), None);
    let routes = file.table.iter_mut().find(|t| t.name == "routes").unwrap();
    routes.column[0].required = false;
    assert_eq!(fixed_tables_refusal(&file).as_deref(), Some("routes"));
    let mut file = parse_schema(NINE.as_bytes()).expect("the nine parse");
    let tools = file.table.iter_mut().find(|t| t.name == "tools").unwrap();
    tools.key = TableKey::One("tool".into());
    assert_eq!(fixed_tables_refusal(&file).as_deref(), Some("tools"));
    let mut file = parse_schema(NINE.as_bytes()).expect("the nine parse");
    file.table.retain(|t| t.name != "settings");
    assert_eq!(fixed_tables_refusal(&file).as_deref(), Some("vocabulary"));
    file.table.retain(|t| t.name == "routes");
    assert_eq!(fixed_tables_refusal(&file), None, "routes alone");
}

mod search;

mod access;
