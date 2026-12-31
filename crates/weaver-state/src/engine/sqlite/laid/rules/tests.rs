//! The operator's trace filter rules at open and at the landing
//! (`weaver-state-Spec` sections 3 and 4, `state-management-spec-16` TF-RUN,
//! TF-ROW and TF-BOUND).

use super::*;
use crate::engine::sqlite::Sqlite;
use crate::store::{CustodyFault, Election, Store};

const NINE: &str =
    include_str!("../../../../../../weaver-types/tests/fixtures/schema-nine-tables.toml");

/// One declared table in a rule's shape, with the columns given after the key
/// and the three the member fills, each a name, a type and whether it is
/// required.
fn table(name: &str, columns: &[(&str, &str, bool)]) -> String {
    let mut text = format!("[[table]]\nname = \"{name}\"\nkey = \"id\"\n");
    let fixed = [
        ("id", "integer", true),
        ("event_run", "text", true),
        ("event_sequence", "text", true),
        ("origin", "text", true),
    ];
    for (column, kind, required) in fixed.iter().chain(columns) {
        text.push_str(&format!(
            "[[table.column]]\nname = \"{column}\"\ntype = \"{kind}\"\nrequired = {required}\n"
        ));
    }
    text
}

/// One rule, its conditions the TOML given and its copies column and path.
fn rule(name: &str, kind: &str, table: &str, conditions: &str, copies: &[(&str, &str)]) -> String {
    let copies: Vec<String> = copies
        .iter()
        .map(|(column, path)| format!("{{ column = \"{column}\", path = \"{path}\" }}"))
        .collect();
    format!(
        "[[rule]]\nname = \"{name}\"\nkind = \"{kind}\"\ntable = \"{table}\"\n\
         match = [{conditions}]\ncopy = [{}]\n",
        copies.join(", ")
    )
}

fn parsed(parts: &[String]) -> SchemaFile {
    weaver_types::parse_schema(format!("{NINE}\n{}", parts.concat()).as_bytes())
        .expect("the schema parses")
}

fn stood(parts: &[String]) -> Sqlite {
    let mut store = Sqlite::stand().expect("stands");
    store
        .stand_schema(&parsed(parts))
        .expect("the schema stands");
    store
}

/// The Spec's own rule over its table (TF-RULE).
fn chat() -> Vec<String> {
    vec![
        table(
            "chat_turns",
            &[
                ("dialer", "integer", true),
                ("request", "text", true),
                ("turn", "text", false),
            ],
        ),
        rule(
            "chat_turns",
            "turn.started",
            "chat_turns",
            "{ path = \"loop\", equals = \"chat\" }",
            &[
                ("dialer", "source.dialer"),
                ("request", "request"),
                ("turn", "envelope.turn"),
            ],
        ),
    ]
}

/// A line of a kind with its payload members as the rules read them, carried.
fn line(kind: &str, sequence: i64, carried: &[(&str, &str)]) -> Distillate {
    Distillate {
        session: "s".into(),
        run: "r-1".into(),
        turn: Some("t-1".into()),
        kind: kind.into(),
        sequence,
        pairs: Vec::new(),
        carried: carried
            .iter()
            .map(|(path, value)| (path.to_string(), value.to_string()))
            .collect(),
        elided: Vec::new(),
        past_carrying: false,
    }
}

/// A store of one rule `seen` on `tool.call.completed` copying the member `v` into one
/// column `v` of the type given.
fn one_column(column_type: &str, required: bool) -> Sqlite {
    stood(&[
        table("seen", &[("v", column_type, required)]),
        rule("seen", "tool.call.completed", "seen", "", &[("v", "v")]),
    ])
}

fn results(landings: &[RuleLanding]) -> Vec<(&str, Result<i64, RuleRefusal>)> {
    landings
        .iter()
        .map(|landing| (landing.rule.as_str(), landing.result))
        .collect()
}

fn count(store: &Sqlite, table: &str) -> i64 {
    store
        .connection
        .query_row(&format!("SELECT count(*) FROM \"{table}\""), [], |row| {
            row.get(0)
        })
        .expect("counts")
}

/// The one value of a query answering one row and one column.
fn one<T: rusqlite::types::FromSql>(store: &Sqlite, sql: &str) -> T {
    store
        .connection
        .query_row(sql, [], |row| row.get(0))
        .expect("answers one row")
}

/// The store's sum and the sum its rows measure, which must agree.
fn sums(store: &Sqlite) -> (u64, u64) {
    let measured = tables_size(&store.connection, &store.declared, &store.rules).expect("measures");
    (store.rule_tables, measured)
}

/// The election a load resolves from the laid file: the operator's, and what
/// the rules read beside it.
fn election(
    schema: &SchemaFile,
    all_kinds: bool,
    keys: &[(&str, &[&str])],
) -> weaver_trace::Election {
    weaver_trace::Election {
        all_kinds,
        keys: keys
            .iter()
            .map(|(kind, paths)| weaver_trace::ElectedKind {
                kind: kind.to_string(),
                paths: paths.iter().map(|path| path.to_string()).collect(),
            })
            .collect(),
        carried: schema
            .carried()
            .into_iter()
            .map(|entry| weaver_trace::ElectedKind {
                kind: entry.kind,
                paths: entry.paths,
            })
            .collect(),
    }
}

/// A canonical line through the tee and the member's parse, as a load sends it.
fn through_the_tee(
    election: &weaver_trace::Election,
    kind: &str,
    sequence: u64,
    payload: &str,
) -> Distillate {
    let line = format!(
        concat!(
            r#"{{"session":"s","run":"r-1","turn":"t-1","kind":"{}","sequence":"{}","#,
            r#""subsystem":"coordinator","wall_ms":1,"monotonic_ns":"1","payload":{}}}"#
        ),
        kind, sequence, payload
    );
    let frame = weaver_trace::distill(&line, election).expect("the line crosses");
    crate::store::parse_distillate(&frame).expect("custody parses the frame")
}

/// **A rule's one statement is built from its copies and the three filled
/// columns**, and the proven rule holds what the landing judges a value by
/// (`weaver-state-Spec` section 3).
#[test]
fn a_rules_insert_is_built_from_its_copies() {
    let store = stood(&chat());
    let [rule] = store.rules() else {
        panic!("one rule proves")
    };
    assert_eq!(
        rule.sql,
        "INSERT INTO \"chat_turns\" (\"dialer\", \"request\", \"turn\", \"event_run\", \
         \"event_sequence\", \"origin\") VALUES (:dialer, :request, :turn, :event_run, \
         :event_sequence, :origin)"
    );
    assert_eq!(
        rule.copies
            .iter()
            .map(|copy| (copy.column_type, copy.required, copy.path.as_str()))
            .collect::<Vec<_>>(),
        [
            (ColumnType::Integer, true, "source.dialer"),
            (ColumnType::Text, true, "request"),
            (ColumnType::Text, false, "envelope.turn"),
        ]
    );
}

/// **A rule's proof allows inserting into its table and nothing else**
/// (TF-RULE): a trigger on the table that writes a full-text index of it, as a
/// searched table's would, writes another table, and the schema refuses naming
/// the rule.
///
/// Perturbation: allow every insert in `prove_insert` and the rule proves.
#[test]
fn a_rules_proof_denies_a_table_whose_trigger_writes_an_index() {
    let schema = parsed(&chat());
    let scratch = Sqlite::stand().expect("stands");
    stand_tables(&scratch.connection, &schema).expect("stands");
    prove_rules(&scratch.connection, &schema).expect("proves without the trigger");
    scratch
        .connection
        .execute_batch(
            "CREATE VIRTUAL TABLE found USING fts5(request, content='chat_turns', content_rowid='id');
             CREATE TRIGGER chat_turns_ai AFTER INSERT ON chat_turns BEGIN
                 INSERT INTO found(rowid, request) VALUES (new.id, new.request);
             END;",
        )
        .expect("the index and its trigger stand");
    let refusal = prove_rules(&scratch.connection, &schema).expect_err("the trigger writes");
    assert_eq!(refusal.reason(), "rule-refused: chat_turns");
    let SchemaRefusal::Rule { fault, .. } = refusal else {
        panic!("a rule's refusal")
    };
    assert!(
        fault.contains("denies") && fault.contains("found"),
        "{fault}"
    );
}

/// **The proof is the backstop to the parse** (`weaver-state-Spec` section 3):
/// a parsed file changed after its parse, so that a rule's table is one of the
/// nine, undeclared, an append's, not keyed by one integer column or without a
/// filled column, or so that a copy names a column twice, the key, a filled
/// column or none of the table's, refuses at open and stands no table.
///
/// Perturbation: drop one judgment from `rule_statement` and its case stands
/// or refuses for another reason.
#[test]
fn a_rule_the_parse_would_refuse_refuses_at_open() {
    type Change = fn(&mut SchemaFile);
    fn chat_table(schema: &mut SchemaFile) -> &mut DeclaredTable {
        schema
            .table
            .iter_mut()
            .find(|table| table.name == "chat_turns")
            .expect("declared")
    }
    let cases: [(Change, &str); 10] = [
        (|s| s.rule[0].table = "routes".into(), "one of the nine"),
        (|s| s.rule[0].table = "nowhere".into(), "is not declared"),
        (
            |s| {
                s.append.push(NamedAppend {
                    name: "note_it".into(),
                    about: None,
                    table: "chat_turns".into(),
                    binding: Vec::new(),
                })
            },
            "takes appends",
        ),
        (
            |s| chat_table(s).key = TableKey::One("request".into()),
            "key is not one integer column",
        ),
        (
            |s| chat_table(s).column.retain(|c| c.name != "event_run"),
            "no required text event_run column",
        ),
        (
            |s| chat_table(s).column.retain(|c| c.name != "event_sequence"),
            "no required text event_sequence column",
        ),
        (
            |s| chat_table(s).column.retain(|c| c.name != "origin"),
            "no required text origin column",
        ),
        (
            |s| {
                let twice = s.rule[0].copy[0].clone();
                s.rule[0].copy.push(twice);
            },
            "copies dialer twice",
        ),
        (
            |s| s.rule[0].copy[0].column = "id".into(),
            "copies id, which the member fills",
        ),
        (
            |s| s.rule[0].copy[0].column = "absent".into(),
            "has no column absent",
        ),
    ];
    for (change, why) in cases {
        let mut schema = parsed(&chat());
        change(&mut schema);
        let scratch = Sqlite::stand().expect("stands");
        stand_tables(&scratch.connection, &schema).expect("stands");
        match prove_rules(&scratch.connection, &schema) {
            Err(SchemaRefusal::Rule { name, fault }) => {
                assert_eq!(name, "chat_turns");
                assert!(fault.contains(why), "{fault} names {why}");
            }
            other => panic!("{why}: {other:?}"),
        }
    }
    // Through the open itself, which stands nothing under a refused rule.
    let mut schema = parsed(&chat());
    schema.rule[0].copy[0].column = "absent".into();
    let mut store = Sqlite::stand().expect("stands");
    let refusal = store.stand_schema(&schema).expect_err("refuses");
    assert_eq!(refusal.reason(), "rule-refused: chat_turns");
    assert!(!store.schema().expect("reads").contains("table chat_turns"));
}

/// **A rule's row lands beside its event, naming it, and its carried pairs
/// land as no field row** (TF-RUN, TF-ROW, TF-CARRY), the line crossing the
/// real tee: the copies from the pairs and the carried pairs alike, the
/// event's run and sequence and the mark `filter`, and `field` holding what
/// the operator elected alone.
///
/// Perturbations: land the carried pairs with the pairs, and `request` is a
/// field row; fill `event_run`, `event_sequence` or `origin` otherwise; read
/// the copies from the pairs alone, and the row is `missing-member`.
#[test]
fn a_rules_row_lands_with_its_event_and_its_carried_pairs_land_nowhere_else() {
    let schema = parsed(&chat());
    let mut store = stood(&chat());
    let elected = election(&schema, false, &[("turn.started", &["loop_version"])]);
    let landings = store
        .land(&through_the_tee(
            &elected,
            "turn.started",
            41,
            r#"{"source":{"route":0,"dialer":1000},"loop":"chat","loop_version":3,"conversation":null,"request":"hello"}"#,
        ))
        .expect("lands");
    assert_eq!(results(&landings), [("chat_turns", Ok(1))]);
    let row: (i64, String, String, String, String, String) = store
        .connection
        .query_row(
            "SELECT dialer, request, turn, event_run, event_sequence, origin FROM chat_turns",
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            },
        )
        .expect("one row");
    assert_eq!(
        row,
        (
            1000,
            "hello".into(),
            "t-1".into(),
            "r-1".into(),
            "41".into(),
            "filter".into()
        )
    );
    let keys: String = one(
        &store,
        "SELECT group_concat(key, ' ') FROM (SELECT key FROM field ORDER BY key)",
    );
    assert_eq!(keys, "conversation loop loop_version source");
}

/// **A line that crossed for a rule alone lands its event row and no field
/// row** (Spec 16 section 3): under an election naming nothing of its kind,
/// its envelope stands in `event`, the rule's row names it, and a line whose
/// rule refuses it still leaves its event row.
///
/// Perturbation: skip the event row for a line without pairs, and the row
/// names an event the store does not hold.
#[test]
fn a_line_that_crossed_for_a_rule_alone_lands_its_event_row() {
    let parts = [
        table("closes", &[("close", "text", true)]),
        rule("closes", "turn.closed", "closes", "", &[("close", "close")]),
    ];
    let schema = parsed(&parts);
    let mut store = stood(&parts);
    let nothing = election(&schema, false, &[]);
    for (sequence, payload, result) in [
        (7, r#"{"close":"clean"}"#, Ok(1)),
        (8, r#"{"close":7}"#, Err(RuleRefusal::TypeMismatch)),
    ] {
        let distillate = through_the_tee(&nothing, "turn.closed", sequence, payload);
        assert!(distillate.pairs.is_empty(), "no pair is elected");
        let landings = store.land(&distillate).expect("lands");
        assert_eq!(results(&landings), [("closes", result)]);
    }
    let event: (String, String, String, String) = store
        .connection
        .query_row(
            "SELECT session, event.run, turn, kind FROM closes
             JOIN event ON event.run = event_run AND event.sequence = CAST(event_sequence AS INTEGER)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .expect("the row's event stands");
    assert_eq!(
        event,
        ("s".into(), "r-1".into(), "t-1".into(), "turn.closed".into())
    );
    assert_eq!((count(&store, "event"), count(&store, "field")), (2, 0));
    let recalled = store.replay("s").expect("replays");
    assert!(recalled.iter().all(|event| event.pairs.is_empty()));
}

/// **A rule runs on its own kind and only where every condition holds**
/// (TF-RULE): a condition holds on a value of its own type and equal, and an
/// absent path, another type, an object or an array holds nothing. An empty
/// `match` takes every line of the kind.
///
/// Perturbations: drop the kind's test; read the conditions with `any`; compare
/// spellings across types.
#[test]
fn a_rule_runs_on_its_kind_where_every_condition_holds() {
    let parts = [
        table("seen", &[("v", "json", false)]),
        rule(
            "three",
            "tool.call.completed",
            "seen",
            "{ path = \"s\", equals = \"7\" }, { path = \"i\", equals = 7 }, { path = \"b\", equals = true }",
            &[("v", "v")],
        ),
        rule("every", "tool.call.completed", "seen", "", &[("v", "v")]),
    ];
    let mut store = stood(&parts);
    let holds = [("s", "\"7\""), ("i", "7"), ("b", "true")];
    let mut sequence = 0;
    let mut ran = |kind: &str, members: &[(&str, &str)]| -> Vec<String> {
        sequence += 1;
        store
            .land(&line(kind, sequence, members))
            .expect("lands")
            .into_iter()
            .map(|landing| landing.rule)
            .collect()
    };
    assert_eq!(ran("tool.call.completed", &holds), ["three", "every"]);
    assert_eq!(ran("load", &holds), [] as [&str; 0], "another kind");
    for (at, value) in [
        (0, "7"),
        (0, "\"8\""),
        (0, "[\"7\"]"),
        (1, "\"7\""),
        (1, "7.0"),
        (1, "8"),
        (1, "{\"i\":7}"),
        (2, "\"true\""),
        (2, "false"),
        (2, "1"),
        (2, "null"),
    ] {
        let mut members = holds;
        members[at].1 = value;
        assert_eq!(
            ran("tool.call.completed", &members),
            ["every"],
            "{members:?}"
        );
    }
    for absent in 0..3 {
        let mut members = holds.to_vec();
        members.remove(absent);
        assert_eq!(
            ran("tool.call.completed", &members),
            ["every"],
            "without {absent}"
        );
    }
}

/// **A copied value is judged against its column's type** (Spec 16 section 3's
/// table), the edges of a signed 64-bit integer among them: a JSON integer or
/// a string of decimal digits inside it is taken, and one past it, a sign or a
/// blank in a string, a fraction or any other type is `type-mismatch`.
///
/// Perturbations: take any string that parses, and `"-1"` and `"+1"` land;
/// store a digit string as text, and the table refuses it; read an integer as
/// a double, and the edges move.
#[test]
fn a_copied_value_is_judged_by_its_columns_type() {
    let mismatch = || Err(RuleRefusal::TypeMismatch);
    let judged = |column: &str, value: &str| {
        let mut store = one_column(column, true);
        let landings = store
            .land(&line("tool.call.completed", 1, &[("v", value)]))
            .expect("the line lands whatever the rule does");
        let stored = landings[0]
            .result
            .map(|_| one::<rusqlite::types::Value>(&store, "SELECT v FROM seen"));
        assert_eq!(count(&store, "event"), 1);
        assert_eq!(count(&store, "seen"), i64::from(stored.is_ok()));
        stored
    };
    let integer = |n: i64| Ok(Value::Integer(n));
    for (value, expected) in [
        ("7", integer(7)),
        ("9223372036854775807", integer(i64::MAX)),
        ("-9223372036854775808", integer(i64::MIN)),
        ("9223372036854775808", mismatch()),
        ("-9223372036854775809", mismatch()),
        ("\"0\"", integer(0)),
        ("\"9223372036854775807\"", integer(i64::MAX)),
        ("\"9223372036854775808\"", mismatch()),
        ("\"-9223372036854775808\"", mismatch()),
        ("\"-1\"", mismatch()),
        ("\"+1\"", mismatch()),
        ("\"\"", mismatch()),
        ("\" 1\"", mismatch()),
        ("\"seven\"", mismatch()),
        ("1.5", mismatch()),
        ("true", mismatch()),
        ("null", mismatch()),
    ] {
        assert_eq!(judged("integer", value), expected, "integer takes {value}");
    }
    let text = |t: &str| Ok(Value::Text(t.into()));
    for (value, expected) in [
        ("\"a\\\"b\"", text("a\"b")),
        ("\"\"", text("")),
        ("7", mismatch()),
        ("null", mismatch()),
        ("[\"a\"]", mismatch()),
    ] {
        assert_eq!(judged("text", value), expected, "text takes {value}");
    }
    for (value, expected) in [
        ("true", integer(1)),
        ("false", integer(0)),
        ("1", mismatch()),
        ("\"true\"", mismatch()),
        ("null", mismatch()),
    ] {
        assert_eq!(judged("boolean", value), expected, "boolean takes {value}");
    }
    for value in ["{\"b\":1,\"a\":[2.5]}", "\"x\"", "7", "true", "null"] {
        assert_eq!(judged("json", value), text(value), "json keeps {value}");
    }
}

/// **Each envelope member the tee carries is a string to its column**, and an
/// absent one is an absent member: an optional column stays null, and a
/// required one refuses the row.
#[test]
fn the_envelopes_members_copy_as_strings() {
    let columns: &[(&str, &str, bool)] = &[
        ("session", "text", true),
        ("run", "text", true),
        ("kind", "text", true),
        ("at", "integer", true),
        ("turn", "text", false),
    ];
    let copies: &[(&str, &str)] = &[
        ("session", "envelope.session"),
        ("run", "envelope.run"),
        ("kind", "envelope.kind"),
        ("at", "envelope.sequence"),
        ("turn", "envelope.turn"),
    ];
    let mut store = stood(&[
        table("seen", columns),
        table("turned", &[("turn", "text", true)]),
        rule("seen", "tool.call.completed", "seen", "", copies),
        rule(
            "turned",
            "tool.call.completed",
            "turned",
            "",
            &[("turn", "envelope.turn")],
        ),
    ]);
    let mut turnless = line("tool.call.completed", 12, &[]);
    turnless.turn = None;
    let landings = store.land(&turnless).expect("lands");
    assert_eq!(
        results(&landings),
        [("seen", Ok(1)), ("turned", Err(RuleRefusal::MissingMember))]
    );
    let row: (String, String, String, i64, Option<String>) = store
        .connection
        .query_row("SELECT session, run, kind, at, turn FROM seen", [], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })
        .expect("one row");
    assert_eq!(
        row,
        (
            "s".into(),
            "r-1".into(),
            "tool.call.completed".into(),
            12,
            None
        )
    );
}

/// **A refused rule costs its own row and nothing else** (TF-RUN, TF-BOUND):
/// in the file's order, a rule refused before its insert, one the table
/// refuses at it and two that land, on one line, whose event row stands and
/// whose landing is no fault. **`landing-refused` is the table's**: a value
/// nested past the engine's own JSON depth meets the column's check.
///
/// Perturbations: answer a refusal as the landing's fault, and the event row
/// goes with it; insert outside a save point and let the error end the
/// landing; stop at the first refusal, and the last rule never runs.
#[test]
fn a_refused_rule_takes_no_other_row_with_it() {
    let mut store = stood(&[
        table("first", &[("v", "json", false)]),
        table("numbers", &[("n", "integer", true)]),
        table("last", &[("n", "text", true)]),
        rule(
            "first",
            "tool.call.completed",
            "first",
            "",
            &[("v", "small")],
        ),
        rule(
            "typed",
            "tool.call.completed",
            "numbers",
            "",
            &[("n", "word")],
        ),
        rule("deep", "tool.call.completed", "first", "", &[("v", "deep")]),
        rule(
            "absent",
            "tool.call.completed",
            "numbers",
            "",
            &[("n", "nowhere")],
        ),
        rule("last", "tool.call.completed", "last", "", &[("n", "word")]),
    ]);
    let deep = format!("{}{}", "[".repeat(1100), "]".repeat(1100));
    let landings = store
        .land(&line(
            "tool.call.completed",
            3,
            &[("small", "1"), ("word", "\"seven\""), ("deep", &deep)],
        ))
        .expect("the line lands");
    assert_eq!(
        results(&landings),
        [
            ("first", Ok(1)),
            ("typed", Err(RuleRefusal::TypeMismatch)),
            ("deep", Err(RuleRefusal::LandingRefused)),
            ("absent", Err(RuleRefusal::MissingMember)),
            ("last", Ok(1)),
        ]
    );
    let stands = ["event", "first", "numbers", "last"].map(|table| count(&store, table));
    assert_eq!(stands, [1, 1, 0, 1]);
    let (held, measured) = sums(&store);
    assert_eq!((held, measured), (8, 8), "1 and \"seven\" alone count");
    let landings = store
        .land(&line(
            "tool.call.completed",
            4,
            &[("small", "2"), ("word", "\"8\"")],
        ))
        .expect("the next line lands");
    assert_eq!(results(&landings)[0], ("first", Ok(2)));
}

/// **A row past 61,440 bytes of copied values refuses `row-too-large`**, their
/// spellings as carried summed over the row and one at the bound landing, and
/// so does a row copying a member the frame names in `elided`, an optional
/// column's included (TF-BOUND, TF-RUN).
///
/// Perturbations: judge each value alone, and the row a byte past lands; read
/// an elided member as absent, and the optional copy lands null.
#[test]
fn a_row_past_its_bound_or_copying_an_elided_member_is_refused() {
    let mut store = stood(&[
        table("seen", &[("a", "text", false), ("b", "text", false)]),
        rule(
            "seen",
            "tool.call.completed",
            "seen",
            "",
            &[("a", "a"), ("b", "b")],
        ),
    ]);
    // Each spelling is its text and two quotes.
    let of = |bytes: usize| format!("\"{}\"", "x".repeat(bytes - 2));
    let half = of(RULE_ROW_BOUND / 2);
    for (second, expected) in [
        (of(RULE_ROW_BOUND / 2), Ok(1)),
        (of(RULE_ROW_BOUND / 2 + 1), Err(RuleRefusal::RowTooLarge)),
    ] {
        let landings = store
            .land(&line(
                "tool.call.completed",
                1,
                &[("a", &half), ("b", &second)],
            ))
            .expect("lands");
        assert_eq!(results(&landings), [("seen", expected)]);
    }
    let (a, b): (String, String) = store
        .connection
        .query_row("SELECT a, b FROM seen WHERE id = 1", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .expect("the row at the bound holds both copies");
    assert_eq!(
        (format!("\"{a}\""), format!("\"{b}\"")),
        (half.clone(), half)
    );
    let mut elided = line("tool.call.completed", 3, &[("a", "\"kept\"")]);
    elided.elided = vec!["b".into()];
    let landings = store.land(&elided).expect("lands");
    assert_eq!(
        results(&landings),
        [("seen", Err(RuleRefusal::RowTooLarge))]
    );
    assert_eq!((count(&store, "event"), count(&store, "seen")), (3, 1));
}

/// **A condition on a member the frame names in `elided` does not hold**, as
/// Spec 16 reads it: the conditions are judged on the pairs and the carried
/// pairs, and an elided member is in neither. The rule has no outcome.
///
/// Perturbation: take an elided member to satisfy its condition, and the rule
/// runs.
#[test]
fn a_condition_on_an_elided_member_does_not_hold() {
    let mut store = stood(&[
        table("seen", &[("v", "json", false)]),
        rule(
            "seen",
            "tool.call.completed",
            "seen",
            "{ path = \"name\", equals = \"calculator\" }",
            &[("v", "v")],
        ),
    ]);
    let mut elided = line("tool.call.completed", 1, &[("v", "1")]);
    elided.elided = vec!["name".into()];
    assert_eq!(store.land(&elided).expect("lands"), []);
    assert_eq!((count(&store, "event"), count(&store, "seen")), (1, 0));
}

/// **A member the real tee left out for size refuses its row**: its path
/// crosses in `elided`, and the line still lands its event row.
#[test]
fn a_member_the_tee_elided_refuses_its_row() {
    let parts = [
        table("closes", &[("reply", "json", false)]),
        rule("closes", "turn.closed", "closes", "", &[("reply", "reply")]),
    ];
    let mut store = stood(&parts);
    let payload = format!(r#"{{"reply":"{}"}}"#, "x".repeat(70_000));
    let distillate = through_the_tee(
        &election(&parsed(&parts), false, &[]),
        "turn.closed",
        1,
        &payload,
    );
    assert_eq!(distillate.elided, ["reply"]);
    let landings = store.land(&distillate).expect("lands");
    assert_eq!(
        results(&landings),
        [("closes", Err(RuleRefusal::RowTooLarge))]
    );
    assert_eq!((count(&store, "event"), count(&store, "closes")), (1, 0));
}

/// **An earlier rule's large copies crowd out no later rule's condition**
/// (`state-management-spec-16` TF-CARRY): the tee spends the frame's bound on
/// every condition first, so the member left out is a copy, whose row is
/// refused on the record, and the later rule matches.
///
/// Perturbation: resolve a rule's copies before the next rule's conditions,
/// and `close` is left out and `cleans` has no outcome.
#[test]
fn a_large_copy_crowds_out_no_later_rules_condition() {
    let parts = [
        table(
            "wide",
            &[
                ("a", "text", false),
                ("b", "text", false),
                ("c", "text", false),
            ],
        ),
        table("cleans", &[("close", "text", true)]),
        rule(
            "wide",
            "turn.closed",
            "wide",
            "",
            &[("a", "a"), ("b", "b"), ("c", "c")],
        ),
        rule(
            "cleans",
            "turn.closed",
            "cleans",
            "{ path = \"close\", equals = \"clean\" }",
            &[("close", "close")],
        ),
    ];
    let mut store = stood(&parts);
    // `a`, `b` and `c` alone fill the frame's bound to the byte: each pair
    // measures its value and the seven bytes of its key, colon, quotes and
    // comma beside it.
    let of = |size: usize| "x".repeat(size);
    let whole = weaver_trace::CARRY_FRAME_BOUND - 3 * 7;
    let payload = format!(
        r#"{{"a":"{}","b":"{}","c":"{}","close":"clean"}}"#,
        of(61_438),
        of(61_438),
        of(whole - 2 * 61_438)
    );
    let distillate = through_the_tee(
        &election(&parsed(&parts), false, &[]),
        "turn.closed",
        1,
        &payload,
    );
    assert_eq!(distillate.elided, ["c"], "a copy is left out, no condition");
    let landings = store.land(&distillate).expect("lands");
    assert_eq!(
        results(&landings),
        [("wide", Err(RuleRefusal::RowTooLarge)), ("cleans", Ok(1))]
    );
}

/// **A frame past the length under which the tee adds anything refuses a copy
/// it does not hold, `row-too-large`** (TF-CARRY): the tee adds and names
/// nothing past 196,608 bytes of envelope and elected pairs, so the member
/// tells such a frame by its length, measured as the tee measures it. At the
/// bound the copy lands, and one the line never held is null, as in any frame.
/// A byte past it neither can be told from a member left out, so each row is
/// refused on the record and no null stands for a value the line may hold. A
/// copy the election's own pairs hold, and one of the envelope's, still land.
///
/// Perturbations: drop the length's reading and the rows past the bound land
/// null; measure without the newline and the row at one past the bound lands
/// null; let an envelope's member read as left out and `held` is refused.
#[test]
fn a_frame_past_the_carrying_bound_refuses_a_copy_it_does_not_hold() {
    let bound = weaver_trace::CARRYING_ELECTED_BOUND;
    assert_eq!(
        bound,
        weaver_types::write_grammar::CARRYING_ELECTED_BOUND,
        "one measure on both sides"
    );
    let parts = [
        table("tags", &[("tag", "text", false)]),
        table("held", &[("t", "text", false), ("role", "text", true)]),
        rule("tags", "message.user", "tags", "", &[("tag", "tag")]),
        rule(
            "held",
            "message.user",
            "held",
            "",
            &[("t", "envelope.turn"), ("role", "role")],
        ),
    ];
    let election = election(
        &parsed(&parts),
        false,
        &[("message.user", &["big", "role"])],
    );
    let own = weaver_trace::Election {
        carried: Vec::new(),
        ..election.clone()
    };
    let mut store = stood(&parts);
    // The frame of a turnless line, its elected part `length` bytes.
    let framed = |sequence: u64, length: usize, tag: &str| {
        let line = |big: usize| {
            format!(
                concat!(
                    r#"{{"session":"s","run":"r-1","kind":"message.user","sequence":"{}","#,
                    r#""subsystem":"coordinator","wall_ms":1,"monotonic_ns":"1","#,
                    r#""payload":{{"role":"user","big":"{}"{}}}}}"#
                ),
                sequence,
                "x".repeat(big),
                tag
            )
        };
        let bare = weaver_trace::distill(&line(0), &own)
            .expect("crosses")
            .len();
        let line = line(length - bare);
        assert_eq!(
            weaver_trace::distill(&line, &own).expect("crosses").len(),
            length
        );
        weaver_trace::distill(&line, &election).expect("crosses")
    };
    let held = |store: &Sqlite, table: &str, column: &str, row: i64| -> Option<String> {
        store
            .connection
            .query_row(
                &format!("SELECT {column} FROM {table} WHERE id = ?1"),
                [row],
                |row| row.get(0),
            )
            .expect("the row stands")
    };
    let tag = r#","tag":"t""#;
    let refused = Err(RuleRefusal::RowTooLarge);
    for (sequence, length, tag, expected, copied) in [
        (1, bound, tag, Ok(1), Some("t")),
        (2, bound, "", Ok(2), None),
        (3, bound + 1, tag, refused, None),
        (4, bound + 1, "", refused, None),
    ] {
        let frame = framed(sequence, length, tag);
        // The reader takes the newline off, and the parse measures it either way.
        let distillate = crate::store::parse_distillate(frame.trim_end()).expect("parses");
        assert_eq!(
            crate::store::parse_distillate(&frame),
            Some(distillate.clone())
        );
        assert_eq!(distillate.past_carrying, length > bound);
        let landings = store.land(&distillate).expect("lands");
        assert_eq!(
            results(&landings),
            [("tags", expected), ("held", Ok(sequence as i64))],
            "{length} bytes, tag {tag:?}"
        );
        if let Ok(row) = expected {
            assert_eq!(held(&store, "tags", "tag", row).as_deref(), copied);
        }
        assert_eq!(
            held(&store, "held", "role", sequence as i64).as_deref(),
            Some("user")
        );
    }
    assert_eq!(count(&store, "tags"), 2, "no row past the bound");
}

/// **The rules' tables are bounded together** (TF-BOUND): with the sum a few
/// bytes under `RULE_TABLES_BOUND`, a row that reaches the bound lands, one
/// past it is refused `tables-full` whichever table it is for, and the line
/// lands under both.
///
/// Perturbations: drop the check, or leave the sum where a row landed.
#[test]
fn a_row_past_the_tables_bound_is_refused() {
    let mut store = stood(&[
        table("one", &[("v", "text", true)]),
        table("two", &[("v", "text", true)]),
        rule("one", "tool.call.completed", "one", "", &[("v", "v")]),
        rule("two", "tool.call.completed", "two", "", &[("v", "v")]),
    ]);
    store.rule_tables = RULE_TABLES_BOUND - 9;
    let landings = store
        .land(&line("tool.call.completed", 1, &[("v", "\"abc\"")]))
        .expect("lands");
    assert_eq!(
        results(&landings),
        [("one", Ok(1)), ("two", Err(RuleRefusal::TablesFull))]
    );
    assert_eq!(store.rule_tables, RULE_TABLES_BOUND - 4);
    let landings = store
        .land(&line("tool.call.completed", 2, &[("v", "\"ab\"")]))
        .expect("lands");
    assert_eq!(
        results(&landings),
        [("one", Ok(2)), ("two", Err(RuleRefusal::TablesFull))]
    );
    assert_eq!(store.rule_tables, RULE_TABLES_BOUND);
    assert_eq!(count(&store, "event"), 2);
}

/// **A save point holds the rules' rows and a restore stands them, their sum
/// and their mark** (TF-RAM, TF-BOUND, `weaver-state-Spec` section 4): the sum
/// read from the rows equals the one the landings left, over every column
/// type, a digit string in an integer column, an escaped text, a null and two
/// rules of one table among them, and the next row takes the next key.
///
/// Perturbations: leave the sum unread in `adopt`, and it stands at 0; measure
/// the carried spelling at the landing, and the digit string's quotes part the
/// two; count a table once per rule, and the sum doubles.
#[test]
fn a_restore_stands_the_rows_their_sum_and_their_mark() {
    let parts = [
        table(
            "seen",
            &[
                ("t", "text", false),
                ("n", "integer", false),
                ("b", "boolean", false),
                ("j", "json", false),
            ],
        ),
        rule(
            "seen",
            "tool.call.completed",
            "seen",
            "",
            &[("t", "t"), ("n", "n"), ("b", "b"), ("j", "j")],
        ),
        rule("again", "tool.call.completed", "seen", "", &[("n", "n")]),
        "[[query]]\nname = \"all\"\nsql = \"SELECT origin, n FROM seen ORDER BY id\"\n".to_string(),
    ];
    let mut store = stood(&parts);
    store
        .land(&line(
            "tool.call.completed",
            1,
            &[
                ("t", "\"a\\n\\\"b\\u0001\""),
                ("n", "\"9007199254740993\""),
                ("b", "false"),
                ("j", "{\"z\":[1.5,null]}"),
            ],
        ))
        .expect("lands");
    store
        .land(&line(
            "tool.call.completed",
            2,
            &[("n", "-3"), ("b", "true")],
        ))
        .expect("lands");
    let (held, measured) = sums(&store);
    // The text 14, the digits 16 twice, false 5, the json 16, -3 twice, true 4.
    assert_eq!((held, measured), (75, 75));

    let image = store.image().expect("images");
    let mut restored = stood(&parts);
    assert_eq!(restored.mark("all"), None);
    restored
        .adopt(&image, &Election::default())
        .expect("adopts");
    assert_eq!(sums(&restored), (75, 75));
    assert_eq!(count(&restored, "seen"), 4);
    assert_eq!(restored.mark("all"), Some("filter"));
    let landings = restored
        .land(&line("tool.call.completed", 3, &[("n", "4")]))
        .expect("lands");
    assert_eq!(results(&landings), [("seen", Ok(5)), ("again", Ok(6))]);
}

/// **A store that fails under a rule's row is the landing's failure**
/// (`weaver-state-Spec` section 4): the pages capped so that the event row
/// fits and the rule's does not, the landing answers `LandingFailed` with no
/// outcome, nothing of the line stands, and the sum does not move.
///
/// Perturbation: answer every engine error `landing-refused`, and the line
/// lands with an outcome over a full store.
#[test]
fn a_store_that_fails_under_a_rule_fails_the_landing() {
    let mut store = one_column("text", true);
    let pages: i64 = one(&store, "PRAGMA page_count");
    store
        .connection
        .query_row(
            &format!("PRAGMA max_page_count = {}", pages + 4),
            [],
            |_| Ok(()),
        )
        .expect("caps");
    let value = format!("\"{}\"", "x".repeat(60_000));
    let failed = store.land(&line("tool.call.completed", 1, &[("v", &value)]));
    assert!(
        matches!(failed, Err(CustodyFault::LandingFailed(ref why)) if why.contains("full")),
        "{failed:?}"
    );
    assert_eq!((store.held().expect("counts"), store.rule_tables), (0, 0));
}

/// **Rows land in the record's order and a table two rules fill keeps one run
/// of keys** (TF-CARRY, TF-ROW).
#[test]
fn rows_land_in_the_lines_order() {
    let mut store = stood(&[
        table("seen", &[("v", "integer", true)]),
        rule("a", "tool.call.completed", "seen", "", &[("v", "v")]),
        rule("b", "tool.call.completed", "seen", "", &[("v", "v")]),
    ]);
    for sequence in [3, 9, 12] {
        store
            .land(&line("tool.call.completed", sequence, &[("v", "1")]))
            .expect("lands");
    }
    let order: String = one(
        &store,
        "SELECT group_concat(event_sequence, ' ') FROM (SELECT event_sequence FROM seen ORDER BY id)",
    );
    assert_eq!(order, "3 3 9 9 12 12");
}

/// **A query that reads a rule's table selects its `origin`, and its answer is
/// marked `filter` or less trusted** (TF-ROW): no mark before a row, `filter`
/// once one landed, a refused row moving nothing, and `external` where the
/// query also reads an appended table that held one. `filter` stands after
/// `external` and before `tool` in the order of trust.
///
/// Perturbations: read no mark for a rule's table; leave the mark where a row
/// landed; set `filter` after `tool`, and the mixed answer with a tool's row
/// reads `tool`; leave the rules' tables out of the proof, and `bodies` stands.
#[test]
fn a_query_reading_a_rules_table_is_marked_filter() {
    let base = || {
        vec![
            table("seen", &[("v", "text", true)]),
            rule("seen", "tool.call.completed", "seen", "", &[("v", "v")]),
            "[[table]]\nname = \"ledger\"\nkey = \"id\"\n\
             [[table.column]]\nname = \"id\"\ntype = \"integer\"\nrequired = true\n\
             [[table.column]]\nname = \"origin\"\ntype = \"text\"\nrequired = true\n\
             [[append]]\nname = \"note_it\"\ntable = \"ledger\"\n\
             binding = [{ column = \"origin\", input = \"origin\" }]\n\
             [[query]]\nname = \"all\"\nsql = \"SELECT origin, v FROM seen\"\n\
             [[query]]\nname = \"mixed\"\nsql = \"SELECT seen.origin, ledger.origin AS o FROM seen, ledger\"\n"
                .to_string(),
        ]
    };
    let mut unmarked = base();
    unmarked.push("[[query]]\nname = \"bodies\"\nsql = \"SELECT v FROM seen\"\n".into());
    let refusal = Sqlite::stand()
        .expect("stands")
        .stand_schema(&parsed(&unmarked))
        .expect_err("selects no origin");
    assert_eq!(refusal.reason(), "query-refused: bodies");

    let mut store = stood(&base());
    let append = |sequence: i64, origin: &str| {
        let mut record = line("state.append", sequence, &[]);
        record.pairs = vec![
            ("table".into(), "\"ledger\"".into()),
            ("append".into(), "\"note_it\"".into()),
            ("values".into(), format!("{{\"origin\":\"{origin}\"}}")),
        ];
        record
    };
    store
        .land(&line("tool.call.completed", 1, &[("v", "7")]))
        .expect("lands");
    assert_eq!(store.mark("all"), None, "a refused row holds no text");
    store.land(&append(2, "tool")).expect("lands");
    assert_eq!(store.mark("mixed"), Some("tool"));
    store
        .land(&line("tool.call.completed", 3, &[("v", "\"x\"")]))
        .expect("lands");
    assert_eq!(store.mark("all"), Some("filter"));
    assert_eq!(store.mark("mixed"), Some("filter"));
    store.land(&append(4, "external")).expect("lands");
    assert_eq!(store.mark("mixed"), Some("external"));
    assert_eq!(store.mark("all"), Some("filter"));
}

/// **An install's row in a rule's table counts as any row does**: admin
/// refuses one (`weaver-admin-Spec` section 4), and one that reached the
/// member lowers the mark and joins the sum, so neither stands lower than the
/// rows.
///
/// Perturbation: leave the sum or the mark unread under an install.
#[test]
fn an_installs_row_in_a_rules_table_is_counted() {
    let mut store = stood(&[
        table("seen", &[("v", "text", true)]),
        rule("seen", "tool.call.completed", "seen", "", &[("v", "v")]),
        "[[query]]\nname = \"all\"\nsql = \"SELECT origin, v FROM seen\"\n".to_string(),
    ]);
    let mut install = line("state.write", 1, &[]);
    install.turn = None;
    install.pairs = vec![
        ("key".into(), "\"seen\"".into()),
        (
            "value".into(),
            r#"[{"id":1,"event_run":"r","event_sequence":"1","origin":"external","v":"laid"}]"#
                .into(),
        ),
    ];
    store.land(&install).expect("lands");
    assert_eq!(sums(&store), (6, 6));
    assert_eq!(store.mark("all"), Some("external"));
}
