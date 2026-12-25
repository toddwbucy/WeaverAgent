//! A table's search index, its `search` member, per `weaver-types-Spec`
//! section 2.1. Each refusal is asked of the Spec's example changed in one
//! thing, so a test fails where its rule is removed.

use super::*;

const EXAMPLE: &str = include_str!("../../../../tests/fixtures/schema-search-example.toml");

/// The example with the first `from` replaced by `to`.
fn example(from: &str, to: &str) -> String {
    assert!(EXAMPLE.contains(from), "{from}");
    EXAMPLE.replacen(from, to, 1)
}

/// A table of the given name, keyed by one integer column, carrying the
/// search index `index` over its one text column where one is named.
fn plain_table(name: &str, index: Option<&str>) -> String {
    let search = index.map_or(String::new(), |index| {
        format!("\n[table.search]\nname = \"{index}\"\ncolumns = [\"text\"]\n")
    });
    format!(
        "[[table]]\nname = \"{name}\"\nkey = \"id\"\n\n[[table.column]]\nname = \"id\"\n\
         type = \"integer\"\nrequired = true\n\n[[table.column]]\nname = \"text\"\n\
         type = \"text\"\nrequired = true\n{search}\n"
    )
}

/// The example with a second table after `docs`, before its `[[query]]`.
fn with_second(name: &str, index: Option<&str>) -> String {
    example(
        "[[query]]",
        &format!("{}[[query]]", plain_table(name, index)),
    )
}

/// **The example parses, and the fixture is the Spec's file byte for byte**,
/// so the member's tests stand what `weaver-types-Spec` section 2.1 writes.
#[test]
fn the_example_parses_and_is_the_specs() {
    let file = parse_schema(EXAMPLE.as_bytes()).expect("the example parses");
    assert_eq!(
        file.table[0].search,
        Some(TableSearch {
            name: "docs_search".into(),
            columns: vec!["title".into(), "body".into()],
            tokenizer: SearchTokenizer::Unicode61,
        })
    );
    assert_eq!(file.query[0].name, "find_docs");
    let stated = parse_schema(
        example(
            "columns = [\"title\", \"body\"]",
            "columns = [\"title\", \"body\"]\ntokenizer = \"unicode61\"",
        )
        .as_bytes(),
    )
    .expect("a stated tokenizer parses");
    assert_eq!(stated, file, "unicode61 where the file states none");
    // A file whose tables carry no index reads as before.
    assert_eq!(parse_schema(BASE.as_bytes()).unwrap().table[0].search, None);

    let spec = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/crates/weaver-types/weaver-types-Spec.md"
    ))
    .expect("the Spec reads");
    let start = spec
        .find("[[table]]\nname = \"docs\"")
        .expect("the Spec holds the example");
    let end = start + spec[start..].find("\n```").expect("its block ends");
    assert_eq!(
        &spec[start..=end],
        EXAMPLE,
        "the fixture is the Spec's file"
    );
}

/// **The index's name is held to a table's own rule, and table and index
/// names are unique together**, a second use naming the second.
#[test]
fn an_index_name_is_a_table_name() {
    for name in [
        "Docs",
        "9docs",
        "docs-search",
        "event",
        "sqlite_docs",
        "json_each",
    ] {
        bad(
            &example("name = \"docs_search\"", &format!("name = \"{name}\"")),
            "table.0.search.name",
        );
    }
    // Its own table's name.
    bad(
        &example("name = \"docs_search\"", "name = \"docs\""),
        "table.0.search.name",
    );
    // A later table named as the index names the later table.
    bad(&with_second("docs_search", None), "table.1.name");
    // A later index named as an earlier index, or as an earlier table.
    bad(
        &with_second("notes", Some("docs_search")),
        "table.1.search.name",
    );
    bad(&with_second("notes", Some("docs")), "table.1.search.name");
    parse_schema(with_second("notes", Some("notes_search")).as_bytes())
        .expect("two tables, each with its index, parse");
}

/// **The engine holds five names beside each index**: no table and no index
/// takes one, in either order in the file, and none is the store's own. The
/// refusal names the index whose shadow name it is.
#[test]
fn an_index_shadow_name_is_taken_by_nothing() {
    for suffix in SEARCH_SHADOW_SUFFIXES {
        let shadow = format!("docs_search{suffix}");
        // A table after the index's table.
        bad(&with_second(&shadow, None), "table.0.search.name");
        // An index after it.
        bad(&with_second("notes", Some(&shadow)), "table.0.search.name");
        // A table before the index's table, which is then the second.
        bad(
            &format!("{}{EXAMPLE}", plain_table(&shadow, None)),
            "table.1.search.name",
        );
    }
    // A shadow name the store holds for itself: `field_elected_data` begins
    // with the election's indexes' prefix.
    bad(
        &example("name = \"docs_search\"", "name = \"field_elected\""),
        "table.0.search.name",
    );
}

/// **An index is not named `rank` or `rowid`**, which the engine keeps for
/// itself in every index: it refuses to stand the one, and no row goes into a
/// table whose index is the other. A table of either name stands.
///
/// Perturbation: judge an index's name by the table's rule alone, and both
/// parse.
#[test]
fn an_index_is_named_by_no_name_the_engine_keeps() {
    for kept in ["rank", "rowid"] {
        bad(&with_second("notes", Some(kept)), "table.1.search.name");
        let table = with_second(kept, Some("notes_search"));
        let file = parse_schema(table.as_bytes()).expect("a table of that name parses");
        assert_eq!(file.table[1].name, kept);
    }
}

/// **`columns` lists 1 to 32 of the table's `text` columns, each once**, and
/// none a name the engine keeps for itself in every index.
#[test]
fn an_index_holds_text_columns_of_its_table() {
    let columns = |to: &str| {
        example(
            "columns = [\"title\", \"body\"]",
            &format!("columns = {to}"),
        )
    };
    bad(&columns("[]"), "table.0.search.columns");
    bad(&columns("\"title\""), "table.0.search.columns");
    let past: Vec<&str> = std::iter::repeat_n("\"title\"", SCHEMA_COLUMN_BOUND + 1).collect();
    bad(
        &columns(&format!("[{}]", past.join(", "))),
        "table.0.search.columns",
    );
    bad(
        &columns("[\"title\", \"nope\"]"),
        "table.0.search.columns.1",
    );
    bad(&columns("[\"id\"]"), "table.0.search.columns.0");
    bad(
        &columns("[\"title\", \"title\"]"),
        "table.0.search.columns.1",
    );
    bad(&columns("[\"title\", 7]"), "table.0.search.columns.1");
    // `rank`, `rowid` and the index's own name are the engine's in every
    // index, a `text` column of the table though each is here.
    for kept in ["rank", "rowid", "docs_search"] {
        let source = example("name = \"title\"", &format!("name = \"{kept}\"")).replacen(
            "columns = [\"title\", \"body\"]",
            &format!("columns = [\"body\", \"{kept}\"]"),
            1,
        );
        bad(&source, "table.0.search.columns.1");
        parse_schema(
            source
                .replacen(&format!("[\"body\", \"{kept}\"]"), "[\"body\"]", 1)
                .as_bytes(),
        )
        .expect("the table holds the column, and the index leaves it out");
    }
}

/// **`tokenizer` is `unicode61` and nothing else.**
#[test]
fn an_index_takes_the_one_tokenizer() {
    for tokenizer in [
        "\"porter\"",
        "\"trigram\"",
        "\"ascii\"",
        "\"unicode61 remove_diacritics 2\"",
        "\"\"",
        "7",
    ] {
        bad(
            &example(
                "columns = [\"title\", \"body\"]",
                &format!("columns = [\"title\", \"body\"]\ntokenizer = {tokenizer}"),
            ),
            "table.0.search.tokenizer",
        );
    }
}

/// **A searched table is keyed by one `integer` column and is none of the
/// nine.**
#[test]
fn a_searched_table_is_keyed_by_one_integer_and_none_of_the_nine() {
    bad(
        &example("key = \"id\"", "key = [\"id\", \"title\"]"),
        "table.0.search",
    );
    bad(
        &example(
            "name = \"id\"\ntype = \"integer\"",
            "name = \"id\"\ntype = \"text\"",
        ),
        "table.0.search",
    );
    // `routes`, the ninth table and the file's last, is keyed by one integer
    // column and holds `text` columns, and takes no index for all that.
    let routes =
        format!("{NINE}\n[table.search]\nname = \"routes_search\"\ncolumns = [\"loop\"]\n");
    bad(&routes, "table.8.search");
    let mut file = parse_schema(NINE.as_bytes()).expect("the nine parse");
    file.table[8].search = Some(TableSearch {
        name: "routes_search".into(),
        columns: vec!["loop".into()],
        tokenizer: SearchTokenizer::Unicode61,
    });
    assert_eq!(
        fixed_tables_refusal(&file),
        Some("routes".into()),
        "the member's backstop refuses it too"
    );
}

/// **The member's members**: a `search` that is no table, a key outside the
/// three, and an absent `name` or `columns`, each by its place.
#[test]
fn an_index_refuses_by_its_place() {
    bad(
        &example("key = \"id\"", "key = \"id\"\nsearch = \"docs_search\"").replacen(
            "[table.search]\nname = \"docs_search\"\ncolumns = [\"title\", \"body\"]\n",
            "",
            1,
        ),
        "table.0.search",
    );
    assert_eq!(
        refusal(&example(
            "columns = [\"title\", \"body\"]",
            "columns = [\"title\", \"body\"]\nabout = \"The passages.\""
        )),
        (
            ConfigErrorKind::UnknownField,
            Some("table.0.search.about".into())
        )
    );
    assert_eq!(
        refusal(&example("name = \"docs_search\"\n", "")),
        (
            ConfigErrorKind::MissingField,
            Some("table.0.search.name".into())
        )
    );
    assert_eq!(
        refusal(&example("columns = [\"title\", \"body\"]\n", "")),
        (
            ConfigErrorKind::MissingField,
            Some("table.0.search.columns".into())
        )
    );
}

/// **No append names a searched table**: the same append parses where the
/// table carries no index, and refuses naming its `table` where it does.
#[test]
fn no_append_names_a_searched_table() {
    let origin = "[[table.column]]\nname = \"origin\"\ntype = \"text\"\nrequired = true\n\n";
    let append = "\n[[append]]\nname = \"keep\"\ntable = \"docs\"\nbinding = [\n  \
                  { column = \"origin\", input = \"origin\" },\n  \
                  { column = \"title\", input = \"noun\" },\n  \
                  { column = \"body\", input = \"received\" },\n]\n";
    let searched = format!(
        "{}{append}",
        example("[table.search]", &format!("{origin}[table.search]"))
    );
    bad(&searched, "append.0.table");
    let plain = searched.replacen(
        "[table.search]\nname = \"docs_search\"\ncolumns = [\"title\", \"body\"]\n",
        "",
        1,
    );
    assert_ne!(plain, searched);
    parse_schema(plain.as_bytes()).expect("the append parses where the table is not searched");
}
