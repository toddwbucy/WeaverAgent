//! conforms: web-the-service-transcript-is-its-pin
//!
//! **The service's kept transcript** (`weaver-admin-operator-contract`
//! section 8.10): `tests/fixtures/service-transcript.ndjson` is WeaverAgent's
//! own transcript of its service, the same bytes as
//! `crates/weaver-admin/tests/fixtures/`' own, and pinned here by SHA-256.
//! It speaks version 14 alone, as admin-con does. Each line is one JSON
//! object: the `case`, who sent the line (`connector`, `service`, or, for
//! the one intake, `root` and `worker`), and the `line` itself.
//!
//! It is read three ways: every line a connector sends that this
//! repository's types can say is said byte for byte; admin-con's own
//! invoker, opening at version 14 against a server that answers from the
//! transcript alone, asks a verb, the prompt's read, the save points, the
//! schema's lay, the state's install, a held turn's answer, the tables'
//! install, a channel's conversation, the loops by name, the trace's
//! settings, a replay and the save points kept, and sends exactly the
//! transcript's lines and the frames of the digests its lines name; and the
//! fixture is pinned.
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
    "86ed6a380ba045a8a6b88f577c4ec7a3d40c229d478407d9d1382d2fbadf9cc3";

/// The connector's lines no type of this repository can say, in the
/// transcript's order: the contract's deliberate refusals (a purpose it does
/// not have, an ask it does not have, an ask naming `length` that frames no
/// bytes, and a held turn naming its turn as a number).
const UNSAYABLE: [&str; 4] = [
    "opening refused: purpose",
    "ask unknown",
    "length outside the six framed asks",
    "held turn malformed",
];

/// **The frames of a `replay`**, which are no ask: the connection
/// says them, as [`the_invoker_speaks_a_replay`] drives.
const FRAMES: [&str; 4] = [
    "replay",
    "replay refused: stream",
    "replay refused: go_on",
    "replay refused: running",
];

/// The connector's lines on the feed's connection, in the transcript's
/// order. They are no control ask: the feed's own client says them.
const FEED_ASKS: [&str; 4] = ["feed", "feed taken", "feed again", "feed taken malformed"];

/// **The transcript is its pin**, 198 lines, each from the connector or the
/// service, but the intake's two, admin's opening and the worker's line,
/// which are no connector's.
///
/// Perturbation (measured 2026-12-05): one byte of the fixture changed, and
/// the pin fails.
#[test]
fn the_transcript_is_its_pin() {
    assert_eq!(admin_service::sha256_hex(TRANSCRIPT), TRANSCRIPT_SHA256);
    let said = said();
    assert_eq!(said.len(), 198);
    let others: Vec<(&str, &str)> = said
        .iter()
        .filter(|s| s.from != "connector" && s.from != "service")
        .map(|s| (s.case.as_str(), s.from.as_str()))
        .collect();
    assert_eq!(others, [("intake", "root"), ("intake", "worker")]);
}

/// **Every connector line this repository's types can say is said byte for
/// byte**: parsed to the opening's type or to an ask and written again by
/// the one writer the connector uses, it is the transcript's line; the lines
/// no type can say are exactly the contract's deliberate refusals. So the
/// member order, the names and the nesting of every ask recorded,
/// `install_prompt`, `prompt`, `save_points`, `restore_named`,
/// `check_model`, `lay_schema`, `install_state`, `held_turn`,
/// `install_tables`, `set_conversation`, `install_loop` and `loop` by name,
/// `loops`, `remove_loop` and `trace_full` among them, are the service's.
/// The feed's own lines are no control ask and are listed.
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
            feed = opening.weaver_admin.purpose == admin_service::Purpose::Trace;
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
                .any(|a| matches!(a, Ask::InstallLoop { name, .. } if name == "triage")),
        ),
        (
            "loop by name",
            asks.iter()
                .any(|a| matches!(a, Ask::Loop { name, .. } if name == "triage")),
        ),
        (
            "replay",
            asks.iter().any(|a| matches!(a, Ask::Replay { .. })),
        ),
        (
            "keep_save_points",
            asks.iter().any(|a| matches!(a, Ask::KeepSavePoints { .. })),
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

/// **admin-con's invoker speaks the schema's lay and the state's install**:
/// against the same server it lays the example schema (`schema_laid`, its
/// version 3 and origin as the line names them) and installs the example
/// state (`state_seeded`, run on `install-state`), and every line it sent is
/// one of the transcript's.
///
/// Perturbation (measured 2026-12-15): order `lay_schema`'s members
/// version after origin, and the server holds no such line, closes, and the
/// lay is not answered.
#[tokio::test]
async fn the_invoker_speaks_the_lays_and_the_installs_lines() {
    let (_dir, socket, strays) = replay_server();
    let invoker = ServiceInvoker::new(&socket, "a1", SOON);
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
    assert!(
        strays.lock().unwrap().is_empty(),
        "{:?}",
        strays.lock().unwrap()
    );
}

/// **admin-con's invoker speaks the transcript's lines**: against a server
/// answering from the transcript alone, it reads the grants, asks a `load`
/// that ran and an `unload` that faulted, each with the run's time (the
/// `load`'s carried beside its answer, the `unload`'s said in its fault),
/// reads the prompt (none) and lists the save points, and every line it sent
/// is one of the transcript's.
///
/// Perturbation (measured 2026-12-05): send the listing as a `verb` ask of
/// `list-save-points`, and the server finds no such line of the transcript
/// and the stray is named.
#[tokio::test]
async fn the_invoker_speaks_the_transcripts_lines() {
    let (_dir, socket, strays) = replay_server();
    let invoker = ServiceInvoker::new(&socket, "a1", SOON);
    let grants = tokio::time::timeout(SOON, invoker.grants())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(grants, ["show", "load", "unload"]);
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
    assert!(
        strays.lock().unwrap().is_empty(),
        "{:?}",
        strays.lock().unwrap()
    );
}

/// **The recorded model's check and restore by name**: the check is
/// `model_checked` at exit 0 and the restore `restore_unnamed`, after the
/// baseline every verb takes.
#[tokio::test]
async fn the_invoker_reads_the_recorded_check_and_restore() {
    let (_dir, socket, strays) = replay_server();
    let invoker = ServiceInvoker::new(&socket, "a1", SOON);
    let person = Principal::Person {
        person_id: "pe-0123456789abcdef".into(),
    };
    let checked = tokio::time::timeout(SOON, invoker.check_model("a1", &person))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(checked.exit_code, Some(0), "{checked:?}");
    assert_eq!(checked.answer.unwrap()["kind"], "model_checked");
    let named = tokio::time::timeout(
        SOON,
        invoker.restore_named("a1", "0003-20261204T231500Z.save-point", &Principal::Server),
    )
    .await
    .unwrap();
    let named = named.unwrap();
    assert_eq!(named.exit_code, Some(1), "{named:?}");
    assert_eq!(named.answer.unwrap()["kind"], "restore_unnamed");
    assert!(
        strays.lock().unwrap().is_empty(),
        "{:?}",
        strays.lock().unwrap()
    );
}

/// **admin-con's invoker speaks a held turn's, the tables', a
/// conversation's and the named loops' lines**: against the same server it
/// releases a held turn (`turn_released` naming the run and turn sent),
/// installs the tables (`tables_installed`, its frame of the digest its line
/// names), sets channel 0's conversation (`conversation_kept` at
/// `next_load`), installs the loop `triage` with no cap (`loop_installed`
/// naming its cap of 8), reads it back by name (its bytes), reads a loop not
/// laid (none), lists the laid loops (two, in name order), and removes
/// `triage` (`loop_removed`) and a loop not laid (`no_loop`); and every line
/// it sent is one of the transcript's.
#[tokio::test]
async fn the_invoker_speaks_the_holds_and_the_named_loops_lines() {
    let (_dir, socket, strays) = replay_server();
    let person = Principal::Person {
        person_id: "pe-0123456789abcdef".into(),
    };
    let invoker = ServiceInvoker::new(&socket, "a1", SOON);
    let released = tokio::time::timeout(
        SOON,
        invoker.held_turn(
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
        invoker.install_tables("a1", &admin_service::sha256_hex(TABLES), TABLES, &person),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(tables.exit_code, Some(0), "{tables:?}");
    assert_eq!(tables.answer.unwrap()["kind"], "tables_installed");
    let kept = tokio::time::timeout(
        SOON,
        invoker.set_conversation("a1", 0, Some("c-2026-12-16-a"), &person),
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

    let installed = tokio::time::timeout(
        SOON,
        invoker.install_named_loop(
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
    let answer = installed.answer.unwrap();
    assert_eq!(
        (answer["kind"].as_str(), answer["max_decodes"].as_u64()),
        (Some("loop_installed"), Some(8))
    );
    let read = tokio::time::timeout(
        SOON,
        invoker.read_named_loop("a1", "triage", &Principal::Server),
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
        invoker.read_named_loop("a1", "absent", &Principal::Server),
    )
    .await
    .unwrap();
    assert!(matches!(absent, Ok(LoopRead::None)), "{absent:?}");
    let listed = tokio::time::timeout(SOON, invoker.list_loops("a1", &Principal::Server))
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
        let removed =
            tokio::time::timeout(SOON, invoker.remove_loop("a1", name, &Principal::Server))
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

/// **admin-con's invoker speaks the trace's settings**: against the same
/// server, a read is answered `unknown`, since the transcript's service is
/// one under test whose sizes are below the contract's least and the answer
/// is not taken; a size it refuses comes back `buffer_refused` naming the
/// ceiling; and every line sent is one of the transcript's.
///
/// Perturbation (measured 2026-12-27): write an unset `buffer` as null, and
/// the server holds no such line and the stray is named.
#[tokio::test]
async fn the_invoker_speaks_the_settings_lines() {
    let (_dir, socket, strays) = replay_server();
    let a1 = ServiceInvoker::new(&socket, "a1", SOON);
    let read = tokio::time::timeout(SOON, a1.trace_full(None, None))
        .await
        .unwrap()
        .unwrap_err();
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
    assert!(
        strays.lock().unwrap().is_empty(),
        "{:?}",
        strays.lock().unwrap()
    );
}

/// **An agent the service holds no entry for comes back `agent_unknown`**
/// to a `trace_full`.
#[tokio::test]
async fn the_invoker_reads_the_recorded_agent_unknown() {
    let (_dir, socket, strays) = replay_server();
    let nobody = ServiceInvoker::new(&socket, "nobody", SOON);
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

/// **admin-con's invoker speaks a replay**: against the same server, a
/// stream of one frame goes out as its line, the frame's line and its
/// bytes, each the transcript's, and `agent_running` comes back as admin
/// wrote it.
///
/// Perturbation: order the frame's members by name, and the server holds no
/// such line, closes, and the stray is named.
#[tokio::test]
async fn the_invoker_speaks_a_replay() {
    const ONE: &[u8] = b"{\"run\":{}}\n{\"frame\"";
    let (_dir, socket, strays) = replay_server();
    let a1 = ServiceInvoker::new(&socket, "a1", SOON);
    let named = super::replay::Named {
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

/// **admin-con's invoker speaks the save points kept**: the number
/// and a mark go out as the transcript's lines, and each answer comes back as
/// admin wrote it, `not here` among them.
///
/// Perturbation: write a mark's owner first, and the server holds no such
/// line, closes, and the stray is named.
#[tokio::test]
async fn the_invoker_speaks_the_save_points_kept() {
    use super::admin_service::{KeepAsk, SavePointMark};
    let (_dir, socket, strays) = replay_server();
    let a1 = ServiceInvoker::new(&socket, "a1", SOON);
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
