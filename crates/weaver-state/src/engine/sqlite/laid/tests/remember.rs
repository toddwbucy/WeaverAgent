//! **The /remember loop's schema**
//! (`docs/crates/weaver-coordinator/Loops/remember-schema.toml`, `remember-loop.md`
//! section 4): the file parses, its queries and appends prove, and each search
//! answers what the loop reads. The messages land as the tee's distillates do.

use std::time::Instant;

use weaver_types::write_grammar::{Strict, parse_strict};

use super::*;
use crate::store::{Election, QUERY_TIME_BOUND, QueryAnswer};

const SCHEMA: &str =
    include_str!("../../../../../../../docs/crates/weaver-coordinator/Loops/remember-schema.toml");

const LOOP: &str = include_str!("../../../../../../../loop-runner/library/remember.py");

pub(super) const FIRST: &str = "2026-12-01T09:00:00.000Z-a-0000000000000001";
pub(super) const SECOND: &str = "2026-12-20T09:00:00.000Z-a-0000000000000002";
pub(super) const THIRD: &str = "2026-12-21T00:00:00.000Z-a-0000000000000003";
pub(super) const USER: &str = "message.user";
pub(super) const ASSISTANT: &str = "message.assistant";

fn empty() -> Sqlite {
    let schema = weaver_types::parse_schema(SCHEMA.as_bytes()).expect("the schema parses");
    let mut store = Sqlite::stand().expect("stands");
    store
        .stand_schema(&schema)
        .expect("the queries and the appends prove");
    store
}

/// One message of a turn the loop ran, the `loop.ask` before a person's among it.
pub(super) fn said(
    store: &mut Sqlite,
    session: &str,
    run: &str,
    at: (&str, i64),
    kind: &str,
    blocks: &[&str],
) {
    if kind == USER {
        store
            .land(&Distillate {
                carried: Vec::new(),
                elided: Vec::new(),
                past_carrying: false,
                session: session.into(),
                run: run.into(),
                turn: Some(at.0.into()),
                kind: "loop.ask".into(),
                sequence: at.1,
                pairs: Vec::new(),
            })
            .expect("the ask lands");
    }
    message(store, session, run, at, kind, blocks);
}

/// One message as the tee hands it over, its blocks spelled as the trace does.
pub(super) fn message(
    store: &mut Sqlite,
    session: &str,
    run: &str,
    at: (&str, i64),
    kind: &str,
    blocks: &[&str],
) {
    let blocks: Vec<String> = blocks
        .iter()
        .map(|text| {
            format!(
                r#"{{"type":"text","text":{}}}"#,
                serde_json::to_string(text).expect("a string")
            )
        })
        .collect();
    store
        .land(&Distillate {
            carried: Vec::new(),
            elided: Vec::new(),
            past_carrying: false,
            session: session.into(),
            run: run.into(),
            turn: Some(at.0.into()),
            kind: kind.into(),
            sequence: at.1,
            pairs: vec![("content".into(), format!("[{}]", blocks.join(",")))],
        })
        .expect("the message lands");
}

/// Three runs of two sessions: a fact, talk beside it, one earlier search of
/// each form with its reply, and a reply that speaks of the command.
pub(super) fn talked() -> Sqlite {
    talk(empty())
}

/// The same talk landed in `store`.
pub(super) fn talk(mut store: Sqlite) -> Sqlite {
    let s = &mut store;
    said(
        s,
        "s-1",
        FIRST,
        ("t-1", 1),
        USER,
        &["My dog Rex eats at seven."],
    );
    said(s, "s-1", FIRST, ("t-1", 2), ASSISTANT, &["Noted."]);
    said(s, "s-1", FIRST, ("t-2", 3), USER, &["Name a colour."]);
    said(
        s,
        "s-1",
        FIRST,
        ("t-2", 4),
        ASSISTANT,
        &["Blue, like the dog\u{2019}s lead."],
    );
    let copy = "[From the record]\n2026-12-01\nuser: My dog Rex eats at seven.";
    said(
        s,
        "s-2",
        SECOND,
        ("t-1", 1),
        USER,
        &[copy, "/remember my zebra dog"],
    );
    said(
        s,
        "s-2",
        SECOND,
        ("t-1", 2),
        ASSISTANT,
        &["Rex eats at seven."],
    );
    let form = "EXAMINE your memory for the zebra dog.";
    said(s, "s-2", SECOND, ("t-2", 3), USER, &[copy, form]);
    said(
        s,
        "s-2",
        SECOND,
        ("t-2", 4),
        ASSISTANT,
        &["Rex eats at seven."],
    );
    said(s, "s-2", SECOND, ("t-3", 5), USER, &["Good evening."]);
    said(
        s,
        "s-2",
        THIRD,
        ("t-1", 1),
        USER,
        &["Examine the code for errors, by remembering Rex."],
    );
    said(
        s,
        "s-2",
        THIRD,
        ("t-1", 2),
        ASSISTANT,
        &["/remember is a command."],
    );
    store
}

pub(super) fn ask(store: &Sqlite, name: &str, parameters: &str) -> serde_json::Value {
    let Strict::Object(parameters) = parse_strict(parameters.as_bytes()).expect("strict") else {
        panic!("not an object")
    };
    match store
        .query(name, &parameters, Instant::now() + QUERY_TIME_BOUND)
        .expect("the store answers")
    {
        QueryAnswer::Answered(value) => serde_json::from_str(&value).expect("parses"),
        refused => panic!("{name} refused: {refused:?}"),
    }
}

/// `search_said`'s rows as (run, hits, text).
pub(super) fn search(
    store: &Sqlite,
    words: &[&str],
    since: &str,
    until: &str,
) -> Vec<(String, i64, String)> {
    let parameters = serde_json::json!({
        "words": serde_json::to_string(words).expect("a list"),
        "since": since, "until": until, "most": 6, "caller": "operator",
    });
    let answer = ask(store, "search_said", &parameters.to_string());
    assert_eq!(
        answer["columns"],
        serde_json::json!(["run", "hits", "text"])
    );
    answer["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| {
            (
                row[0].as_str().expect("a run").to_string(),
                row[1].as_i64().expect("a count"),
                row[2].as_str().expect("a text").to_string(),
            )
        })
        .collect()
}

fn texts(rows: &[(String, i64, String)]) -> Vec<&str> {
    rows.iter().map(|(_, _, text)| text.as_str()).collect()
}

/// **A search answers whole exchanges of every session, the most words first
/// and then the newest**, whatever the case of the ASCII letters.
/// Perturbations: order by the newest alone; count the words in `text`, its
/// labels among them; drop the `replace`.
#[test]
fn a_search_answers_exchanges_of_every_session_by_words_then_age() {
    let store = talked();
    let rows = search(&store, &["DOG", "eat"], "", "~");
    assert_eq!(
        rows[0],
        (
            FIRST.to_string(),
            2,
            "user: My dog Rex eats at seven.\nassistant: Noted.".to_string()
        )
    );
    assert_eq!(
        texts(&rows[1..]),
        ["user: Name a colour.\nassistant: Blue, like the dog\u{2019}s lead."],
        "one word"
    );
    assert_eq!(
        search(&store, &["dog's"], "", "~").len(),
        1,
        "a curly apostrophe is read as the straight one"
    );
    assert!(search(&store, &["kettle"], "", "~").is_empty());
    assert!(search(&store, &[], "", "~").is_empty());
    assert!(
        search(&store, &["assistant"], "", "~").is_empty()
            && search(&store, &["user"], "", "~").is_empty(),
        "the labels the query adds are no one's words"
    );
    assert!(search(&store, &["%", "' OR 1=1 --"], "", "~").is_empty());
}

/// **A search never finds an earlier search**: a turn whose message is either
/// form of the command is left out whole, its reply too, while an ordinary
/// message that starts alike, a reply that does, and a turn whose cleared
/// context was read back stay. What the loop writes at the head of a block is
/// what the query leaves out. Perturbations: change the loop's `MARK` or either
/// `form`; drop each of the three `LIKE` terms, or the space that ends either
/// command; apply the two command terms to a reply as well; leave out the
/// command's message alone; drop the `lower` of the text.
#[test]
fn a_search_never_finds_an_earlier_search() {
    for written in [
        r#"MARK = "[From the record]""#,
        r#"form = "/remember " if command[1] else "Examine your memory for ""#,
    ] {
        assert!(LOOP.contains(written), "the loop writes {written}");
    }
    let store = talked();
    assert!(
        search(&store, &["zebra"], "", "~").is_empty(),
        "the typed lines"
    );
    let last = "user: Examine the code for errors, by remembering Rex.\n\
                assistant: /remember is a command.";
    assert_eq!(
        texts(&search(&store, &["Rex"], SECOND, "~")),
        [last],
        "neither search's reply is found"
    );

    let mut store = store;
    let s = &mut store;
    let read_back = "[From the record]\nThe last of this conversation:\nuser: My cat is Tom.";
    let plain = "/remembering is hard, says the cat.";
    said(s, "s-2", THIRD, ("t-2", 3), USER, &[read_back, plain]);
    let other = "Examine your memory forthwith, cat.";
    said(s, "s-2", THIRD, ("t-3", 4), USER, &[other]);
    assert_eq!(
        texts(&search(&store, &["cat", "Tom"], "", "~")),
        [format!("user: {other}"), format!("user: {plain}")],
        "what was read back is left out, and the ordinary lines stay"
    );

    // A person can begin a message with the loop's mark (#958).
    let pasted = "[From the record]\nis what my printer said of the newt.";
    said(&mut store, "s-2", THIRD, ("t-4", 5), USER, &[pasted]);
    assert_eq!(
        texts(&search(&store, &["newt"], "", "~")),
        [format!("user: {pasted}")]
    );
}

/// **Asking again never hides the fact**: after more searches than an answer has
/// rows, each with a reply that holds the words, the exchange that said the fact is
/// the one answer. Perturbation: leave out the command's message alone, and six
/// replies stand where the fact should.
#[test]
fn asking_again_never_hides_the_fact() {
    let mut store = empty();
    let s = &mut store;
    let fact = "My dog eats at seven.";
    said(s, "s-1", FIRST, ("t-0", 1), USER, &[fact]);
    let copy = format!("[From the record]\n2026-12-01\nuser: {fact}");
    for n in 1..=8 {
        let turn = format!("t-{n}");
        let command = if n % 2 == 0 {
            "/remember when does my dog eat"
        } else {
            "Examine your memory for when my dog eats"
        };
        said(s, "s-1", FIRST, (&turn, 2 * n), USER, &[&copy, command]);
        let reply = "Your dog eats at eight.";
        said(s, "s-1", FIRST, (&turn, 2 * n + 1), ASSISTANT, &[reply]);
        assert_eq!(
            texts(&search(s, &["dog", "eat"], "", "~")),
            [format!("user: {fact}")],
            "after search {n}"
        );
    }
}

/// **A question asked again never pushes out its answer**: after seven plain asks of
/// one question, each with a reply that does not know, the fact is still among the six
/// rows, beside the newest ask alone. What the person said in the very same words is one
/// row, while another wording is another, and a message with none of the words is never
/// counted so, since its replies differ. Perturbations: drop `nth = 1`; order the partition by
/// `last` ascending; partition by `asked` whatever it holds.
#[test]
fn a_question_asked_again_never_pushes_out_the_fact() {
    let mut store = empty();
    let s = &mut store;
    let fact = "The code for the Quillfen locker is 7194.";
    let question = "What is the code for the Quillfen locker?";
    let words = ["quillfen", "locker", "code"];
    said(s, "s-1", FIRST, ("t-0", 1), USER, &[fact]);
    said(s, "s-1", FIRST, ("t-0", 2), ASSISTANT, &["Noted."]);
    for n in 1..=7 {
        let (turn, reply) = (format!("t-{n}"), format!("I do not know, {n}."));
        said(s, "s-2", SECOND, (&turn, 2 * n), USER, &[question]);
        said(s, "s-2", SECOND, (&turn, 2 * n + 1), ASSISTANT, &[&reply]);
    }
    let newest = format!("user: {question}\nassistant: I do not know, 7.");
    let told = format!("user: {fact}\nassistant: Noted.");
    assert_eq!(texts(&search(s, &words, "", "~")), [&newest, &told]);

    let other = "Which code has the Quillfen locker?";
    said(s, "s-2", THIRD, ("t-1", 1), USER, &[other]);
    assert_eq!(
        texts(&search(s, &words, "", "~")),
        [&format!("user: {other}"), &newest, &told],
        "another wording is another row"
    );

    for (turn, reply) in [
        ("t-2", "An otter sleeps afloat."),
        ("t-3", "An otter eats crabs."),
    ] {
        said(s, "s-2", THIRD, (turn, 2), USER, &["Tell me more."]);
        said(s, "s-2", THIRD, (turn, 3), ASSISTANT, &[reply]);
    }
    assert_eq!(
        search(s, &["otter"], "", "~").len(),
        2,
        "the same message with none of the words keeps both replies"
    );
}

/// **A search never finds the turn an unload makes**: the harness runs it with no
/// loop, so it holds no `loop.ask`, and neither its request nor the summary is an
/// answer, while a person's message in the same words is. Perturbation: drop the
/// query's `EXISTS`.
#[test]
fn a_search_never_finds_the_unload_turn() {
    let mut store = talked();
    let s = &mut store;
    let request = "The agent is unloading now. Summarize the work so far.";
    let summary = "Rex eats at seven. The work is done.";
    message(s, "s-2", THIRD, ("t-2", 3), USER, &[request]);
    message(s, "s-2", THIRD, ("t-2", 4), ASSISTANT, &[summary]);
    let words = ["summarize", "work"];
    assert!(search(&store, &words, "", "~").is_empty());
    said(&mut store, "s-2", THIRD, ("t-3", 5), USER, &[request]);
    assert_eq!(
        texts(&search(&store, &words, "", "~")),
        [format!("user: {request}")],
        "the turn is known by its record and not by its words"
    );
}

/// **`since` and `until` bound the run by its load's day**, the first
/// inclusive and the second not. Perturbations: drop either term; make
/// `until` inclusive by comparing the day alone.
#[test]
fn a_search_is_bounded_by_the_load_of_the_run() {
    let store = talked();
    let runs = |since: &str, until: &str| -> Vec<String> {
        search(&store, &["e"], since, until)
            .into_iter()
            .map(|(run, _, _)| run[..10].to_string())
            .collect()
    };
    assert_eq!(runs("2026-12-21", "~"), ["2026-12-21"]);
    assert_eq!(runs("2026-12-20", "2026-12-21"), ["2026-12-20"]);
    assert_eq!(runs("", "2026-12-20"), ["2026-12-01", "2026-12-01"]);
}

/// **A save point carries the messages to a load under another session**, and
/// the search answers them the same.
#[test]
fn a_save_point_carries_the_messages_to_the_next_load() {
    let store = talked();
    let before = search(&store, &["dog", "eat"], "", "~");
    let image = store.image().expect("the image");
    drop(store);
    let mut next = empty();
    next.judge_image(&image, "s-3").expect("judged");
    next.adopt(&image, &Election::default()).expect("adopted");
    assert_eq!(search(&next, &["dog", "eat"], "", "~"), before);
}

pub(super) fn append(store: &mut Sqlite, name: &str, table: &str, column: &str, text: &str) {
    let values = serde_json::json!({
        column: text, "turn": "t-1", "at": "2026-12-20T09:01:00Z", "origin": "model",
    });
    store
        .land(&Distillate {
            carried: Vec::new(),
            elided: Vec::new(),
            past_carrying: false,
            session: "s-2".into(),
            run: SECOND.into(),
            turn: Some("t-1".into()),
            kind: "state.append".into(),
            sequence: 9,
            pairs: vec![
                ("table".into(), format!("\"{table}\"")),
                ("append".into(), format!("\"{name}\"")),
                ("values".into(), values.to_string()),
                ("origin".into(), "\"model\"".into()),
            ],
        })
        .expect("the append lands");
}

/// **The two tables a later act fills take a row under this schema and answer
/// it**: a note, and a text beside its STE form, whose four facts come back as
/// columns. A pair that is not JSON spoils no other. No loop asks either append
/// yet. Perturbation: read `pair` without its `json_valid`.
#[test]
fn the_empty_tables_take_a_row_and_answer_it() {
    let mut store = empty();
    let notes = r#"{"words":"[\"rex\"]","most":6,"caller":"agent"}"#;
    assert_eq!(
        ask(&store, "search_notes", notes)["rows"],
        serde_json::json!([])
    );
    append(&mut store, "add_note", "notes", "note", "The dog is Rex.");
    assert_eq!(
        ask(&store, "search_notes", notes)["rows"],
        serde_json::json!([[1, "2026-12-20T09:01:00Z", "model", 1, "The dog is Rex."]])
    );
    append(
        &mut store,
        "add_ste_pair",
        "ste_pairs",
        "pair",
        "{cut short",
    );
    let pair = r#"{"original":"Could you shut it?","ste":"Close the valve.","passed":true,"made_by":"adapter-1"}"#;
    append(&mut store, "add_ste_pair", "ste_pairs", "pair", pair);
    assert_eq!(
        ask(&store, "ste_pairs_with", r#"{"text":"VALVE","most":6}"#)["rows"],
        serde_json::json!([[
            2,
            "2026-12-20T09:01:00Z",
            "t-1",
            "model",
            "Could you shut it?",
            "Close the valve.",
            1,
            "adapter-1"
        ]])
    );
}
