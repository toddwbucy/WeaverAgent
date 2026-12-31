//! **What crossed the gate, in the Chat template's table `exchange`**
//! (`templates/chat/1/schema.toml` and `queries.toml`, on the operator's approval of
//! 2026-12-29 of the gate table): the six rules fill it from the lines as the coordinator
//! loop spells them, through the tee's own election, and the question `exchanges` puts the
//! rows with one ID together. The lines are built from the trace's own types, so a member
//! that is renamed there fails here.

use std::time::Instant;

use serde::Serialize;
use serde_json::{Value, json};
use weaver_trace::{Exchange, Opener, ReplyEnd, ReplyEnded, TurnClose, TurnClosed, TurnRef};
use weaver_types::{ExchangeId, KillCause, RefusalRecord, ToolOutcome, WorldRefusal};

use super::remember::ask;
use super::templates::chat;
use super::*;
use crate::store::QUERY_TIME_BOUND;

const RUN: &str = "2026-12-31T09:00:00.000Z-a-0000000000000001";
const LATER: &str = "2026-12-31T11:00:00.000Z-a-0000000000000002";

/// A payload with the exchange beside its own members, as the coordinator loop
/// writes the lines that cross.
#[derive(Serialize)]
struct Crossed<'a, T: Serialize> {
    #[serde(flatten)]
    of: &'a T,
    #[serde(skip_serializing_if = "Option::is_none")]
    exchange: Option<Exchange>,
}

fn gate(ordinal: u64) -> Exchange {
    let opener = Opener::Gate;
    Exchange { opener, ordinal }
}

fn call(ordinal: u64) -> Exchange {
    let opener = Opener::Coordinator;
    Exchange { opener, ordinal }
}

/// A store of the template and the election a load of its schema resolves.
struct Agent {
    store: Sqlite,
    election: weaver_trace::Election,
    sequence: u64,
    run: &'static str,
    person: Option<&'static str>,
}

impl Agent {
    fn new() -> Agent {
        let schema = chat().schema();
        let elected = |entries: Vec<(String, Vec<String>)>| {
            let entries = entries.into_iter();
            entries
                .map(|(kind, paths)| weaver_trace::ElectedKind { kind, paths })
                .collect()
        };
        let own = schema.election.clone().expect("Chat elects");
        let keys = own.keys.into_iter().map(|e| (e.kind, e.paths)).collect();
        let carried = schema.carried().into_iter();
        Agent {
            store: chat().store(),
            election: weaver_trace::Election {
                all_kinds: own.all_kinds,
                keys: elected(keys),
                carried: elected(carried.map(|e| (e.kind, e.paths)).collect()),
            },
            sequence: 0,
            run: RUN,
            person: Some("p-7"),
        }
    }

    /// One line of the trace, through the tee and the member's parse into the
    /// store. Answers the rules that wrote a row; a refused row fails.
    fn line(&mut self, kind: &str, turn: Option<&str>, payload: Value) -> Vec<String> {
        self.sequence += 1;
        let mut line = json!({
            "session": "s-1", "run": self.run, "kind": kind,
            "sequence": self.sequence.to_string(), "subsystem": "coordinator",
            "wall_ms": 1, "monotonic_ns": "1", "payload": payload,
        });
        if let Some(turn) = turn {
            line["turn"] = json!(turn);
        }
        let frame = weaver_trace::distill(&line.to_string(), &self.election).expect("it crosses");
        let distillate = crate::store::parse_distillate(&frame).expect("custody parses it");
        let landings = self.store.land(&distillate).expect("it lands");
        landings
            .into_iter()
            .map(|landing| {
                landing
                    .result
                    .unwrap_or_else(|why| panic!("{}: {why:?}", landing.rule));
                landing.rule
            })
            .collect()
    }

    fn opened(
        &mut self,
        turn: &str,
        exchange: Option<Exchange>,
        conversation: Option<&str>,
    ) -> Vec<String> {
        let started = weaver_trace::TurnStarted {
            request: "Hello.".into(),
            source: exchange.map(|_| weaver_trace::TurnSource {
                dialer: 1000,
                groups: vec![1000],
                route: 1,
            }),
            loop_name: exchange.map(|_| "chat".into()),
            conversation: conversation.map(|name| Some(name.to_string())),
            person: exchange.and(self.person).map(Into::into),
            exchange,
        };
        self.line("turn.started", Some(turn), json!(started))
    }

    fn closed(&mut self, turn: &str, close: TurnClose, exchange: Option<Exchange>) -> Vec<String> {
        self.line(
            "turn.closed",
            Some(turn),
            json!(TurnClosed { close, exchange }),
        )
    }

    fn ended(&mut self, turn: &str, ordinal: u64, end: ReplyEnd) -> Vec<String> {
        let ended = ReplyEnded {
            exchange: gate(ordinal),
            turn: TurnRef(turn.into()),
            end,
            report: (end == ReplyEnd::Delivered).then(|| gate(ordinal + 1)),
        };
        self.line("reply.ended", None, json!(ended))
    }

    fn called(&mut self, turn: &str, tool: &str, exchange: Option<Exchange>) -> Vec<String> {
        let of = json!({"name": tool, "arguments": "{}"});
        let payload = json!(Crossed { of: &of, exchange });
        self.line("tool.call.started", Some(turn), payload)
    }

    fn returned(&mut self, turn: &str, of: ToolOutcome, exchange: Option<Exchange>) -> Vec<String> {
        let payload = json!(Crossed { of: &of, exchange });
        self.line("tool.call.completed", Some(turn), payload)
    }

    fn refused(&mut self, record: RefusalRecord) -> Vec<String> {
        self.line("refusal", None, json!(record))
    }

    fn exchanges(&self, most: i64) -> Vec<Value> {
        let asked = json!({"most": most, "caller": "operator"}).to_string();
        let answer = ask(&self.store, "exchanges", &asked);
        assert_eq!(
            answer["columns"],
            json!([
                "run",
                "opener",
                "ordinal",
                "turn",
                "tool",
                "conversation",
                "person",
                "closed",
                "ended",
                "refused",
                "origin"
            ])
        );
        answer["rows"].as_array().expect("rows").clone()
    }
}

fn clean() -> TurnClose {
    TurnClose::Clean {
        reply: None,
        reply_text: None,
    }
}

fn result() -> ToolOutcome {
    ToolOutcome::Result {
        content: "done".into(),
    }
}

/// **Each request stands with its reply and its end, and each call with its
/// return**, told apart by the ID alone: two requests and two calls are open at
/// once and end in the other order. The gate's 5 and the coordinator loop's 5 are
/// two exchanges, and so is the 5 of a later run.
///
/// Perturbations, each in the template: leave the opener or the run out of the
/// question's groups; copy `envelope.turn` for `turn` in `exchange_ended`; copy
/// `envelope.kind` for `close`; name the wrong opener in a rule.
#[test]
fn a_request_and_a_call_each_find_their_own_end() {
    let mut agent = Agent::new();
    assert_eq!(
        agent.opened("t-1", Some(gate(5)), Some("garden")),
        ["exchange_request"]
    );
    assert_eq!(
        agent.called("t-1", "run_python", Some(call(5))),
        ["exchange_call"]
    );
    assert_eq!(
        agent.called("t-1", "write_file", Some(call(6))),
        ["exchange_call"]
    );
    let killed = ToolOutcome::Killed {
        partial: None,
        by: KillCause::Clock,
    };
    assert_eq!(
        agent.returned("t-1", killed, Some(call(6))),
        ["exchange_return"]
    );
    assert_eq!(
        agent.returned("t-1", result(), Some(call(5))),
        ["exchange_return"]
    );
    assert_eq!(
        agent.closed("t-1", clean(), Some(gate(5))),
        ["exchange_reply"]
    );
    agent.opened("t-2", Some(gate(6)), None);
    assert_eq!(
        agent.ended("t-1", 5, ReplyEnd::Delivered),
        ["exchange_ended"]
    );
    let stopped = TurnClose::Stopped {
        reason: weaver_trace::StopReason::Fault,
        cause: None,
    };
    agent.closed("t-2", stopped, Some(gate(6)));
    agent.ended("t-2", 6, ReplyEnd::Failed);
    agent.run = LATER;
    agent.opened("t-1", Some(gate(5)), None);

    let of = |run: &str, opener: &str, ordinal: u64, rest: [Value; 7]| {
        let mut row = vec![json!(run), json!(opener), json!(ordinal)];
        row.extend(rest);
        row.push(json!("filter"));
        Value::Array(row)
    };
    let none = Value::Null;
    let no = json!(0);
    assert_eq!(
        agent.exchanges(64),
        [
            of(
                LATER,
                "gate",
                5,
                [
                    json!("t-1"),
                    none.clone(),
                    none.clone(),
                    json!("p-7"),
                    none.clone(),
                    none.clone(),
                    no.clone()
                ]
            ),
            of(
                RUN,
                "gate",
                6,
                [
                    json!("t-2"),
                    none.clone(),
                    none.clone(),
                    json!("p-7"),
                    json!("stopped"),
                    json!("failed"),
                    no.clone()
                ]
            ),
            of(
                RUN,
                "gate",
                5,
                [
                    json!("t-1"),
                    none.clone(),
                    json!("garden"),
                    json!("p-7"),
                    json!("clean"),
                    json!("delivered"),
                    no.clone()
                ]
            ),
            of(
                RUN,
                "coordinator",
                5,
                [
                    json!("t-1"),
                    json!("run_python"),
                    none.clone(),
                    none.clone(),
                    json!("result"),
                    none.clone(),
                    no.clone()
                ]
            ),
            of(
                RUN,
                "coordinator",
                6,
                [
                    json!("t-1"),
                    json!("write_file"),
                    none.clone(),
                    none.clone(),
                    json!("killed"),
                    none.clone(),
                    no.clone()
                ]
            ),
        ]
    );
    // The end of a reply names its turn itself: its line stands in no turn.
    let ends: Vec<(String, String)> = agent
        .store
        .connection
        .prepare("SELECT turn, how FROM exchange WHERE kind = 'reply.ended' ORDER BY id")
        .expect("prepares")
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("asks")
        .collect::<Result<_, _>>()
        .expect("each names its turn");
    assert_eq!(
        ends,
        [
            ("t-1".into(), "delivered".into()),
            ("t-2".into(), "failed".into())
        ]
    );
    assert_eq!(agent.exchanges(1).len(), 1, "no more than asked");
    let unnamed = json!({"most": 64, "caller": ""}).to_string();
    assert_eq!(ask(&agent.store, "exchanges", &unnamed)["rows"], json!([]));
}

/// **A line with no ID crossed nothing and leaves no row, and no refusal of a
/// row either**: the turn that nobody asked for, a call that was never sent, and
/// a refusal of an ask of admin's. A refused request leaves its one row.
///
/// Perturbation: take a rule's condition away. Its row is then refused, for the
/// member it copies is absent.
#[test]
fn a_line_that_crossed_nothing_leaves_no_row() {
    let mut agent = Agent::new();
    let nothing: [&str; 0] = [];
    assert_eq!(agent.opened("t-1", None, None), nothing);
    assert_eq!(agent.called("t-1", "run_python", None), nothing);
    let refused = ToolOutcome::Refused {
        reason: "no".into(),
    };
    assert_eq!(agent.returned("t-1", refused, None), nothing);
    assert_eq!(agent.closed("t-1", clean(), None), nothing);
    let admins = RefusalRecord::Lifecycle {
        asked: weaver_types::LifecycleAsk::Admit,
        refusal: weaver_types::LifecycleRefusal::Unloading,
        exchange: None,
    };
    assert_eq!(agent.refused(admins), nothing);
    assert_eq!(agent.exchanges(64), nothing);

    let line = RefusalRecord::World {
        case: WorldRefusal::Unreadable,
        exchange: ExchangeId {
            opener: weaver_types::Opener::Gate,
            ordinal: 9,
        },
    };
    assert_eq!(agent.refused(line), ["exchange_refused"]);
    let none = Value::Null;
    assert_eq!(
        agent.exchanges(64),
        [json!([
            RUN, "gate", 9, none, none, none, none, none, none, 1, "filter"
        ])]
    );
}

/// Whether any column of any table holds the person that `opened` names.
fn holds_the_person(agent: &Agent) -> Vec<String> {
    let strings = |sql: &str| -> Vec<String> {
        let mut all = agent.store.connection.prepare(sql).expect("prepares");
        let rows = all.query_map([], |row| row.get(0)).expect("asks");
        rows.collect::<Result<_, _>>().expect("reads")
    };
    let mut found = Vec::new();
    for table in strings("SELECT name FROM sqlite_master WHERE type = 'table'") {
        for column in strings(&format!("SELECT name FROM pragma_table_info('{table}')")) {
            let held = format!("SELECT 'x' FROM \"{table}\" WHERE instr(\"{column}\", 'p-7') > 0");
            if !strings(&held).is_empty() {
                found.push(format!("{table}.{column}"));
            }
        }
    }
    found
}

/// **The person of a message stands in the request's row alone**, and the
/// question finds them by the run and the turn. A message that names none has
/// none.
///
/// Perturbations: leave `person` out of the request's rule, or copy the
/// conversation for it.
#[test]
fn the_question_finds_who_sent_a_message_by_its_run_and_turn() {
    let mut agent = Agent::new();
    agent.opened("t-1", Some(gate(1)), Some("garden"));
    agent.closed("t-1", clean(), Some(gate(1)));
    agent.person = None;
    agent.opened("t-2", Some(gate(2)), Some("garden"));
    assert_eq!(holds_the_person(&agent), ["exchange.person"]);
    let of = |turn: &str| {
        let rows = agent.exchanges(64);
        let row = rows
            .iter()
            .find(|row| row[0] == json!(RUN) && row[3] == json!(turn));
        row.expect("the exchange")[6].clone()
    };
    assert_eq!(of("t-1"), json!("p-7"));
    assert_eq!(of("t-2"), Value::Null);
}

/// **The table comes back with the save point**, and the lines of the next run go
/// on in it.
///
/// Perturbation: read the rows of one run alone in the question.
#[test]
fn the_table_goes_on_after_a_reload() {
    let mut agent = Agent::new();
    agent.opened("t-1", Some(gate(1)), None);
    agent.closed("t-1", clean(), Some(gate(1)));
    let before = agent.exchanges(64);
    let image = agent.store.image().expect("an image");
    let mut next = Agent::new();
    next.store
        .adopt(&image, &crate::store::Election::default())
        .expect("it restores");
    assert_eq!(next.exchanges(64), before);
    next.run = LATER;
    next.opened("t-1", Some(gate(1)), None);
    assert_eq!(next.exchanges(64).len(), 2);
}

/// **The question answers within the store's time with 30,000 rows**, which is
/// 10,000 messages, in a build without optimization too.
#[test]
fn the_question_answers_in_time_over_many_rows() {
    let agent = Agent::new();
    agent
        .store
        .connection
        .execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 30000)
             INSERT INTO exchange
               (opener, ordinal, kind, turn, how, event_run, event_sequence, origin)
             SELECT 'gate', (i + 2) / 3,
                    CASE i % 3 WHEN 1 THEN 'turn.started' WHEN 2 THEN 'turn.closed'
                         ELSE 'reply.ended' END,
                    't-' || (i + 2) / 3,
                    CASE i % 3 WHEN 2 THEN 'clean' WHEN 0 THEN 'delivered' END,
                    'r-1', i, 'filter' FROM n",
        )
        .expect("the rows land");
    let began = Instant::now();
    let rows = agent.exchanges(64);
    assert!(began.elapsed() < QUERY_TIME_BOUND, "{:?}", began.elapsed());
    assert_eq!(rows.len(), 64);
    assert_eq!(rows[0][2], json!(10_000));
    assert_eq!(
        (&rows[0][7], &rows[0][8]),
        (&json!("clean"), &json!("delivered"))
    );
}
