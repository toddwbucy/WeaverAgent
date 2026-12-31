//! conforms: web-the-service-transcript-is-its-pin
//!
//! **The service's kept transcript** (`weaver-admin-operator-contract`
//! section 8.10): `tests/fixtures/service-transcript.ndjson` is WeaverAgent's
//! own transcript of its service, versions 1 to 11 and 13 to 15, the same bytes as
//! `crates/weaver-admin/tests/fixtures/`' own, and pinned here by SHA-256.
//! admin-con speaks version 15, as the transcript does: its one opening refused
//! `version_unknown` asks 12 and names 1 to 11 and 13 to 15. Each line is one JSON
//! object: the `case`, who sent the line (`connector`, `service`, or, for
//! the one intake, `root` and `worker`), and the `line` itself.
//!
//! It is read four ways: every line a connector sends that this
//! repository's types can say is said byte for byte; every line the service
//! sends parses to this repository's type for it, version 5's answers to the
//! model's check read as the check's outcomes, version 6's to the seed as
//! the seed's, version 7's final lines with the run's time, version 8's
//! as the schema's lay and the state's install, version 9's as a held
//! turn's answer, the tables' install and a channel's conversation,
//! version 10's as the loops by name, listed and removed, and version 11's
//! as the trace's settings; admin-con's own invoker, asking a verb at
//! version 7, asking the model's check, the state's seed, version 4's three
//! reads and a restore, and at version 8 the schema's lay, the state's
//! install and the seed on its alias, at version 9 a held turn's answer, the
//! tables' install and a channel's conversation, at version 10 a loop
//! installed, read, listed and removed by name, and at version 11 the
//! trace's settings, of a server that answers from the transcript alone,
//! sends exactly the transcript's lines and the frames of the digests its
//! lines name; and admin-con's own client of the feed, of the same server,
//! sends the transcript's `from` and `taken` and reads its feed whole. The
//! listener's catch keeps the same feed in `catch_tests`.
//!
//! **The transcript's service is WeaverAgent's under test**, whose buffer
//! runs from 32768 to 65536 bytes, below the contract's least of 33554432
//! (section 8.5.2), so its `trace_full` answer is one this repository reads
//! and does not take.

use super::admin_con::{Invoker, TraceFullBack};
use super::admin_service::{self, Ask, OnFull, OpeningLine, to_line, word};
use super::frames::{Principal, TraceFullRefused, VerbFault};
use super::schema_lay::SchemaLay;
use super::service_invoker::{LoopRead, LoopsRead, PromptRead, ServiceInvoker};
use super::service_transcript::*;
use super::tests::SOON;

/// **The transcript's SHA-256**, compared with WeaverAgent's at every push
/// word. A change on WeaverAgent's side moves it in a commit of its own.
pub(crate) const TRANSCRIPT_SHA256: &str =
    "e001f3f7146c3c85dc928a1fd7e93725cda56bc125343176adee9be5d7969a31";

/// The connector's lines no type of this repository can say, in the
/// transcript's order: the contract's deliberate refusals (a purpose it does
/// not have, an ask it does not have, an ask naming `length` that frames no
/// bytes, a seed naming no frame, `lay_schema` asked at version 7 naming no
/// frame, and a held turn naming its turn as a number).
const UNSAYABLE: [&str; 10] = [
    "opening refused: purpose",
    "ask unknown",
    "length outside install_loop",
    "length outside install_loop and gate_adopt",
    "length outside the three framed asks",
    "length outside the four framed asks",
    "seed state at version 5",
    "length outside the six framed asks",
    "lay schema at version 7",
    "held turn malformed",
];

/// **The frames of version 13's `replay` and version 15's `fork`**, which are
/// no ask: the connection says them, as [`the_invoker_speaks_version_13s_replay`]
/// and [`the_invoker_speaks_version_15s_fork`] drive.
const FRAMES: [&str; 8] = [
    "replay",
    "replay refused: stream",
    "replay refused: go_on",
    "replay refused: running",
    "fork from the member",
    "fork from a save point",
    "fork refused: memory",
    "fork refused: cut",
];

/// The connector's lines on the feed's connection, in the transcript's
/// order. They are no control ask: the feed's own client says them, driven
/// in [`the_feeds_client_speaks_the_transcripts_feed`], but the last, a
/// `taken` above the highest line sent, which the client never writes, and the
/// side feed's `from`, which is the feed's own.
const FEED_ASKS: [&str; 5] = [
    "feed",
    "feed taken",
    "feed again",
    "feed taken malformed",
    "side feed",
];

/// **The transcript is its pin**, 306 lines, each from the connector or the
/// service, but the two intakes' two each, admin's opening and the worker's line,
/// which are no connector's.
///
/// Perturbation (measured 2026-12-05): one byte of the fixture changed, and
/// the pin fails.
#[test]
fn the_transcript_is_its_pin() {
    assert_eq!(admin_service::sha256_hex(TRANSCRIPT), TRANSCRIPT_SHA256);
    let said = said();
    assert_eq!(said.len(), 345);
    let others: Vec<(&str, &str)> = said
        .iter()
        .filter(|s| s.from != "connector" && s.from != "service")
        .map(|s| (s.case.as_str(), s.from.as_str()))
        .collect();
    assert_eq!(
        others,
        [
            ("intake", "root"),
            ("intake", "worker"),
            ("side intake", "root"),
            ("side intake", "worker"),
        ]
    );
}

/// **Every connector line this repository's types can say is said byte for
/// byte**: parsed to the opening's type or to an ask and written again by
/// the one writer the connector uses, it is the transcript's line; the lines
/// no type can say are exactly the contract's deliberate refusals. So the
/// member order, the names and the nesting of every ask of versions 1 to 8,
/// `install_prompt`, `prompt`, `save_points`, `restore_named`,
/// `check_model`, `seed_state`, `lay_schema` and `install_state` among them,
/// are the service's, and so are those of version 9's `held_turn`,
/// `install_tables` and `set_conversation`, version 10's `install_loop`
/// and `loop` by name, `loops` and `remove_loop`, and version 11's
/// `trace_full`. The feed's own lines are no control ask and are listed.
///
/// Perturbation (measured 2026-12-05): order `restore_named`'s members
/// principal first, and its line is named. Perturbation (measured
/// 2026-12-18): order `install_loop`'s `name` after `principal`, and the
/// named install's line is named.
#[test]
fn every_connector_line_our_types_can_say_is_said_byte_for_byte() {
    let mut unsaid = Vec::new();
    let mut asks = Vec::new();
    let mut fed = Vec::new();
    let mut feed = false;
    for s in said().into_iter().filter(|s| s.from == "connector") {
        if let Ok(opening) = serde_json::from_str::<OpeningLine>(&s.line) {
            feed = match opening.weaver_admin.purpose {
                admin_service::Purpose::Trace => {
                    opening.weaver_admin.version == admin_service::FEED_VERSION
                }
                purpose => purpose == admin_service::Purpose::SideTrace,
            };
        } else if feed {
            fed.push(s.case);
            continue;
        }
        let want = format!("{}\n", s.line);
        let again = if let Ok(opening) = serde_json::from_str::<OpeningLine>(&s.line) {
            Some(to_line(&opening))
        } else if let Ok(ask) = serde_json::from_str::<Ask>(&s.line) {
            asks.push(ask.clone());
            Some(to_line(&ask))
        } else {
            None
        };
        if again.as_deref() != Some(want.as_bytes()) {
            unsaid.push(s.case);
        }
    }
    unsaid.dedup();
    assert_eq!(unsaid, [&UNSAYABLE[..], &FRAMES[..]].concat());
    assert_eq!(fed, FEED_ASKS.to_vec());
    for (name, found) in [
        (
            "install_prompt",
            asks.iter().any(|a| matches!(a, Ask::InstallPrompt { .. })),
        ),
        (
            "prompt",
            asks.iter().any(|a| matches!(a, Ask::Prompt { .. })),
        ),
        (
            "save_points",
            asks.iter().any(|a| matches!(a, Ask::SavePoints { .. })),
        ),
        (
            "restore_named",
            asks.iter().any(|a| matches!(a, Ask::RestoreNamed { .. })),
        ),
        (
            "check_model",
            asks.iter().any(|a| matches!(a, Ask::CheckModel { .. })),
        ),
        (
            "seed_state",
            asks.iter().any(|a| matches!(a, Ask::SeedState { .. })),
        ),
        (
            "lay_schema",
            asks.iter().any(|a| matches!(a, Ask::LaySchema { .. })),
        ),
        (
            "install_state",
            asks.iter().any(|a| matches!(a, Ask::InstallState { .. })),
        ),
        (
            "held_turn",
            asks.iter().any(|a| matches!(a, Ask::HeldTurn { .. })),
        ),
        (
            "install_tables",
            asks.iter().any(|a| matches!(a, Ask::InstallTables { .. })),
        ),
        (
            "set_conversation",
            asks.iter()
                .any(|a| matches!(a, Ask::SetConversation { .. })),
        ),
        (
            "install_loop by name",
            asks.iter()
                .any(|a| matches!(a, Ask::InstallLoop { name: Some(n), .. } if n == "triage")),
        ),
        (
            "loop by name",
            asks.iter()
                .any(|a| matches!(a, Ask::Loop { name: Some(n), .. } if n == "triage")),
        ),
        (
            "replay",
            asks.iter().any(|a| matches!(a, Ask::Replay { .. })),
        ),
        (
            "keep_save_points",
            asks.iter().any(|a| matches!(a, Ask::KeepSavePoints { .. })),
        ),
        ("fork", asks.iter().any(|a| matches!(a, Ask::Fork { .. }))),
        (
            "end_fork",
            asks.iter().any(|a| matches!(a, Ask::EndFork { .. })),
        ),
        ("loops", asks.iter().any(|a| matches!(a, Ask::Loops { .. }))),
        (
            "remove_loop",
            asks.iter().any(|a| matches!(a, Ask::RemoveLoop { .. })),
        ),
        (
            "trace_full",
            asks.iter().any(|a| matches!(a, Ask::TraceFull { .. })),
        ),
    ] {
        assert!(found, "the transcript's {name} was said");
    }
}

/// **The tables the transcript's `install_tables` carries**: WeaverAgent's
/// own example, 152 bytes of the digest its line names.
const TABLES: &[u8] = br#"{"entries":{"routes":[{"position":0,"caller_kind":"uid","caller":4000,"loop":"ste-default","approved_by":"pe-1","approved_at":"2026-12-17T00:00:00Z"}]}}"#;

/// **admin-con's invoker speaks version 8's lines**: against the same
/// server, opened at 8 as below a service of version 8, it reads the
/// eighteen's grants (the transcript's four
/// at 8), states `move`, lays the example schema (`schema_laid`, its
/// version 3 and origin as the line names them), installs the seed's
/// example as the state (`state_seeded`, run on `install-state`) and seeds
/// it on its alias, and every line it sent is one of the transcript's.
///
/// Perturbation (measured 2026-12-15): order `lay_schema`'s members
/// version after origin, and the server holds no such line, closes, and the
/// lay is not answered.
#[tokio::test]
async fn the_invoker_speaks_version_8s_lines() {
    let (_dir, socket, strays) = replay_server();
    let invoker = ServiceInvoker::new(&socket, "a1", SOON);
    invoker.opens_below("0123456789abcdef", 8);
    let grants = tokio::time::timeout(SOON, invoker.grants())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        grants,
        ["seed", "check-model", "lay-schema", "install-state"]
    );
    assert_eq!(invoker.version(), Some(8));
    assert!(invoker.speaks_seed());
    assert!(invoker.speaks_move());
    let person = Principal::Person {
        person_id: "pe-0123456789abcdef".into(),
    };
    let laid = tokio::time::timeout(
        SOON,
        invoker.lay_schema(
            "a1",
            &SchemaLay::judged(
                admin_service::sha256_hex(weaver_link::examples::SCHEMA_EXAMPLE),
                3,
                "sv-0123456789abcdef".to_owned(),
                weaver_link::examples::SCHEMA_EXAMPLE.to_vec(),
            )
            .unwrap(),
            &person,
        ),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(laid.exit_code, Some(0), "{laid:?}");
    let answer = laid.answer.unwrap();
    assert_eq!(answer["kind"], "schema_laid");
    assert_eq!(
        (answer["version"].as_u64(), answer["again"].as_bool()),
        (Some(3), Some(false))
    );
    let seed = weaver_link::examples::EXAMPLE_FRAME.as_bytes();
    let installed = tokio::time::timeout(
        SOON,
        invoker.install_state("a1", &admin_service::sha256_hex(seed), seed, &person),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(installed.exit_code, Some(0), "{installed:?}");
    assert_eq!(installed.answer.unwrap()["kind"], "state_seeded");
    let seeded = tokio::time::timeout(
        SOON,
        invoker.seed_state("a1", &admin_service::sha256_hex(seed), seed, &person),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(seeded.exit_code, Some(0), "{seeded:?}");
    assert!(
        strays.lock().unwrap().is_empty(),
        "{:?}",
        strays.lock().unwrap()
    );
}

/// **admin-con's invoker speaks the transcript's lines**: against a server
/// answering from the transcript alone, opened at 7 as below a service of
/// version 7, it reads the grants
/// (`load` and `unload`, the transcript's grant at 7), asks a `load` that
/// ran and an `unload` that faulted, each with the run's time (the `load`'s
/// carried beside its answer, the `unload`'s said in its fault), asks the
/// model's check
/// (`model_checked` at exit 0), seeds the contract's example
/// (`state_seeded` at exit 0, its frame of the digest its line names),
/// reads the prompt (none), lists the
/// save points (empty), and names a save point (`restore_unnamed`, after the
/// baseline every verb takes), and every line it sent is one of the
/// transcript's.
///
/// Perturbation (measured 2026-12-05): send the listing as a `verb` ask of
/// `list-save-points`, and the server finds no such line of the transcript
/// and the stray is named.
#[tokio::test]
async fn the_invoker_speaks_the_transcripts_lines() {
    let (_dir, socket, strays) = replay_server();
    let invoker = ServiceInvoker::new(&socket, "a1", SOON);
    // **As after a service of version 7 refused 8**: the transcript holds
    // version 7's verbs with the run's time, and no verb at version 8.
    invoker.opens_below("0123456789abcdef", 7);
    let grants = tokio::time::timeout(SOON, invoker.grants())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(grants, ["load", "unload"]);
    assert_eq!(invoker.version(), Some(7));
    assert!(invoker.speaks_prompt());
    assert!(invoker.speaks_seed());
    let person = Principal::Person {
        person_id: "pe-0123456789abcdef".into(),
    };
    let loaded = tokio::time::timeout(SOON, invoker.run("a1", "load", &person))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(loaded.exit_code, Some(0), "{loaded:?}");
    assert_eq!(
        loaded.took,
        Some(crate::link::frames::Took {
            started_ms: 1795651200000,
            elapsed_ms: 1840
        })
    );
    let unloaded = tokio::time::timeout(SOON, invoker.run("a1", "unload", &person))
        .await
        .unwrap();
    match unloaded {
        Err(fault) => {
            assert_eq!(fault.kind, VerbFault::FAULT, "{fault:?}");
            assert!(
                fault.message.starts_with("unload ran 1.84 s and ended"),
                "{fault:?}"
            );
        }
        other => panic!("{other:?}"),
    }
    let checked = tokio::time::timeout(SOON, invoker.check_model("a1", &person))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(checked.exit_code, Some(0), "{checked:?}");
    assert_eq!(checked.answer.unwrap()["kind"], "model_checked");
    let seed = weaver_link::examples::EXAMPLE_FRAME.as_bytes();
    let seeded = tokio::time::timeout(
        SOON,
        invoker.seed_state("a1", &admin_service::sha256_hex(seed), seed, &person),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(seeded.exit_code, Some(0), "{seeded:?}");
    assert_eq!(seeded.answer.unwrap()["kind"], "state_seeded");
    let read = tokio::time::timeout(SOON, invoker.read_prompt("a1", &Principal::Server))
        .await
        .unwrap();
    assert!(matches!(read, Ok(PromptRead::None)), "{read:?}");
    let listed = tokio::time::timeout(SOON, invoker.save_points("a1", &Principal::Server))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(listed.exit_code, Some(0), "{listed:?}");
    assert_eq!(listed.answer.unwrap()["kind"], "save_points");
    let named = tokio::time::timeout(
        SOON,
        invoker.restore_named("a1", "0003-20261204T231500Z.save-point", &Principal::Server),
    )
    .await
    .unwrap();
    let named: Result<_, VerbFault> = named;
    let named = named.unwrap();
    assert_eq!(named.exit_code, Some(1), "{named:?}");
    assert_eq!(named.answer.unwrap()["kind"], "restore_unnamed");
    assert!(
        strays.lock().unwrap().is_empty(),
        "{:?}",
        strays.lock().unwrap()
    );
}

/// **admin-con's invoker speaks versions 9 and 10's lines**: against the
/// same server, opened at 9 as below a service of version 9, it reads the
/// four lines the transcript grants at 9, releases a held turn
/// (`turn_released` naming the run and turn sent), installs the tables
/// (`tables_installed`, its frame of the digest its line names) and sets
/// channel 0's conversation (`conversation_kept` at `next_load`); then,
/// opened at 10 as below a service of version 10, it installs the loop `triage` with no cap
/// (`loop_installed` naming its cap of 8), reads it back by name (its
/// bytes), reads a loop not laid (none), lists the laid loops (two, in name
/// order), and removes `triage` (`loop_removed`) and a loop not laid
/// (`no_loop`); and every line it sent is one of the transcript's.
///
/// Perturbation (measured 2026-12-18): send the named install's ask with
/// no `name` at version 10, and the server holds no such line, closes, and
/// the install did not run.
#[tokio::test]
async fn the_invoker_speaks_version_9_and_10s_lines() {
    let (_dir, socket, strays) = replay_server();
    let person = Principal::Person {
        person_id: "pe-0123456789abcdef".into(),
    };
    let at9 = ServiceInvoker::new(&socket, "a1", SOON);
    at9.opens_below("0123456789abcdef", 9);
    let grants = tokio::time::timeout(SOON, at9.grants())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        grants,
        [
            "release-turn",
            "refuse-turn",
            "install-tables",
            "set-conversation"
        ]
    );
    assert_eq!(at9.version(), Some(9));
    let released = tokio::time::timeout(
        SOON,
        at9.held_turn(
            "a1",
            admin_service::HeldAnswer::Release,
            "r-1",
            "7",
            &person,
        ),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(
        released.answer,
        Some(serde_json::json!({"kind": "turn_released", "run": "r-1", "turn": "7"}))
    );
    let tables = tokio::time::timeout(
        SOON,
        at9.install_tables("a1", &admin_service::sha256_hex(TABLES), TABLES, &person),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(tables.exit_code, Some(0), "{tables:?}");
    assert_eq!(tables.answer.unwrap()["kind"], "tables_installed");
    let kept = tokio::time::timeout(
        SOON,
        at9.set_conversation("a1", 0, Some("c-2026-12-16-a"), &person),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(
        kept.answer,
        Some(serde_json::json!({
            "kind": "conversation_kept",
            "channel": 0,
            "conversation": "c-2026-12-16-a",
            "at": "next_load",
        }))
    );

    let at10 = ServiceInvoker::new(&socket, "a1", SOON);
    at10.opens_below(INSTANCE, 10);
    let installed = tokio::time::timeout(
        SOON,
        at10.install_named_loop(
            "a1",
            "triage",
            None,
            &admin_service::sha256_hex(WIRES),
            WIRES,
            &person,
        ),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(at10.version(), Some(10));
    let answer = installed.answer.unwrap();
    assert_eq!(
        (answer["kind"].as_str(), answer["max_decodes"].as_u64()),
        (Some("loop_installed"), Some(8))
    );
    let read = tokio::time::timeout(
        SOON,
        at10.read_named_loop("a1", "triage", &Principal::Server),
    )
    .await
    .unwrap()
    .unwrap();
    match read {
        LoopRead::Laid { bytes, .. } => assert_eq!(bytes, WIRES),
        other => panic!("{other:?}"),
    }
    let absent = tokio::time::timeout(
        SOON,
        at10.read_named_loop("a1", "absent", &Principal::Server),
    )
    .await
    .unwrap();
    assert!(matches!(absent, Ok(LoopRead::None)), "{absent:?}");
    let listed = tokio::time::timeout(SOON, at10.list_loops("a1", &Principal::Server))
        .await
        .unwrap()
        .unwrap();
    match listed {
        LoopsRead::Listed(loops) => {
            let names: Vec<&str> = loops.iter().map(|l| l.name.as_str()).collect();
            assert_eq!(names, ["default", "triage"]);
        }
        other => panic!("{other:?}"),
    }
    for (name, kind) in [("triage", "loop_removed"), ("absent", "no_loop")] {
        let removed = tokio::time::timeout(SOON, at10.remove_loop("a1", name, &Principal::Server))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(removed.exit_code, Some(0), "{removed:?}");
        assert_eq!(removed.answer.unwrap()["kind"], kind, "{name}");
    }
    assert!(
        strays.lock().unwrap().is_empty(),
        "{:?}",
        strays.lock().unwrap()
    );
}

/// **admin-con's invoker speaks version 11's settings**: against the same
/// server, opened at version 11, a read is answered
/// `unknown`, since the transcript's service is one under test whose sizes
/// are below the contract's least and the answer is not taken; a size it
/// refuses comes back `buffer_refused` naming the ceiling; an agent it holds
/// no entry for comes back `agent_unknown`; and every line sent is one of
/// the transcript's.
///
/// Perturbation (measured 2026-12-27): write an unset `buffer` as null, and
/// the server holds no such line and the stray is named.
#[tokio::test]
async fn the_invoker_speaks_version_11s_settings() {
    let (_dir, socket, strays) = replay_server();
    let a1 = ServiceInvoker::new(&socket, "a1", SOON);
    a1.opens_below("0123456789abcdef", 11);
    let read = tokio::time::timeout(SOON, a1.trace_full(None, None))
        .await
        .unwrap()
        .unwrap_err();
    assert_eq!(a1.version(), Some(11));
    assert_eq!(read.kind, VerbFault::UNKNOWN, "{read:?}");
    assert!(read.message.contains("buffer: 65536"), "{read:?}");
    let refused = tokio::time::timeout(SOON, a1.trace_full(None, Some(1)))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        refused,
        TraceFullBack::Refused(TraceFullRefused {
            word: word::BUFFER_REFUSED.into(),
            ceiling: Some(65536),
        })
    );
    let nobody = ServiceInvoker::new(&socket, "nobody", SOON);
    nobody.opens_below("0123456789abcdef", 11);
    let unknown = tokio::time::timeout(SOON, nobody.trace_full(Some(OnFull::MarkGap), None))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        unknown,
        TraceFullBack::Refused(TraceFullRefused {
            word: word::AGENT_UNKNOWN.into(),
            ceiling: None,
        })
    );
    assert!(
        strays.lock().unwrap().is_empty(),
        "{:?}",
        strays.lock().unwrap()
    );
}

/// **admin-con's invoker speaks version 13's replay**: against the same
/// server, opened at the transcript's newest control version, a stream of one frame goes out as its line, the frame's line and its bytes,
/// each the transcript's, and `agent_running` comes back as admin wrote it.
///
/// Perturbation: order the frame's members by name, and the server holds no
/// such line, closes, and the stray is named.
#[tokio::test]
async fn the_invoker_speaks_version_13s_replay() {
    const ONE: &[u8] = b"{\"run\":{}}\n{\"frame\"";
    let (_dir, socket, strays) = replay_server();
    let a1 = ServiceInvoker::new(&socket, "a1", SOON);
    a1.opens_below(INSTANCE, 14);
    let grants = tokio::time::timeout(SOON, a1.grants())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(a1.version(), Some(14));
    assert!(grants.contains(&"keep-save-points".to_string()));
    let named = super::replay::Named {
        line: super::replay::Line::Replay,
        source: super::replay::Source {
            session: "s-a1".into(),
            run: "2026-12-30T04:19:02.113Z-a1-0123456789abcdef".into(),
            through: 1,
        },
        session: "s-a1.replay-1".into(),
        go_on: serde_json::Value::Null,
        elect: super::replay::Elect {
            readout: false,
            surprisal: true,
            field: Some(4),
        },
        bytes: ONE.len() as u64,
        sha256: admin_service::sha256_hex(ONE),
    };
    let refused = tokio::time::timeout(SOON, a1.replay("a1", &named, ONE, &Principal::Server))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (refused.verb.as_str(), refused.exit_code),
        ("replay", Some(1))
    );
    assert_eq!(refused.answer.unwrap()["kind"], "agent_running");
    assert!(
        strays.lock().unwrap().is_empty(),
        "{:?}",
        strays.lock().unwrap()
    );
}

/// **admin-con's invoker speaks version 14's save points kept**: the number
/// and a mark go out as the transcript's lines, and each answer comes back as
/// admin wrote it, `not here` among them.
///
/// Perturbation: write a mark's owner first, and the server holds no such
/// line, closes, and the stray is named.
#[tokio::test]
async fn the_invoker_speaks_version_14s_save_points_kept() {
    use super::admin_service::{KeepAsk, SavePointMark};
    let (_dir, socket, strays) = replay_server();
    let a1 = ServiceInvoker::new(&socket, "a1", SOON);
    a1.opens_below(INSTANCE, 14);
    let mark = |letter: &str| {
        KeepAsk::Mark(SavePointMark {
            save_point: letter.repeat(64),
            owner: "person".into(),
        })
    };
    for (asked, kind) in [
        (KeepAsk::Keep(10), "save_points_kept"),
        (mark("a"), "save_points_kept"),
        (mark("b"), "save_point_not_here"),
        (mark("c"), "keep_refused"),
    ] {
        let kept = a1.keep_save_points("a1", &asked, &Principal::Server);
        let done = tokio::time::timeout(SOON, kept).await.unwrap().unwrap();
        assert_eq!(done.answer.unwrap()["kind"], kind, "{asked:?}");
    }
    let strays = strays.lock().unwrap();
    assert!(strays.is_empty(), "{strays:?}");
}

/// **admin-con's invoker speaks version 15's fork**: one that no side
/// connection hears is `not_started`, one from a save point goes out as the
/// transcript's line and its frame, and its end comes back as admin wrote it.
///
/// Perturbations: ask it as a `replay`, or name a member beside the principal
/// in its end, and the server holds no such line, closes, and it is named.
#[tokio::test]
async fn the_invoker_speaks_version_15s_fork() {
    const ONE: &[u8] = b"{\"run\":{}}\n{\"frame\"";
    let (_dir, socket, strays) = replay_server();
    let a1 = ServiceInvoker::new(&socket, "a1", SOON);
    let grants = tokio::time::timeout(SOON, a1.grants()).await.unwrap();
    let grants = grants.unwrap();
    assert_eq!(a1.version(), Some(15));
    assert_eq!(&grants[grants.len() - 2..], ["fork", "end-fork"]);
    let mut named = super::replay::Named {
        line: super::replay::Line::Fork,
        source: super::replay::Source {
            session: "s-a1".into(),
            run: "2026-12-30T04:19:02.113Z-a1-0123456789abcdef".into(),
            through: 1,
        },
        session: "s-a1.replay-1".into(),
        go_on: serde_json::json!({
            "change": {"kind": "message"}, "state": {"from": "member"}, "tools": "off",
        }),
        elect: super::replay::Elect {
            readout: false,
            surprisal: true,
            field: Some(4),
        },
        bytes: ONE.len() as u64,
        sha256: admin_service::sha256_hex(ONE),
    };
    let unheard = tokio::time::timeout(SOON, a1.replay("a1", &named, ONE, &Principal::Server));
    let unheard = unheard.await.unwrap().unwrap_err();
    assert_eq!(unheard.kind, VerbFault::NOT_STARTED);
    assert!(unheard.message.contains("side_feed_closed"), "{unheard:?}");
    named.go_on["state"] = serde_json::json!({
        "save_point": "a".repeat(64), "bytes": 0, "sha256": admin_service::sha256_hex(b""),
    });
    let forking = tokio::time::timeout(SOON, a1.replay("a1", &named, ONE, &Principal::Server));
    let forking = forking.await.unwrap().unwrap();
    assert_eq!(
        (forking.verb.as_str(), forking.exit_code),
        ("fork", Some(0))
    );
    assert_eq!(forking.answer.unwrap()["kind"], "forking");
    let ended = tokio::time::timeout(SOON, a1.end_fork("a1", &Principal::Server));
    let ended = ended.await.unwrap().unwrap();
    assert_eq!(ended.verb, "end-fork");
    assert_eq!(ended.answer.unwrap()["kind"], "fork_ended");
    let strays = strays.lock().unwrap();
    assert!(strays.is_empty(), "{strays:?}");
}
