//! **The docs lookup loop's schema example**
//! (`docs/crates/weaver-harness/Loops/docs-lookup-schema.toml`, its section 4):
//! the file parses, its two named queries prove, and each answers what the
//! loop reads. The rows of `docs` land as Install state's do, and the tool
//! results as the tee's distillates do.

use std::time::Instant;

use weaver_traits::{ContentBlock, ToolResultBlock};
use weaver_types::write_grammar::Strict;

use super::*;
use crate::store::{QUERY_TIME_BOUND, QueryAnswer};

const EXAMPLE: &str =
    include_str!("../../../../../../../docs/crates/weaver-harness/Loops/docs-lookup-schema.toml");

fn example() -> Sqlite {
    let schema = weaver_types::parse_schema(EXAMPLE.as_bytes()).expect("the example parses");
    let election = schema.election.as_ref().expect("the example elects");
    assert!(election.all_kinds, "every kind's envelope crosses");
    assert_eq!(election.keys.len(), 1);
    assert_eq!(election.keys[0].kind, "message.tool_result");
    assert_eq!(election.keys[0].paths, ["content"]);
    let mut store = Sqlite::stand().expect("stands");
    store.stand_schema(&schema).expect("the queries prove");
    store
}

/// The corpus's shape: an inherited member under the class that defines it,
/// a class under its alias, and one alias on two rows.
fn library() -> Sqlite {
    let mut store = example();
    store
        .land(&install_write(
            "r-0",
            1,
            "docs_package",
            r#"[{"name":"pandas","version":"2.0.3"},{"name":"scikit-learn","version":"1.3.1"}]"#,
        ))
        .expect("the packages land");
    store
        .land(&install_write(
            "r-0",
            2,
            "docs",
            r#"[{"id":1,"name":"pandas.core.generic.NDFrame.to_csv","kind":"method","package":"pandas","signature":"def to_csv(self, sep=',')","body":"Write object to a comma-separated values (csv) file."},
                {"id":2,"name":"pandas.core.frame.DataFrame","kind":"class","package":"pandas","signature":"class DataFrame(NDFrame)","aliases":"pandas.DataFrame pandas.core.api.DataFrame","body":"Two-dimensional tabular data. See to_csv."},
                {"id":3,"name":"sklearn.linear_model._base.LinearRegression","kind":"class","package":"scikit-learn","signature":"class LinearRegression","aliases":"sklearn.linear_model.LinearRegression","body":"Ordinary least squares."},
                {"id":4,"name":"sklearn.metrics.pairwise.kernel_metrics","kind":"function","package":"scikit-learn","signature":"def kernel_metrics()","aliases":"sklearn.metrics.metrics","body":"Valid metrics."},
                {"id":5,"name":"sklearn.metrics._scorer.get_scorer","kind":"function","package":"scikit-learn","signature":"def get_scorer(scoring)","aliases":"sklearn.metrics.metrics","body":"Get a scorer."}]"#,
        ))
        .expect("the names land");
    store
}

fn ask(store: &Sqlite, name: &str, parameters: &[(String, Strict)]) -> QueryAnswer {
    store
        .query(name, parameters, Instant::now() + QUERY_TIME_BOUND)
        .expect("the store answers")
}

fn answered(answer: QueryAnswer) -> serde_json::Value {
    match answer {
        QueryAnswer::Answered(value) => serde_json::from_str(&value).expect("the answer parses"),
        refused => panic!("refused: {refused:?}"),
    }
}

/// `find_docs` over one MATCH text: its answer whole.
fn find(store: &Sqlite, q: &str) -> serde_json::Value {
    answered(ask(
        store,
        "find_docs",
        &[("q".to_string(), Strict::Str(q.to_string()))],
    ))
}

fn names(answer: &serde_json::Value) -> Vec<&str> {
    answer["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row[0].as_str().expect("a name"))
        .collect()
}

/// **`find_docs` answers the names the loop seeks**, in the search text the
/// loop writes, and the columns the loop reads: a dotted name, a name through
/// its alias, an alias on two rows, an inherited member that has no row under
/// its subclass and is found by its own name, and a member inside its
/// package. Perturbations, each in the example: leave `aliases` out of the
/// index and the search is refused; drop the arm that places a whole name
/// first and the dotted row is no longer exact.
#[test]
fn find_docs_answers_the_names_the_loop_seeks() {
    let store = library();
    let dotted = find(
        &store,
        r#"{name aliases} : "pandas.core.generic.NDFrame.to_csv""#,
    );
    assert_eq!(
        dotted["columns"],
        serde_json::json!([
            "name",
            "kind",
            "package",
            "version",
            "signature",
            "aliases",
            "body",
            "exact"
        ])
    );
    assert_eq!(
        dotted["rows"],
        serde_json::json!([[
            "pandas.core.generic.NDFrame.to_csv",
            "method",
            "pandas",
            "2.0.3",
            "def to_csv(self, sep=',')",
            null,
            "Write object to a comma-separated values (csv) file.",
            1
        ]])
    );
    for (q, found) in [
        (
            r#"{name aliases} : "sklearn.linear_model.LinearRegression""#,
            vec!["sklearn.linear_model._base.LinearRegression"],
        ),
        (
            r#"{name aliases} : "sklearn.metrics.metrics""#,
            vec![
                "sklearn.metrics._scorer.get_scorer",
                "sklearn.metrics.pairwise.kernel_metrics",
            ],
        ),
        (r#"{name aliases} : "DataFrame.to_csv""#, vec![]),
        (
            r#"{name aliases} : "to_csv""#,
            vec!["pandas.core.generic.NDFrame.to_csv"],
        ),
        (
            r#"{name aliases} : "to_csv" AND {name aliases} : "pandas""#,
            vec!["pandas.core.generic.NDFrame.to_csv"],
        ),
        (
            r#"{name aliases} : "to_csv" AND {name aliases} : "sklearn""#,
            vec![],
        ),
    ] {
        let answer = find(&store, q);
        let mut held = names(&answer);
        held.sort_unstable();
        assert_eq!(held, found, "{q}");
    }
}

/// **A quote in the search text is the module's error and never a wider
/// search**: an unbalanced one answers `engine`, and the store answers the
/// next query. The loop sends no quote but its own, so it never meets this.
#[test]
fn a_quote_in_the_search_text_answers_engine() {
    let store = library();
    let refused = ask(
        &store,
        "find_docs",
        &[(
            "q".to_string(),
            Strict::Str(r#"{name aliases} : "to"csv""#.to_string()),
        )],
    );
    assert_eq!(refused, QueryAnswer::Refused("engine"));
    assert_eq!(
        names(&find(&store, r#"{name aliases} : "NDFrame.to_csv""#)),
        ["pandas.core.generic.NDFrame.to_csv"]
    );
}

/// One event of a turn, as the tee's distillate carries it.
fn event(turn: &str, sequence: i64, kind: &str, content: Option<&str>) -> Distillate {
    Distillate {
        session: "s-1".into(),
        run: "r-1".into(),
        turn: Some(turn.into()),
        kind: kind.into(),
        sequence,
        pairs: content
            .map(|text| {
                (
                    "content".to_string(),
                    serde_json::to_string(&[ContentBlock::ToolResult(ToolResultBlock {
                        content: text.into(),
                    })])
                    .expect("the floor renders the block"),
                )
            })
            .into_iter()
            .collect(),
    }
}

/// `last_tool_result`'s rows.
fn last(store: &Sqlite) -> serde_json::Value {
    let answer = answered(ask(store, "last_tool_result", &[]));
    assert_eq!(answer["columns"], serde_json::json!(["content"]));
    answer["rows"].clone()
}

/// **`last_tool_result` answers the open turn's newest tool result and no
/// older turn's**, as the bytes the model saw: no row before any, the newest
/// of two, no row once a later turn opened, that turn's own after it, and a
/// null where the election carried no text. Perturbations: leave the turn's
/// comparison out and the older turn's failure answers in the new turn; order
/// by the oldest and the first result answers; join `part` inside and the
/// text-less event answers no row.
#[test]
fn last_tool_result_answers_the_open_turn_alone() {
    let failed = r#"{"id":"0123456789abcdef","exit":1,"stdout":"","stderr":"Traceback: \"a\"\n","stdout_dropped":0,"stderr_dropped":0,"wall_ms":41}"#;
    let ended = r#"{"id":"0123456789abcdee","exit":0,"stdout":"2\n","stderr":"","stdout_dropped":0,"stderr_dropped":0,"wall_ms":40}"#;
    let mut store = example();
    let mut land = |store: &mut Sqlite, turn: &str, n: i64, kind: &str, content: Option<&str>| {
        store.land(&event(turn, n, kind, content)).expect("lands");
    };
    let none = serde_json::json!([]);
    assert_eq!(last(&store), none, "no turn");
    land(&mut store, "t-1", 1, "turn.started", None);
    assert_eq!(last(&store), none, "a turn with no tool result");
    land(&mut store, "t-1", 2, "message.tool_result", Some(ended));
    land(&mut store, "t-1", 3, "message.tool_result", Some(failed));
    assert_eq!(last(&store), serde_json::json!([[failed]]), "the newest");
    land(&mut store, "t-1", 4, "turn.closed", None);
    land(&mut store, "t-2", 5, "turn.started", None);
    assert_eq!(last(&store), none, "an older turn's result never answers");
    land(&mut store, "t-2", 6, "message.tool_result", Some(ended));
    assert_eq!(last(&store), serde_json::json!([[ended]]));
    land(&mut store, "t-2", 7, "message.tool_result", None);
    assert_eq!(last(&store), serde_json::json!([[null]]), "no text crossed");
}
