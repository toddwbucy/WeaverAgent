//! conforms: web-the-prompt-and-a-previous-state-go-in-and-out-at-version-4
//!
//! **The prompt and a previous state through admin-con's invoker** (Spec
//! 7.4; `weaver-admin-operator-contract` section 8.12): `install_prompt`,
//! `prompt`, `save_points` and `restore_named` against the fake service, at
//! version 4 and on a version 3 service, which is never sent any of them.

use super::admin_con::Invoker;
use super::admin_service::{self, Refused, word};
use super::entries::Entries;
use super::fake_service::{Act, Cut, FakePrompt, FakeService, Script};
use super::frames::{Principal, VerbFault, VerbOutcome};
use super::service_invoker::{PromptRead, ServiceInvoker};
use super::tests::SOON;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

const AGENT: &str = "karl";

/// The fifteen lines a version 4 service may grant, in the grants' order.
const FIFTEEN: [&str; 15] = [
    "show",
    "validate",
    "load",
    "unload",
    "stop",
    "save-point",
    "restore",
    "force-unload",
    "install-loop",
    "read-loop",
    "gate-request",
    "gate-adopt",
    "seed",
    "read-prompt",
    "list-save-points",
];

fn person() -> Principal {
    Principal::Person {
        person_id: "pe-0123456789abcdef".to_owned(),
    }
}

/// An invoker of the fake, its entries attached, its poll short.
fn invoker(fake: &FakeService) -> (ServiceInvoker, Entries) {
    // **Version 4's prompt, at a service of version 7**, whose prompt runs
    // on `seed`; at version 8 it runs on `install-state` (the contract's
    // section 8.16), which `admin_con_lays_the_schema_and_installs_the_state_at_version_8`
    // carries.
    // A test that set an earlier version keeps it.
    fake.with(|s| s.speaks = s.speaks.min(7));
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

/// A prompt's text, and its digest.
fn text(text: &str) -> (Vec<u8>, String) {
    let bytes = text.as_bytes().to_vec();
    let sha = admin_service::sha256_hex(&bytes);
    (bytes, sha)
}

async fn seed(invoker: &ServiceInvoker, sha: &str, bytes: &[u8]) -> Result<VerbOutcome, VerbFault> {
    tokio::time::timeout(
        SOON,
        invoker.install_prompt(AGENT, sha, bytes, false, &person()),
    )
    .await
    .expect("the install was answered in time")
}

async fn read(invoker: &ServiceInvoker) -> Result<PromptRead, VerbFault> {
    tokio::time::timeout(SOON, invoker.read_prompt(AGENT, &person()))
        .await
        .expect("the read was answered in time")
}

async fn listed(invoker: &ServiceInvoker) -> Result<VerbOutcome, VerbFault> {
    tokio::time::timeout(SOON, invoker.save_points(AGENT, &person()))
        .await
        .expect("the listing was answered in time")
}

async fn restore(invoker: &ServiceInvoker, save_point: &str) -> Result<VerbOutcome, VerbFault> {
    tokio::time::timeout(SOON, invoker.restore_named(AGENT, save_point, &person()))
        .await
        .expect("the restore was answered in time")
}

/// One save point's listing line, as section 8.12 spells it.
fn line(name: &str, ordinal: u64, loadable: serde_json::Value) -> serde_json::Value {
    json!({
        "name": name,
        "sha256": admin_service::sha256_hex(name.as_bytes()),
        "ordinal": ordinal,
        "taken": "2026-12-04T23:15:00Z",
        "how": "published",
        "prompt": null,
        "loadable": loadable,
    })
}

/// **A prompt goes in as sent and reads back as kept** (Spec 7.4; the
/// contract's section 8.12): before any install the read answers none; the
/// install is a verb ask by `seed`, answered by the root program's
/// `prompt_seeded` naming the digest, the byte count and the save point,
/// with the bytes the service received; the read answers those bytes, their
/// digest and that save point; the principal reaches the service with each.
/// No log line carries the prompt's text, and the install's line names its
/// digest.
///
/// Perturbation (measured 2026-12-05): write the install's line without its
/// bytes, and the service refuses it `ask_malformed`.
#[tokio::test]
async fn a_prompt_goes_in_as_sent_and_reads_back_as_kept() {
    let fake = FakeService::start(&FIFTEEN, "unloaded");
    fake.with(|s| s.bytes_wait = Duration::from_millis(500));
    let (invoker, entries) = invoker(&fake);
    assert!(matches!(read(&invoker).await.unwrap(), PromptRead::None));
    let mark = crate::test_log::global_capture().mark();
    let (bytes, sha) = text("MARKER-of-the-prompt-text: you are a careful agent.\n");
    let done = seed(&invoker, &sha, &bytes).await.unwrap();
    assert_eq!(done.exit_code, Some(0), "{done:?}");
    let answer = done.answer.unwrap();
    assert_eq!(answer["kind"], "prompt_seeded");
    assert_eq!(answer["sha256"], sha);
    assert_eq!(answer["bytes"], bytes.len());
    let published = answer["save_point"].as_str().unwrap().to_owned();
    assert_eq!(fake.with(|s| s.prompts.clone()), vec![bytes.clone()]);
    match read(&invoker).await.unwrap() {
        PromptRead::Kept {
            sha256,
            save_point,
            bytes: kept,
        } => {
            assert_eq!(sha256, sha);
            assert_eq!(save_point, published);
            assert_eq!(kept, bytes);
        }
        other => panic!("{other:?}"),
    }
    let ran: Vec<String> = fake.with(|s| s.ran.iter().map(|(v, _)| v.clone()).collect());
    assert_eq!(ran, vec!["read-prompt", "seed", "read-prompt"]);
    assert!(fake.with(|s| s.ran.iter().all(|(_, p)| *p == person())));
    {
        let capture = crate::test_log::global_capture();
        assert!(
            capture
                .logged(mark, &["seed", &sha], Duration::from_secs(5))
                .await,
            "the install's line names its digest"
        );
        assert!(
            !capture
                .logged(
                    mark,
                    &["MARKER-of-the-prompt-text"],
                    Duration::from_millis(300)
                )
                .await,
            "no log line carries the prompt's text"
        );
    }
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **The prompt's four answers are read as the service gives them** (the
/// contract's section 8.12): a prompt kept, with its bytes; none; a prompt
/// whose copy is not kept, named by its digest and save point with no
/// bytes; and a save point naming no prompt. A refusal is the root
/// program's outcome, carried as it stands.
///
/// Perturbation (measured 2026-12-05): read an `unknown` answer as none,
/// and its row is red.
#[tokio::test]
async fn the_prompts_four_answers_are_read() {
    let fake = FakeService::start(&FIFTEEN, "unloaded");
    let (invoker, entries) = invoker(&fake);
    let (bytes, sha) = text("one prompt\n");
    let held = sha.clone();
    fake.with(|s| {
        s.prompt = FakePrompt::Kept {
            bytes: bytes.clone(),
            sha256: held,
            save_point: "0004-a.save-point".into(),
        }
    });
    match read(&invoker).await.unwrap() {
        PromptRead::Kept {
            sha256,
            save_point,
            bytes: kept,
        } => {
            assert_eq!(
                (sha256, save_point, kept),
                (sha.clone(), "0004-a.save-point".into(), bytes)
            );
        }
        other => panic!("{other:?}"),
    }
    fake.with(|s| s.prompt = FakePrompt::None);
    assert!(matches!(read(&invoker).await.unwrap(), PromptRead::None));
    let unkept = sha.clone();
    fake.with(|s| {
        s.prompt = FakePrompt::Unkept {
            sha256: unkept,
            save_point: "0003-b.save-point".into(),
        }
    });
    match read(&invoker).await.unwrap() {
        PromptRead::Unkept { sha256, save_point } => {
            assert_eq!(
                (sha256, save_point),
                (sha.clone(), "0003-b.save-point".into())
            );
        }
        other => panic!("{other:?}"),
    }
    fake.with(|s| {
        s.prompt = FakePrompt::Unknown {
            save_point: "0002-c.save-point".into(),
        }
    });
    match read(&invoker).await.unwrap() {
        PromptRead::Unknown { save_point } => assert_eq!(save_point, "0002-c.save-point"),
        other => panic!("{other:?}"),
    }
    fake.script(Script::of(
        Some("read-prompt"),
        Act::Answer {
            exit_code: 1,
            answer: json!({"kind": "manifest_unreadable"}),
            stderr: String::new(),
            stderr_cut: false,
        },
    ));
    match read(&invoker).await.unwrap() {
        PromptRead::Refused(outcome) => {
            assert_eq!(outcome.exit_code, Some(1));
            assert_eq!(outcome.answer.unwrap()["kind"], "manifest_unreadable");
        }
        other => panic!("{other:?}"),
    }
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **A `prompt` answer outside the contract's shapes is admin-con's fault**
/// (Spec 7.4), and none of it goes on: a short count, a byte past the
/// count, a digest that differs, a header that frames nothing or names no
/// save point, and a bare answer of the wrong shape, each with its entry.
///
/// Perturbations (each measured 2026-12-05): drop the digest's check on a
/// read, and the differing digest's bytes go on; drop the bare answers'
/// judge, and the unkept answer's short digest goes on.
#[tokio::test]
async fn a_prompt_answer_outside_its_shapes_is_a_fault() {
    let (bytes, sha) = text("a prompt\n");
    let (_, other) = text("another prompt\n");
    let frame = |length: usize, sha: &str, save_point: &str, body: &[u8]| {
        let mut raw = serde_json::to_vec(
            &json!({"prompt": {"length": length, "sha256": sha, "save_point": save_point}}),
        )
        .unwrap();
        raw.push(b'\n');
        raw.extend_from_slice(body);
        raw
    };
    let bare = |value: serde_json::Value| {
        let mut raw = serde_json::to_vec(&value).unwrap();
        raw.push(b'\n');
        raw
    };
    const AT: &str = "0005-d.save-point";
    let mut past = bytes.clone();
    past.extend_from_slice(b"extra");
    for (raw, says) in [
        (frame(bytes.len() + 4, &sha, AT, &bytes), "short of"),
        (frame(bytes.len(), &sha, AT, &past), "past the"),
        (frame(bytes.len(), &other, AT, &bytes), "not the"),
        (frame(0, &sha, AT, b""), "frames nothing"),
        (frame(bytes.len(), &sha, "", &bytes), "frames nothing"),
        (frame(bytes.len(), &sha, "a\nb", &bytes), "frames nothing"),
        (
            bare(json!({"prompt": {"unkept": {"sha256": "abc", "save_point": AT}}})),
            "unkept sha256",
        ),
        (
            bare(json!({"prompt": {"unknown": {"save_point": ""}}})),
            "unknown save_point",
        ),
    ] {
        let fake = FakeService::start(&FIFTEEN, "unloaded");
        fake.script(Script::of(Some("read-prompt"), Act::PromptRaw(raw)));
        let (invoker, entries) = invoker(&fake);
        let fault = read(&invoker).await.unwrap_err();
        assert_eq!(fault.kind, VerbFault::FAULT, "{says}: {fault:?}");
        assert!(fault.message.contains(says), "{says}: {fault:?}");
        assert_eq!(kinds(&entries), vec!["service_malformed"], "{says}");
    }
}

/// **A prompt's read answered by a line it cannot read is admin-con's
/// `fault`**: a read changes nothing, so its outcome is known. A line that
/// does not parse as a control line, and one past the bound.
///
/// Perturbation (measured 2026-12-30): answer `unknown` in the read's last
/// arm, as before, and it fails.
#[tokio::test]
async fn an_unreadable_line_on_a_prompts_read_is_a_fault() {
    let mut past = vec![b'x'; admin_service::CONTROL_LINE_BOUND + 1];
    past.push(b'\n');
    for (raw, says) in [
        (b"{\"prompt\":{}}\n".to_vec(), "a malformed line"),
        (past, "byte bound"),
    ] {
        let fake = FakeService::start(&FIFTEEN, "unloaded");
        fake.script(Script::of(Some("read-prompt"), Act::PromptRaw(raw)));
        let (invoker, entries) = invoker(&fake);
        let fault = read(&invoker).await.unwrap_err();
        assert_eq!(fault.kind, VerbFault::FAULT, "{says}: {fault:?}");
        assert!(fault.message.contains(says), "{says}: {fault:?}");
        assert_eq!(kinds(&entries), vec!["service_malformed"], "{says}");
    }
}

/// **The prompt's digest and bound are checked before a byte is written**
/// (Spec 7.4): bytes whose digest is not the one the server named, an empty
/// prompt, and one past 32,768 bytes are each `not_started`, and no connection
/// is opened.
///
/// Perturbation (measured 2026-12-05): drop the digest's check, and the
/// service receives the bytes.
#[tokio::test]
async fn the_prompts_digest_is_checked_before_a_byte_is_written() {
    let fake = FakeService::start(&FIFTEEN, "unloaded");
    let (invoker, _) = invoker(&fake);
    let (bytes, _) = text("prompt one\n");
    let (_, other) = text("prompt two\n");
    let past = vec![b'p'; admin_service::PROMPT_BOUND + 1];
    let past_sha = admin_service::sha256_hex(&past);
    for (sha, bytes, says) in [
        (other.as_str(), bytes.as_slice(), "not the"),
        (other.as_str(), &[][..], "outside 1 to"),
        (past_sha.as_str(), past.as_slice(), "outside 1 to"),
    ] {
        let fault = seed(&invoker, sha, bytes).await.unwrap_err();
        assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
        assert!(fault.message.contains(says), "{says}: {fault:?}");
    }
    assert!(fake.with(|s| s.prompts.is_empty()));
    assert!(fake.with(|s| s.asked.is_empty()), "no connection opened");
}

/// **The prompt's bound is 32,768 bytes** (the Planner's ruling of
/// 2026-12-05; the contract's section 8.12 at commit `b3ab595b` says 262,144
/// until WeaverAgent's follow-up act): a prompt of exactly 32,768 bytes
/// goes in, and one of 32,769 is `not_started` with nothing sent.
///
/// Perturbation (measured 2026-12-05): put the bound back at 262,144, and
/// the pin fails.
#[tokio::test]
async fn the_prompts_bound_is_32768_bytes() {
    assert_eq!(admin_service::PROMPT_BOUND, 32_768);
    let fake = FakeService::start(&FIFTEEN, "unloaded");
    fake.with(|s| s.bytes_wait = Duration::from_millis(500));
    let (invoker, _) = invoker(&fake);
    let most = vec![b'p'; 32_768];
    let done = seed(&invoker, &admin_service::sha256_hex(&most), &most)
        .await
        .unwrap();
    assert_eq!(done.exit_code, Some(0), "{done:?}");
    let past = vec![b'p'; 32_769];
    let fault = seed(&invoker, &admin_service::sha256_hex(&past), &past)
        .await
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert_eq!(fake.with(|s| s.prompts.clone()), vec![most]);
}

/// **A read's bound is 262,144 bytes, not the install's** (the Planner's
/// ruling of 2026-12-05; WeaverAgent's #744 reads kept copies within its
/// `PROMPT_READ_BOUND` of the same number): a kept prompt past what this
/// server installs is read back whole, and a header past the read's bound
/// frames nothing.
///
/// Perturbation (measured 2026-12-05): judge a read's header by the
/// install's bound, and the 40,000 bytes kept are a fault.
#[tokio::test]
async fn a_reads_bound_is_262144_bytes() {
    assert_eq!(admin_service::PROMPT_READ_BOUND, 262_144);
    let fake = FakeService::start(&FIFTEEN, "unloaded");
    let (invoker, entries) = invoker(&fake);
    let bytes = vec![b'k'; 40_000];
    let sha = admin_service::sha256_hex(&bytes);
    let held = sha.clone();
    let kept_bytes = bytes.clone();
    fake.with(|s| {
        s.prompt = FakePrompt::Kept {
            bytes: kept_bytes,
            sha256: held,
            save_point: "0004-a.save-point".into(),
        }
    });
    match read(&invoker).await.unwrap() {
        PromptRead::Kept {
            sha256,
            bytes: kept,
            ..
        } => {
            assert_eq!(sha256, sha);
            assert_eq!(kept, bytes);
        }
        other => panic!("not kept: {other:?}"),
    }
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
    let header = |length: u64| admin_service::PromptHeader {
        length,
        sha256: sha.clone(),
        save_point: "0004-a.save-point".into(),
    };
    assert!(header(262_144).judge().is_ok());
    assert!(header(262_145).judge().is_err());
    assert!(header(0).judge().is_err());
}

/// **A prompt's carried length is its JSON string form** (Spec 7.5; the
/// Planner's ruling of 2026-12-05, which WeaverAgent's follow-up to its
/// issue 743 writes into section 8.12): the quotes excluded, a quote, a
/// backslash, a tab, a line feed and a carriage return two bytes each, every
/// other character its UTF-8 bytes, and any other control character
/// (Unicode's `Cc`, U+0000 to U+001F and U+007F to U+009F) refused. The bound of 32,768 is on that length, so a prompt of
/// 16,385 line feeds, 16,385 raw bytes, is past it.
///
/// Perturbations (measured 2026-12-05): count a line feed once, and the
/// browser's line break is 3 bytes in place of 4; admit a control character
/// as one byte, and an escape character is counted; drop U+007F to U+009F
/// from the refused range, and DEL is counted; move the bound one byte, and
/// 32,768 bytes of text are refused.
#[test]
fn a_prompts_carried_length_is_its_json_string_form() {
    use admin_service::{PromptUnfit, carried_length, check_prompt};
    for (text, carried) in [
        ("abc", 3),
        ("a\"b", 4),
        ("a\\b", 4),
        ("\t", 2),
        ("one\ntwo", 8),
        ("one\r\ntwo", 10),
        ("\r\n", 4),
        ("\u{e9}", 2),
        ("\u{20ac}", 3),
        ("\u{1d11e}", 4),
        ("~", 1),
        ("\u{a0}", 2),
        ("/", 1),
        ("\u{20}", 1),
    ] {
        assert_eq!(carried_length(text), Ok(carried), "{text:?}");
    }
    for text in [
        "\u{0}",
        "a\u{1}b",
        "\u{1b}[0m",
        "\u{b}",
        "\u{c}",
        "\u{1f}",
        "\u{7f}",
        "\u{85}",
        "\u{9f}",
    ] {
        assert_eq!(
            carried_length(text),
            Err(PromptUnfit::ControlCharacter),
            "{text:?}"
        );
    }
    assert_eq!(check_prompt(""), Err(PromptUnfit::Empty));
    let past = |carried| Err(PromptUnfit::PastBound { carried });
    assert_eq!(check_prompt(&"a".repeat(32_768)), Ok(32_768));
    assert_eq!(check_prompt(&"a".repeat(32_769)), past(32_769));
    assert_eq!(check_prompt(&"\n".repeat(16_384)), Ok(32_768));
    assert_eq!(check_prompt(&"\n".repeat(16_385)), past(32_770));
    assert_eq!(check_prompt(&"\r\n".repeat(8_192)), Ok(32_768));
    assert_eq!(check_prompt(&"\r\n".repeat(8_193)), past(32_772));
    assert_eq!(
        check_prompt(&format!("{}a", "\"".repeat(16_384))),
        past(32_769)
    );
    assert_eq!(check_prompt(&"\u{20ac}".repeat(10_922)), Ok(32_766));
    assert_eq!(check_prompt(&"\u{20ac}".repeat(10_923)), past(32_769));
    assert_eq!(
        check_prompt(&format!("{}\u{1b}", "a".repeat(40_000))),
        Err(PromptUnfit::ControlCharacter),
        "a control character is named before the length"
    );
}

/// **The root program's refusal of a seed is carried as it stands**, and a
/// seed the service does not grant is `not_granted` (the contract's section
/// 8.12): text that is not UTF-8 is `prompt_refused` naming `encoding`, at
/// exit 1, nothing kept; a service granting the twelve refuses `seed`.
#[tokio::test]
async fn a_seeds_refusals_are_carried() {
    let fake = FakeService::start(&FIFTEEN, "unloaded");
    let (invoker, _) = invoker(&fake);
    let bytes = vec![0xff, 0xfe, b'\n'];
    let sha = admin_service::sha256_hex(&bytes);
    let done = seed(&invoker, &sha, &bytes).await.unwrap();
    assert_eq!(done.exit_code, Some(1), "{done:?}");
    assert_eq!(done.answer.as_ref().unwrap()["kind"], "prompt_refused");
    assert_eq!(done.answer.unwrap()["cause"], "encoding");
    assert_eq!(fake.with(|s| s.prompt.clone()), FakePrompt::None);

    let twelve = FakeService::start(&FIFTEEN[..12], "unloaded");
    let (invoker, _) = self::invoker(&twelve);
    let (bytes, sha) = text("a prompt\n");
    let fault = seed(&invoker, &sha, &bytes).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_GRANTED, "{fault:?}");
    let fault = read(&invoker).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_GRANTED, "{fault:?}");
}

/// **The save points are a read as `show` is** (the contract's section
/// 8.12): answered by `ran` carrying the listing the service holds, started
/// beside a load that stands, never `busy`; and a listing whose connection
/// drops is `unknown` at once, since a read is never listed as standing;
/// one the service stops answering is `unknown` within the line wait.
///
/// Perturbations (measured 2026-12-05): answer a dropped listing by the
/// `run` poll, as a verb's, and it is not `unknown` at once; read a
/// listing's lines with no wait, and the silent one never ends.
#[tokio::test]
async fn the_save_points_are_a_read_as_show_is() {
    let fake = FakeService::start(&FIFTEEN, "unloaded");
    let lines = json!({"kind": "save_points", "lines": [
        line("0001-a.save-point", 1, json!(true)),
        line("0002-b.save-point", 2, json!("its file does not digest to its line")),
    ]});
    let listing = lines.clone();
    fake.with(|s| s.save_points = listing);
    let (invoker, entries) = invoker(&fake);
    let release = Arc::new(Notify::new());
    let mut held = Script::answer(Some("load"), json!({"kind": "loaded"}));
    held.release = Some(release.clone());
    fake.script(held);
    let load = {
        let invoker = invoker.clone();
        tokio::spawn(async move { invoker.run(AGENT, "load", &person()).await })
    };
    let until = tokio::time::Instant::now() + SOON;
    while !fake.with(|s| s.runs.contains(&"start load".to_owned())) {
        assert!(
            tokio::time::Instant::now() < until,
            "the load never started"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let done = listed(&invoker).await.unwrap();
    assert_eq!(done.exit_code, Some(0), "{done:?}");
    assert_eq!(done.answer.unwrap(), lines);
    release.notify_one();
    assert_eq!(load.await.unwrap().unwrap().exit_code, Some(0));

    let mut cut = Script::of(Some("list-save-points"), Act::SavePoints);
    cut.cut = Cut::WhileRunning;
    cut.delay = Duration::from_millis(300);
    fake.script(cut);
    let started = tokio::time::Instant::now();
    let fault = listed(&invoker).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::UNKNOWN, "{fault:?}");
    assert!(
        started.elapsed() < Duration::from_millis(250),
        "unknown at once, not after a poll: {:?}",
        started.elapsed()
    );
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));

    // **A listing is a read, each line within `line_wait`**: a service
    // that stops answering one is left, and the read is unknown within the
    // wait, so admin-con's invocation slot is freed.
    let mut quick = invoker.clone();
    quick.line_wait = Duration::from_millis(200);
    let mut silent = Script::of(Some("list-save-points"), Act::SavePoints);
    silent.delay = Duration::from_secs(5);
    fake.script(silent);
    let started = tokio::time::Instant::now();
    let fault = tokio::time::timeout(SOON, quick.save_points(AGENT, &person()))
        .await
        .expect("the listing ended within the line wait")
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::UNKNOWN, "{fault:?}");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}

/// **A save point is named for the next load** (the contract's section
/// 8.12): `restore_named` is a verb ask by `restore`, its name reaching the
/// service as sent; a listed, loadable save point is named
/// (`restore_named`), one not loadable or not listed is refused
/// `restore_unnamed` at exit 1; a name outside a save point's shape (empty,
/// past 255 bytes, holding a control character) is `not_started` with
/// nothing sent; and one beside a load that stands is `busy`.
///
/// Perturbation (measured 2026-12-05): drop the name's check, and the
/// empty name reaches the service.
#[tokio::test]
async fn a_save_point_is_named_for_the_next_load() {
    let fake = FakeService::start(&FIFTEEN, "unloaded");
    let listing = json!({"kind": "save_points", "lines": [
        line("0001-a.save-point", 1, json!(true)),
        line("0002-b.save-point", 2, json!("its file is missing")),
    ]});
    fake.with(|s| s.save_points = listing);
    let (invoker, entries) = invoker(&fake);
    let done = restore(&invoker, "0001-a.save-point").await.unwrap();
    assert_eq!(done.exit_code, Some(0), "{done:?}");
    assert_eq!(done.answer.unwrap()["kind"], "restore_named");
    for refused in ["0002-b.save-point", "0009-z.save-point"] {
        let done = restore(&invoker, refused).await.unwrap();
        assert_eq!(done.exit_code, Some(1), "{refused}: {done:?}");
        assert_eq!(done.answer.unwrap()["kind"], "restore_unnamed", "{refused}");
    }
    let long = "s".repeat(admin_service::SAVE_POINT_BOUND + 1);
    for shapeless in ["", long.as_str(), "a\nb"] {
        let fault = restore(&invoker, shapeless).await.unwrap_err();
        assert_eq!(
            fault.kind,
            VerbFault::NOT_STARTED,
            "{shapeless:?}: {fault:?}"
        );
    }
    assert_eq!(
        fake.with(|s| s.restores.clone()),
        vec![
            "0001-a.save-point",
            "0002-b.save-point",
            "0009-z.save-point"
        ]
    );
    let ran: Vec<String> = fake.with(|s| s.ran.iter().map(|(v, _)| v.clone()).collect());
    assert_eq!(ran, vec!["restore", "restore", "restore"]);

    let release = Arc::new(Notify::new());
    let mut held = Script::answer(Some("load"), json!({"kind": "loaded"}));
    held.release = Some(release.clone());
    fake.script(held);
    let load = {
        let invoker = invoker.clone();
        tokio::spawn(async move { invoker.run(AGENT, "load", &person()).await })
    };
    let until = tokio::time::Instant::now() + SOON;
    while !fake.with(|s| s.runs.contains(&"start load".to_owned())) {
        assert!(
            tokio::time::Instant::now() < until,
            "the load never started"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let fault = restore(&invoker, "0001-a.save-point").await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::BUSY, "{fault:?}");
    release.notify_one();
    assert_eq!(load.await.unwrap().unwrap().exit_code, Some(0));
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **A version 3 service is sent no ask of version 4** (Spec 7.4): the
/// invoker opens at 4, is refused, and opens at 3; each of the four asks is
/// then `not_started` naming the version, and nothing of them reaches the
/// service.
///
/// Perturbation (measured 2026-12-05): drop `Sent::needs`'s arm for the
/// prompt, and the seed's line reaches the version 3 service, which refuses
/// it `ask_unknown`.
#[tokio::test]
async fn a_version_3_service_is_sent_no_ask_of_version_4() {
    let fake = FakeService::start(&FIFTEEN, "unloaded");
    fake.with(|s| s.speaks = 3);
    let (invoker, entries) = invoker(&fake);
    let (bytes, sha) = text("a prompt\n");
    let faults = [
        seed(&invoker, &sha, &bytes).await.unwrap_err(),
        read(&invoker).await.unwrap_err(),
        listed(&invoker).await.unwrap_err(),
        restore(&invoker, "0001-a.save-point").await.unwrap_err(),
    ];
    for fault in &faults {
        assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
        assert!(fault.message.contains("speaks version 3"), "{fault:?}");
    }
    assert_eq!(invoker.version(), Some(3));
    assert!(fake.with(|s| s.prompts.is_empty() && s.restores.is_empty()));
    assert!(fake.with(|s| s.ran.is_empty()), "nothing ran");
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **A refusal by the service before a start is carried by its word** for
/// the asks of version 4 as for every verb: a scripted `grant_unread` on
/// the listing and on a restore is `not_started`.
#[tokio::test]
async fn a_refusal_before_a_start_is_carried() {
    let fake = FakeService::start(&FIFTEEN, "unloaded");
    let (invoker, _) = invoker(&fake);
    for verb in ["list-save-points", "restore"] {
        fake.script(Script::of(
            Some(verb),
            Act::Refuse(Refused::new(word::GRANT_UNREAD, "the read failed")),
        ));
    }
    let fault = listed(&invoker).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    let fault = restore(&invoker, "0001-a.save-point").await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
}
