use super::*;

const PROBES: &str =
    include_str!("../../../../weaver-types/tests/fixtures/query-origin-probes.txt");
const PROBE_SCHEMA: &str =
    include_str!("../../../../weaver-types/tests/fixtures/schema-query-probes.toml");

/// Each probe line: its name, the member's verdict, the reading's verdict
/// and its statement.
fn probes() -> Vec<(&'static str, bool, bool, String)> {
    PROBES
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let mut parts = line.splitn(4, '|');
            let mut next = || parts.next().expect("four parts");
            let (name, member, admin, sql) = (next(), next(), next(), next());
            let admits = |verdict: &str| match verdict {
                "admit" => true,
                "refuse" => false,
                other => panic!("{name}: a verdict of {other}"),
            };
            (
                name,
                admits(member),
                admits(admin),
                sql.replace("\\n", "\n"),
            )
        })
        .collect()
}

/// **The reading answers each probe as the probes record, and agrees with
/// the member's proof on all but the gaps named**
/// (`weaver-admin-Spec` section 4). The member's own test asserts the
/// member's column (`weaver-state`, the proof at open), so the two are
/// measured against one list. Each probe stands as the one query of the
/// probe schema, through `query_hiding_origin`. Perturbations: read no
/// parenthesised table, take an alias or a common table expression's name
/// for the table, or count `origin` anywhere in the statement, and a probe
/// answers wrong.
#[test]
fn the_reading_answers_the_probes_and_agrees_but_for_the_named_gaps() {
    let probes = probes();
    assert!(probes.len() >= 40, "{} probes", probes.len());
    for (name, member, admin, sql) in probes {
        let source = format!(
            "{PROBE_SCHEMA}\n[[query]]\nname = \"probe\"\nsql = {}\n",
            toml::Value::String(sql.clone())
        );
        let schema = weaver_types::parse_schema(source.as_bytes()).expect("the probe parses");
        assert_eq!(
            query_hiding_origin(&schema).is_none(),
            admin,
            "{name}: {sql}"
        );
        if member != admin {
            let prefix = if admin { "gap-admits-" } else { "gap-refuses-" };
            assert!(
                name.starts_with(prefix),
                "{name} disagrees and is not a {prefix} gap"
            );
        } else {
            assert!(
                !name.starts_with("gap-"),
                "{name} agrees and is named a gap"
            );
        }
    }
}

/// **A rule's table is read as an append's is** (`state-management-spec-16`
/// TF-ROW): a query of one that selects no `origin` is refused by its place,
/// where the schema lays no append at all, and one that selects it, or reads
/// a table no rule names, is admitted. Perturbation: build the list from the
/// appends alone, and the first query passes.
#[test]
fn a_query_of_a_rules_table_selects_its_origin() {
    const RULED: &str =
        include_str!("../../../../weaver-types/tests/fixtures/schema-one-rule.toml");
    let hiding = |statements: &[&str]| {
        let queries: String = statements
            .iter()
            .enumerate()
            .map(|(at, sql)| format!("[[query]]\nname = \"q{at}\"\nsql = \"{sql}\"\n"))
            .collect();
        let source = format!("{RULED}\n{queries}");
        query_hiding_origin(&weaver_types::parse_schema(source.as_bytes()).expect("parses"))
    };
    assert_eq!(hiding(&["SELECT request FROM seen"]), Some(0));
    assert_eq!(
        hiding(&[
            "SELECT request, origin FROM seen",
            "SELECT k FROM notes",
            "SELECT count(*) FROM seen"
        ]),
        Some(2)
    );
    assert_eq!(hiding(&["SELECT * FROM seen", "SELECT k FROM notes"]), None);
}

/// **The tokens**: a word lowercased, a quoted identifier in each of its
/// three quotings keeping its mark and its whole text, a string literal as
/// one `'`, comments dropped and every other mark its own token.
/// Perturbation: drop the quoted identifier's mark, or read a literal as its
/// words, and this fails.
#[test]
fn the_tokens_keep_quoted_names_and_drop_literals_and_comments() {
    assert_eq!(
        sql_tokens("SELECT \"From\", `a b`, [c] FROM t -- x\n/* y */ WHERE k = 'from ledger'"),
        [
            "select", "\"from", ",", "\"a b", ",", "\"c", "from", "t", "where", "k", "=", "'"
        ]
    );
    assert!(!is_name("from"));
    assert!(is_name("\"from"));
    assert_eq!(ident("\"from"), "from");
}

/// **A `FROM` list ends at the clause after it**, so a word after a comma in
/// `ORDER BY` or `GROUP BY` is no table, and a word after `WHERE` is none;
/// `JOIN` reads its table, and a parenthesis opening tables keeps them in the
/// first select's own `FROM`. Perturbation: keep the list open past `WHERE`
/// or `ORDER`, or read a parenthesis as an expression, and this fails.
#[test]
fn a_from_list_ends_at_the_clause_after_it() {
    let tables = |sql: &str| {
        read_tables(&sql_tokens(sql))
            .into_iter()
            .map(|read| (read.table, read.direct, read.alias))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        tables("SELECT k FROM other WHERE k IN (1, 2) ORDER BY k, ledger"),
        [("other".to_string(), true, None)]
    );
    assert_eq!(
        tables("SELECT k FROM other o GROUP BY k, ledger"),
        [("other".to_string(), true, Some("o".to_string()))]
    );
    assert_eq!(
        tables("SELECT 1 FROM (other JOIN main.ledger AS l ON 1), (SELECT 1 FROM x)"),
        [
            ("other".to_string(), true, None),
            ("ledger".to_string(), true, Some("l".to_string())),
            ("x".to_string(), false, None),
        ]
    );
    assert_eq!(
        tables("SELECT 1 FROM a UNION SELECT 1 FROM b"),
        [
            ("a".to_string(), true, None),
            ("b".to_string(), false, None)
        ]
    );
}

/// **The first select list stops at its own `FROM`**, so a column named
/// after it is not selected, and each item loses its alias. Perturbation:
/// read past `FROM`, or keep the alias, and this fails.
#[test]
fn the_first_select_list_stops_at_its_from() {
    let items = |sql: &str| first_select_items(&sql_tokens(sql));
    assert_eq!(
        items("SELECT body, f(a, b) AS c FROM ledger WHERE origin = 1"),
        [
            vec!["body".to_string()],
            ["f", "(", "a", ",", "b", ")"].map(String::from).to_vec()
        ]
    );
    assert_eq!(
        items("WITH c AS (SELECT origin FROM ledger) SELECT DISTINCT l.origin o FROM c"),
        [["l", ".", "origin"].map(String::from).to_vec()]
    );
    assert!(items("VALUES (1)").is_empty());
}
