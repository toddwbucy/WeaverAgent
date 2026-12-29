//! **The store's `turn` table** (`weaver-state-Spec` sections 3 and 4, the
//! operator's ruling of 2026-12-16 at 18:43 UTC): its row landed with each
//! `turn.started` that carries `conversation`, the history a named query
//! reads across sessions while the standing asks keep the opener's, its
//! rebuild from the record, and the adoption of an image taken before it.

use std::collections::BTreeSet;

use super::*;

/// A distillate of `kind` in `session` and `run`, with its turn and pairs.
fn distillate(
    session: &str,
    run: &str,
    turn: Option<&str>,
    kind: &str,
    sequence: i64,
    pairs: &[(&str, &str)],
) -> Distillate {
    Distillate {
        carried: Vec::new(),
        elided: Vec::new(),
        past_carrying: false,
        session: session.into(),
        run: run.into(),
        turn: turn.map(Into::into),
        kind: kind.into(),
        sequence,
        pairs: pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
    }
}

/// One session's record: a load, a routed turn on channel 2 with a
/// conversation set, its user message, a turn on channel 0 with none set, and
/// Loop 0's own turn, which no source opened.
fn record(session: &str, run: &str) -> Vec<Distillate> {
    vec![
        distillate(session, run, None, "load", 0, &[]),
        distillate(
            session,
            run,
            None,
            "message.system",
            1,
            &[("payload.content", "\"the prompt\"")],
        ),
        distillate(
            session,
            run,
            Some("t-1"),
            "turn.started",
            2,
            &[
                ("conversation", "\"billing\""),
                ("loop", "\"gate\""),
                ("request", "\"hi\""),
                ("source", r#"{"dialer":1000,"groups":[1000,900],"route":2}"#),
            ],
        ),
        distillate(
            session,
            run,
            Some("t-1"),
            "message.user",
            3,
            &[("payload.content", "\"hello\"")],
        ),
        distillate(
            session,
            run,
            Some("t-2"),
            "turn.started",
            4,
            &[
                ("conversation", "null"),
                ("loop", "\"gate\""),
                ("source", r#"{"dialer":1001,"groups":[1001],"route":0}"#),
            ],
        ),
        distillate(
            session,
            run,
            Some("t-3"),
            "turn.started",
            5,
            &[("conversation", "null")],
        ),
    ]
}

type TurnRows = Vec<(
    String,
    String,
    Option<i64>,
    Option<i64>,
    Option<String>,
    Option<String>,
)>;

/// Every `turn` row with its columns but `event_id`, in key order.
fn turn_rows(store: &Sqlite) -> TurnRows {
    store
        .connection
        .prepare(
            "SELECT run, turn, channel, dialer, conversation, loop FROM turn ORDER BY run, turn",
        )
        .unwrap()
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
            ))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn landed_all(records: &[Distillate]) -> Sqlite {
    let mut store = Sqlite::stand().expect("stands");
    store.index_election(&Election::default()).expect("indexes");
    for each in records {
        store.land(each).expect("lands");
    }
    store
}

/// **A `turn.started` that carries `conversation` lands its `turn` row** in
/// the event's transaction, `channel` from `source.route`, `dialer` from
/// `source.dialer`, `conversation` null where none is set, and every column
/// but the keys null on Loop 0's own turn (`weaver-state-Spec` section 3).
/// Perturbations: land no row, or take `channel` from another member, and the
/// rows differ.
#[test]
fn a_turn_started_carrying_conversation_lands_its_row() {
    let store = landed_all(&record("s-1", "r-1"));
    assert_eq!(
        turn_rows(&store),
        [
            (
                "r-1".into(),
                "t-1".into(),
                Some(2),
                Some(1000),
                Some("billing".into()),
                Some("gate".into())
            ),
            (
                "r-1".into(),
                "t-2".into(),
                Some(0),
                Some(1001),
                None,
                Some("gate".into())
            ),
            ("r-1".into(), "t-3".into(), None, None, None, None),
        ]
    );
    let joined: i64 = store
        .connection
        .query_row(
            "SELECT count(*) FROM turn t JOIN event e ON e.id = t.event_id
             WHERE e.kind = 'turn.started' AND e.run = t.run AND e.turn = t.turn",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(joined, 3, "each row names its own turn.started");
}

/// **A `turn.started` without `conversation` lands no row**: it was written
/// before the table stood, so the record's own marker decides, and no row is
/// derived from an older event. Perturbation: land a row for every
/// `turn.started` and this one lands.
#[test]
fn a_turn_started_without_conversation_lands_no_row() {
    let store = landed_all(&[
        distillate("s-1", "r-1", None, "load", 0, &[]),
        distillate(
            "s-1",
            "r-1",
            Some("t-1"),
            "turn.started",
            1,
            &[("request", "\"hi\"")],
        ),
    ]);
    assert!(turn_rows(&store).is_empty());
    assert_eq!(store.held().unwrap(), 2, "the event itself lands");
}

/// **A `turn.started` whose `source` does not read refuses whole**: nothing of
/// it lands, its event row included. Perturbation: read a malformed `source`
/// as absent and the event lands with a row of nulls.
#[test]
fn a_turn_started_whose_source_does_not_read_refuses_whole() {
    let mut store = landed_all(&[distillate("s-1", "r-1", None, "load", 0, &[])]);
    for source in [r#"{"dialer":1000}"#, r#"{"route":-1,"dialer":5}"#, "[]"] {
        let refused = store.land(&distillate(
            "s-1",
            "r-1",
            Some("t-1"),
            "turn.started",
            1,
            &[("conversation", "null"), ("source", source)],
        ));
        assert!(
            matches!(refused, Err(CustodyFault::LandingRefused(_))),
            "{source}: {refused:?}"
        );
    }
    assert_eq!(store.held().unwrap(), 1);
    assert!(turn_rows(&store).is_empty());
}

/// One case of the guards' test: what it is, its turn, and its pairs.
type Case<'a> = (&'a str, &'a str, Vec<(&'a str, &'a str)>);

/// **Each guard on a `turn` row refuses the whole event** (`weaver-state-Spec`
/// section 3): a second `turn.started` of a turn already holding its row, a
/// `conversation` that is no string or null, a `loop` that is no string, a
/// `dialer` past `u32`, and `source` without `loop` or `loop` without
/// `source`. None lands its event, and the row the turn holds stands.
/// Perturbations: drop the table's `PRIMARY KEY`, read `conversation` or
/// `loop` as any value, cast the dialer truncating, or land a partial pair,
/// and the matching case lands.
#[test]
fn each_guard_on_a_turn_row_refuses_the_whole_event() {
    let mut store = landed_all(&record("s-1", "r-1"));
    let held = store.held().unwrap();
    let rows = turn_rows(&store);
    let source = r#"{"dialer":1000,"groups":[1000],"route":2}"#;
    let past_u32 = r#"{"dialer":4294967296,"groups":[1000],"route":2}"#;
    let cases: [Case<'_>; 6] = [
        (
            "a second start of t-1",
            "t-1",
            vec![
                ("conversation", "null"),
                ("loop", "\"gate\""),
                ("source", source),
            ],
        ),
        (
            "a conversation of 5",
            "t-9",
            vec![
                ("conversation", "5"),
                ("loop", "\"gate\""),
                ("source", source),
            ],
        ),
        (
            "a loop of 5",
            "t-9",
            vec![("conversation", "null"), ("loop", "5"), ("source", source)],
        ),
        (
            "a dialer past u32",
            "t-9",
            vec![
                ("conversation", "null"),
                ("loop", "\"gate\""),
                ("source", past_u32),
            ],
        ),
        (
            "a source without a loop",
            "t-9",
            vec![("conversation", "null"), ("source", source)],
        ),
        (
            "a loop without a source",
            "t-9",
            vec![("conversation", "null"), ("loop", "\"gate\"")],
        ),
    ];
    for (sequence, (what, turn, pairs)) in cases.into_iter().enumerate() {
        let refused = store.land(&distillate(
            "s-1",
            "r-1",
            Some(turn),
            "turn.started",
            100 + i64::try_from(sequence).unwrap(),
            &pairs,
        ));
        assert!(refused.is_err(), "{what} lands: {refused:?}");
        assert_eq!(store.held().unwrap(), held, "{what} landed its event");
        assert_eq!(turn_rows(&store), rows, "{what} moved the rows");
    }
}

/// **A named query reads the history across sessions; the standing asks keep
/// the opener's** (`weaver-state-Spec` section 3, the operator's ruling of
/// 2026-12-16 at 18:43 UTC): a proven query joining `turn`, `event`,
/// `message` and `part` answers both sessions' rows, while `shape`, `recall`,
/// `replay` and `identity` answer the running session's alone.
/// Perturbations: drop any standing ask's `WHERE session` and its answer
/// holds the other session's rows; deny the history in the proof and the
/// query does not stand.
#[test]
fn a_named_query_reads_across_sessions_and_the_standing_asks_do_not() {
    let schema = weaver_types::parse_schema(
        br#"
[[table]]
name = "notes"
key = "name"

[[table.column]]
name = "name"
type = "text"
required = true

[[query]]
name = "history"
sql = "SELECT e.session, t.turn, t.conversation FROM turn t JOIN event e ON e.id = t.event_id ORDER BY e.id"
"#,
    )
    .expect("the schema parses");
    let mut store = Sqlite::stand().expect("stands");
    store.stand_schema(&schema).expect("the history proves");
    store.index_election(&Election::default()).expect("indexes");
    // The running session lands first, so the other session holds the newest
    // prompt: an `identity` unbounded by session would elect its run.
    for each in record("new", "r-new").iter().chain(&record("old", "r-old")) {
        store.land(each).expect("lands");
    }
    let sql = &store.proven()[0].sql;
    let sessions: Vec<String> = store
        .connection
        .prepare(sql)
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(sessions, ["new", "new", "new", "old", "old", "old"]);
    // **Through the `query` ask**, which binds no session (section 4).
    let answer = store
        .query(
            "history",
            &[],
            std::time::Instant::now() + crate::store::QUERY_TIME_BOUND,
        )
        .expect("answers");
    let crate::store::QueryAnswer::Answered(answer) = answer else {
        panic!("refused: {answer:?}");
    };
    let value: serde_json::Value = serde_json::from_str(&answer).expect("parses");
    let asked: Vec<&str> = value["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row[0].as_str().expect("a session"))
        .collect();
    assert_eq!(asked, ["new", "new", "new", "old", "old", "old"]);

    let runs = |events: Vec<crate::store::RecalledEvent>| -> BTreeSet<String> {
        events.into_iter().map(|event| event.run).collect()
    };
    let only_new = BTreeSet::from(["r-new".to_string()]);
    assert_eq!(runs(store.replay("new").unwrap()), only_new, "replay");
    assert_eq!(runs(store.recall("new", None).unwrap()), only_new, "recall");
    assert_eq!(runs(store.identity("new").unwrap()), only_new, "identity");
    let shape: Vec<String> = store
        .shape("new")
        .unwrap()
        .into_iter()
        .map(|run| run.run)
        .collect();
    assert_eq!(shape, ["r-new"], "shape");
}

/// **`turn` rebuilds from the record and equals a restore** (`weaver-state-Spec`
/// section 3): the same record landed afresh stands the rows a save point of
/// the first store restores. Perturbation: leave `turn` out of the image's
/// adoption, or land its rows from another member, and the three differ.
#[test]
fn the_turn_table_rebuilds_from_the_record_and_equals_a_restore() {
    let records = record("s-1", "r-1");
    let first = landed_all(&records);
    let mut restored = Sqlite::stand().expect("stands");
    restored
        .adopt(&first.image().unwrap(), &Election::default())
        .expect("adopts");
    let rebuilt = landed_all(&records);
    assert_eq!(turn_rows(&restored), turn_rows(&first));
    assert_eq!(turn_rows(&rebuilt), turn_rows(&first));
    assert_eq!(turn_rows(&first).len(), 3);
}

/// **An image taken before the `turn` table adopts it empty, and equals its
/// rebuild** (`weaver-state-Spec` section 4): the image's catalog is the
/// standing one without `turn`, which `schema_before_turn` names; the
/// adoption stands the table with no row, the catalog after it is the
/// standing one, and the record's `turn.started`, carrying no
/// `conversation`, rebuilds no row either. Perturbations: skip standing `turn`
/// in the adoption and the table is missing; leave the entry in
/// `without_turn` and the earlier catalog is not named.
#[test]
fn an_image_taken_before_the_turn_table_adopts_it_empty() {
    let older = [
        distillate("s-1", "r-1", None, "load", 0, &[]),
        distillate(
            "s-1",
            "r-1",
            Some("t-1"),
            "turn.started",
            1,
            &[("request", "\"hi\"")],
        ),
    ];
    let taken = landed_all(&older);
    taken.connection.execute_batch("DROP TABLE turn").unwrap();
    let image = taken.image().unwrap();

    let mut store = Sqlite::stand().expect("stands");
    store.index_election(&Election::default()).expect("indexes");
    let standing = store.schema().unwrap();
    let facts = store.judge_image(&image, "s-1").expect("judged");
    assert_ne!(facts.schema, standing, "the image lacks turn");
    assert_eq!(store.schema_before_turn().unwrap(), facts.schema);
    assert!(standing.contains("table turn\n"));

    store
        .adopt(&image, &Election::default())
        .expect("adopts with turn stood");
    assert!(turn_rows(&store).is_empty(), "no row is derived");
    assert_eq!(
        store.schema().unwrap(),
        standing,
        "the catalog is the standing one"
    );
    assert_eq!(store.held().unwrap(), 2);
    assert_eq!(turn_rows(&landed_all(&older)), turn_rows(&store));
}

/// **`without_turn` removes the table's entry whole and nothing else**: an
/// entry after it keeps its name line. Perturbation: skip the next name line
/// and the entry after `turn` is lost.
#[test]
fn without_turn_removes_the_entry_alone() {
    let text = "table part\nCREATE TABLE part (\n  x\n)\n\
                table turn\nCREATE TABLE turn (\n  run TEXT\n)\n\
                trigger z\nCREATE TRIGGER z\n";
    assert_eq!(
        without_turn(text),
        "table part\nCREATE TABLE part (\n  x\n)\ntrigger z\nCREATE TRIGGER z\n"
    );
    assert_eq!(
        without_turn("table event\nCREATE TABLE event (x)\n"),
        "table event\nCREATE TABLE event (x)\n"
    );
}

/// **The preload opener retires its session's `turn` rows with its events**:
/// another session's stay. Perturbation: leave `turn` out of the retirement
/// and the retired session's rows stand, their events gone.
#[test]
fn the_preload_opener_retires_its_sessions_turn_rows() {
    let mut store = landed_all(&record("old", "r-old"));
    for each in record("new", "r-new") {
        store.land(&each).expect("lands");
    }
    store
        .retire_and_index("old", &Election::default())
        .expect("retires");
    let runs: BTreeSet<String> = turn_rows(&store).into_iter().map(|row| row.0).collect();
    assert_eq!(runs, BTreeSet::from(["r-new".to_string()]));
}

/// **A line's names land as the Spec says** (`weaver-state-Spec` section 3):
/// the `turn` row takes the `conversation`, and holds no `person`, which stands
/// among the event's own fields and in no other table. Perturbation: take the
/// row's `conversation` from the `person` pair, and the row differs and `turn`
/// holds the person.
#[test]
fn a_person_stands_in_the_events_fields_alone() {
    let store = landed_all(&[distillate(
        "s-1",
        "r-1",
        Some("t-1"),
        "turn.started",
        0,
        &[
            ("conversation", "\"garden\""),
            ("person", "\"pe-0123456789abcdef\""),
        ],
    )]);
    assert_eq!(
        turn_rows(&store),
        [(
            "r-1".into(),
            "t-1".into(),
            None,
            None,
            Some("garden".into()),
            None
        )]
    );
    let strings = |sql: &str| -> Vec<String> {
        store
            .connection
            .prepare(sql)
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let holding: Vec<String> = strings("SELECT name FROM sqlite_master WHERE type = 'table'")
        .into_iter()
        .filter(|table| {
            let columns = strings(&format!("SELECT name FROM pragma_table_info('{table}')"));
            let any = columns
                .iter()
                .map(|column| format!("instr(\"{column}\", 'pe-0123456789abcdef') > 0"))
                .collect::<Vec<_>>()
                .join(" OR ");
            let found: i64 = store
                .connection
                .query_row(
                    &format!("SELECT count(*) FROM \"{table}\" WHERE {any}"),
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            found > 0
        })
        .collect();
    assert_eq!(holding, ["field"]);
}
