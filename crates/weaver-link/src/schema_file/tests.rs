//! The schema file's parse against the agent's grammar as read.

use super::*;

/// The passage as read, from its heading on.
const COPY: &str = include_str!("schema-file-cd6dc8fc.md");

/// The passage's text with its line breaks as spaces, so a phrase the copy
/// wraps is found whole.
fn prose() -> String {
    COPY.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn refusal(source: &str) -> Refused {
    parse(source.as_bytes()).expect_err(source)
}

/// One table `t` keyed by `k`, with the columns given as TOML.
fn one_table(columns: &str) -> String {
    format!("[[table]]\nname = \"t\"\nkey = \"k\"\n{columns}")
}

const KEY_COLUMN: &str = "[[table.column]]\nname = \"k\"\ntype = \"text\"\nrequired = true\n";

/// **The copy is the one read at the pin**, its first line naming the
/// commit [`SCHEMA_FILE_READ_AT`] holds.
#[test]
fn the_schema_file_was_read_at_its_pin() {
    let first = COPY.lines().next().unwrap();
    assert!(first.contains(SCHEMA_FILE_READ_AT), "{first}");
    assert!(COPY.contains("### 2.1 The schema file"));
}

/// **Template 1 is the agent's, byte for byte**, and parses whole: one
/// table, its election, its query.
#[test]
fn template_1_is_the_agents_as_read() {
    let fence = COPY
        .split("```toml\n")
        .find(|block| block.starts_with("about = \"Template 1"))
        .expect("the copy writes template 1 in full")
        .split("```")
        .next()
        .unwrap();
    assert_eq!(TEMPLATE_1, fence);
    let file = parse(TEMPLATE_1.as_bytes()).unwrap();
    assert_eq!(file.tables.len(), 1);
    let entries = file.table("entries").unwrap();
    assert_eq!(entries.key, TableKey::from("key"));
    assert_eq!(
        entries.column("value").unwrap().column_type,
        ColumnType::Json
    );
    assert!(entries.column("value").unwrap().required);
    let election = file.election.unwrap();
    assert!(election.all_kinds);
    assert_eq!(election.keys.len(), 2);
    assert_eq!(file.queries[0].name, "entry");
    assert_eq!(
        file.queries[0].parameters[0].parameter_type,
        ParameterType::Text
    );
}

/// **The reserved names are the copy's**: every identifier the passage
/// names between "A table never takes a name" and the refusal that closes
/// it, and none more, besides the names reserved ahead of the copy, each of
/// which the copy does not name yet.
#[test]
fn the_reserved_names_are_the_agents_as_read() {
    let prose = prose();
    let start = prose.find("**A table never takes a name").unwrap();
    let end = start
        + prose[start..]
            .find("Each refuses `BadValue` naming `table.<n>.name`")
            .unwrap();
    let mut named: Vec<&str> = prose[start..end]
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|token| is_identifier(token))
        .collect();
    for ahead in RESERVED_AHEAD_OF_THE_COPY {
        assert!(
            !named.contains(&ahead),
            "the copy names {ahead} now; take it off RESERVED_AHEAD_OF_THE_COPY"
        );
    }
    named.extend(RESERVED_AHEAD_OF_THE_COPY);
    named.sort_unstable();
    named.dedup();
    let mut ours: Vec<&str> = RESERVED
        .iter()
        .chain(RESERVED_PREFIXES.iter())
        .copied()
        .collect();
    ours.sort_unstable();
    assert_eq!(named, ours);
    for name in RESERVED {
        assert!(is_reserved(name), "{name}");
    }
    assert!(is_reserved("sqlite_master"));
    assert!(is_reserved("field_elected_x"));
    assert!(!is_reserved("entries"));
}

/// **The bounds are the copy's**: the file, the tables, the columns, the
/// queries, the appends, the statement, admin's entry bound and the
/// election's rendering.
#[test]
fn the_bounds_are_the_agents_as_read() {
    let prose = prose();
    for phrase in [
        format!("UTF-8, at most {FILE_BOUND} bytes"),
        format!("from 0 to {TABLES_BOUND} tables a file"),
        format!("Each table has 1 to {COLUMNS_BOUND} columns"),
        format!("from 0 to {QUERIES_BOUND} queries a file"),
        format!("its text 1 to {SQL_BOUND} bytes"),
        format!("at most {ENTRY_BOUND} bytes spelled"),
        format!("from 0 to {APPENDS_BOUND} appends a file"),
        format!("at most `SCHEMA_ELECTION_BOUND`, {ELECTION_BOUND} bytes"),
    ] {
        assert!(prose.contains(&phrase), "{phrase}");
    }
}

/// **An empty file is a file of no tables**, and a file past its bound or
/// not UTF-8 is `Malformed`, naming no field.
#[test]
fn the_whole_file_is_judged_first() {
    let empty = parse(b"").unwrap();
    assert!(empty.tables.is_empty() && empty.queries.is_empty() && empty.election.is_none());
    let long = format!("about = \"{}\"", "a".repeat(FILE_BOUND));
    assert_eq!(refusal(&long).word, Word::Malformed);
    let bad = parse(&[0xff, 0xfe]).unwrap_err();
    assert_eq!((bad.word, bad.field.as_str()), (Word::Malformed, ""));
    assert_eq!(refusal("about = ").word, Word::Malformed);
}

/// **Each refusal names its place**, by index from zero, with the agent's
/// word.
#[test]
fn each_refusal_names_its_place() {
    let cases: Vec<(String, Word, &str)> = vec![
        ("colour = 1".into(), Word::UnknownField, "colour"),
        (
            one_table(&format!("{KEY_COLUMN}shade = 1\n")),
            Word::UnknownField,
            "table.0.column.0.shade",
        ),
        (
            "[[table]]\nname = \"t\"\nkey = \"k\"\n".into(),
            Word::MissingField,
            "table.0.column",
        ),
        (
            "[[table]]\nname = \"t\"\n[[table.column]]\nname = \"k\"\ntype = \"text\"\nrequired = true\n".into(),
            Word::MissingField,
            "table.0.key",
        ),
        (
            one_table("[[table.column]]\nname = \"k\"\ntype = \"text\"\n"),
            Word::MissingField,
            "table.0.column.0.required",
        ),
        (
            one_table("[[table.column]]\nname = \"k\"\ntype = \"real\"\nrequired = true\n"),
            Word::BadValue,
            "table.0.column.0.type",
        ),
        (
            one_table("[[table.column]]\nname = \"k\"\ntype = \"text\"\nrequired = false\n"),
            Word::BadValue,
            "table.0.key",
        ),
        (
            format!("[[table]]\nname = \"t\"\nkey = [\"k\"]\n{KEY_COLUMN}"),
            Word::BadValue,
            "table.0.key",
        ),
        (
            format!("[[table]]\nname = \"event\"\nkey = \"k\"\n{KEY_COLUMN}"),
            Word::BadValue,
            "table.0.name",
        ),
        (
            format!("[[table]]\nname = \"sqlite_x\"\nkey = \"k\"\n{KEY_COLUMN}"),
            Word::BadValue,
            "table.0.name",
        ),
        (
            format!("[[table]]\nname = \"Bad\"\nkey = \"k\"\n{KEY_COLUMN}"),
            Word::BadValue,
            "table.0.name",
        ),
        (
            format!("{}\n{}", one_table(KEY_COLUMN), one_table(KEY_COLUMN)),
            Word::BadValue,
            "table.1.name",
        ),
        (
            one_table(&format!("{KEY_COLUMN}{KEY_COLUMN}")),
            Word::BadValue,
            "table.0.column.1.name",
        ),
        (
            "[[query]]\nname = \"q\"\nsql = \"\"\n".into(),
            Word::BadValue,
            "query.0.sql",
        ),
        (
            "[[query]]\nname = \"q\"\nsql = \"SELECT 1\\u0007\"\n".into(),
            Word::BadValue,
            "query.0.sql",
        ),
        (
            format!("[[query]]\nname = \"q\"\nsql = \"{}\"\n", "x".repeat(SQL_BOUND + 1)),
            Word::BadValue,
            "query.0.sql",
        ),
        (
            "[[query]]\nname = \"q\"\nsql = \"SELECT :a\"\nparameters = [{ name = \"a\", type = \"json\" }]\n".into(),
            Word::BadValue,
            "query.0.parameters.0.type",
        ),
        (
            "[[query]]\nname = \"q\"\nsql = \"SELECT :a\"\nparameters = [{ name = \"a\", type = \"text\" }, { name = \"a\", type = \"text\" }]\n".into(),
            Word::BadValue,
            "query.0.parameters.1.name",
        ),
        (
            "[[query]]\nname = \"q\"\n".into(),
            Word::MissingField,
            "query.0.sql",
        ),
        (
            "[election]\nall-kinds = true\n".into(),
            Word::MissingField,
            "election.keys",
        ),
        (
            "[election]\nall-kinds = true\nkeys = []\nextra = 1\n".into(),
            Word::UnknownField,
            "election.extra",
        ),
        (
            "[election]\nall-kinds = true\nkeys = [{ kind = \"nothing\", paths = [\"a\"] }]\n".into(),
            Word::BadValue,
            "election.keys.0.kind",
        ),
    ];
    for (source, word, field) in cases {
        let r = refusal(&source);
        assert_eq!((r.word, r.field.as_str()), (word, field), "{source}\n{r}");
    }
}

/// **The lists' bounds**: 33 tables, 33 columns and 33 queries are each
/// refused, naming the list; 32 of each stand.
#[test]
fn the_lists_are_bounded() {
    let table = |n: usize| format!("[[table]]\nname = \"t{n}\"\nkey = \"k\"\n{KEY_COLUMN}");
    let tables = |count: usize| (0..count).map(table).collect::<Vec<_>>().join("\n");
    assert!(parse(tables(TABLES_BOUND).as_bytes()).is_ok());
    let r = refusal(&tables(TABLES_BOUND + 1));
    assert_eq!((r.word, r.field.as_str()), (Word::BadValue, "table"));

    let column = |m: usize| {
        format!("[[table.column]]\nname = \"c{m}\"\ntype = \"text\"\nrequired = false\n")
    };
    let columns = |count: usize| (1..count).map(column).collect::<String>();
    assert!(
        parse(one_table(&format!("{KEY_COLUMN}{}", columns(COLUMNS_BOUND))).as_bytes()).is_ok()
    );
    let r = refusal(&one_table(&format!(
        "{KEY_COLUMN}{}",
        columns(COLUMNS_BOUND + 1)
    )));
    assert_eq!(
        (r.word, r.field.as_str()),
        (Word::BadValue, "table.0.column")
    );

    let query = |n: usize| format!("[[query]]\nname = \"q{n}\"\nsql = \"SELECT 1\"\n");
    let queries = |count: usize| (0..count).map(query).collect::<String>();
    assert!(parse(queries(QUERIES_BOUND).as_bytes()).is_ok());
    let r = refusal(&queries(QUERIES_BOUND + 1));
    assert_eq!((r.word, r.field.as_str()), (Word::BadValue, "query"));
}

/// **A table named `file` is refused**: the agent's refusal names the file
/// itself `file`, so no table takes that name.
///
/// Perturbation (measured 2026-12-14): take `file` off the reserved list, and
/// the file parses.
#[test]
fn a_table_named_file_is_refused() {
    let text = TEMPLATE_1.replace("name = \"entries\"", "name = \"file\"");
    assert_ne!(text, TEMPLATE_1);
    let refused = parse(text.as_bytes()).unwrap_err();
    assert_eq!(refused.word, Word::BadValue);
    assert_eq!(refused.field, "table.0.name");
}

/// **A table named `turn` is refused**: the store keeps one row per turn
/// under that name, and a query may read it.
///
/// Perturbation: take `turn` off the reserved list, and the file parses.
#[test]
fn a_table_named_turn_is_refused() {
    let text = TEMPLATE_1.replace("name = \"entries\"", "name = \"turn\"");
    let refused = parse(text.as_bytes()).unwrap_err();
    assert_eq!(
        (refused.word, refused.field.as_str()),
        (Word::BadValue, "table.0.name")
    );
}

/// A table `t` keyed by `key` (TOML), its columns `a` and `b` text and
/// required, and `c` text and optional.
fn two_keyed(key: &str) -> String {
    format!(
        "[[table]]\nname = \"t\"\nkey = {key}\n\
         [[table.column]]\nname = \"a\"\ntype = \"text\"\nrequired = true\n\
         [[table.column]]\nname = \"b\"\ntype = \"integer\"\nrequired = true\n\
         [[table.column]]\nname = \"c\"\ntype = \"text\"\nrequired = false\n"
    )
}

/// **A key of two columns** is a list of exactly two required columns of
/// the table, each named once, kept in its order; any other list, a column
/// twice or an optional column is refused, naming the key.
///
/// Perturbation: read a list of any length as a key, and the list of three
/// parses.
#[test]
fn a_key_is_one_column_or_two() {
    let file = parse(two_keyed("[\"b\", \"a\"]").as_bytes()).unwrap();
    assert_eq!(
        file.tables[0].key,
        TableKey::Two(["b".to_owned(), "a".to_owned()])
    );
    assert_eq!(file.tables[0].key.to_string(), "b and a");
    assert_eq!(
        parse(two_keyed("\"a\"").as_bytes()).unwrap().tables[0].key,
        TableKey::from("a")
    );
    for key in [
        "[\"a\"]",
        "[\"a\", \"b\", \"c\"]",
        "[]",
        "[\"a\", \"a\"]",
        "[\"a\", \"c\"]",
        "[\"a\", \"x\"]",
        "[\"a\", 1]",
        "1",
    ] {
        let r = refusal(&two_keyed(key));
        assert_eq!(
            (r.word, r.field.as_str()),
            (Word::BadValue, "table.0.key"),
            "{key}"
        );
    }
}

/// **`translate-returns`** is a boolean on a named query, `false` where
/// absent, spelled kebab-case as every key of the file is: the snake-case
/// spelling is no member, and any other value is refused.
#[test]
fn a_query_may_translate_its_returns() {
    let query = |extra: &str| format!("[[query]]\nname = \"q\"\nsql = \"SELECT 1\"\n{extra}");
    assert!(!parse(query("").as_bytes()).unwrap().queries[0].translate_returns);
    assert!(
        parse(query("translate-returns = true\n").as_bytes())
            .unwrap()
            .queries[0]
            .translate_returns
    );
    let r = refusal(&query("translate-returns = \"yes\"\n"));
    assert_eq!(
        (r.word, r.field.as_str()),
        (Word::BadValue, "query.0.translate-returns")
    );
    let r = refusal(&query("translate_returns = true\n"));
    assert_eq!(
        (r.word, r.field.as_str()),
        (Word::UnknownField, "query.0.translate_returns")
    );
}

/// The table `note`, keyed by the integer `id`, with the required text
/// `origin` and `body`, and the optional text `seen`; then `extra`.
fn noted(extra: &str) -> String {
    format!(
        "[[table]]\nname = \"note\"\nkey = \"id\"\n\
         [[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n\
         [[table.column]]\nname = \"origin\"\ntype = \"text\"\nrequired = true\n\
         [[table.column]]\nname = \"body\"\ntype = \"text\"\nrequired = true\n\
         [[table.column]]\nname = \"seen\"\ntype = \"text\"\nrequired = false\n\
         [[table.column]]\nname = \"n\"\ntype = \"integer\"\nrequired = false\n\
         {extra}"
    )
}

/// An append of `note` with the bindings given as TOML.
fn note_append(binding: &str) -> String {
    noted(&format!(
        "[[append]]\nname = \"keep\"\ntable = \"note\"\nbinding = [{binding}]\n"
    ))
}

const GOOD_BINDING: &str =
    "{ column = \"origin\", input = \"origin\" }, { column = \"body\", input = \"received\" }";

/// **A named append is read whole**: its table, each binding in order, and
/// an input bound to more than one column.
#[test]
fn an_append_is_read() {
    let file = parse(
        note_append(&format!(
            "{GOOD_BINDING}, {{ column = \"seen\", input = \"received\" }}"
        ))
        .as_bytes(),
    )
    .unwrap();
    let append = &file.appends[0];
    assert_eq!(
        (append.name.as_str(), append.table.as_str()),
        ("keep", "note")
    );
    assert_eq!(
        append.binding,
        vec![
            Binding {
                column: "origin".to_owned(),
                input: AppendInput::Origin
            },
            Binding {
                column: "body".to_owned(),
                input: AppendInput::Received
            },
            Binding {
                column: "seen".to_owned(),
                input: AppendInput::Received
            },
        ]
    );
    for input in AppendInput::ALL {
        assert_eq!(AppendInput::parse(input.as_str()), Some(input));
    }
}

/// **Each refusal of an append names its member**, as the copy names them:
/// `append.<n>.table`, `append.<n>.binding` and
/// `append.<n>.binding.<m>.column`.
///
/// Perturbations: drop any one rule, and its case parses.
#[test]
fn each_refusal_of_an_append_names_its_member() {
    let a = |table: &str, binding: &str| {
        format!("[[append]]\nname = \"keep\"\ntable = \"{table}\"\nbinding = [{binding}]\n")
    };
    let cases: Vec<(String, Word, &str)> = vec![
        // The table: undeclared, a fixed one, keyed other than by one
        // integer column.
        (
            noted(&a("nothing", GOOD_BINDING)),
            Word::BadValue,
            "append.0.table",
        ),
        (
            format!(
                "{}{}",
                fixed::shape("routes")
                    .map(|s| write::write(&SchemaFile {
                        about: None,
                        tables: vec![s.table()],
                        election: None,
                        queries: vec![],
                        appends: vec![],
                        writes: vec![],
                        rules: vec![],
                    }))
                    .unwrap(),
                a("routes", "{ column = \"loop\", input = \"received\" }")
            ),
            Word::BadValue,
            "append.0.table",
        ),
        (
            noted(&a("note", GOOD_BINDING)).replace(
                "name = \"id\"\ntype = \"integer\"",
                "name = \"id\"\ntype = \"text\"",
            ),
            Word::BadValue,
            "append.0.table",
        ),
        // A bound column: none of the table's, not text, bound twice.
        (
            note_append(&format!(
                "{GOOD_BINDING}, {{ column = \"x\", input = \"noun\" }}"
            )),
            Word::BadValue,
            "append.0.binding.2.column",
        ),
        (
            note_append(&format!(
                "{GOOD_BINDING}, {{ column = \"id\", input = \"turn\" }}"
            )),
            Word::BadValue,
            "append.0.binding.2.column",
        ),
        (
            note_append(&format!(
                "{GOOD_BINDING}, {{ column = \"n\", input = \"turn\" }}"
            )),
            Word::BadValue,
            "append.0.binding.2.column",
        ),
        (
            note_append(&format!(
                "{GOOD_BINDING}, {{ column = \"body\", input = \"time\" }}"
            )),
            Word::BadValue,
            "append.0.binding.2.column",
        ),
        // origin: unbound, bound to another input, or not in the table.
        (
            note_append("{ column = \"body\", input = \"received\" }"),
            Word::BadValue,
            "append.0.binding",
        ),
        (
            note_append(
                "{ column = \"origin\", input = \"received\" }, { column = \"body\", input = \"received\" }",
            ),
            Word::BadValue,
            "append.0.binding",
        ),
        // A required column left unbound.
        (
            note_append("{ column = \"origin\", input = \"origin\" }"),
            Word::BadValue,
            "append.0.binding",
        ),
        // An input outside the five.
        (
            note_append(&format!(
                "{GOOD_BINDING}, {{ column = \"seen\", input = \"agent\" }}"
            )),
            Word::BadValue,
            "append.0.binding.2.input",
        ),
        // A name a query takes.
        (
            note_append(GOOD_BINDING).replace(
                "[[append]]",
                "[[query]]\nname = \"keep\"\nsql = \"SELECT origin FROM note\"\n\n[[append]]",
            ),
            Word::BadValue,
            "append.0.name",
        ),
        (
            note_append("").replace("binding = []\n", ""),
            Word::MissingField,
            "append.0.binding",
        ),
    ];
    for (text, word, field) in cases {
        let r = refusal(&text);
        assert_eq!((r.word, r.field.as_str()), (word, field), "{text}\n{r}");
    }
}

/// **A file faulty in two places is refused at the place the agent's parse
/// meets first** (WeaverAgent's B1, `weaver-types` `parse.rs`): a name taken
/// before anything after it, an append's table and key before its bindings,
/// and a binding's column before its input.
///
/// Perturbations: read the bindings before the table, and the first case
/// names `append.0.binding`; judge a name taken after the whole table, and
/// the table case names its column.
#[test]
fn a_file_faulty_twice_is_refused_where_the_agent_refuses_it() {
    let text_keyed = "[[table]]\nname = \"tag\"\nkey = \"word\"\n\
         [[table.column]]\nname = \"word\"\ntype = \"text\"\nrequired = true\n\
         [[table.column]]\nname = \"origin\"\ntype = \"text\"\nrequired = true\n";
    let query = "[[query]]\nname = \"keep\"\nsql = \"SELECT 1\"\n";
    let cases: Vec<(String, Word, &str)> = vec![
        // m1: no table by that name, and no binding at all.
        (
            noted("[[append]]\nname = \"keep\"\ntable = \"nope\"\n"),
            Word::BadValue,
            "append.0.table",
        ),
        // m2: a text key, and a binding naming no column.
        (
            format!(
                "{text_keyed}[[append]]\nname = \"keep\"\ntable = \"tag\"\n\
                 binding = [{{ column = \"nothing\", input = \"origin\" }}]\n"
            ),
            Word::BadValue,
            "append.0.table",
        ),
        // m3: a binding's column and its input both wrong.
        (
            note_append("{ column = \"n\", input = \"everything\" }"),
            Word::BadValue,
            "append.0.binding.0.column",
        ),
        // m3: a name a query holds, and a table the file does not declare.
        (
            noted(&format!(
                "{query}[[append]]\nname = \"keep\"\ntable = \"nope\"\nbinding = []\n"
            )),
            Word::BadValue,
            "append.0.name",
        ),
        // A table's name taken, and a column of an unknown type.
        (
            noted(
                "[[table]]\nname = \"note\"\nkey = \"id\"\n\
                 [[table.column]]\nname = \"id\"\ntype = \"float\"\nrequired = true\n",
            ),
            Word::BadValue,
            "table.1.name",
        ),
        // A query's name taken, and no statement.
        (
            format!("{query}[[query]]\nname = \"keep\"\n"),
            Word::BadValue,
            "query.1.name",
        ),
    ];
    for (text, word, field) in cases {
        let r = refusal(&text);
        assert_eq!((r.word, r.field.as_str()), (word, field), "{text}\n{r}");
    }
}

/// **33 appends are refused**, naming the list; 32 stand.
#[test]
fn the_appends_are_bounded() {
    let append = |n: usize| {
        format!("[[append]]\nname = \"a{n}\"\ntable = \"note\"\nbinding = [{GOOD_BINDING}]\n")
    };
    let appends = |count: usize| noted(&(0..count).map(append).collect::<String>());
    assert!(parse(appends(APPENDS_BOUND).as_bytes()).is_ok());
    let r = refusal(&appends(APPENDS_BOUND + 1));
    assert_eq!((r.word, r.field.as_str()), (Word::BadValue, "append"));
}

/// **The fixed shapes are the copy's**: each row of the copy's table, its
/// key and each column's name, type and flag (`?` optional), against
/// [`fixed::FIXED`], in the copy's order; the row naming three tables
/// gives each the one shape. The copy states `queries` in a sentence of its
/// own, not in the table, so it is read from there.
///
/// Perturbation: change any column's type in `FIXED`, and this fails.
#[test]
fn the_fixed_shapes_are_the_agents_as_read() {
    /// A table as the copy's row names it: name, key, and each column's
    /// name, type and whether it is required.
    type Read = (String, Vec<String>, Vec<(String, String, bool)>);
    let start = COPY.find("| Table | Key | Columns |").unwrap();
    let mut read: Vec<Read> = Vec::new();
    for line in COPY[start..].lines().skip(2) {
        if !line.starts_with('|') {
            break;
        }
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        let names: Vec<String> = cells[1]
            .split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect();
        let key: Vec<String> = cells[2]
            .split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect();
        let columns: Vec<(String, String, bool)> = cells[3]
            .split(", ")
            .map(|c| {
                let words: Vec<&str> = c.split_whitespace().collect();
                (
                    words[0].trim_matches('`').to_owned(),
                    words[1].to_owned(),
                    words.get(2) != Some(&"`?`"),
                )
            })
            .collect();
        for name in names {
            read.push((name, key.clone(), columns.clone()));
        }
    }
    let ours: Vec<Read> = fixed::FIXED
        .iter()
        .map(|s| {
            (
                s.name.to_owned(),
                s.key.iter().map(|k| (*k).to_owned()).collect(),
                s.columns
                    .iter()
                    .map(|(n, t, r)| ((*n).to_owned(), t.as_str().to_owned(), *r))
                    .collect(),
            )
        })
        .collect();
    assert_eq!(read, ours[..9]);
    // `queries`: "the key `name`, then `purpose` text, ... every one
    // required but `frame`".
    let start = COPY.find("**`queries` stands beside the nine").unwrap();
    let said = COPY[start..].replace('\n', " ");
    let said = &said[said.find("the key `name`").unwrap()..];
    let said = &said[..said.find("every one required but `frame`").unwrap()];
    let words: Vec<&str> = said.split('`').collect();
    let named: Vec<(String, String, bool)> = words[1..]
        .chunks(2)
        .filter(|c| c.len() == 2)
        .map(|c| {
            let typed = c[1]
                .split([' ', ','])
                .find(|w| !w.is_empty() && *w != "then");
            let typed = if c[0] == "name" {
                "text"
            } else {
                typed.unwrap()
            };
            (c[0].to_owned(), typed.to_owned(), c[0] != "frame")
        })
        .collect();
    assert_eq!(
        ours[9],
        ("queries".to_owned(), vec!["name".to_owned()], named)
    );
}

/// The file of the shapes given, written whole.
fn shaped(names: &[&str]) -> String {
    write::write(&SchemaFile {
        about: None,
        tables: names
            .iter()
            .map(|n| fixed::shape(n).unwrap().table())
            .collect(),
        election: None,
        queries: vec![],
        appends: vec![],
        writes: vec![],
        rules: vec![],
    })
}

/// **All the fixed tables parse together, and so does `routes` alone**; the eight come
/// together or not at all, a file lacking one naming the first missing;
/// `declares_routes` says whether the lay will take the file.
///
/// Perturbation: drop the together rule, and seven of the eight parse.
#[test]
fn the_eight_come_together_and_routes_alone() {
    let all: Vec<&str> = fixed::FIXED.iter().map(|s| s.name).collect();
    let file = parse(shaped(&all).as_bytes()).unwrap();
    assert_eq!(file.tables.len(), 10);
    assert!(file.declares_routes());
    assert!(
        parse(shaped(&["routes"]).as_bytes())
            .unwrap()
            .declares_routes()
    );
    assert!(!parse(TEMPLATE_1.as_bytes()).unwrap().declares_routes());
    let r = refusal(&shaped(&["vocabulary", "gate_input", "routes", "tools"]));
    assert_eq!((r.word, r.field.as_str()), (Word::BadValue, "table"));
    assert!(r.why.contains("state_output"), "{r}");
}

/// **A fixed table in any other shape is refused**, naming the member that
/// differs: a column of another type or flag, a column of none of the
/// shape's, a column the shape names left out, or the key in another
/// order. Columns may come in any order.
///
/// Perturbation: skip the shape check, and each case parses.
#[test]
fn a_fixed_table_keeps_its_shape() {
    let routes = shaped(&["routes"]);
    let moved = routes.replacen(
        "[[table.column]]\nname = \"position\"\ntype = \"integer\"\nrequired = true\n",
        "",
        1,
    ) + "\n[[table.column]]\nname = \"position\"\ntype = \"integer\"\nrequired = true\n";
    assert!(parse(moved.as_bytes()).is_ok(), "{moved}");
    let risky = shaped(&fixed::FIXED[..8].iter().map(|s| s.name).collect::<Vec<_>>());
    let cases: Vec<(String, &str)> = vec![
        (
            routes.replace(
                "name = \"caller\"\ntype = \"integer\"",
                "name = \"caller\"\ntype = \"text\"",
            ),
            "table.0.column.2.type",
        ),
        (
            routes.replace(
                "name = \"loop\"\ntype = \"text\"\nrequired = true",
                "name = \"loop\"\ntype = \"text\"\nrequired = false",
            ),
            "table.0.column.3.required",
        ),
        (
            routes.replace("name = \"approved_at\"", "name = \"approved_on\""),
            "table.0.column.5.name",
        ),
        (
            routes.replacen(
                "\n[[table.column]]\nname = \"approved_at\"\ntype = \"text\"\nrequired = true\n",
                "",
                1,
            ),
            "table.0.column",
        ),
        (
            risky.replace(
                "key = [\"word\", \"risky_verb\"]",
                "key = [\"risky_verb\", \"word\"]",
            ),
            "table.5.key",
        ),
    ];
    for (text, field) in cases {
        assert_ne!(text, routes);
        let r = refusal(&text);
        assert_eq!((r.word, r.field.as_str()), (Word::BadValue, field), "{r}");
    }
}

/// **The election's rendering is bounded**: an election whose compact
/// JSON passes 8192 bytes is refused, naming `election`; one within it
/// stands. Each kind holds at most 32 paths of 256 characters, so one kind
/// of 32 long paths passes the bound.
///
/// Perturbation: drop the bound, and the long election parses.
#[test]
fn the_elections_rendering_is_bounded() {
    let election = |long: usize| {
        let paths: Vec<String> = (0..32)
            .map(|n| format!("\"p{n:02}{}\"", "a".repeat(long)))
            .collect();
        format!(
            "[election]\nall-kinds = true\nkeys = [{{ kind = \"message.user\", paths = [{}] }}]\n",
            paths.join(", ")
        )
    };
    let within = parse(election(200).as_bytes()).unwrap();
    assert!(election_rendering(within.election.as_ref().unwrap()).len() <= ELECTION_BOUND);
    let past = parse(election(250).as_bytes());
    let r = past.expect_err("32 paths of 253 characters render past the bound");
    assert_eq!((r.word, r.field.as_str()), (Word::BadValue, "election"));
}

/// **Every new member writes back to the same parts**: a two-column key,
/// a query translating its returns and an append.
#[test]
fn the_new_members_write_back() {
    let text = format!(
        "{}\n[[query]]\nname = \"q\"\nsql = \"SELECT origin FROM note\"\ntranslate-returns = true\n\n[[append]]\nname = \"keep\"\nabout = \"Keeps a note.\"\ntable = \"note\"\nbinding = [{GOOD_BINDING}]\n",
        noted("")
    ) + &two_keyed("[\"b\", \"a\"]");
    let file = parse(text.as_bytes()).unwrap();
    let written = write::write(&file);
    assert_eq!(parse(written.as_bytes()).unwrap(), file, "{written}");
    assert!(written.contains("key = [\"b\", \"a\"]"));
    assert!(written.contains("translate-returns = true"));
    let plain = write::write(&parse(TEMPLATE_1.as_bytes()).unwrap());
    assert!(!plain.contains("translate"));
}

/// **Template 1's second version is the first and `routes`**: the same
/// entries table, election and query, the routes table in its fixed shape,
/// and so a file the lay takes.
#[test]
fn template_1_v2_adds_routes() {
    let first = parse(TEMPLATE_1.as_bytes()).unwrap();
    let second = parse(TEMPLATE_1_V2.as_bytes()).unwrap();
    assert!(second.declares_routes());
    assert_eq!(second.tables.len(), 2);
    assert_eq!(second.tables[0], first.tables[0]);
    assert_eq!(second.election, first.election);
    assert_eq!(second.queries, first.queries);
    let routes = second.table("routes").unwrap();
    let bare = |t: &Table| {
        let mut t = t.clone();
        t.about = None;
        for c in &mut t.columns {
            c.about = None;
        }
        t
    };
    assert_eq!(bare(routes), fixed::shape("routes").unwrap().table());
    assert!(routes.columns.iter().all(|c| c.about.is_some()));
}

/// **A saved version is read by the rules of its day**: a table named
/// `turn`, `routes` in another shape (the shape rule alone), `vocabulary`
/// in its shape without the other seven (the together rule alone) and an
/// election past the rendering bound each load by [`parse_saved`], and each
/// is refused by [`parse`], today's rules, which every new write and every
/// lay meets, at the field its own rule names. What today's grammar never
/// took stays refused either way.
///
/// Perturbation: read a saved version by today's rules, and the first case
/// fails to load.
#[test]
fn a_saved_version_is_read_by_the_rules_of_its_day() {
    let long_paths: Vec<String> = (0..32)
        .map(|n| format!("\"p{n:02}{}\"", "a".repeat(250)))
        .collect();
    let cases = [
        (
            TEMPLATE_1.replace("name = \"entries\"", "name = \"turn\""),
            "table.0.name",
        ),
        (
            TEMPLATE_1.replace("name = \"entries\"", "name = \"routes\""),
            "table.0.column.0.name",
        ),
        (shaped(&["vocabulary"]), "table"),
        (
            format!(
                "{}[election]\nall-kinds = true\nkeys = [{{ kind = \"message.user\", paths = [{}] }}]\n",
                one_table(KEY_COLUMN),
                long_paths.join(", ")
            ),
            "election",
        ),
    ];
    for (text, field) in &cases {
        assert!(parse_saved(text.as_bytes()).is_ok(), "{text}");
        assert_eq!(refusal(text).field, *field, "{text}");
    }
    let event = TEMPLATE_1.replace("name = \"entries\"", "name = \"event\"");
    assert!(parse_saved(event.as_bytes()).is_err());
}

/// **A list's entries are all tables before any entry is judged**, as the
/// agent's parse has it: a faulty first entry and a second that is no table
/// name the second. Perturbation: drop any one list's check, and that list
/// names its first entry.
#[test]
fn a_list_entry_that_is_no_table_is_named_before_any_entry() {
    let table = one_table(KEY_COLUMN);
    let cases = [
        ("table.1", "table = [{}, 1]\n".to_owned()),
        (
            "table.0.column.1",
            "[[table]]\nname = \"t\"\nkey = \"k\"\ncolumn = [{}, 1]\n".to_owned(),
        ),
        ("query.1", "query = [{}, 1]\n".to_owned()),
        (
            "query.0.parameters.1",
            "[[query]]\nname = \"q\"\nsql = \"select 1\"\nparameters = [{}, 1]\n".to_owned(),
        ),
        ("append.1", "append = [{}, 1]\n".to_owned()),
        (
            "append.0.binding.1",
            "[[table]]\nname = \"t\"\nkey = \"k\"\n\
             [[table.column]]\nname = \"k\"\ntype = \"integer\"\nrequired = true\n\
             [[append]]\nname = \"a\"\ntable = \"t\"\nbinding = [{}, 1]\n"
                .to_owned(),
        ),
        ("write.1", format!("write = [{{}}, 1]\n{table}")),
    ];
    let named: Vec<String> = cases
        .iter()
        .map(|(_, source)| refusal(source).field)
        .collect();
    let want: Vec<&str> = cases.iter().map(|(field, _)| *field).collect();
    assert_eq!(named, want);
}
