//! **The three queries of `/find`** (`templates/chat/1/queries.toml`): the list of
//! conversations, one conversation's exchanges, and the numbers of runs, each asked
//! by name of the Chat template's store. A conversation is one run; its exchanges are
//! the turns that hold a `message.user` and a `loop.ask`; its number is its place by
//! its first exchange's `event.id`, from 1. The messages land as in `remember`.

use std::time::Instant;

use serde_json::{Value, json};

use super::remember::{ASSISTANT, FIRST, SECOND, THIRD, USER, ask, message, said, talk};
use super::templates::chat;
use super::*;
use crate::store::{Election, QUERY_TIME_BOUND};

/// Above every number a line can name: nine digits at most.
const ALL: i64 = 1_000_000_000;

/// A store standing the Chat template with its rows and nothing said.
fn empty() -> Sqlite {
    chat().store()
}

/// The talk of `remember`: conversation 1 is `FIRST`'s two exchanges, 2 is
/// `SECOND`'s three, two of them searches, and 3 is `THIRD`'s one.
fn talked() -> Sqlite {
    talk(empty())
}

/// One exchange: the person's line under its `loop.ask`, and a reply.
fn exchange(store: &mut Sqlite, run: &str, turn: &str, at: i64, user: &str, reply: &str) {
    said(store, "s-1", run, (turn, at), USER, &[user]);
    said(store, "s-1", run, (turn, at + 1), ASSISTANT, &[reply]);
}

/// The rows of one answer, its columns held to `columns`.
fn rows(store: &Sqlite, name: &str, parameters: Value, columns: &[&str]) -> Vec<Value> {
    let answer = ask(store, name, &parameters.to_string());
    assert_eq!(answer["columns"], json!(columns), "{name}");
    answer["rows"].as_array().expect("rows").clone()
}

fn list(store: &Sqlite, before: i64, most: i64) -> Vec<Value> {
    rows(
        store,
        "conversations",
        json!({"before": before, "most": most, "caller": "operator"}),
        &["number", "run", "exchanges", "total", "subject"],
    )
}

fn open(store: &Sqlite, number: i64, place: i64, most: i64) -> Vec<Value> {
    rows(
        store,
        "conversation",
        json!({"number": number, "place": place, "most": most, "caller": "operator"}),
        &["run", "place", "total", "length", "text"],
    )
}

/// The numbers of `runs`, by run: the query states no order.
fn numbers(store: &Sqlite, runs: &[&str]) -> Vec<(String, i64)> {
    let runs = serde_json::to_string(runs).expect("a list");
    let mut found: Vec<(String, i64)> = rows(
        store,
        "conversation_numbers",
        json!({"runs": runs, "caller": "operator"}),
        &["run", "number"],
    )
    .iter()
    .map(|row| {
        (
            row[0].as_str().expect("a run").to_string(),
            row[1].as_i64().expect("a number"),
        )
    })
    .collect();
    found.sort();
    found
}

fn subjects(store: &Sqlite) -> Vec<(String, Value)> {
    list(store, ALL, 20)
        .iter()
        .map(|row| (row[1].as_str().expect("a run").to_string(), row[4].clone()))
        .collect()
}

/// **The three rows are prepared reads with no frame**: each a `SELECT` that
/// translates no return, with at most 20 rows and exactly its parameters.
/// Perturbation: give one row a `frame`, or `most_rows` 21.
#[test]
fn the_three_rows_of_find_stand_as_designed() {
    let held = chat().queries();
    for (name, parameters) in [
        (
            "conversations",
            json!([
                ["before", "integer"],
                ["caller", "text"],
                ["most", "integer"]
            ]),
        ),
        (
            "conversation",
            json!([
                ["caller", "text"],
                ["most", "integer"],
                ["number", "integer"],
                ["place", "integer"]
            ]),
        ),
        (
            "conversation_numbers",
            json!([["caller", "text"], ["runs", "text"]]),
        ),
    ] {
        let row = held
            .iter()
            .find(|row| row["name"] == name)
            .unwrap_or_else(|| panic!("{name} stands"));
        assert_eq!(row["statement"], "SELECT", "{name}");
        assert_eq!(row["translate_returns"], false, "{name}");
        assert_eq!(row["most_rows"], 20, "{name}");
        assert!(!row.contains_key("frame"), "{name}");
        let mut found: Vec<(String, String)> = row["parameters"]
            .as_array()
            .expect("a list")
            .iter()
            .map(|p| {
                (
                    p["name"].as_str().expect("a name").to_string(),
                    p["type"].as_str().expect("a type").to_string(),
                )
            })
            .collect();
        found.sort();
        assert_eq!(json!(found), parameters, "{name}");
    }
}

/// **Conversations are numbered from the oldest and listed from the newest**,
/// each with its exchanges, the count of all and its subject, and a number never
/// changes when more talk is added. Perturbations: number from the newest;
/// number by the last exchange's `event.id`; order the rows oldest first.
#[test]
fn numbers_follow_first_exchanges_and_never_change() {
    let mut store = talked();
    let before = json!([
        [
            3,
            THIRD,
            1,
            3,
            "Examine the code for errors, by remembering Rex."
        ],
        [2, SECOND, 3, 3, "Good evening."],
        [1, FIRST, 2, 3, "My dog Rex eats at seven."]
    ]);
    assert_eq!(json!(list(&store, ALL, 15)), before);

    let later = "2026-12-22T09:00:00.000Z-a-0000000000000004";
    // The oldest run takes a further exchange after the newest has begun.
    exchange(&mut store, later, "t-1", 1, "And the cat?", "Tom.");
    exchange(&mut store, FIRST, "t-9", 90, "One more.", "Yes.");
    assert_eq!(
        numbers(&store, &[FIRST, SECOND, THIRD, later]),
        [
            (FIRST.to_string(), 1),
            (SECOND.to_string(), 2),
            (THIRD.to_string(), 3),
            (later.to_string(), 4)
        ]
    );
    let listed: Vec<Value> = list(&store, ALL, 15)
        .iter()
        .map(|row| json!([row[0], row[1], row[2], row[3]]))
        .collect();
    assert_eq!(
        json!(listed),
        json!([
            [4, later, 1, 4],
            [3, THIRD, 1, 4],
            [2, SECOND, 3, 4],
            [1, FIRST, 3, 4]
        ])
    );
}

/// **A number is a place by the first exchange's `event.id`**, not by the run's
/// name, nor by a message of the run that is no exchange. Perturbations: order by
/// `run`; order by the run's least `event.id` of any message.
#[test]
fn a_number_is_placed_by_the_first_exchange_and_not_by_the_runs_name() {
    let mut store = empty();
    // THIRD's first message is no exchange: no loop ran it.
    message(
        &mut store,
        "s-1",
        THIRD,
        ("t-0", 1),
        USER,
        &["no loop ran this"],
    );
    exchange(&mut store, SECOND, "t-1", 1, "second run", "a");
    exchange(&mut store, THIRD, "t-1", 2, "third run", "b");
    exchange(&mut store, FIRST, "t-1", 1, "first run", "c");
    assert_eq!(
        numbers(&store, &[FIRST, SECOND, THIRD]),
        [
            (FIRST.to_string(), 3),
            (SECOND.to_string(), 1),
            (THIRD.to_string(), 2)
        ]
    );
}

/// **A turn no loop ran is counted nowhere**: an unload's turn adds no exchange,
/// no text and no subject, and a run that holds only one is no conversation.
/// Perturbation: drop the test for a `loop.ask` from any of the three queries.
#[test]
fn an_unload_turn_is_counted_nowhere() {
    let mut store = empty();
    let request = "The agent is unloading now. Summarize the work so far, at length.";
    message(&mut store, "s-1", FIRST, ("t-1", 1), USER, &[request]);
    message(
        &mut store,
        "s-1",
        FIRST,
        ("t-1", 2),
        ASSISTANT,
        &["Nothing."],
    );
    assert!(list(&store, ALL, 15).is_empty());
    assert!(numbers(&store, &[FIRST]).is_empty());
    assert!(open(&store, 1, 1, 20).is_empty());

    exchange(&mut store, SECOND, "t-1", 1, "Hello.", "Hi.");
    message(&mut store, "s-1", SECOND, ("t-2", 3), USER, &[request]);
    message(
        &mut store,
        "s-1",
        SECOND,
        ("t-2", 4),
        ASSISTANT,
        &["A summary."],
    );
    assert_eq!(
        json!(list(&store, ALL, 15)),
        json!([[1, SECOND, 1, 1, "Hello."]])
    );
    assert_eq!(
        json!(open(&store, 1, 1, 20)),
        json!([[SECOND, 1, 1, 27, "user: Hello.\nassistant: Hi."]])
    );
    assert_eq!(numbers(&store, &[FIRST, SECOND]), [(SECOND.to_string(), 1)]);
}

/// **A subject is the longest of the person's messages of the first five
/// exchanges**, the earliest of equals, and no reply. Perturbations: take the
/// longest of every exchange, or of the first four; take the latest of equals;
/// count the assistant's text; count an unload's turn among the five.
#[test]
fn a_subject_is_the_longest_of_the_first_five_the_earliest_of_equals() {
    let mut store = empty();
    let long_reply = "r".repeat(70);
    let lines = [
        "short",
        "equal length AAAA",
        "equal length BBBB",
        "tiny",
        "small",
        "the sixth message is far longer than every one before it",
    ];
    for (n, line) in lines.iter().enumerate() {
        let turn = format!("t-{n}");
        exchange(&mut store, FIRST, &turn, 2 * n as i64, line, &long_reply);
    }
    for (n, line) in ["a", "b", "c", "d"].iter().enumerate() {
        let turn = format!("t-{n}");
        exchange(&mut store, SECOND, &turn, 2 * n as i64, line, "ok");
    }
    let unloading = "a long line of a turn that no loop ran at all";
    message(&mut store, "s-1", SECOND, ("t-u", 20), USER, &[unloading]);
    exchange(&mut store, SECOND, "t-5", 30, "the fifth exchange", "ok");
    assert_eq!(
        subjects(&store),
        [
            (SECOND.to_string(), json!("the fifth exchange")),
            (FIRST.to_string(), json!("equal length AAAA"))
        ]
    );
}

/// **A subject leaves out what the loop wrote and the command's lines**, in either
/// form and any letter case, and is null where nothing is left; a line that only
/// starts like the command stays. Perturbations: drop the test of
/// `[From the record]`, or either command's; give `''` for null.
#[test]
fn a_subject_leaves_out_record_blocks_and_command_lines() {
    let mut store = empty();
    let block = format!("[From the record]\n2026-12-01\nuser: {}", "x".repeat(200));
    let typed = format!("/remember the dog and {}", "y".repeat(100));
    let other = format!("EXAMINE Your Memory FOR {}", "z".repeat(100));
    said(
        &mut store,
        "s-1",
        FIRST,
        ("t-1", 1),
        USER,
        &[&block, &typed],
    );
    said(
        &mut store,
        "s-1",
        FIRST,
        ("t-2", 2),
        USER,
        &[&block, &other],
    );
    assert_eq!(subjects(&store), [(FIRST.to_string(), Value::Null)]);
    assert_eq!(list(&store, ALL, 15)[0][2], 2, "both are exchanges");

    said(&mut store, "s-1", FIRST, ("t-3", 3), USER, &[&block, "Hi."]);
    assert_eq!(subjects(&store), [(FIRST.to_string(), json!("Hi."))]);
    let alike = "/remembering is hard.";
    said(&mut store, "s-1", FIRST, ("t-4", 4), USER, &[alike]);
    assert_eq!(subjects(&store), [(FIRST.to_string(), json!(alike))]);
}

/// **A subject is cut to 80 characters**, never counted in bytes.
/// Perturbations: cut to 81; cut 80 bytes.
#[test]
fn a_subject_is_cut_to_eighty_characters() {
    let mut store = empty();
    let line = "\u{e9}".repeat(100);
    exchange(&mut store, FIRST, "t-1", 1, &line, "ok");
    assert_eq!(
        subjects(&store),
        [(FIRST.to_string(), json!("\u{e9}".repeat(80)))]
    );
}

/// **The list holds the conversations below `before`, `most` at most, the newest
/// first, and `total` counts them all.** Perturbations: `<=` for `<`; count
/// `total` after `before` or `most`; drop `LIMIT`; keep the oldest.
#[test]
fn the_list_is_bounded_by_before_and_most_and_totals_all() {
    let store = talked();
    let shown = |before: i64, most: i64| -> Vec<(i64, i64)> {
        list(&store, before, most)
            .iter()
            .map(|row| {
                (
                    row[0].as_i64().expect("a number"),
                    row[3].as_i64().expect("a total"),
                )
            })
            .collect()
    };
    assert_eq!(shown(ALL, 2), [(3, 3), (2, 3)]);
    assert_eq!(shown(3, 15), [(2, 3), (1, 3)]);
    assert_eq!(shown(3, 1), [(2, 3)]);
    assert!(shown(1, 15).is_empty());
}

/// **A conversation opens at a place and goes on in order**, `most` at most, each
/// exchange with its place, the count of all, its length and its text, the loop's
/// blocks left out. Perturbations: `>` for `>=` on the place; count `total` from
/// the place; number places from 0; keep the record block in the text; give
/// another run's exchanges.
#[test]
fn a_conversation_opens_from_a_place() {
    let store = talked();
    let first = "user: /remember my zebra dog\nassistant: Rex eats at seven.";
    let second = "user: EXAMINE your memory for the zebra dog.\nassistant: Rex eats at seven.";
    let third = "user: Good evening.";
    let row = |place: i64, text: &str| json!([SECOND, place, 3, text.chars().count(), text]);
    assert_eq!(
        json!(open(&store, 2, 1, 20)),
        json!([row(1, first), row(2, second), row(3, third)])
    );
    assert_eq!(
        json!(open(&store, 2, 2, 20)),
        json!([row(2, second), row(3, third)])
    );
    assert_eq!(json!(open(&store, 2, 2, 1)), json!([row(2, second)]));
    assert!(open(&store, 2, 4, 20).is_empty(), "past its last exchange");
    assert!(open(&store, 9, 1, 20).is_empty(), "no such conversation");
}

/// **An exchange's text is cut to 4000 characters and its length is told as it
/// was**. Perturbations: give the length of the cut text; count bytes; cut to
/// 2000 as the search does.
#[test]
fn an_exchanges_text_is_cut_at_4000_characters() {
    let mut store = empty();
    let line = "\u{e9}".repeat(5000);
    said(&mut store, "s-1", FIRST, ("t-1", 1), USER, &[&line]);
    // `user: ` is six characters: this one is 4000 exactly.
    let whole = "w".repeat(3994);
    said(&mut store, "s-1", FIRST, ("t-2", 2), USER, &[&whole]);
    let cut = format!("user: {}", "\u{e9}".repeat(3994));
    assert_eq!(
        json!(open(&store, 1, 1, 20)),
        json!([
            [FIRST, 1, 2, 5006, cut],
            [FIRST, 2, 2, 4000, format!("user: {whole}")]
        ])
    );
}

/// **The numbers of the runs asked**, one row for each that is a conversation.
/// Perturbations: give a row for every run of the record; give a row with a null
/// number for an unknown run.
#[test]
fn conversation_numbers_answers_known_runs_alone() {
    let store = talked();
    assert_eq!(
        numbers(&store, &[THIRD, "2026-01-01T00:00:00.000Z-unknown", FIRST]),
        [(FIRST.to_string(), 1), (THIRD.to_string(), 3)]
    );
    assert!(numbers(&store, &["unknown"]).is_empty());
    assert!(numbers(&store, &[]).is_empty());
}

/// **A store where nothing was said gives no rows**, and no query answers a
/// caller that names no one. Perturbations: give a row of nulls from an empty
/// store; drop `:caller <> ''` from any of the three.
#[test]
fn an_empty_store_and_an_unnamed_caller_give_no_rows() {
    let store = empty();
    assert!(list(&store, ALL, 15).is_empty());
    assert!(open(&store, 1, 1, 20).is_empty());
    assert!(numbers(&store, &[FIRST]).is_empty());

    let store = talked();
    for (name, parameters) in [
        (
            "conversations",
            json!({"before": ALL, "most": 15, "caller": ""}),
        ),
        (
            "conversation",
            json!({"number": 1, "place": 1, "most": 20, "caller": ""}),
        ),
        (
            "conversation_numbers",
            json!({"runs": json!([FIRST]).to_string(), "caller": ""}),
        ),
    ] {
        assert_eq!(
            ask(&store, name, &parameters.to_string())["rows"],
            json!([]),
            "{name}"
        );
    }
}

/// **A save point carries the conversations to the next load**, under another
/// session, and all three queries answer the same. Perturbation: number
/// conversations from something the image does not carry.
#[test]
fn a_save_point_carries_the_conversations_to_the_next_load() {
    let store = talked();
    let answers = |store: &Sqlite| {
        (
            list(store, ALL, 15),
            open(store, 2, 1, 20),
            numbers(store, &[FIRST, SECOND, THIRD]),
        )
    };
    let before = answers(&store);
    assert_eq!(before.0.len(), 3);
    let image = store.image().expect("the image");
    drop(store);
    let mut next = Sqlite::stand().expect("stands");
    next.stand_schema(&chat().schema())
        .expect("the schema stands");
    next.judge_image(&image, "s-3").expect("judged");
    next.adopt(&image, &Election::default()).expect("adopted");
    assert_eq!(answers(&next), before);
}

/// **The three queries answer inside a query's time bound** over 100
/// conversations of 10 exchanges: `ask` gives each the member's deadline.
/// Perturbation: number conversations by a correlated subquery over every event
/// for every event.
#[test]
fn the_queries_of_find_answer_inside_the_time_bound() {
    let mut store = empty();
    let runs: Vec<String> = (0..100)
        .map(|n| format!("2026-11-01T09:00:00.000Z-a-{n:016}"))
        .collect();
    let reply = "An answer of an ordinary length. ".repeat(12);
    for run in &runs {
        for n in 0..10 {
            let turn = format!("t-{n}");
            let line = format!("Question {n} about the locker and the pear tree?");
            exchange(&mut store, run, &turn, 2 * n, &line, &reply);
        }
    }
    let six: Vec<&str> = runs.iter().rev().take(6).map(String::as_str).collect();
    let start = Instant::now();
    assert_eq!(list(&store, ALL, 15).len(), 15);
    assert!(start.elapsed() < QUERY_TIME_BOUND, "{:?}", start.elapsed());
    let start = Instant::now();
    assert_eq!(open(&store, 100, 1, 20).len(), 10);
    assert!(start.elapsed() < QUERY_TIME_BOUND, "{:?}", start.elapsed());
    let start = Instant::now();
    assert_eq!(numbers(&store, &six).len(), 6);
    assert!(start.elapsed() < QUERY_TIME_BOUND, "{:?}", start.elapsed());
}

/// **A closed thought is not shown and does not use up the cut**: the loop kept
/// it from the person, so the opening and the search give what follows the last
/// `</think>`. The person's own text is never cut so, and a reply that ends in
/// its thought is given whole. Perturbation: give `p.text` in either query.
#[test]
fn a_closed_thought_is_left_out_of_what_find_shows() {
    let mut store = empty();
    let thought = "Rex is the \"dog\", \\ I think.\n".repeat(200);
    let reply = format!("{thought}</think>one</think>\n\nRex eats at \"seven\", \u{e9}.");
    exchange(
        &mut store,
        FIRST,
        "t-1",
        1,
        "When does Rex </think> eat?",
        &reply,
    );
    exchange(
        &mut store,
        FIRST,
        "t-2",
        3,
        "And the pear?",
        "A pear.</think>",
    );
    let one = "user: When does Rex </think> eat?\nassistant: Rex eats at \"seven\", \u{e9}.";
    let two = "user: And the pear?\nassistant: A pear.</think>";
    assert_eq!(
        json!(open(&store, 1, 1, 20)),
        json!([
            [FIRST, 1, 2, one.chars().count(), one],
            [FIRST, 2, 2, two.chars().count(), two]
        ])
    );
    let asked = |word: &str| {
        let parameters = json!({"words": json!([word]).to_string(), "since": "", "until": "~",
                                "most": 6, "caller": "operator"});
        rows(&store, "search_said", parameters, &["run", "hits", "text"])
    };
    assert_eq!(json!(asked("seven")), json!([[FIRST, 1, one]]));
    // The thought is no match either.
    assert_eq!(json!(asked("dog")), json!([]));
}

/// **A person's message that begins with the loop's mark is the person's**
/// (#958): each query shows it, alone in its message or after a block that the
/// loop read in, and leaves that block out. Perturbation: leave out every text
/// with the mark, in any one of the three queries.
#[test]
fn a_persons_message_that_begins_with_the_mark_is_shown() {
    let mut store = empty();
    let pasted = "[From the record]\nis what my printer said, about the zeppelin.";
    exchange(&mut store, FIRST, "t-1", 1, pasted, "Odd.");
    let block = "[From the record]\n2026-12-01\nuser: a zeppelin of the loop's";
    said(&mut store, "s-1", FIRST, ("t-2", 3), USER, &[block, pasted]);
    said(&mut store, "s-1", FIRST, ("t-2", 4), ASSISTANT, &["Again."]);

    let found = rows(
        &store,
        "search_said",
        json!({"words": "[\"zeppelin\"]", "since": "", "until": "~", "most": 6,
               "caller": "operator"}),
        &["run", "hits", "text"],
    );
    assert_eq!(found.len(), 1, "one row for the same message: {found:?}");
    assert_eq!(found[0][2], format!("user: {pasted}\nassistant: Again."));
    assert_eq!(
        list(&store, 9, 9)[0][4],
        pasted,
        "the conversation's subject"
    );
    let shown: Vec<Value> = open(&store, 1, 1, 9)
        .into_iter()
        .map(|row| row[4].clone())
        .collect();
    assert_eq!(
        shown,
        [
            format!("user: {pasted}\nassistant: Odd."),
            format!("user: {pasted}\nassistant: Again.")
        ]
    );
}
