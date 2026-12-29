//! conforms: web-a-schema-file-is-the-agents-grammar-as-read
//!
//! A table's search index and a trace filter rule against the agent's
//! grammar as read: WeaverAgent's own fixtures byte for byte, each refusal
//! at the member the agent's parse names, and both written back whole.

use super::rule::{MATCH_BOUND, REFUSED_KINDS, RULES_BOUND, TRACE_KINDS, carried};
use super::*;
use crate::examples::{ORIGIN_PROBES, PROBES, RULE, SEARCH};

const COPY: &str = include_str!("schema-file-60c253e3.md");

/// **The fixtures are the agent's bytes.**
#[test]
fn the_fixtures_are_the_agents_byte_for_byte() {
    for (text, sum) in [
        (
            SEARCH,
            "969b021954977e4764cefb2a978a1ab1bb4ff0e63e038a44537e449632ecac78",
        ),
        (
            RULE,
            "c92086c4e745f98ad6886099054d8e2d29a223744f012d4ce764176296ff8134",
        ),
        (
            PROBES,
            "89813cc3d73313ae42911e9bad137aeea75bc68c2b91f6b361fce00311347ed7",
        ),
        (
            ORIGIN_PROBES,
            "829f1bc4c822fd56b79ba0dca764df805c9af90aaad5784c3c02f28eb0ae81eb",
        ),
    ] {
        assert_eq!(crate::link::admin_service::sha256_hex(text.as_bytes()), sum);
    }
}

/// The copy's prose, its line breaks as spaces.
fn prose() -> String {
    COPY.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The passage's names in backticks between two phrases.
fn named<'a>(prose: &'a str, from: &str, to: &str) -> Vec<&'a str> {
    let start = prose.find(from).expect(from) + from.len();
    let end = start + prose[start..].find(to).expect(to);
    prose[start..end].split('`').skip(1).step_by(2).collect()
}

/// **A rule's kinds, its refused eight, its bounds and an index's shadow
/// names are the copy's**, in its order.
#[test]
fn the_rules_and_the_indexs_words_are_the_agents_as_read() {
    let prose = prose();
    assert_eq!(
        named(
            &prose,
            "the thirty-eight spellings of `weaver-trace-Spec` section 3:",
            "Weaver Web checks"
        ),
        TRACE_KINDS
    );
    assert_eq!(
        named(
            &prose,
            "`kind` is one of `TRACE_KINDS` and none of",
            ", naming `rule.<n>.kind`"
        ),
        REFUSED_KINDS
    );
    assert_eq!(
        named(&prose, "its shadow tables:", "No table and no index"),
        search::SHADOW_SUFFIXES
            .map(|suffix| format!("<name>{suffix}"))
            .to_vec()
    );
    for phrase in [
        format!("from 0 to {RULES_BOUND} rules a file"),
        format!("`match` holds at most {MATCH_BOUND} conditions"),
        format!("`columns` lists 1 to {COLUMNS_BOUND} of the table's columns"),
    ] {
        assert!(prose.contains(&phrase), "{phrase}");
    }
}

/// **The agent's fixtures parse as it reads them**, and each writes back to
/// the same parts: the index after its table's columns, the rule with its
/// condition and its copies.
///
/// Perturbations: leave the search index, or the rules, out of
/// `write::write`, and the fixture holding one writes back without it.
#[test]
fn the_fixtures_parse_and_write_back_whole() {
    let searched = parse(SEARCH.as_bytes()).unwrap();
    let index = searched.table("docs").unwrap().search.clone().unwrap();
    assert_eq!(index.name, "docs_search");
    assert_eq!(index.columns, ["title", "body"]);
    assert_eq!(index.tokenizer, None);

    let ruled = parse(RULE.as_bytes()).unwrap();
    assert!(ruled.ruled("seen") && !ruled.ruled("notes"));
    let rule = &ruled.rules[0];
    assert_eq!(
        (rule.name.as_str(), rule.kind.as_str()),
        ("chat_turns", "turn.started")
    );
    assert_eq!(rule.conditions[0].equals, rule::Equals::Text("chat".into()));
    assert_eq!(rule.copies[0].path, "request");

    // Every member stated, each kind of value a condition compares with,
    // and a rule copying nothing.
    let full = RULE
        .replace("name = \"chat_turns\"", "name = \"chat_turns\"\nabout = \"Each \\\"chat\\\" turn.\"")
        .replace(
            "match = [{ path = \"loop\", equals = \"chat\" }]",
            "match = [{ path = \"loop\", equals = \"ch\\\"at\" }, { path = \"channel\", equals = -3 }, { path = \"a.b\", equals = true }]",
        )
        + "\n[[rule]]\nname = \"bare\"\nkind = \"fault\"\ntable = \"seen\"\ncopy = []\n";
    let stated = SEARCH.replace(
        "columns = [\"title\", \"body\"]",
        "columns = [\"title\", \"body\"]\ntokenizer = \"unicode61\"",
    );
    for text in [SEARCH, RULE, PROBES, &full, &stated] {
        let file = parse(text.as_bytes()).unwrap();
        let written = write::write(&file);
        assert_eq!(parse(written.as_bytes()).unwrap(), file, "{written}");
    }
    assert!(!write::write(&searched).contains("tokenizer"));
}

/// The refusal of `text`, as its word and its field.
fn refused_at(text: &str) -> (Word, String) {
    let r = parse(text.as_bytes()).expect_err(text);
    (r.word, r.field)
}

/// `text` with `from`, which it holds, replaced by `to`.
fn with(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "{from}");
    text.replacen(from, to, 1)
}

/// **Each refusal of a search index names the member the agent's names.**
///
/// Perturbation: drop `search::judge_shadows`, and a table named
/// `docs_search_data` parses.
#[test]
fn each_refusal_of_a_search_index_names_its_member() {
    const NAME: &str = "name = \"docs_search\"";
    const COLUMNS: &str = "columns = [\"title\", \"body\"]";
    let columns = |list: &str| with(SEARCH, COLUMNS, &format!("columns = {list}"));
    let named_as = |name: &str| with(SEARCH, NAME, &format!("name = \"{name}\""));
    let second = |name: &str| {
        format!(
            "{SEARCH}\n[[table]]\nname = \"{name}\"\nkey = \"k\"\n[[table.column]]\nname = \"k\"\ntype = \"text\"\nrequired = true\n"
        )
    };
    let text_key = with(SEARCH, "type = \"integer\"", "type = \"text\"");
    let bad = Word::BadValue;
    for (text, word, field) in [
        (
            "[[table]]\nname = \"t\"\nkey = \"k\"\nsearch = 1\ncolumn = [{ name = \"k\", type = \"integer\", required = true }]\n".to_owned(),
            bad,
            "table.0.search",
        ),
        (with(SEARCH, NAME, &format!("{NAME}\nweight = 1")), Word::UnknownField, "table.0.search.weight"),
        (with(SEARCH, NAME, ""), Word::MissingField, "table.0.search.name"),
        (with(SEARCH, COLUMNS, ""), Word::MissingField, "table.0.search.columns"),
        (named_as("Docs"), bad, "table.0.search.name"),
        (named_as("event"), bad, "table.0.search.name"),
        (named_as("sqlite_docs"), bad, "table.0.search.name"),
        (named_as("rank"), bad, "table.0.search.name"),
        (named_as("rowid"), bad, "table.0.search.name"),
        (named_as("docs"), bad, "table.0.search.name"),
        (columns("\"title\""), bad, "table.0.search.columns"),
        (columns("[]"), bad, "table.0.search.columns"),
        (columns("[\"title\", \"title\"]"), bad, "table.0.search.columns.1"),
        (columns("[\"id\"]"), bad, "table.0.search.columns.0"),
        (columns("[\"title\", \"nope\"]"), bad, "table.0.search.columns.1"),
        (columns("[1]"), bad, "table.0.search.columns.0"),
        (with(SEARCH, NAME, &format!("{NAME}\ntokenizer = \"porter\"")), bad, "table.0.search.tokenizer"),
        (text_key, bad, "table.0.search"),
        // The index stands in the tables' namespace, and so do its shadows.
        (second("docs_search"), bad, "table.1.name"),
        (second("docs_search_data"), bad, "table.0.search.name"),
        (second("docs_search_config"), bad, "table.0.search.name"),
        // No append and no rule names a searched table.
        (
            format!("{SEARCH}\n[[append]]\nname = \"a\"\ntable = \"docs\"\nbinding = [{{ column = \"body\", input = \"received\" }}]\n"),
            bad,
            "append.0.table",
        ),
        (
            format!("{SEARCH}\n[[rule]]\nname = \"r\"\nkind = \"fault\"\ntable = \"docs\"\ncopy = []\n"),
            bad,
            "rule.0.table",
        ),
    ] {
        assert_eq!(refused_at(&text), (word, field.to_owned()), "{text}");
    }
    // An index's own name is no column of it, though the table may carry
    // the column.
    let own = with(
        &with(SEARCH, "name = \"title\"", "name = \"docs_search\""),
        COLUMNS,
        "columns = [\"docs_search\"]",
    );
    assert_eq!(
        refused_at(&own),
        (bad, "table.0.search.columns.0".to_owned())
    );
    // None of the nine carries one.
    let mut tools = fixed::shape("tools").unwrap().table();
    let first = tools.columns[0].name.clone();
    tools.search = Some(search::Search {
        name: "tools_search".to_owned(),
        columns: vec![first],
        tokenizer: None,
    });
    let r = fixed::judge(&tools, "table.0").expect_err("a searched fixed table");
    assert_eq!((r.word, r.field.as_str()), (bad, "table.0.search"));
}

/// **Each refusal of a rule names the member the agent's names.**
///
/// Perturbations: drop `carriable`, and the rule on `turn.path` parses;
/// drop the check that no append names the table, and the shared table
/// parses.
#[test]
fn each_refusal_of_a_rule_names_its_member() {
    const KIND: &str = "kind = \"turn.started\"";
    const MATCH: &str = "match = [{ path = \"loop\", equals = \"chat\" }]";
    const COPIED: &str = "{ column = \"request\", path = \"request\" },";
    let kind = |k: &str| with(RULE, KIND, &format!("kind = \"{k}\""));
    let matched = |m: &str| with(RULE, MATCH, &format!("match = {m}"));
    let copied = |c: &str| with(RULE, COPIED, c);
    let on = |t: &str| with(RULE, "table = \"seen\"", &format!("table = \"{t}\""));
    let nine = "{ path = \"a\", equals = 1 }, ".repeat(MATCH_BOUND + 1);
    let copy_list = "copy = [\n  { column = \"request\", path = \"request\" },\n]";
    let more = "\n[[rule]]\nname = \"chat_turns\"\nkind = \"fault\"\ntable = \"seen\"\ncopy = []\n";
    let many: String = (0..=RULES_BOUND)
        .map(|n| {
            format!("\n[[rule]]\nname = \"r{n}\"\nkind = \"fault\"\ntable = \"seen\"\ncopy = []\n")
        })
        .collect();
    let bad = Word::BadValue;
    for (text, word, field) in [
        ("rule = 1".to_owned(), bad, "rule"),
        ("rule = [1]".to_owned(), bad, "rule.0"),
        (
            with(RULE, KIND, &format!("{KIND}\nwhen = 1")),
            Word::UnknownField,
            "rule.0.when",
        ),
        (
            with(RULE, "name = \"chat_turns\"", ""),
            Word::MissingField,
            "rule.0.name",
        ),
        (with(RULE, KIND, ""), Word::MissingField, "rule.0.kind"),
        (with(RULE, copy_list, ""), Word::MissingField, "rule.0.copy"),
        (kind("turn.begun"), bad, "rule.0.kind"),
        (kind("state.filtered"), bad, "rule.0.kind"),
        (kind("save_point"), bad, "rule.0.kind"),
        (on("nowhere"), bad, "rule.0.table"),
        (on("notes"), bad, "rule.0.table"),
        (
            with(
                RULE,
                "\"origin\", type = \"text\", required = true",
                "\"origin\", type = \"text\", required = false",
            ),
            bad,
            "rule.0.table",
        ),
        (
            with(
                RULE,
                "{ name = \"event_run\", type = \"text\", required = true },",
                "",
            ),
            bad,
            "rule.0.table",
        ),
        // A required column no copy fills.
        (
            with(
                RULE,
                "\"request\", type = \"text\", required = false",
                "\"request\", type = \"text\", required = true",
            )
            .replacen(COPIED, "", 1),
            bad,
            "rule.0.table",
        ),
        (matched("1"), bad, "rule.0.match"),
        (matched(&format!("[{nine}]")), bad, "rule.0.match"),
        (
            matched("[{ path = \"\", equals = 1 }]"),
            bad,
            "rule.0.match.0.path",
        ),
        (
            matched("[{ path = \"a..b\", equals = 1 }]"),
            bad,
            "rule.0.match.0.path",
        ),
        (
            matched("[{ path = \"envelope.run\", equals = 1 }]"),
            bad,
            "rule.0.match.0.path",
        ),
        (
            matched("[{ path = \"a\" }]"),
            Word::MissingField,
            "rule.0.match.0.equals",
        ),
        (
            matched("[{ path = \"a\", equals = 1.5 }]"),
            bad,
            "rule.0.match.0.equals",
        ),
        (
            matched("[{ path = \"a\", equals = 1, not = 1 }]"),
            Word::UnknownField,
            "rule.0.match.0.not",
        ),
        (
            copied("{ column = \"nope\", path = \"a\" },"),
            bad,
            "rule.0.copy.0.column",
        ),
        (
            copied("{ column = \"id\", path = \"a\" },"),
            bad,
            "rule.0.copy.0.column",
        ),
        (
            copied("{ column = \"origin\", path = \"a\" },"),
            bad,
            "rule.0.copy.0.column",
        ),
        (
            copied(
                "{ column = \"request\", path = \"a\" }, { column = \"request\", path = \"b\" },",
            ),
            bad,
            "rule.0.copy.1.column",
        ),
        (
            copied("{ column = \"request\", path = \"envelope.id\" },"),
            bad,
            "rule.0.copy.0.path",
        ),
        (
            copied("{ column = \"request\", path = \"a.\" },"),
            bad,
            "rule.0.copy.0.path",
        ),
        // A payload path only where the tee can carry it.
        (
            with(&kind("turn.path"), MATCH, ""),
            bad,
            "rule.0.copy.0.path",
        ),
        (kind("match"), bad, "rule.0.match.0.path"),
        (
            with(
                &kind("message.system"),
                "path = \"request\"",
                "path = \"a.b\"",
            ),
            bad,
            "rule.0.copy.0.path",
        ),
        (format!("{RULE}{more}"), bad, "rule.1.name"),
        (format!("{RULE}{many}"), bad, "rule"),
        // The bound is judged before any entry is.
        (
            format!("{RULE}\n[[query]]\nname = \"chat_turns\"\nsql = \"SELECT k FROM notes\"\n"),
            bad,
            "rule.0.name",
        ),
        (
            format!(
                "{RULE}\n[[append]]\nname = \"a\"\ntable = \"seen\"\nbinding = [{{ column = \"origin\", input = \"origin\" }}, {{ column = \"event_run\", input = \"turn\" }}, {{ column = \"event_sequence\", input = \"time\" }}]\n"
            ),
            bad,
            "rule.0.table",
        ),
    ] {
        assert_eq!(refused_at(&text), (word, field.to_owned()), "{text}");
    }
    // What it admits: the envelope's five on any kind, a dotted path, and
    // no condition.
    for text in [
        with(
            &with(&kind("turn.path"), MATCH, ""),
            "path = \"request\"",
            "path = \"envelope.turn\"",
        ),
        copied("{ column = \"request\", path = \"a.b\" },"),
        kind("message.system"),
    ] {
        assert!(parse(text.as_bytes()).is_ok(), "{text}");
    }
}

/// **The election with what the rules read is bounded, and only where a
/// rule stands**: an election the bound holds alone is refused naming
/// `rule` once a rule's paths pass it, the default election and every
/// path counted once, conditions first.
///
/// Perturbation: judge the rendering without `carried`, and the long rules
/// parse.
#[test]
fn the_election_with_the_rules_paths_is_bounded() {
    let two = format!(
        "{RULE}\n[[rule]]\nname = \"again\"\nkind = \"turn.started\"\ntable = \"seen\"\nmatch = [{{ path = \"channel\", equals = 1 }}, {{ path = \"loop\", equals = \"x\" }}]\ncopy = [{{ column = \"request\", path = \"envelope.kind\" }}]\n"
    );
    let entries = carried(&parse(two.as_bytes()).unwrap().rules);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].kind, "turn.started");
    assert_eq!(entries[0].paths, ["loop", "channel", "request"]);

    let rules = |long: usize| -> String {
        let more: String = (0..8)
            .map(|n| {
                let paths: Vec<String> = (0..MATCH_BOUND)
                    .map(|m| format!("{{ path = \"p{n}{m}{}\", equals = 1 }}", "a".repeat(long)))
                    .collect();
                format!(
                    "\n[[rule]]\nname = \"r{n}\"\nkind = \"fault\"\ntable = \"seen\"\nmatch = [{}]\ncopy = []\n",
                    paths.join(", ")
                )
            })
            .collect();
        format!("{RULE}{more}")
    };
    assert!(parse(rules(110).as_bytes()).is_ok());
    assert_eq!(refused_at(&rules(130)), (Word::BadValue, "rule".to_owned()));
}
