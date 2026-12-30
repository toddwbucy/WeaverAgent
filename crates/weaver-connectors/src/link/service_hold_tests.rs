//! **A held turn's answer and the tables' install through admin-con's
//! invoker** (`weaver-admin-operator-contract` sections 8.17 and 8.18, as
//! WeaverAgent's #809 merged them, main `f459becb`): `held_turn` and
//! `install_tables` against the fake service at version 9, each a verb ask
//! by its line, carried as sent and answered as the root program wrote it;
//! each checked before a byte is sent; and a version 8 service, which is
//! sent neither.

use super::admin_con::Invoker;
use super::admin_service::{self, HeldAnswer, Purpose, sha256_hex, word};
use super::entries::Entries;
use super::fake_service::{Act, FakeService, Script};
use super::frames::{Principal, VerbFault, VerbOutcome};
use super::service_invoker::ServiceInvoker;
use super::tests::SOON;
use serde_json::json;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

const AGENT: &str = "karl";
const RUN: &str = "0123456789abcdef";
const TURN: &str = "t-7";

/// A tables frame: each of a schema's tables an entry, rows or none.
const TABLES: &str = r#"{"entries":{"tools":[{"name":"grep"}],"rules":[]}}"#;

fn person() -> Principal {
    Principal::Person {
        person_id: "pe-0123456789abcdef".to_owned(),
    }
}

/// An invoker of the fake, its entries attached, its poll short.
fn invoker(fake: &FakeService) -> (ServiceInvoker, Entries) {
    let mut invoker = ServiceInvoker::new(&fake.socket, AGENT, SOON);
    invoker.poll = Duration::from_millis(50);
    let entries = Entries::new("admin-con");
    invoker.attach(&entries);
    (invoker, entries)
}

/// The kinds of the connector failure entries raised so far.
fn kinds(entries: &Entries) -> Vec<String> {
    entries
        .pending()
        .into_iter()
        .filter_map(|(_, e)| e["kind"].as_str().map(str::to_owned))
        .collect()
}

async fn held(
    invoker: &ServiceInvoker,
    answer: HeldAnswer,
    run: &str,
    turn: &str,
) -> Result<VerbOutcome, VerbFault> {
    tokio::time::timeout(
        SOON,
        Invoker::held_turn(invoker, AGENT, answer, run, turn, &person()),
    )
    .await
    .unwrap()
}

async fn tables(
    invoker: &ServiceInvoker,
    sha256: &str,
    bytes: &[u8],
) -> Result<VerbOutcome, VerbFault> {
    tokio::time::timeout(
        SOON,
        Invoker::install_tables(invoker, AGENT, sha256, bytes, &person()),
    )
    .await
    .unwrap()
}

/// **A held turn's answer is carried as sent and answered as the root
/// program wrote it** (the contract's section 8.17): at version 9 the
/// invoker states `hold` and the grants name the twenty-one; a release is a
/// verb ask by `release-turn` and a refusal by `refuse-turn`, each naming
/// the run and turn sent, answered by `ran` with `turn_released` or
/// `turn_refused` naming them. A second answer for the same turn, which
/// admin answers `not_held` at exit 1, is carried as it came. The
/// principal reaches the service, and nothing raises an entry.
///
/// Perturbation (measured 2026-12-16): run a release on `refuse-turn`'s
/// line, and the fake records and answers the refusal.
#[tokio::test]
async fn a_held_turns_answer_is_carried_as_sent_and_answered_as_admin_wrote_it() {
    let lines = admin_service::lines(9);
    let fake = FakeService::start(&lines, "loaded");
    let (invoker, entries) = invoker(&fake);
    assert_eq!(invoker.grants().await.unwrap(), lines);
    assert_eq!(invoker.version(), Some(10));
    assert!(Invoker::speaks_hold(&invoker));
    assert!(Invoker::speaks_move(&invoker));

    let done = held(&invoker, HeldAnswer::Release, RUN, TURN)
        .await
        .unwrap();
    assert_eq!(
        (done.verb.as_str(), done.agent.as_str(), done.exit_code),
        ("release-turn", AGENT, Some(0))
    );
    assert_eq!(
        done.answer,
        Some(json!({"kind": "turn_released", "run": RUN, "turn": TURN}))
    );
    let done = held(&invoker, HeldAnswer::Refuse, RUN, "t-8")
        .await
        .unwrap();
    assert_eq!(
        (done.verb.as_str(), done.exit_code),
        ("refuse-turn", Some(0))
    );
    assert_eq!(
        done.answer,
        Some(json!({"kind": "turn_refused", "run": RUN, "turn": "t-8"}))
    );

    fake.script(Script::of(
        Some("release-turn"),
        Act::Answer {
            exit_code: 1,
            answer: json!({"kind": "not_held", "run": RUN, "turn": TURN}),
            stderr: String::new(),
            stderr_cut: false,
        },
    ));
    let done = held(&invoker, HeldAnswer::Release, RUN, TURN)
        .await
        .unwrap();
    assert_eq!(
        (done.verb.as_str(), done.exit_code),
        ("release-turn", Some(1))
    );
    assert_eq!(
        done.answer,
        Some(json!({"kind": "not_held", "run": RUN, "turn": TURN}))
    );

    assert_eq!(
        fake.with(|s| s.holds.clone()),
        vec![
            ("release-turn", RUN.to_owned(), TURN.to_owned()),
            ("refuse-turn", RUN.to_owned(), "t-8".to_owned()),
            ("release-turn", RUN.to_owned(), TURN.to_owned()),
        ]
    );
    assert_eq!(
        fake.with(|s| s.ran.clone()),
        vec![
            ("release-turn".to_owned(), person()),
            ("refuse-turn".to_owned(), person()),
            ("release-turn".to_owned(), person()),
        ]
    );
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **A held turn's run and turn are checked before a byte is sent** (the
/// contract's section 8.17): an empty run, a turn past 256 bytes, and one
/// holding a control character are each `not_started`, "was not asked",
/// nothing reaching the service.
///
/// Perturbation (measured 2026-12-16): drop the invoker's check, and the
/// fake refuses the turn past 256 bytes `ask_malformed`, which the invoker
/// reports as a refusal of the ask, not as one it never sent.
#[tokio::test]
async fn a_held_turn_is_checked_before_a_byte_is_sent() {
    let lines = admin_service::lines(9);
    let fake = FakeService::start(&lines, "loaded");
    let (invoker, entries) = invoker(&fake);
    invoker.grants().await.unwrap();
    let long = "t".repeat(257);
    for (run, turn) in [("", TURN), (RUN, long.as_str()), (RUN, "t\n7")] {
        let fault = held(&invoker, HeldAnswer::Release, run, turn)
            .await
            .unwrap_err();
        assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
        assert!(fault.message.contains("was not asked"), "{fault:?}");
    }
    assert!(fake.with(|s| s.holds.is_empty()), "nothing reached it");
    assert!(fake.with(|s| s.ran.is_empty()), "nothing ran");
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **The fake refuses a `held_turn` of another shape `ask_malformed`**
/// (the contract's section 8.10): a `turn` that is not a string, and an
/// answer other than `release` or `refuse`; a well-formed one is taken.
#[tokio::test]
async fn the_fake_refuses_a_held_turn_of_another_shape() {
    let fake = FakeService::start(&admin_service::lines(9), "loaded");
    let ask = |answer: &str, turn: serde_json::Value| {
        let mut line = serde_json::to_vec(&json!({"held_turn": {
            "answer": answer,
            "run": RUN,
            "turn": turn,
            "principal": {"kind": "person", "person_id": "pe-0123456789abcdef"},
        }}))
        .unwrap();
        line.push(b'\n');
        line
    };
    for (line, malformed) in [
        (ask("release", json!(7)), true),
        (ask("hold", json!(TURN)), true),
        (ask("refuse", json!(TURN)), false),
    ] {
        let opened = admin_service::open(
            &fake.socket,
            Purpose::Control,
            AGENT,
            fake.with(|s| s.speaks),
            SOON,
        )
        .await;
        let Ok(admin_service::Opened::Open(connection)) = opened else {
            panic!("the opening was not answered open: {opened:?}");
        };
        let mut stream = connection.into_inner();
        stream.get_mut().write_all(&line).await.unwrap();
        let mut answer = String::new();
        stream.read_line(&mut answer).await.unwrap();
        assert_eq!(answer.contains(word::ASK_MALFORMED), malformed, "{answer}");
    }
    assert_eq!(
        fake.with(|s| s.holds.clone()),
        vec![("refuse-turn", RUN.to_owned(), TURN.to_owned())]
    );
}

/// **The tables are carried as sent and answered as the root program
/// wrote it** (the contract's section 8.18): a verb ask by
/// `install-tables`, the frame's bytes reaching the service exactly,
/// answered by `ran` with `tables_installed` naming the digest, the length
/// and the save point published.
///
/// Perturbation (measured 2026-12-16): send the tables as an
/// `install_state`, and the service takes it as a state's install, its
/// answer not `install-tables`' at exit 0.
#[tokio::test]
async fn the_tables_are_carried_as_sent_and_answered_as_admin_wrote_it() {
    let lines = admin_service::lines(9);
    let fake = FakeService::start(&lines, "unloaded");
    let (invoker, entries) = invoker(&fake);
    invoker.grants().await.unwrap();
    let sha = sha256_hex(TABLES.as_bytes());
    let done = tables(&invoker, &sha, TABLES.as_bytes()).await.unwrap();
    assert_eq!(
        (done.verb.as_str(), done.exit_code),
        ("install-tables", Some(0))
    );
    assert_eq!(
        done.answer,
        Some(json!({
            "kind": "tables_installed",
            "sha256": sha,
            "bytes": TABLES.len(),
            "save_point": "0001-tables.save-point",
        }))
    );
    assert_eq!(
        fake.with(|s| s.tables.clone()),
        vec![TABLES.as_bytes().to_vec()]
    );
    assert_eq!(
        fake.with(|s| s.ran.clone()),
        vec![("install-tables".to_owned(), person())]
    );
    assert!(fake.with(|s| s.seeds.is_empty()), "no install of state");
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **The tables are checked before a byte is sent** (the contract's
/// section 8.18): bytes whose digest is not the one named, a frame of two
/// members, and one that is not an object are each `not_started`, nothing
/// reaching the service.
///
/// Perturbation (measured 2026-12-16): drop the frame's check in
/// `install_tables`, and the frame of two members reaches the service.
#[tokio::test]
async fn the_tables_are_checked_before_a_byte_is_sent() {
    let lines = admin_service::lines(9);
    let fake = FakeService::start(&lines, "unloaded");
    let (invoker, entries) = invoker(&fake);
    invoker.grants().await.unwrap();
    let fault = tables(&invoker, &"a".repeat(64), TABLES.as_bytes())
        .await
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fault.message.contains("digest"), "{fault:?}");
    for frame in [r#"{"entries":{},"prompt":"p"}"#, "[]"] {
        let fault = tables(&invoker, &sha256_hex(frame.as_bytes()), frame.as_bytes())
            .await
            .unwrap_err();
        assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{frame}: {fault:?}");
        assert!(fault.message.contains("frame is refused"), "{fault:?}");
    }
    assert!(fake.with(|s| s.tables.is_empty()), "nothing reached it");
    assert!(fake.with(|s| s.ran.is_empty()), "nothing ran");
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **A version 8 service is sent neither** (the contract's sections 8.17
/// and 8.18): the invoker opens at 9, is refused, and opens at 8; a held
/// turn's answer and the tables' install are then each `not_started`
/// naming the version, nothing of either reaches the service, and the
/// invoker states no `hold`, its `move` standing.
///
/// Perturbation (measured 2026-12-16): drop `Sent::needs`'s arm for the
/// held turn, and its line reaches the version 8 service, which refuses it
/// `ask_unknown`.
#[tokio::test]
async fn a_version_8_service_is_sent_neither() {
    let fake = FakeService::start(&admin_service::lines(8), "loaded");
    fake.with(|s| s.speaks = 8);
    let (invoker, entries) = invoker(&fake);
    assert_eq!(invoker.grants().await.unwrap(), admin_service::lines(8));
    assert_eq!(invoker.version(), Some(8));
    assert!(!Invoker::speaks_hold(&invoker));
    assert!(Invoker::speaks_move(&invoker));
    let fault = held(&invoker, HeldAnswer::Release, RUN, TURN)
        .await
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fault.message.contains("speaks version 8"), "{fault:?}");
    let fault = tables(&invoker, &sha256_hex(TABLES.as_bytes()), TABLES.as_bytes())
        .await
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fault.message.contains("speaks version 8"), "{fault:?}");
    assert_eq!(
        fake.with(|s| s.asked.clone())[..2],
        [admin_service::VERSION, 8]
    );
    assert!(fake.with(|s| s.holds.is_empty() && s.tables.is_empty()));
    assert!(fake.with(|s| s.ran.is_empty()), "nothing ran");
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}
