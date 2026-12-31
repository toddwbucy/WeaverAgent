//! conforms: web-a-channels-conversation-and-the-named-loops-are-carried-at-version-10
//!
//! **A channel's conversation and the loops by name through admin-con's
//! invoker** (`weaver-admin-operator-contract` sections 8.3, 8.9 and 8.19,
//! as the contract stands at WeaverAgent main `1d869a61`): `set_conversation`
//! at version 9, and at version 10 `install_loop` and `loop` naming the
//! loop, `loops` and `remove_loop`, each against the fake service, carried
//! as sent and answered as the root program wrote it; each checked before a
//! byte is sent; a service below the version sent none; and the fake's
//! refusal of a line naming a member twice.

use super::admin_con::Invoker;
use super::admin_service::{self, CHANNEL_MAX, Purpose, sha256_hex, word};
use super::entries::Entries;
use super::fake_service::{Act, FakeService, Script};
use super::frames::{Principal, VerbFault};
use super::service_invoker::{LoopRead, LoopsRead, ServiceInvoker};
use super::tests::SOON;
use serde_json::json;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

const AGENT: &str = "karl";

/// A wire file's text.
const WIRES: &[u8] = b"loop = 1\n";

fn person() -> Principal {
    Principal::Person {
        person_id: "pe-0123456789abcdef".to_owned(),
    }
}

/// An invoker of the fake, its poll short.
fn invoker(fake: &FakeService) -> ServiceInvoker {
    let mut invoker = ServiceInvoker::new(&fake.socket, AGENT, SOON);
    invoker.poll = Duration::from_millis(50);
    invoker
}

/// **One raw line on a control connection opened at `version`**, and the
/// first line the fake answers.
async fn raw(fake: &FakeService, version: u64, line: &str) -> String {
    let opened = admin_service::open(&fake.socket, Purpose::Control, AGENT, version, SOON).await;
    let Ok(admin_service::Opened::Open(connection)) = opened else {
        panic!("the opening was not answered open: {opened:?}");
    };
    let mut stream = connection.into_inner();
    stream
        .get_mut()
        .write_all(format!("{line}\n").as_bytes())
        .await
        .unwrap();
    let mut answer = String::new();
    tokio::time::timeout(SOON, stream.read_line(&mut answer))
        .await
        .unwrap()
        .unwrap();
    answer
}

/// Writes `sent` on a control connection opened at `version` and answers
/// the first line naming `needle`, of at most four.
async fn raw_until(fake: &FakeService, version: u64, sent: &[u8], needle: &str) -> String {
    let opened = admin_service::open(&fake.socket, Purpose::Control, AGENT, version, SOON).await;
    let Ok(admin_service::Opened::Open(connection)) = opened else {
        panic!("the opening was not answered open: {opened:?}");
    };
    let mut stream = connection.into_inner();
    stream.get_mut().write_all(sent).await.unwrap();
    for _ in 0..4 {
        let mut answer = String::new();
        tokio::time::timeout(SOON, stream.read_line(&mut answer))
            .await
            .unwrap()
            .unwrap();
        if answer.contains(needle) {
            return answer;
        }
    }
    panic!("no line named {needle}");
}

async fn install(
    invoker: &ServiceInvoker,
    name: &str,
    cap: Option<u64>,
) -> Result<super::frames::VerbOutcome, VerbFault> {
    tokio::time::timeout(
        SOON,
        invoker.install_named_loop(AGENT, name, cap, &sha256_hex(WIRES), WIRES, &person()),
    )
    .await
    .unwrap()
}

/// **The loop's name and a channel's conversation are judged by the
/// contract's grammar** (sections 8.9 and 8.19): a name of 1 to 64 bytes of
/// `a` to `z`, `0` to `9` and `-`, never `wires`; a conversation of 1 to 64
/// bytes of ASCII letters, digits, `.`, `_` and `-`. A cleared conversation
/// is said `null`, and an install or a read below version 10 names no loop.
///
/// Perturbation (measured 2026-12-18): let `is_loop_name` take `wires`,
/// and it fails.
#[test]
fn the_loop_name_and_the_conversation_are_judged_by_the_grammar() {
    for name in ["default", "triage", "a", "a-1", &"z".repeat(64)] {
        assert!(admin_service::is_loop_name(name), "{name}");
    }
    for name in ["", "wires", "TRIAGE", "a_1", "a.b", &"z".repeat(65)] {
        assert!(!admin_service::is_loop_name(name), "{name}");
    }
    for c in ["c-2026-12-16-a", "A.b_c", &"x".repeat(64)] {
        assert!(admin_service::is_conversation(c), "{c}");
    }
    for c in ["", "c 1", "c/1", "c\u{e9}", &"x".repeat(65)] {
        assert!(!admin_service::is_conversation(c), "{c}");
    }
    let cleared = admin_service::to_line(&admin_service::Ask::SetConversation {
        channel: 3,
        conversation: None,
        principal: Principal::Server,
    });
    assert_eq!(
        cleared,
        b"{\"set_conversation\":{\"channel\":3,\"conversation\":null,\"principal\":{\"kind\":\"server\"}}}\n"
    );
    let unnamed = admin_service::to_line(&admin_service::Ask::Loop {
        name: None,
        principal: Principal::Server,
    });
    assert_eq!(
        unnamed,
        b"{\"loop\":{\"principal\":{\"kind\":\"server\"}}}\n"
    );
}

/// **A list of the laid loops is judged before it is carried** (section
/// 8.9): at most 8, in name order, each of the contract's shapes.
///
/// Perturbation (measured 2026-12-18): drop the name-order test, and the
/// list out of order passes.
#[test]
fn a_list_of_the_loops_is_judged_by_its_shape() {
    let listed = |name: &str, cap: u64| admin_service::ListedLoop {
        name: name.to_owned(),
        sha256: sha256_hex(WIRES),
        bytes: WIRES.len() as u64,
        laid: "2026-11-29T23:30:00Z".to_owned(),
        max_decodes: cap,
    };
    assert_eq!(admin_service::judge_loops(&[]), Ok(()));
    assert_eq!(
        admin_service::judge_loops(&[listed("default", 8), listed("triage", 3)]),
        Ok(())
    );
    let nine: Vec<_> = (0..9).map(|n| listed(&format!("l{n}"), 8)).collect();
    for (loops, says) in [
        (
            vec![listed("triage", 3), listed("default", 8)],
            "name order",
        ),
        (vec![listed("triage", 3), listed("triage", 3)], "name order"),
        (nine, "more than 8"),
        (vec![listed("wires", 8)], "outside the grammar"),
        (vec![listed("default", 0)], "max_decodes"),
        (vec![listed("default", 64)], "max_decodes"),
    ] {
        let why = admin_service::judge_loops(&loops).unwrap_err();
        assert!(why.contains(says), "{says}: {why}");
    }
}

/// **The fake lays loops by name at version 10** (section 8.9): an install
/// names its loop and cap and lays that loop alone, a ninth name is refused
/// `count`, a read names the loop asked with its cap, the list is in name
/// order, and a removal answers `loop_removed` or `no_loop`; the fake
/// records each name and cap and each removal. A list's members beside the
/// principal are not read.
///
/// Perturbation (measured 2026-12-18): send the install's cap below version
/// 10 alone, and the install's answer names a cap of 8, not 3; let the
/// fake refuse a list's member beside the principal, and the list naming
/// `since` is refused.
#[tokio::test]
async fn the_loops_are_laid_read_listed_and_removed_by_name() {
    let fake = FakeService::start(&admin_service::lines(10), "unloaded");
    let invoker = invoker(&fake);
    let done = install(&invoker, "triage", Some(3)).await.unwrap();
    assert_eq!(invoker.version(), Some(10));
    assert_eq!(
        done.answer,
        Some(json!({
            "kind": "loop_installed", "sha256": sha256_hex(WIRES), "bytes": WIRES.len(),
            "name": "triage", "max_decodes": 3,
        }))
    );
    install(&invoker, "default", None).await.unwrap();
    let read = tokio::time::timeout(
        SOON,
        invoker.read_named_loop(AGENT, "triage", &Principal::Server),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(
        matches!(read, LoopRead::Laid { ref bytes, .. } if bytes == WIRES),
        "{read:?}"
    );
    let absent = tokio::time::timeout(
        SOON,
        invoker.read_named_loop(AGENT, "absent", &Principal::Server),
    )
    .await
    .unwrap();
    assert!(matches!(absent, Ok(LoopRead::None)), "{absent:?}");
    let listed = tokio::time::timeout(SOON, invoker.list_loops(AGENT, &Principal::Server))
        .await
        .unwrap()
        .unwrap();
    let LoopsRead::Listed(loops) = listed else {
        panic!("{listed:?}");
    };
    let named: Vec<(&str, u64)> = loops
        .iter()
        .map(|l| (l.name.as_str(), l.max_decodes))
        .collect();
    assert_eq!(named, [("default", 8), ("triage", 3)]);
    for kind in ["loop_removed", "no_loop"] {
        let removed = tokio::time::timeout(
            SOON,
            invoker.remove_loop(AGENT, "triage", &Principal::Server),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(
            (removed.verb.as_str(), removed.exit_code),
            ("remove-loop", Some(0))
        );
        assert_eq!(removed.answer.unwrap()["kind"], kind);
    }
    assert_eq!(
        fake.with(|s| s.installs_named.clone()),
        [("triage".to_owned(), Some(3)), ("default".to_owned(), None)]
    );
    assert_eq!(fake.with(|s| s.removals.clone()), ["triage", "triage"]);
    for n in 0..7 {
        install(&invoker, &format!("l{n}"), None).await.unwrap();
    }
    assert_eq!(fake.with(|s| s.loops.len()), 8);
    let ninth = install(&invoker, "ninth", None).await.unwrap();
    assert_eq!(
        (ninth.exit_code, ninth.answer),
        (
            Some(1),
            Some(json!({"kind": "loop_refused", "cause": "count"}))
        )
    );
    let again = install(&invoker, "default", Some(5)).await.unwrap();
    assert_eq!(again.exit_code, Some(0), "a laid name is replaced");
    // A list's members beside the principal are not read, as the service
    // reads none: a raw line, checking the fake alone.
    let answer = raw_until(
        &fake,
        10,
        b"{\"loops\":{\"principal\":{\"kind\":\"server\"},\"since\":1}}\n",
        "\"loops\"",
    )
    .await;
    assert!(answer.contains("\"default\""), "{answer}");
}

/// **A loop's name or cap outside the grammar is sent nothing** (section
/// 8.9): the invoker answers `not_started` before it opens a connection, for
/// an install, a read and a removal alike, since the service's
/// `ask_malformed` closes the connection; and the fake refuses such a line
/// `ask_malformed` as the service does. Below version 10 the fake reads
/// neither member, as the service does: an install naming `triage` and a
/// cap lays `default` at 8, and a read naming `triage` answers `default`.
/// **The invoker's half is the client's own code; the raw lines after it
/// check the fake alone.**
///
/// Perturbation (measured 2026-12-18): drop the invoker's name check from
/// the removal, and the fake is asked and refuses `wires` `ask_malformed`;
/// let the fake refuse a name, or a cap, below 10, and the install naming
/// `triage` at 9 is refused.
#[tokio::test]
async fn a_loop_name_or_cap_outside_the_grammar_is_sent_nothing() {
    let fake = FakeService::start(&admin_service::lines(10), "unloaded");
    let invoker = invoker(&fake);
    for (name, cap) in [
        ("TRIAGE", None),
        ("wires", None),
        ("", None),
        ("triage", Some(0)),
        ("triage", Some(64)),
    ] {
        let fault = install(&invoker, name, cap).await.unwrap_err();
        assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{name}: {fault:?}");
    }
    let fault = tokio::time::timeout(
        SOON,
        invoker.read_named_loop(AGENT, "wires", &Principal::Server),
    )
    .await
    .unwrap()
    .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    let fault = tokio::time::timeout(
        SOON,
        invoker.remove_loop(AGENT, "wires", &Principal::Server),
    )
    .await
    .unwrap()
    .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(
        fake.with(|s| s.asked.is_empty()),
        "no connection was opened"
    );
    for line in [
        r#"{"remove_loop":{"name":"wires","principal":{"kind":"server"}}}"#,
        r#"{"loop":{"name":"TRIAGE","principal":{"kind":"server"}}}"#,
        r#"{"loop":{"principal":{"kind":"server"}}}"#,
    ] {
        let answer = raw(&fake, 10, line).await;
        assert!(answer.contains(word::ASK_MALFORMED), "{line}: {answer}");
    }
    assert!(fake.with(|s| s.removals.is_empty()));
    // Below 10 the service reads neither a loop's name nor its cap, and acts
    // on `default` at the default cap (WeaverAgent's service at `1d869a61`).
    let mut sent = admin_service::to_line(&json!({"install_loop": {
        "length": WIRES.len(), "sha256": sha256_hex(WIRES), "name": "triage",
        "max_decodes": 3, "principal": {"kind": "server"}}}));
    sent.extend_from_slice(WIRES);
    let answer = raw_until(&fake, 9, &sent, "loop_installed").await;
    assert!(!answer.contains("triage"), "{answer}");
    fake.with(|s| {
        assert_eq!(s.loops.keys().collect::<Vec<_>>(), ["default"]);
        assert_eq!(s.loops["default"].max_decodes, 8);
    });
    let answer = raw_until(
        &fake,
        9,
        b"{\"loop\":{\"name\":\"triage\",\"principal\":{\"kind\":\"server\"}}}\n",
        "\"loop\"",
    )
    .await;
    assert!(
        answer.contains(&sha256_hex(WIRES)),
        "a read naming triage at 9: {answer}"
    );
    assert!(!answer.contains("triage"), "{answer}");
}

/// **A service of version 9 names no loop** (section 8.9): an install and a
/// read are `default`'s, the ask naming no loop and no cap; a loop other
/// than `default`, a cap, the list and a removal are `not_started` naming
/// the version; and a header naming a loop on that connection is a fault,
/// since version 9's frame names none.
///
/// Perturbation (measured 2026-12-18): drop `Sent::needs`'s arm for a
/// named install, and the install of `triage` asked of the version 9
/// service lays `default`.
#[tokio::test]
async fn a_version_9_service_names_no_loop() {
    let fake = FakeService::start(&admin_service::lines(9), "unloaded");
    fake.with(|s| s.speaks = 9);
    let invoker = invoker(&fake);
    let done = install(&invoker, "default", None).await.unwrap();
    assert_eq!(invoker.version(), Some(9));
    assert_eq!(done.answer.unwrap()["kind"], "loop_installed");
    assert_eq!(
        fake.with(|s| s.installs_named.clone()),
        [("default".to_owned(), None)]
    );
    for (name, cap) in [("triage", None), ("default", Some(3))] {
        let fault = install(&invoker, name, cap).await.unwrap_err();
        assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
        assert!(fault.message.contains("speaks version 9"), "{fault:?}");
    }
    let read = tokio::time::timeout(SOON, invoker.read_loop(AGENT, &Principal::Server))
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(read, LoopRead::Laid { .. }), "{read:?}");
    let fault = tokio::time::timeout(
        SOON,
        invoker.read_named_loop(AGENT, "triage", &Principal::Server),
    )
    .await
    .unwrap()
    .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    let fault = tokio::time::timeout(SOON, invoker.list_loops(AGENT, &Principal::Server))
        .await
        .unwrap()
        .unwrap_err();
    assert!(fault.message.contains("speaks version 9"), "{fault:?}");
    let fault = tokio::time::timeout(
        SOON,
        invoker.remove_loop(AGENT, "default", &Principal::Server),
    )
    .await
    .unwrap()
    .unwrap_err();
    assert!(fault.message.contains("speaks version 9"), "{fault:?}");
    assert!(fake.with(|s| s.removals.is_empty()));
    let named = format!(
        "{{\"loop\":{{\"length\":{},\"sha256\":\"{}\",\"laid\":\"2026-12-01T03:00:00Z\",\"name\":\"default\",\"max_decodes\":8}}}}\n",
        WIRES.len(),
        sha256_hex(WIRES)
    );
    let mut frame = named.into_bytes();
    frame.extend_from_slice(WIRES);
    fake.script(Script::of(Some("read-loop"), Act::LoopRaw(frame)));
    let fault = tokio::time::timeout(SOON, invoker.read_loop(AGENT, &Principal::Server))
        .await
        .unwrap()
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::FAULT, "{fault:?}");
    assert!(fault.message.contains("version 9"), "{fault:?}");
}

/// **A read's header naming another loop, and a list out of its shape, are
/// faults** (section 8.9): admin-con carries nothing of either.
///
/// Perturbation (measured 2026-12-18): judge the header without the loop
/// asked, and the frame of `other` is carried as `triage`'s.
#[tokio::test]
async fn a_header_naming_another_loop_or_a_list_out_of_shape_is_a_fault() {
    let fake = FakeService::start(&admin_service::lines(10), "unloaded");
    let invoker = invoker(&fake);
    let frame = |name: &str, cap: u64| {
        let mut out = format!(
            "{{\"loop\":{{\"length\":{},\"sha256\":\"{}\",\"laid\":\"2026-12-01T03:00:00Z\",\"name\":\"{name}\",\"max_decodes\":{cap}}}}}\n",
            WIRES.len(),
            sha256_hex(WIRES)
        )
        .into_bytes();
        out.extend_from_slice(WIRES);
        out
    };
    for (raw, says) in [
        (frame("other", 8), "not the triage asked"),
        (frame("triage", 64), "max_decodes"),
    ] {
        fake.script(Script::of(Some("read-loop"), Act::LoopRaw(raw)));
        let fault = tokio::time::timeout(
            SOON,
            invoker.read_named_loop(AGENT, "triage", &Principal::Server),
        )
        .await
        .unwrap()
        .unwrap_err();
        assert_eq!(fault.kind, VerbFault::FAULT, "{says}: {fault:?}");
        assert!(fault.message.contains(says), "{says}: {fault:?}");
    }
    let item = |name: &str| {
        json!({"name": name, "sha256": sha256_hex(WIRES), "bytes": WIRES.len(),
               "laid": "2026-11-29T23:30:00Z", "max_decodes": 8})
    };
    let out_of_order = admin_service::to_line(&json!({"loops": [item("triage"), item("default")]}));
    fake.script(Script::of(Some("read-loop"), Act::LoopRaw(out_of_order)));
    let fault = tokio::time::timeout(SOON, invoker.list_loops(AGENT, &Principal::Server))
        .await
        .unwrap()
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::FAULT, "{fault:?}");
    assert!(fault.message.contains("name order"), "{fault:?}");
}

/// Two lines no read can take: one that does not parse as a control line
/// (a listed loop with its name alone), and one past the bound.
fn unreadable_lines() -> [(Vec<u8>, &'static str); 2] {
    let mut past = vec![b'x'; admin_service::CONTROL_LINE_BOUND + 1];
    past.push(b'\n');
    [
        (
            b"{\"loops\":[{\"name\":\"triage\"}]}\n".to_vec(),
            "a malformed line",
        ),
        (past, "byte bound"),
    ]
}

/// An invoker of the fake, and the entries it raises.
fn invoker_with_entries(fake: &FakeService) -> (ServiceInvoker, Entries) {
    let invoker = invoker(fake);
    let entries = Entries::new("admin-con");
    invoker.attach(&entries);
    (invoker, entries)
}

fn kinds(entries: &Entries) -> Vec<String> {
    entries
        .pending()
        .into_iter()
        .filter_map(|(_, e)| e["kind"].as_str().map(str::to_owned))
        .collect()
}

/// **A loop's read answered by a line it cannot read is admin-con's
/// `fault`**: a read changes nothing, so its outcome is known.
///
/// Perturbation (measured 2026-12-30): answer `unknown` in the read's last
/// arm, as before, and it fails.
#[tokio::test]
async fn an_unreadable_line_on_a_loops_read_is_a_fault() {
    for (raw, says) in unreadable_lines() {
        let fake = FakeService::start(&admin_service::lines(10), "unloaded");
        let (invoker, entries) = invoker_with_entries(&fake);
        fake.script(Script::of(Some("read-loop"), Act::LoopRaw(raw)));
        let fault = tokio::time::timeout(
            SOON,
            invoker.read_named_loop(AGENT, "triage", &Principal::Server),
        )
        .await
        .unwrap()
        .unwrap_err();
        assert_eq!(fault.kind, VerbFault::FAULT, "{says}: {fault:?}");
        assert!(fault.message.contains(says), "{says}: {fault:?}");
        assert_eq!(kinds(&entries), vec!["service_malformed"], "{says}");
    }
}

/// **The loops' list answered by a line it cannot read is admin-con's
/// `fault`**, as a loop's read is.
///
/// Perturbation (measured 2026-12-30): answer `unknown` in the list's last
/// arm, as before, and it fails.
#[tokio::test]
async fn an_unreadable_line_on_the_loops_list_is_a_fault() {
    for (raw, says) in unreadable_lines() {
        let fake = FakeService::start(&admin_service::lines(10), "unloaded");
        let (invoker, entries) = invoker_with_entries(&fake);
        fake.script(Script::of(Some("read-loop"), Act::LoopRaw(raw)));
        let fault = tokio::time::timeout(SOON, invoker.list_loops(AGENT, &Principal::Server))
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(fault.kind, VerbFault::FAULT, "{says}: {fault:?}");
        assert!(fault.message.contains(says), "{says}: {fault:?}");
        assert_eq!(kinds(&entries), vec!["service_malformed"], "{says}");
    }
}

/// **A line cut short and a connection closed with no line are still
/// `unknown`** on all three reads, and raise no entry: nothing was said
/// that could be judged.
///
/// Perturbation (measured 2026-12-30): take `Io` and `Truncated` out of a
/// read's lost arm, so a cut line falls to the unreadable one, and it fails.
#[tokio::test]
async fn a_line_cut_short_or_a_lost_connection_on_a_read_is_unknown() {
    for raw in [b"{\"loops\":[".to_vec(), Vec::new()] {
        let fake = FakeService::start(&admin_service::lines(10), "unloaded");
        let (invoker, entries) = invoker_with_entries(&fake);
        fake.script(Script::of(Some("read-loop"), Act::LoopRaw(raw.clone())));
        fake.script(Script::of(Some("read-loop"), Act::LoopRaw(raw.clone())));
        fake.script(Script::of(Some("read-prompt"), Act::PromptRaw(raw)));
        let one = tokio::time::timeout(
            SOON,
            invoker.read_named_loop(AGENT, "triage", &Principal::Server),
        )
        .await
        .unwrap()
        .unwrap_err();
        let list = tokio::time::timeout(SOON, invoker.list_loops(AGENT, &Principal::Server))
            .await
            .unwrap()
            .unwrap_err();
        let prompt = tokio::time::timeout(SOON, invoker.read_prompt(AGENT, &Principal::Server))
            .await
            .unwrap()
            .unwrap_err();
        for fault in [one, list, prompt] {
            assert_eq!(fault.kind, VerbFault::UNKNOWN, "{fault:?}");
        }
        assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
    }
}

/// **A removal is a verb ask by its own line** (section 8.9): a service
/// whose grants leave `remove-loop` out refuses it `not_granted`, and
/// nothing is removed.
///
/// This test guards the fake's fidelity to the contract, not admin-con's
/// code: admin-con names no root line, the service does.
///
/// Perturbation (measured 2026-12-18): run the removal on `install-loop`,
/// and the service grants it and removes the loop.
#[tokio::test]
async fn a_removal_is_asked_on_its_own_line() {
    let lines: Vec<&str> = admin_service::lines(10)
        .into_iter()
        .filter(|l| *l != "remove-loop")
        .collect();
    let fake = FakeService::start(&lines, "unloaded");
    let invoker = invoker(&fake);
    install(&invoker, "triage", None).await.unwrap();
    let fault = tokio::time::timeout(
        SOON,
        invoker.remove_loop(AGENT, "triage", &Principal::Server),
    )
    .await
    .unwrap()
    .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_GRANTED, "{fault:?}");
    assert!(fake.with(|s| s.loops.contains_key("triage")));
}

/// **A channel's conversation is carried as sent** (section 8.19): a verb
/// ask by `set-conversation`, the channel and the conversation reaching the
/// service as sent, `None` as `null`, answered `conversation_kept` naming
/// the `at` the service holds; a channel past 2^53 - 1 or a conversation
/// outside the grammar is `not_started` with nothing sent; a service of
/// version 8 is sent none; and a grant without the line refuses it
/// `not_granted`.
///
/// Perturbation (measured 2026-12-18): drop the invoker's conversation
/// check, and the fake is asked `c 1` and refuses it `ask_malformed`.
#[tokio::test]
async fn a_channels_conversation_is_carried_as_sent() {
    let fake = FakeService::start(&admin_service::lines(10), "loaded");
    let invoker = invoker(&fake);
    let set = |channel: u64, conversation: Option<&'static str>| {
        let invoker = invoker.clone();
        async move {
            tokio::time::timeout(
                SOON,
                invoker.set_conversation(AGENT, channel, conversation, &person()),
            )
            .await
            .unwrap()
        }
    };
    let kept = set(3, Some("c-1")).await.unwrap();
    assert_eq!(
        (kept.verb.as_str(), kept.exit_code),
        ("set-conversation", Some(0))
    );
    assert_eq!(
        kept.answer,
        Some(
            json!({"kind": "conversation_kept", "channel": 3, "conversation": "c-1", "at": "next_load"})
        )
    );
    fake.with(|s| s.conversation_at = "next_turn");
    let cleared = set(CHANNEL_MAX, None).await.unwrap();
    assert_eq!(
        cleared.answer,
        Some(
            json!({"kind": "conversation_kept", "channel": CHANNEL_MAX, "conversation": null, "at": "next_turn"})
        )
    );
    let opened = fake.with(|s| s.asked.len());
    for (channel, conversation) in [(0, Some("c 1")), (0, Some("")), (CHANNEL_MAX + 1, None)] {
        let fault = set(channel, conversation).await.unwrap_err();
        assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    }
    assert_eq!(
        fake.with(|s| s.asked.len()),
        opened,
        "no connection was opened for them"
    );
    assert_eq!(
        fake.with(|s| s.conversations.clone()),
        [(3, Some("c-1".to_owned())), (CHANNEL_MAX, None)]
    );
    fake.with(|s| {
        s.granted = Some(
            admin_service::lines(10)
                .into_iter()
                .filter(|l| *l != "set-conversation")
                .map(str::to_owned)
                .collect(),
        )
    });
    let fault = set(1, Some("c-2")).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_GRANTED, "{fault:?}");

    let at8 = FakeService::start(&admin_service::lines(8), "loaded");
    at8.with(|s| s.speaks = 8);
    let old = self::invoker(&at8);
    let fault = tokio::time::timeout(SOON, old.set_conversation(AGENT, 1, Some("c-2"), &person()))
        .await
        .unwrap()
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fault.message.contains("speaks version 8"), "{fault:?}");
    assert!(at8.with(|s| s.conversations.is_empty()));
}

/// **A line naming a member twice is malformed** (section 8.2): for
/// `held_turn`, `install_tables` and `set_conversation` from version 9 and
/// the four loop asks at version 10, the fake refuses it `ask_malformed`
/// and takes nothing, so `{"name":"evil","name":"triage"}` never reads as
/// `triage`; the same line with each member once is taken.
///
/// **This checks the fake alone**: raw lines the client's types cannot say.
///
/// Perturbation (measured 2026-12-18): drop the fake's repeated-member
/// test, and the removal naming `evil` then `triage` is taken.
#[tokio::test]
async fn a_line_naming_a_member_twice_is_malformed() {
    let fake = FakeService::start(&admin_service::lines(10), "unloaded");
    let invoker = invoker(&fake);
    install(&invoker, "triage", None).await.unwrap();
    let sha = sha256_hex(WIRES);
    let server = r#""principal":{"kind":"server"}"#;
    for line in [
        format!(r#"{{"remove_loop":{{"name":"evil","name":"triage",{server}}}}}"#),
        format!(r#"{{"loop":{{"name":"evil","name":"triage",{server}}}}}"#),
        format!(r#"{{"loops":{{{server},{server}}}}}"#),
        format!(
            r#"{{"install_loop":{{"length":{},"sha256":"{sha}","name":"a","name":"triage",{server}}}}}"#,
            WIRES.len()
        ),
        format!(
            r#"{{"set_conversation":{{"channel":1,"channel":0,"conversation":"c",{server}}}}}"#
        ),
        format!(
            r#"{{"held_turn":{{"answer":"release","run":"r","turn":"t","turn":"u",{server}}}}}"#
        ),
        format!(
            r#"{{"install_tables":{{"length":15,"sha256":"{sha}","sha256":"{sha}",{server}}}}}"#
        ),
    ] {
        let answer = raw(&fake, 10, &line).await;
        assert!(answer.contains(word::ASK_MALFORMED), "{line}: {answer}");
        assert!(answer.contains("twice"), "{line}: {answer}");
    }
    assert!(fake.with(|s| s.removals.is_empty()
        && s.conversations.is_empty()
        && s.holds.is_empty()
        && s.tables.is_empty()));
    assert_eq!(fake.with(|s| s.installs.len()), 1);
    let answer = raw(
        &fake,
        10,
        &format!(r#"{{"remove_loop":{{"name":"triage",{server}}}}}"#),
    )
    .await;
    assert!(answer.contains("started"), "{answer}");
    let deadline = std::time::Instant::now() + SOON;
    while fake.with(|s| s.loops.contains_key("triage")) {
        assert!(std::time::Instant::now() < deadline, "the removal ran");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(fake.with(|s| s.removals.clone()), ["triage"]);
}
