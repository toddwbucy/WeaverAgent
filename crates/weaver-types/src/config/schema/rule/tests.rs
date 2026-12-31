//! A trace filter rule's parse, per `weaver-types-Spec` sections 2.1 and 5
//! and `state-management-spec-16` TF-RULE, TF-CARRY, TF-BOUND and TF-WRITE.
//! Each refusal is asked of a file that parses but for the one change, so a
//! test fails where its rule is removed from the parse.

use super::*;
use crate::config::{ConfigErrorKind, ElectedKindConfig, FieldName, StateElection};
use crate::{SCHEMA_ELECTION_BOUND, SCHEMA_FILE_BOUND, SCHEMA_RULE_BOUND, parse_schema};

/// The Spec's rule (TF-RULE) over a table in the shape a rule's table takes.
const CHAT: &str = r#"
[[table]]
name = "chat_turns"
key = "id"

[[table.column]]
name = "id"
type = "integer"
required = true

[[table.column]]
name = "event_run"
type = "text"
required = true

[[table.column]]
name = "event_sequence"
type = "text"
required = true

[[table.column]]
name = "origin"
type = "text"
required = true

[[table.column]]
name = "dialer"
type = "integer"
required = true

[[table.column]]
name = "request"
type = "text"
required = true

[[table.column]]
name = "turn"
type = "text"
required = false

[[rule]]
name = "chat_turns"
about = "Each turn the chat loop opened: who dialed and what was asked."
kind = "turn.started"
table = "chat_turns"
match = [{ path = "loop", equals = "chat" }]
copy = [
  { column = "dialer", path = "source.dialer" },
  { column = "request", path = "request" },
  { column = "turn", path = "envelope.turn" },
]
"#;

/// A rule's table with no column a rule must copy, so a rule over it may take
/// any kind and any copies.
const PLAIN: &str = r#"
[[table]]
name = "seen"
key = "id"

[[table.column]]
name = "id"
type = "integer"
required = true

[[table.column]]
name = "event_run"
type = "text"
required = true

[[table.column]]
name = "event_sequence"
type = "text"
required = true

[[table.column]]
name = "origin"
type = "text"
required = true

[[table.column]]
name = "what"
type = "json"
required = false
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

/// `CHAT` with its first `from` replaced by `to`.
fn chat(from: &str, to: &str) -> String {
    assert!(CHAT.contains(from), "{from}");
    CHAT.replacen(from, to, 1)
}

/// `PLAIN` with one rule of `kind` over it, holding `body`'s members.
fn plain(kind: &str, body: &str) -> String {
    format!("{PLAIN}\n[[rule]]\nname = \"r\"\nkind = \"{kind}\"\ntable = \"seen\"\n{body}\n")
}

/// **The Spec's rule parses**, with its kind, its conditions, its table and
/// its copies as the file writes them, and a file with no `[[rule]]` holds
/// none.
#[test]
fn a_rule_parses_as_the_spec_writes_it() {
    let file = parse_schema(CHAT.as_bytes()).expect("the rule parses");
    assert_eq!(
        file.rule,
        vec![TraceRule {
            name: "chat_turns".into(),
            about: Some("Each turn the chat loop opened: who dialed and what was asked.".into()),
            kind: "turn.started".into(),
            table: "chat_turns".into(),
            conditions: vec![RuleCondition {
                path: "loop".into(),
                equals: RuleValue::Text("chat".into()),
            }],
            copy: vec![
                RuleCopy {
                    column: "dialer".into(),
                    path: "source.dialer".into(),
                },
                RuleCopy {
                    column: "request".into(),
                    path: "request".into(),
                },
                RuleCopy {
                    column: "turn".into(),
                    path: "envelope.turn".into(),
                },
            ],
        }]
    );
    let none = parse_schema(PLAIN.as_bytes()).expect("a file with no rule parses");
    assert!(none.rule.is_empty());
    assert!(none.carried().is_empty());
}

/// **A rule's own members**: a key no member names refuses `UnknownField`, a
/// missing one `MissingField`, an `about` that is no string `BadValue`, and a
/// name outside the identifier rule `BadValue`, each naming its place.
#[test]
fn a_rules_members_refuse_by_their_place() {
    assert_eq!(
        refusal(&chat(
            "kind = \"turn.started\"",
            "kind = \"turn.started\"\nsql = \"x\""
        )),
        (ConfigErrorKind::UnknownField, Some("rule.0.sql".into()))
    );
    for (member, without) in [
        ("name", chat("name = \"chat_turns\"\nabout", "about")),
        ("kind", chat("kind = \"turn.started\"\n", "")),
        ("table", chat("table = \"chat_turns\"\nmatch", "match")),
    ] {
        assert_eq!(
            refusal(&without),
            (
                ConfigErrorKind::MissingField,
                Some(format!("rule.0.{member}"))
            ),
            "{member}"
        );
    }
    assert_eq!(
        refusal(&plain("load", "")),
        (ConfigErrorKind::MissingField, Some("rule.0.copy".into())),
        "`copy` is required, an empty list where the rule copies nothing"
    );
    bad(
        &chat(
            "about = \"Each turn the chat loop opened: who dialed and what was asked.\"",
            "about = 1",
        ),
        "rule.0.about",
    );
    bad(
        &chat("name = \"chat_turns\"\nabout", "name = \"Chat\"\nabout"),
        "rule.0.name",
    );
    bad(&plain("load", "copy = 1"), "rule.0.copy");
    bad(&plain("load", "copy = [1]"), "rule.0.copy.0");
    bad(&plain("load", "copy = []\nmatch = 1"), "rule.0.match");
}

/// **Query, append and rule names are unique in the file together**, a second
/// use refusing naming the second.
///
/// Perturbation: give the rules a name set of their own and each parses.
#[test]
fn a_rule_shares_its_name_with_no_query_append_or_rule() {
    let query = "\n[[query]]\nname = \"taken\"\nsql = \"SELECT 1\"\n";
    let rule = |name: &str| {
        format!("\n[[rule]]\nname = \"{name}\"\nkind = \"load\"\ntable = \"seen\"\ncopy = []\n")
    };
    bad(&format!("{PLAIN}{query}{}", rule("taken")), "rule.0.name");
    bad(
        &format!("{PLAIN}{}{}", rule("twice"), rule("twice")),
        "rule.1.name",
    );
    let ledger = concat!(
        "\n[[table]]\nname = \"ledger\"\nkey = \"id\"\n",
        "[[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n",
        "[[table.column]]\nname = \"origin\"\ntype = \"text\"\nrequired = true\n",
        "\n[[append]]\nname = \"taken\"\ntable = \"ledger\"\n",
        "binding = [{ column = \"origin\", input = \"origin\" }]\n",
    );
    bad(&format!("{PLAIN}{ledger}{}", rule("taken")), "rule.0.name");
    bad(
        &format!("{PLAIN}{query}{ledger}{}", rule("free")),
        "append.0.name",
    );
    parse_schema(format!("{PLAIN}{query}{}{}", rule("one"), rule("two")).as_bytes())
        .expect("distinct names parse");
}

/// **A rule's `kind` is one of `TRACE_KINDS` and none of the nine a rule never
/// names** (TF-RULE, TF-WRITE): `save_point`, `admin.act` and `tool.files`,
/// which the tee never carries, and `state.write`, `state.append`, `state.clear`,
/// `state.filtered`, `state.change` and `state.remove`, which are state's own
/// records. Every other kind of the
/// vocabulary parses, and a spelling outside it refuses, so a misspelled kind
/// never lays.
///
/// Perturbations: drop the refused-kinds check and each of the nine parses;
/// drop the `TRACE_KINDS` check and `turn.start` parses.
#[test]
fn a_rule_names_a_kind_of_the_vocabulary_and_none_of_the_nine() {
    let refused = [
        "save_point",
        "admin.act",
        "tool.files",
        "state.write",
        "state.append",
        "state.clear",
        "state.filtered",
        "state.change",
        "state.remove",
    ];
    let mut parsed = 0;
    for kind in TRACE_KINDS {
        let source = plain(kind, "copy = []");
        if refused.contains(&kind) {
            bad(&source, "rule.0.kind");
        } else {
            let file = parse_schema(source.as_bytes())
                .unwrap_or_else(|error| panic!("{kind} parses: {error:?}"));
            assert_eq!(file.rule[0].kind, kind);
            parsed += 1;
        }
    }
    assert_eq!(parsed, TRACE_KINDS.len() - refused.len());
    for kind in [
        "turn.start",
        "Turn.Started",
        "turn_started",
        "",
        "message.*",
    ] {
        bad(&plain(kind, "copy = []"), "rule.0.kind");
    }
    bad(&chat("kind = \"turn.started\"", "kind = 4"), "rule.0.kind");
}

/// **`TRACE_KINDS` is forty-four distinct spellings, and the list
/// `weaver-types-Spec` section 2.1 writes for Weaver Web**, read from the
/// Spec so the constant and the document cannot part.
///
/// Perturbation: respell one entry of the constant and the comparison with the
/// Spec's list fails.
#[test]
fn trace_kinds_is_the_specs_list() {
    assert_eq!(TRACE_KINDS.len(), 44);
    for (at, kind) in TRACE_KINDS.iter().enumerate() {
        assert!(!TRACE_KINDS[..at].contains(kind), "{kind} stands twice");
    }
    let spec = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/crates/weaver-types/weaver-types-Spec.md"
    ))
    .expect("the Spec reads");
    let start = spec
        .find("the forty-four spellings of `weaver-trace-Spec`")
        .expect("the Spec holds the list");
    let list = &spec[start..];
    let list = &list[list.find(':').expect("the list opens") + 1..];
    let list = &list[..list.find(". Weaver Web").expect("the list ends")];
    let written: Vec<&str> = list.split('`').skip(1).step_by(2).collect();
    assert_eq!(written, TRACE_KINDS, "the constant is the Spec's list");
}

/// **A rule holds 0 to 8 conditions** (`RULE_MATCH_BOUND`), each a `path` and
/// an `equals` that is a TOML string, integer or boolean. An absent `match`
/// and an empty one both match every event of the kind.
///
/// Perturbations: raise the bound and the ninth condition parses; admit any
/// TOML value and the float parses.
#[test]
fn a_rule_holds_at_most_eight_conditions_of_three_types() {
    let conditions = |count: usize| {
        let list: Vec<String> = (0..count)
            .map(|n| format!("{{ path = \"p{n}\", equals = {n} }}"))
            .collect();
        plain("load", &format!("copy = []\nmatch = [{}]", list.join(", ")))
    };
    assert_eq!(RULE_MATCH_BOUND, 8);
    let file = parse_schema(conditions(RULE_MATCH_BOUND).as_bytes()).expect("8 conditions parse");
    assert_eq!(file.rule[0].conditions.len(), 8);
    bad(&conditions(RULE_MATCH_BOUND + 1), "rule.0.match");

    for body in ["copy = []", "copy = []\nmatch = []"] {
        let file = parse_schema(plain("load", body).as_bytes()).expect("parses");
        assert!(file.rule[0].conditions.is_empty(), "{body}");
    }

    let equals = |value: &str| {
        plain(
            "load",
            &format!("copy = []\nmatch = [{{ path = \"a.b\", equals = {value} }}]"),
        )
    };
    for (value, read) in [
        ("\"chat\"", RuleValue::Text("chat".into())),
        ("\"7\"", RuleValue::Text("7".into())),
        ("7", RuleValue::Integer(7)),
        ("-9223372036854775808", RuleValue::Integer(i64::MIN)),
        ("true", RuleValue::Boolean(true)),
        ("false", RuleValue::Boolean(false)),
    ] {
        let file = parse_schema(equals(value).as_bytes()).expect("parses");
        assert_eq!(file.rule[0].conditions[0].equals, read, "{value}");
        assert_eq!(file.rule[0].conditions[0].path, "a.b");
    }
    for value in ["1.5", "[1]", "{ a = 1 }", "1979-05-27"] {
        bad(&equals(value), "rule.0.match.0.equals");
    }
    assert_eq!(
        refusal(&plain("load", "copy = []\nmatch = [{ path = \"a\" }]")),
        (
            ConfigErrorKind::MissingField,
            Some("rule.0.match.0.equals".into())
        )
    );
    assert_eq!(
        refusal(&plain("load", "copy = []\nmatch = [{ equals = 1 }]")),
        (
            ConfigErrorKind::MissingField,
            Some("rule.0.match.0.path".into())
        )
    );
    assert_eq!(
        refusal(&plain(
            "load",
            "copy = []\nmatch = [{ path = \"a\", equals = 1, not = 2 }]"
        )),
        (
            ConfigErrorKind::UnknownField,
            Some("rule.0.match.0.not".into())
        )
    );
    bad(
        &plain("load", "copy = []\nmatch = [{ path = 1, equals = 1 }]"),
        "rule.0.match.0.path",
    );
}

/// **A path is the election's dotted grammar**: not empty, and no empty
/// segment, in a condition and in a copy alike.
///
/// Perturbation: drop the path check and the empty path parses.
#[test]
fn a_path_is_not_empty_and_holds_no_empty_segment() {
    for path in ["", ".", "a..b", ".a", "a."] {
        bad(
            &plain(
                "load",
                &format!("copy = []\nmatch = [{{ path = \"{path}\", equals = 1 }}]"),
            ),
            "rule.0.match.0.path",
        );
        bad(
            &plain(
                "load",
                &format!("copy = [{{ column = \"what\", path = \"{path}\" }}]"),
            ),
            "rule.0.copy.0.path",
        );
    }
    parse_schema(
        plain(
            "load",
            "copy = [{ column = \"what\", path = \"a.b.c\" }]\nmatch = [{ path = \"d\", equals = 1 }]",
        )
        .as_bytes(),
    )
    .expect("dotted and single paths parse");
}

/// **A payload path only where the tee can carry it** (TF-RULE): a rule on
/// `turn.path` or `match` names no payload path, in a condition or a copy,
/// and copies the envelope's members alone; a rule on `message.system` names
/// top-level members alone.
///
/// Perturbations: let `turn.path` and `match` name payload paths and the
/// condition on `state` parses; let `message.system` name a dotted path and
/// `content.text` parses.
#[test]
fn a_payload_path_stands_only_where_the_tee_can_carry_it() {
    let envelope = concat!(
        "copy = [{ column = \"what\", path = \"envelope.session\" }]\n",
        "# every one of the five is an envelope member\n",
    );
    for kind in ["turn.path", "match"] {
        parse_schema(plain(kind, envelope).as_bytes())
            .unwrap_or_else(|error| panic!("{kind} copies the envelope: {error:?}"));
        parse_schema(plain(kind, "copy = []").as_bytes()).expect("and copies nothing");
        bad(
            &plain(
                kind,
                "copy = []\nmatch = [{ path = \"state\", equals = \"held\" }]",
            ),
            "rule.0.match.0.path",
        );
        bad(
            &plain(kind, "copy = [{ column = \"what\", path = \"state\" }]"),
            "rule.0.copy.0.path",
        );
        // A path under `envelope` that is none of the five is a payload path.
        bad(
            &plain(
                kind,
                "copy = [{ column = \"what\", path = \"envelope.wall_ms\" }]",
            ),
            "rule.0.copy.0.path",
        );
    }
    for path in [
        "envelope.session",
        "envelope.run",
        "envelope.turn",
        "envelope.kind",
        "envelope.sequence",
    ] {
        let source = plain(
            "match",
            &format!("copy = [{{ column = \"what\", path = \"{path}\" }}]"),
        );
        let file = parse_schema(source.as_bytes()).expect("an envelope member copies");
        assert_eq!(
            file.carried(),
            vec![ElectedKindConfig {
                kind: "match".into(),
                paths: Vec::new(),
            }],
            "{path} names no payload path"
        );
    }

    parse_schema(
        plain(
            "message.system",
            "copy = [{ column = \"what\", path = \"content\" }]\nmatch = [{ path = \"role\", equals = \"system\" }]",
        )
        .as_bytes(),
    )
    .expect("message.system names top-level members");
    parse_schema(
        plain(
            "message.system",
            "copy = [{ column = \"what\", path = \"envelope.turn\" }]",
        )
        .as_bytes(),
    )
    .expect("and the envelope's");
    bad(
        &plain(
            "message.system",
            "copy = []\nmatch = [{ path = \"content.text\", equals = \"x\" }]",
        ),
        "rule.0.match.0.path",
    );
    bad(
        &plain(
            "message.system",
            "copy = [{ column = \"what\", path = \"content.text\" }]",
        ),
        "rule.0.copy.0.path",
    );
    // Every other kind names dotted payload paths.
    parse_schema(
        plain(
            "message.user",
            "copy = [{ column = \"what\", path = \"content.text\" }]",
        )
        .as_bytes(),
    )
    .expect("message.user names a dotted path");
}

/// **No payload path begins at `envelope`** (TF-RULE): no kind's payload holds
/// such a member, so a condition under it, one of the five included, refuses,
/// and a copy under it that is none of the five does. A member whose name
/// only begins with the word is a payload's.
///
/// Perturbations: let a condition name one, and `envelope.turn` parses; let a
/// copy, and `envelope.wall_ms` does; judge by the word and not the segment,
/// and `envelopes` refuses.
#[test]
fn no_payload_path_begins_at_the_envelope() {
    for path in ["envelope", "envelope.turn", "envelope.kind", "envelope.a.b"] {
        bad(
            &plain(
                "message.user",
                &format!("copy = []\nmatch = [{{ path = \"{path}\", equals = \"x\" }}]"),
            ),
            "rule.0.match.0.path",
        );
    }
    for path in ["envelope", "envelope.wall_ms", "envelope.turn.id"] {
        bad(
            &plain(
                "message.user",
                &format!("copy = [{{ column = \"what\", path = \"{path}\" }}]"),
            ),
            "rule.0.copy.0.path",
        );
    }
    let near = "copy = [{ column = \"what\", path = \"envelopes.turn\" }]\n\
                match = [{ path = \"content.envelope\", equals = \"x\" }]";
    parse_schema(plain("message.user", near).as_bytes()).expect("a payload's own members");
}

/// **`table` names a declared table of the file, none of the nine and no
/// table an append names**, so a table takes rows from rules or from appends,
/// never both (TF-BESIDE).
///
/// Perturbation: drop the appends' check and the appended table parses. The
/// nine's refusal stands on two checks, since none of the nine carries the
/// three columns a rule's table must: with the named check dropped, the
/// shape's still refuses `routes` by the same place.
#[test]
fn a_rule_names_a_declared_table_no_append_names() {
    bad(
        &chat("table = \"chat_turns\"\nmatch", "table = \"nope\"\nmatch"),
        "rule.0.table",
    );
    bad(
        &chat("table = \"chat_turns\"\nmatch", "table = 3\nmatch"),
        "rule.0.table",
    );

    // An append's table, in a rule's shape too, takes no rule.
    let appended = format!(
        "{PLAIN}\n[[append]]\nname = \"note_it\"\ntable = \"seen\"\nbinding = [{}]\n{}",
        concat!(
            "{ column = \"origin\", input = \"origin\" }, ",
            "{ column = \"event_run\", input = \"turn\" }, ",
            "{ column = \"event_sequence\", input = \"turn\" }",
        ),
        "\n[[rule]]\nname = \"r\"\nkind = \"load\"\ntable = \"seen\"\ncopy = []\n"
    );
    bad(&appended, "rule.0.table");

    // One of the nine: `routes` in its one shape, which no rule may name.
    let routes = concat!(
        "[[table]]\nname = \"routes\"\nkey = \"position\"\n",
        "[[table.column]]\nname = \"position\"\ntype = \"integer\"\nrequired = true\n",
        "[[table.column]]\nname = \"caller_kind\"\ntype = \"text\"\nrequired = true\n",
        "[[table.column]]\nname = \"caller\"\ntype = \"integer\"\nrequired = true\n",
        "[[table.column]]\nname = \"loop\"\ntype = \"text\"\nrequired = true\n",
        "[[table.column]]\nname = \"approved_by\"\ntype = \"text\"\nrequired = true\n",
        "[[table.column]]\nname = \"approved_at\"\ntype = \"text\"\nrequired = true\n",
    );
    parse_schema(routes.as_bytes()).expect("routes parses alone");
    bad(
        &format!(
            "{routes}\n[[rule]]\nname = \"r\"\nkind = \"load\"\ntable = \"routes\"\ncopy = []\n"
        ),
        "rule.0.table",
    );
}

/// **No rule names a searched table** (`weaver-types-Spec` section 2.1): the
/// same rule parses where the table carries no index.
///
/// Perturbation: drop the index's check and the searched table takes the rule.
#[test]
fn no_rule_names_a_searched_table() {
    let searched = chat(
        "[[rule]]",
        "[table.search]\nname = \"chat_search\"\ncolumns = [\"request\"]\n\n[[rule]]",
    );
    bad(&searched, "rule.0.table");
    let (tables, _) = searched.split_once("[[rule]]").expect("the rule stands");
    parse_schema(tables.as_bytes()).expect("the searched table parses with no rule");
    parse_schema(CHAT.as_bytes()).expect("the rule parses where the table is not searched");
}

/// **The table's shape is the rule's to meet** (TF-RULE), each failure naming
/// `rule.<n>.table`: its key is one `integer` column, it carries the three
/// required `text` columns the member fills, and every other required column
/// has a copy.
///
/// Perturbations: drop the key's check and the text key parses; drop any of
/// the three from the filled columns and the file without it parses; drop the
/// coverage check and the rule without `request` parses.
#[test]
fn a_rules_table_meets_its_shape() {
    // The key: one integer column.
    bad(
        &chat(
            "name = \"id\"\ntype = \"integer\"",
            "name = \"id\"\ntype = \"text\"",
        ),
        "rule.0.table",
    );
    bad(
        &chat(
            "name = \"chat_turns\"\nkey = \"id\"",
            "name = \"chat_turns\"\nkey = [\"id\", \"request\"]",
        ),
        "rule.0.table",
    );
    // The three the member fills: present, required and text.
    for filled in ["event_run", "event_sequence", "origin"] {
        let column =
            format!("[[table.column]]\nname = \"{filled}\"\ntype = \"text\"\nrequired = true\n");
        bad(&chat(&column, ""), "rule.0.table");
        bad(
            &chat(
                &column,
                &format!(
                    "[[table.column]]\nname = \"{filled}\"\ntype = \"text\"\nrequired = false\n"
                ),
            ),
            "rule.0.table",
        );
        bad(
            &chat(
                &column,
                &format!(
                    "[[table.column]]\nname = \"{filled}\"\ntype = \"json\"\nrequired = true\n"
                ),
            ),
            "rule.0.table",
        );
    }
    // Every other required column has a copy; one that is not required may
    // go uncopied.
    bad(
        &chat("  { column = \"request\", path = \"request\" },\n", ""),
        "rule.0.table",
    );
    parse_schema(chat("  { column = \"turn\", path = \"envelope.turn\" },\n", "").as_bytes())
        .expect("a column that is not required may go uncopied");
}

/// **Each `copy` names a column of the table once**: not the key, which the
/// store assigns, and not one of the three the member fills (TF-ROW).
///
/// Perturbations: drop the key from the check and a copy of `id` parses; drop
/// the three and a copy of `origin` parses; drop the once-only rule and the
/// second copy of `request` parses.
#[test]
fn a_copy_names_a_column_of_the_table_once() {
    let third = "{ column = \"turn\", path = \"envelope.turn\" }";
    for column in [
        "id",
        "event_run",
        "event_sequence",
        "origin",
        "nope",
        "request",
    ] {
        bad(
            &chat(
                third,
                &format!("{{ column = \"{column}\", path = \"envelope.turn\" }}"),
            ),
            "rule.0.copy.2.column",
        );
    }
    bad(
        &chat(third, "{ column = 1, path = \"envelope.turn\" }"),
        "rule.0.copy.2.column",
    );
    bad(
        &chat(third, "{ column = \"turn\", path = 1 }"),
        "rule.0.copy.2.path",
    );
    assert_eq!(
        refusal(&chat(third, "{ column = \"turn\" }")),
        (
            ConfigErrorKind::MissingField,
            Some("rule.0.copy.2.path".into())
        )
    );
    assert_eq!(
        refusal(&chat(third, "{ path = \"envelope.turn\" }")),
        (
            ConfigErrorKind::MissingField,
            Some("rule.0.copy.2.column".into())
        )
    );
    assert_eq!(
        refusal(&chat(
            third,
            "{ column = \"turn\", path = \"envelope.turn\", input = \"turn\" }"
        )),
        (
            ConfigErrorKind::UnknownField,
            Some("rule.0.copy.2.input".into())
        )
    );
}

/// A table of 32 columns, the most a table holds: the key, the three the
/// member fills and 28 a rule may copy, `c0` to `c27`.
fn widest() -> String {
    let mut source = String::from("[[table]]\nname = \"wide\"\nkey = \"id\"\n");
    let column = |name: &str, kind: &str, required: bool| {
        format!("[[table.column]]\nname = \"{name}\"\ntype = \"{kind}\"\nrequired = {required}\n")
    };
    source.push_str(&column("id", "integer", true));
    for filled in ["event_run", "event_sequence", "origin"] {
        source.push_str(&column(filled, "text", true));
    }
    for n in 0..28 {
        source.push_str(&column(&format!("c{n}"), "json", false));
    }
    source
}

/// **A rule copies at most the table's columns, 32 at most** (TF-BOUND): the
/// 28 a table of 32 columns leaves to a rule parse, a 29th copy names a column
/// twice, and a list past 32 refuses naming `rule.<n>.copy`.
///
/// Perturbation: raise the list's bound and 33 copies refuse naming the
/// column instead of the list.
#[test]
fn a_rule_copies_at_most_the_tables_columns() {
    let copies = |count: usize| {
        let list: Vec<String> = (0..count)
            .map(|n| format!("{{ column = \"c{}\", path = \"p{n}\" }}", n % 28))
            .collect();
        format!(
            "{}\n[[rule]]\nname = \"r\"\nkind = \"load\"\ntable = \"wide\"\ncopy = [{}]\n",
            widest(),
            list.join(", ")
        )
    };
    let file = parse_schema(copies(28).as_bytes()).expect("28 copies parse");
    assert_eq!(file.rule[0].copy.len(), 28);
    bad(&copies(29), "rule.0.copy.28.column");
    bad(&copies(32), "rule.0.copy.28.column");
    bad(&copies(33), "rule.0.copy");
}

/// **At most 32 rules a file** (`SCHEMA_RULE_BOUND`), a thirty-third refusing
/// `BadValue` naming `rule`.
///
/// Perturbation: raise the bound and the thirty-third parses.
#[test]
fn the_rules_are_bounded() {
    assert_eq!(SCHEMA_RULE_BOUND, 32);
    let rule = |n: usize| {
        format!("\n[[rule]]\nname = \"r{n}\"\nkind = \"load\"\ntable = \"seen\"\ncopy = []\n")
    };
    let mut source = String::from(PLAIN);
    for n in 0..SCHEMA_RULE_BOUND {
        source.push_str(&rule(n));
    }
    let file = parse_schema(source.as_bytes()).expect("32 rules parse");
    assert_eq!(file.rule.len(), 32);
    source.push_str(&rule(99));
    bad(&source, "rule");
    bad(&format!("rule = 1\n{PLAIN}"), "rule");
    bad(&format!("rule = [1]\n{PLAIN}"), "rule.0");
}

/// **`SchemaFile::carried` resolves what the tee carries for the rules**
/// (TF-CARRY): for each kind a rule names, one entry with every payload path
/// its rules' conditions name and then every other their copies name, each in
/// the order the rules first name them, a path named twice standing once and an
/// envelope member adding none.
/// `keys` is unchanged by a rule, and the parse leaves the election's own
/// `carried` empty, since admin resolves it by this function.
///
/// **Every condition's path of a kind stands before any copy's**: the second
/// rule's condition `conversation` stands before the first rule's copies.
///
/// Perturbations: resolve a rule at a time and `conversation` stands last;
/// leave the conditions' paths out and `loop` is missing; take
/// the envelope's members for payload paths and `envelope.turn` is carried;
/// let a rule change `keys` and the election differs from the file's.
#[test]
fn carried_is_every_payload_path_the_rules_name() {
    let election = "\n[election]\nall-kinds = false\nkeys = [{ kind = \"turn.started\", paths = [\"request\"] }]\n";
    let more = concat!(
        "\n[[table]]\nname = \"seen\"\nkey = \"id\"\n",
        "[[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n",
        "[[table.column]]\nname = \"event_run\"\ntype = \"text\"\nrequired = true\n",
        "[[table.column]]\nname = \"event_sequence\"\ntype = \"text\"\nrequired = true\n",
        "[[table.column]]\nname = \"origin\"\ntype = \"text\"\nrequired = true\n",
        "[[table.column]]\nname = \"what\"\ntype = \"json\"\nrequired = false\n",
        "\n[[rule]]\nname = \"closes\"\nkind = \"turn.closed\"\ntable = \"seen\"\n",
        "match = [{ path = \"close\", equals = \"clean\" }]\n",
        "copy = [{ column = \"what\", path = \"reply\" }]\n",
        "\n[[rule]]\nname = \"opens\"\nkind = \"turn.started\"\ntable = \"seen\"\n",
        "match = [{ path = \"conversation\", equals = \"billing\" }, { path = \"loop\", equals = \"chat\" }]\n",
        "copy = [{ column = \"what\", path = \"request\" }]\n",
        "\n[[rule]]\nname = \"paths\"\nkind = \"turn.path\"\ntable = \"seen\"\n",
        "copy = [{ column = \"what\", path = \"envelope.sequence\" }]\n",
    );
    let file = parse_schema(format!("{CHAT}{more}{election}").as_bytes()).expect("parses");
    let entry = |kind: &str, paths: &[&str]| ElectedKindConfig {
        kind: kind.into(),
        paths: paths.iter().map(|path| path.to_string()).collect(),
    };
    assert_eq!(
        file.carried(),
        vec![
            entry(
                "turn.started",
                &["loop", "conversation", "source.dialer", "request"]
            ),
            entry("turn.closed", &["close", "reply"]),
            entry("turn.path", &[]),
        ]
    );
    assert_eq!(
        file.election,
        Some(StateElection {
            all_kinds: false,
            keys: vec![entry("turn.started", &["request"])],
            carried: Vec::new(),
        }),
        "the operator's election means what it meant"
    );
}

/// **The file's `[election]` never names `carried`**: one that does refuses
/// `UnknownField`, since the rules alone resolve it.
#[test]
fn the_files_election_never_names_carried() {
    assert_eq!(
        refusal(&format!(
            "{CHAT}\n[election]\nall-kinds = true\nkeys = []\ncarried = []\n"
        )),
        (
            ConfigErrorKind::UnknownField,
            Some("election.carried".into())
        )
    );
}

/// **The election with `carried` stays within `SCHEMA_ELECTION_BOUND`**
/// (TF-CARRY, TF-BOUND): the rendering the enter carries, the operator's
/// election with the rules' kinds and paths beside it, parses at 8192 bytes
/// and refuses `BadValue` naming `rule` a byte past, though the file is far
/// inside its own bound and the election alone inside its.
///
/// Perturbation: drop the check and the wide one parses.
#[test]
fn the_election_with_carried_is_bounded_by_its_rendering() {
    let with_path = |path: &str| {
        plain(
            "load",
            &format!("copy = []\nmatch = [{{ path = \"{path}\", equals = 1 }}]"),
        )
    };
    let rendered = |carried: Vec<ElectedKindConfig>| {
        serde_json::to_vec(&StateElection {
            carried,
            ..StateElection::default()
        })
        .unwrap()
        .len()
    };
    let frame = rendered(vec![ElectedKindConfig {
        kind: "load".into(),
        paths: vec![String::new()],
    }]);
    let at_bound = "a".repeat(SCHEMA_ELECTION_BOUND - frame);
    let file = parse_schema(with_path(&at_bound).as_bytes())
        .expect("an election with carried at the bound parses");
    assert_eq!(rendered(file.carried()), SCHEMA_ELECTION_BOUND);
    let past = "a".repeat(SCHEMA_ELECTION_BOUND - frame + 1);
    assert!(with_path(&past).len() < SCHEMA_FILE_BOUND);
    bad(&with_path(&past), "rule");

    // The operator's election counts toward the same rendering: one that
    // parses alone refuses naming `rule` once a rule's paths pass the bound
    // with it.
    let election =
        "\n[election]\nall-kinds = true\nkeys = [{ kind = \"load\", paths = [\"declaration\"] }]\n";
    parse_schema(format!("{PLAIN}{election}").as_bytes()).expect("the election alone parses");
    bad(&format!("{}{election}", with_path(&at_bound)), "rule");
}
