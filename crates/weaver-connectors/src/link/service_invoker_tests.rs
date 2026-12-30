//! conforms: web-a-verb-asks-the-service-and-reads-its-run-after-a-drop
//! conforms: web-the-loop-goes-in-and-out-at-version-2
//! conforms: web-a-runs-time-is-shown-at-version-7
//!
//! admin-con's invoker against the fake weaver-admin service
//! (`fake_service`, written from `weaver-admin-operator-contract` section
//! 8.10): every word that can answer a verb or the grants, each row of the
//! drop table, and, against the real listener, the invocation slot and the
//! orderly stop. No agent is reached and no program is run.

use super::admin_con::Invoker;
use super::admin_service::{Purpose, Refused, word};
use super::entries::Entries;
use super::fake_service::{Act, Cut, FakeService, Grants, Script};
use super::frames::{Principal, VerbFault, VerbOutcome};
use super::schema_lay::SchemaLay;
use super::service_invoker::ServiceInvoker;
use super::service_invoker_rig::*;
use super::tests::SOON;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

/// The kinds of the connector failure entries raised so far.
fn kinds(entries: &Entries) -> Vec<String> {
    entries
        .pending()
        .into_iter()
        .filter_map(|(_, e)| e["kind"].as_str().map(str::to_owned))
        .collect()
}

async fn run(invoker: &ServiceInvoker, verb: &str) -> Result<VerbOutcome, VerbFault> {
    tokio::time::timeout(SOON, invoker.run(AGENT, verb, &person()))
        .await
        .expect("the verb was answered in time")
}

/// **Every word that can answer a verb's control connection, read as the
/// brief's table places it**: the six of the opening and the eight of the
/// verb's own, each with its kind and its entry or none.
///
/// Perturbation (measured 2026-11-27): read the service's `busy` as
/// `fault`, and the `busy` row is red.
#[tokio::test]
async fn every_word_at_a_verb_is_placed() {
    // (word, the kind admin-con answers, an entry raised)
    let opening = [
        (word::OPENING_MALFORMED, VerbFault::NOT_STARTED, true),
        (word::OPENING_LATE, VerbFault::NOT_STARTED, false),
        (word::VERSION_UNKNOWN, VerbFault::NOT_STARTED, true),
        (word::PURPOSE_UNKNOWN, VerbFault::NOT_STARTED, true),
        (word::NAME_REFUSED, VerbFault::NOT_STARTED, true),
        (word::FULL, VerbFault::NOT_STARTED, false),
    ];
    let mut placed = 0;
    for (w, kind, entry) in opening {
        let fake = FakeService::start(&["load"], "idle");
        fake.refuse(Some(Purpose::Control), w);
        let (invoker, entries) = invoker(&fake, SOON);
        let fault = run(&invoker, "load").await.unwrap_err();
        assert_eq!(fault.kind, kind, "{w}");
        assert!(fault.message.contains(w), "{w}: {}", fault.message);
        assert_eq!(
            kinds(&entries),
            if entry {
                vec![format!("service_{w}")]
            } else {
                vec![]
            },
            "{w}"
        );
        assert!(fake.with(|s| s.ran.is_empty()), "{w}: nothing ran");
        placed += 1;
    }
    let asked = [
        (word::ASK_UNKNOWN, VerbFault::NOT_STARTED, true),
        (word::ASK_MALFORMED, VerbFault::NOT_STARTED, true),
        (word::ASK_OUTSTANDING, VerbFault::NOT_STARTED, true),
        (word::VERB_UNKNOWN, VerbFault::NOT_STARTED, true),
        (word::NOT_GRANTED, VerbFault::NOT_GRANTED, false),
        (word::GRANT_UNREAD, VerbFault::NOT_STARTED, false),
        (word::BUSY, VerbFault::BUSY, false),
        (word::NOT_STARTED, VerbFault::NOT_STARTED, false),
    ];
    for (w, kind, entry) in asked {
        let fake = FakeService::start(&["load"], "idle");
        let mut refusal = Refused::new(w, format!("the fake refuses {w}"));
        if w == word::BUSY {
            refusal.run = Some("0123456789abcdef".into());
        }
        fake.script(Script::of(Some("load"), Act::Refuse(refusal)));
        let (invoker, entries) = invoker(&fake, SOON);
        let fault = run(&invoker, "load").await.unwrap_err();
        assert_eq!(fault.kind, kind, "{w}");
        match w {
            word::BUSY => assert!(
                fault.message.contains("0123456789abcdef"),
                "{}",
                fault.message
            ),
            word::NOT_GRANTED | word::ASK_OUTSTANDING => {}
            _ => assert!(fault.message.contains(w), "{w}: {}", fault.message),
        }
        assert_eq!(
            kinds(&entries),
            if entry {
                vec![format!("service_{w}")]
            } else {
                vec![]
            },
            "{w}"
        );
        assert!(fake.with(|s| s.ran.is_empty()), "{w}: nothing ran");
        placed += 1;
    }
    assert_eq!(placed, 14, "the six of the opening and the eight of a verb");
}

/// **The service's own judgments reach the same places**: a verb outside
/// the eight is `verb_unknown`, a grant read again at the verb is
/// `not_granted`, a run standing is `busy` naming it, and a start that
/// fails is `not_started`, none with an entry but the first.
#[tokio::test]
async fn the_services_own_judgments_are_read() {
    let fake = FakeService::start(&["load", "validate"], "idle");
    let (invoker, entries) = invoker(&fake, SOON);
    let fault = run(&invoker, "dance").await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED);
    assert_eq!(kinds(&entries), ["service_verb_unknown"]);
    fake.with(|s| s.granted = Some(vec!["validate".into()]));
    assert_eq!(
        run(&invoker, "load").await.unwrap_err().kind,
        VerbFault::NOT_GRANTED
    );
    fake.with(|s| s.granted = None);
    let release = Arc::new(Notify::new());
    let mut held = Script::answer(Some("validate"), json!({"kind": "valid"}));
    held.release = Some(release.clone());
    fake.script(held);
    let first = {
        let invoker = invoker.clone();
        tokio::spawn(async move { invoker.run(AGENT, "validate", &person()).await })
    };
    while fake.with(|s| s.ran.is_empty()) {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let busy = run(&invoker, "load").await.unwrap_err();
    assert_eq!(busy.kind, VerbFault::BUSY);
    release.notify_one();
    assert_eq!(
        first.await.unwrap().unwrap().answer,
        Some(json!({"kind": "valid"}))
    );
    fake.script(Script::of(Some("load"), Act::StartFails));
    assert_eq!(
        run(&invoker, "load").await.unwrap_err().kind,
        VerbFault::NOT_STARTED
    );
    assert_eq!(
        kinds(&entries),
        ["service_verb_unknown"],
        "one entry, for the defect"
    );
}

/// **A verb's final lines**: `ran` is the outcome, its exit code and
/// object and standard error carried; `fault` is admin-con's `fault`; the
/// principal reaches the service's record.
#[tokio::test]
async fn a_final_line_is_the_answer() {
    let fake = FakeService::start(&["load", "unload"], "idle");
    fake.script(Script::of(
        Some("load"),
        Act::Answer {
            exit_code: 1,
            answer: json!({"kind": "refused", "refusal": "busy"}),
            stderr: "why".into(),
            stderr_cut: true,
        },
    ));
    fake.script(Script::of(Some("unload"), Act::Fault("signal 9".into())));
    let (invoker, entries) = invoker(&fake, SOON);
    let ran = run(&invoker, "load").await.unwrap();
    assert_eq!(
        (
            ran.verb.as_str(),
            ran.agent.as_str(),
            ran.exit_code,
            ran.stderr.as_deref()
        ),
        ("load", AGENT, Some(1), Some("why"))
    );
    assert_eq!(
        ran.answer,
        Some(json!({"kind": "refused", "refusal": "busy"}))
    );
    let fault = run(&invoker, "unload").await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::FAULT);
    assert!(fault.message.contains("signal 9"), "{}", fault.message);
    assert_eq!(
        fake.with(|s| s.ran.clone()),
        [
            ("load".to_owned(), person()),
            ("unload".to_owned(), person())
        ]
    );
    assert!(kinds(&entries).is_empty());
}

/// **The grants**: the list the service names, among the eight; every
/// refusal, of the opening or of the ask, an error naming its word.
///
/// Perturbation (measured 2026-11-27): answer the eight verbs whatever the
/// service names, and a verb it does not grant is declared.
#[tokio::test]
async fn the_grants_are_the_services_list_and_every_refusal_names_its_word() {
    let fake = FakeService::start(&["show", "load", "fly"], "idle");
    let (invoker, _) = invoker(&fake, SOON);
    assert_eq!(invoker.grants().await.unwrap(), ["show", "load"]);
    fake.with(|s| s.grants = Grants::Unread);
    let e = invoker.grants().await.unwrap_err().to_string();
    assert!(e.contains(word::GRANTS_UNREAD), "{e}");
    for w in word::OPENING {
        fake.refuse(Some(Purpose::Control), w);
        let e = invoker.grants().await.unwrap_err().to_string();
        assert!(e.contains(w), "{e}");
    }
}

/// **Dropped with its run standing, read until it ends** (the drop table's
/// first two rows): the connection closes after `started`, the run stands
/// and the invocation polls on, and once it ends its final line is the
/// answer.
#[tokio::test]
async fn a_drop_while_running_is_answered_once_its_run_ends() {
    let fake = FakeService::start(&["load"], "idle");
    let release = Arc::new(Notify::new());
    let mut script = Script::answer(Some("load"), json!({"kind": "loaded"}));
    script.release = Some(release.clone());
    script.cut = Cut::WhileRunning;
    fake.script(script);
    let (invoker, entries) = invoker(&fake, SOON);
    let running = {
        let invoker = invoker.clone();
        tokio::spawn(async move { invoker.run(AGENT, "load", &person()).await })
    };
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(!running.is_finished(), "a standing run is polled on");
    release.notify_one();
    let ran = tokio::time::timeout(SOON, running)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(ran.answer, Some(json!({"kind": "loaded"})));
    assert!(kinds(&entries).is_empty());
}

/// **A read that faults says its time as a verb's fault does** (version
/// 7): `read-loop` and `read-prompt` ending in a `fault` say how long they
/// ran before the read's own words; a service of version 6 names no time,
/// and the read's words stand alone.
///
/// Perturbation (measured 2026-12-12): say a read's fault without its time,
/// and the version 7 message lacks it.
#[tokio::test]
async fn a_reads_fault_says_its_time_at_7_and_none_at_6() {
    for speaks in [7, 6] {
        for verb in ["read-loop", "read-prompt"] {
            let fake = FakeService::start(&["read-loop", "read-prompt"], "idle");
            fake.with(|s| {
                s.speaks = speaks;
                s.fails = Some(verb.to_owned());
            });
            let (invoker, _) = invoker(&fake, SOON);
            let fault = if verb == "read-loop" {
                read_back(&invoker).await.unwrap_err()
            } else {
                tokio::time::timeout(SOON, invoker.read_prompt(AGENT, &Principal::Server))
                    .await
                    .expect("the read was answered in time")
                    .unwrap_err()
            };
            assert_eq!(fault.kind, VerbFault::FAULT, "{speaks} {verb}: {fault:?}");
            let timed = fault.message.starts_with(&format!("{verb} ran "))
                && fault
                    .message
                    .contains(" s and ended with no answer to read: ");
            let bare = fault
                .message
                .starts_with(&format!("{verb} ended with no answer to read: "));
            assert!(
                if speaks == 7 { timed } else { bare },
                "{speaks} {verb}: {}",
                fault.message
            );
        }
    }
}

/// **A held run's time starts when its root program does** (version 7):
/// a run held before its start names, on its final line, the same
/// `started_ms` its standing entry named once started, and an `elapsed_ms`
/// that counts none of the hold.
///
/// Perturbation (measured 2026-12-12): read the fake's clocks at the
/// admission, before the hold, and the two starts differ.
#[tokio::test]
async fn a_held_runs_time_starts_with_its_root_program() {
    let fake = FakeService::start(&["load"], "idle");
    let start = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let mut script = Script::answer(Some("load"), json!({"kind": "loaded"}));
    script.hold_start = Some(start.clone());
    script.release = Some(release.clone());
    fake.script(script);
    let (invoker, _) = invoker(&fake, SOON);
    let running = {
        let invoker = invoker.clone();
        tokio::spawn(async move { invoker.run(AGENT, "load", &person()).await })
    };
    // **The run stands before it is held**: waited for under the bound, so
    // an admission slower than the hold is not read as an empty list.
    tokio::time::timeout(SOON, async {
        while fake.with(|s| s.held.first().map(|h| h.started_ms)) != Some(None) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the run stood unstarted");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        fake.with(|s| s.held.first().map(|h| h.started_ms)),
        Some(None),
        "held before its start, the run stands unstarted"
    );
    start.notify_one();
    let standing = tokio::time::timeout(SOON, async {
        loop {
            if let Some(Some(at)) = fake.with(|s| s.held.first().map(|h| h.started_ms)) {
                return at;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the run started");
    release.notify_one();
    let ran = tokio::time::timeout(SOON, running)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let after = u64::try_from(chrono::Utc::now().timestamp_millis()).unwrap();
    let took = ran.took.expect("the run's time at version 7");
    assert_eq!(took.started_ms, standing, "{took:?}");
    assert!(
        took.elapsed_ms <= after - took.started_ms + 5,
        "the hold is not counted: {took:?}, {after}"
    );
}

/// **Dropped while its run stands unstarted, no id held**: the run stands
/// from its grant with `started_ms` null, is read by its verb, and is
/// answered when it ends; a `fault` it ends in is admin-con's `fault`.
#[tokio::test]
async fn a_drop_before_started_reads_the_run_by_its_verb() {
    let fake = FakeService::start(&["load"], "idle");
    let start = Arc::new(Notify::new());
    let mut script = Script::of(Some("load"), Act::Fault("ended by a signal".into()));
    script.hold_start = Some(start.clone());
    script.cut = Cut::Unstarted;
    fake.script(script);
    let (invoker, _) = invoker(&fake, SOON);
    let running = {
        let invoker = invoker.clone();
        tokio::spawn(async move { invoker.run(AGENT, "load", &person()).await })
    };
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !running.is_finished(),
        "an unstarted standing run is polled on"
    );
    start.notify_one();
    let fault = tokio::time::timeout(SOON, running)
        .await
        .unwrap()
        .unwrap()
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::FAULT);
}

/// A schema file judged at version 1 from a file, as admin-con judges one.
fn judged(bytes: &[u8]) -> SchemaLay {
    let sha256 = super::admin_service::sha256_hex(bytes);
    SchemaLay::judged(sha256, 1, "file".to_owned(), bytes.to_vec()).unwrap()
}

/// **A schema that breaks a rule cannot be handed to an invoker at all**
/// (toddwbucy/WeaverWeb#571; the contract's section 8.16): there is no
/// [`SchemaLay`] of bytes another digest names, of a file outside the
/// grammar, or under a version or an origin outside their rules, and one
/// that was judged holds what was judged.
///
/// Perturbations: drop the digest check, or the grammar's.
#[test]
fn no_schema_reaches_an_invoker_unjudged() {
    let schema = weaver_link::examples::SCHEMA_EXAMPLE;
    let sha = |b: &[u8]| super::admin_service::sha256_hex(b);
    let judge = |sha256: String, version: u64, origin: &str, bytes: &[u8]| {
        SchemaLay::judged(sha256, version, origin.to_owned(), bytes.to_vec())
    };
    let why = judge(sha(b"another"), 3, "file", schema).unwrap_err();
    assert_eq!(why, "its bytes are not the digest it names");
    let bad = b"not a schema";
    let why = judge(sha(bad), 3, "file", bad).unwrap_err();
    assert!(why.starts_with("the schema file is refused"), "{why}");
    assert!(judge(sha(schema), 0, "file", schema).is_err());
    assert!(judge(sha(schema), 3, "a\tb", schema).is_err());
    let lay = judge(sha(schema), 3, "file", schema).unwrap();
    assert_eq!(
        (lay.sha256(), lay.version(), lay.origin(), lay.bytes()),
        (sha(schema).as_str(), 3, "file", schema)
    );
}

/// **The invoker's own check stops a state before a byte is written** (Spec
/// 7.9; the contract's section 8.16), whatever admin-con's intake let
/// through: one whose bytes are not its digest and a frame outside the
/// seed's grammar are each `not_started`, "was not asked", and the service
/// runs nothing. A service of version 7 is sent neither a state nor a
/// schema, `not_started` naming the version.
///
/// Perturbations (measured 2026-12-15): drop `install_state`'s seed check,
/// and the frame reaches the service; drop both `Sent::needs` arms of
/// version 8, and a version 7 service is asked.
#[tokio::test]
async fn the_invokers_own_checks_stop_a_state_before_sending() {
    let schema = weaver_link::examples::SCHEMA_EXAMPLE;
    let state = weaver_link::examples::EXAMPLE_FRAME.as_bytes();
    let fake = FakeService::start(&["lay-schema", "install-state"], "unloaded");
    fake.with(|s| s.speaks = 8);
    let (at8, _) = invoker(&fake, SOON);
    at8.grants().await.unwrap();
    assert_eq!(at8.version(), Some(8));
    let sha = |b: &[u8]| super::admin_service::sha256_hex(b);
    let not_asked = |done: Result<VerbOutcome, VerbFault>, says: &str| {
        let fault = done.unwrap_err();
        assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
        assert!(fault.message.contains(says), "{fault:?}");
    };
    let install = |sha256: String, bytes: &'static [u8]| {
        let invoker = at8.clone();
        async move {
            tokio::time::timeout(
                SOON,
                invoker.install_state(AGENT, &sha256, bytes, &person()),
            )
            .await
            .unwrap()
        }
    };
    not_asked(install(sha(b"another"), state).await, "was not asked");
    not_asked(install(sha(b"{}"), b"{}").await, "was not asked");
    assert!(
        fake.with(|s| s.lays.is_empty() && s.seeds.is_empty() && s.runs.is_empty()),
        "the service ran nothing"
    );

    let fake = FakeService::start(&["lay-schema", "install-state"], "unloaded");
    fake.with(|s| s.speaks = 7);
    let (invoker, _) = invoker(&fake, SOON);
    invoker.grants().await.unwrap();
    assert_eq!(invoker.version(), Some(7));
    let lay = tokio::time::timeout(SOON, invoker.lay_schema(AGENT, &judged(schema), &person()))
        .await
        .unwrap();
    not_asked(lay, "speaks version 7");
    let install = tokio::time::timeout(
        SOON,
        invoker.install_state(AGENT, &sha(state), state, &person()),
    )
    .await
    .unwrap();
    not_asked(install, "speaks version 7");
    assert!(
        fake.with(|s| s.lays.is_empty() && s.seeds.is_empty() && s.runs.is_empty()),
        "a version 7 service is asked neither"
    );
}

/// **A prompt's install refused on a line the hello did not judge** (Spec
/// 7.9): the grants read at 7, so the hello stated no `move`; the service
/// restarted at 8, where the prompt runs on `install-state`, which it
/// grants. The install is `not_started`, naming the next hello, and nothing
/// runs. Asked as by a hello that stated `move`, it runs.
///
/// Perturbation (measured 2026-12-15): drop the check of the hello's
/// judgment in `ask_verb`, and the prompt runs on `install-state`.
#[tokio::test]
async fn a_prompt_install_runs_on_no_line_the_hello_did_not_judge() {
    let fake = FakeService::start(&["seed", "install-state"], "unloaded");
    fake.with(|s| s.speaks = 7);
    let (invoker, _) = invoker(&fake, SOON);
    invoker.grants().await.unwrap();
    assert_eq!(invoker.version(), Some(7));
    fake.with(|s| s.speaks = 8);
    fake.restart();
    let bytes = b"a prompt\n".to_vec();
    let sha = super::admin_service::sha256_hex(&bytes);
    let fault = tokio::time::timeout(
        SOON,
        invoker.install_prompt(AGENT, &sha, &bytes, false, &person()),
    )
    .await
    .unwrap()
    .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fault.message.contains("next hello"), "{fault:?}");
    assert!(fake.with(|s| s.prompts.is_empty() && s.runs.is_empty()));
    let done = tokio::time::timeout(
        SOON,
        invoker.install_prompt(AGENT, &sha, &bytes, true, &person()),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(done.exit_code, Some(0), "{done:?}");
    assert!(
        fake.with(|s| s.runs.contains(&"start install-state".to_owned())),
        "{:?}",
        fake.with(|s| s.runs.clone())
    );
}

/// **A prompt's install dropped is read by the line its own connection
/// ran it on** (the contract's section 8.16): the grants read at 8, the
/// service restarted at 7, where the prompt runs on `seed`; the install's
/// connection opens at 7, its run stands unstarted under `seed` when the
/// connection drops, and the run is read by that line and answered when it
/// ends, not taken as never run.
///
/// Perturbation (measured 2026-12-15): read the drop by the line the grants'
/// version names, and the run under `seed` is not the install's, which is
/// answered `not_started` at once.
#[tokio::test]
async fn a_dropped_prompt_install_is_read_by_its_connections_line() {
    let fake = FakeService::start(&["seed", "install-state"], "idle");
    fake.with(|s| s.speaks = 8);
    let (invoker, _) = invoker(&fake, SOON);
    assert_eq!(invoker.grants().await.unwrap(), ["seed", "install-state"]);
    assert_eq!(invoker.version(), Some(8));
    fake.with(|s| s.speaks = 7);
    fake.restart();
    let bytes = b"a prompt\n".to_vec();
    let sha = super::admin_service::sha256_hex(&bytes);
    let start = Arc::new(Notify::new());
    let mut script = Script::of(
        Some("seed"),
        Act::Seed {
            bytes: bytes.clone(),
            sha256: sha.clone(),
        },
    );
    script.hold_start = Some(start.clone());
    script.cut = Cut::Unstarted;
    fake.script(script);
    let running = {
        let invoker = invoker.clone();
        tokio::spawn(async move {
            invoker
                .install_prompt(AGENT, &sha, &bytes, true, &person())
                .await
        })
    };
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !running.is_finished(),
        "the run under seed is the install's, polled on"
    );
    start.notify_one();
    let done = tokio::time::timeout(SOON, running)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(done.exit_code, Some(0), "{done:?}");
    assert_eq!(done.verb, "seed");
}

/// **Nothing of its own after a drop, and the last run ended set aside**
/// (the drop table's third row): an earlier `load` ended and is the
/// service's last ended; a second `load` whose connection drops with
/// nothing standing reads that run as not its own, by the baseline its own
/// connection read, and answers `not_started`.
#[tokio::test]
async fn a_drop_with_nothing_of_its_own_is_not_started() {
    let fake = FakeService::start(&["load"], "idle");
    let (invoker, entries) = invoker(&fake, SOON);
    assert!(run(&invoker, "load").await.is_ok());
    fake.script(Script::of(
        Some("load"),
        Act::Refuse(Refused::new(word::ASK_OUTSTANDING, "as if an ask stood")),
    ));
    let fault = run(&invoker, "load").await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{}", fault.message);
    assert_eq!(kinds(&entries), ["service_ask_outstanding"]);
}

/// **Another `instance` after a drop is `unknown`** (the fourth row): the
/// service restarted while the run went on, so what came of it is the next
/// `show`'s to say.
///
/// Perturbation (measured 2026-11-27): read another `instance` as "did not
/// run", and the verb answers `not_started`.
#[tokio::test]
async fn a_restart_after_a_drop_is_unknown() {
    let fake = FakeService::start(&["load"], "idle");
    let release = Arc::new(Notify::new());
    let mut script = Script::answer(Some("load"), json!({"kind": "loaded"}));
    script.release = Some(release.clone());
    script.cut = Cut::WhileRunning;
    fake.script(script);
    let (invoker, _) = invoker(&fake, SOON);
    let running = {
        let invoker = invoker.clone();
        tokio::spawn(async move { invoker.run(AGENT, "load", &person()).await })
    };
    while fake.with(|s| s.ran.is_empty()) {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    // Polled standing at least once, then the service restarts.
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!running.is_finished());
    fake.restart();
    let fault = tokio::time::timeout(SOON, running)
        .await
        .unwrap()
        .unwrap()
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::UNKNOWN, "{}", fault.message);
    release.notify_one();
}

/// **No socket answering for the verb's bound after a drop is `unknown`**
/// (the fifth row), and the invocation ends, so admin-con's slot is freed
/// while the run may still stand: the service's own machine guards it,
/// refusing the next verb `busy` while it stands. Once it has ended, a
/// later `load` that drops before its grant is read takes nothing of that
/// end as its own.
///
/// Perturbation (measured 2026-11-27): read a drop with no id held by the
/// verb alone, the baseline set aside, and the later `load` answers the
/// earlier run's outcome.
#[tokio::test]
async fn no_socket_for_the_bound_after_a_drop_is_unknown() {
    let fake = FakeService::start(&["load"], "idle");
    let release = Arc::new(Notify::new());
    let mut script = Script::answer(Some("load"), json!({"kind": "loaded"}));
    script.release = Some(release.clone());
    script.cut = Cut::WhileRunning;
    fake.script(script);
    let (invoker, _) = invoker(&fake, Duration::from_millis(600));
    let running = {
        let invoker = invoker.clone();
        tokio::spawn(async move { invoker.run(AGENT, "load", &person()).await })
    };
    while fake.with(|s| s.ran.is_empty()) {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let away = fake.socket.with_extension("away");
    std::fs::rename(&fake.socket, &away).unwrap();
    let fault = tokio::time::timeout(SOON, running)
        .await
        .unwrap()
        .unwrap()
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::UNKNOWN, "{}", fault.message);
    assert!(fault.message.contains("no socket"), "{}", fault.message);
    std::fs::rename(&away, &fake.socket).unwrap();
    then_a_later_drop_takes_nothing_of_its_end(&fake, &invoker, &release).await;
}

/// After an exit that left a `load` standing: the next `load` is `busy`
/// while it stands; once it ends, a `load` whose connection closes before
/// its grant is read is `not_started`, not that end.
async fn then_a_later_drop_takes_nothing_of_its_end(
    fake: &FakeService,
    invoker: &ServiceInvoker,
    release: &Notify,
) {
    let busy = run(invoker, "load").await.unwrap_err();
    assert_eq!(busy.kind, VerbFault::BUSY, "{}", busy.message);
    release.notify_one();
    while !fake.with(|s| s.runs.contains(&"end load".to_owned())) {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    fake.script(Script::of(Some("load"), Act::Vanish));
    let fault = run(invoker, "load").await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{}", fault.message);
}

/// **A drop with no run id held, after a `show`, reads an earlier run's end
/// as not its own** (section 8.4, the third reading): a `load` ends, a
/// `show` runs, which is never kept as ended, and a `load` whose connection
/// closes before its grant is read answers `not_started`; so does one asked
/// by a connector that starts with the service already holding an end.
///
/// Perturbation (measured 2026-11-27): set the baseline aside, and each
/// later `load` answers the first one's outcome.
#[tokio::test]
async fn a_drop_after_a_show_or_a_fresh_start_takes_no_earlier_end_as_its_own() {
    let fake = FakeService::start(&["show", "load"], "idle");
    let (invoker, _) = invoker(&fake, SOON);
    assert!(run(&invoker, "load").await.is_ok());
    assert!(run(&invoker, "show").await.is_ok());
    fake.script(Script::of(Some("load"), Act::Vanish));
    let fault = run(&invoker, "load").await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{}", fault.message);
    let (fresh, _) = self::invoker(&fake, SOON);
    fake.script(Script::of(Some("load"), Act::Vanish));
    let fault = run(&fresh, "load").await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{}", fault.message);
    assert_eq!(
        fake.with(|s| s.runs.clone()),
        ["start load", "end load", "start show", "end show"]
    );
}

/// **A drop is `unknown` where another run has ended since** (#989): the
/// service keeps its last end alone, so a `load` that ran and ended before a
/// `validate` is named nowhere. With its run's id held and with none alike.
///
/// Perturbations: answer `not_started` where the id is held; answer it where
/// the last end is not the baseline's.
#[tokio::test]
async fn a_drop_with_another_end_since_is_unknown() {
    for cut in [Cut::WhileRunning, Cut::BeforeStarted] {
        let fake = Arc::new(FakeService::start(&["load", "validate"], "idle"));
        let (mut slow, _) = invoker(&fake, SOON);
        slow.poll = Duration::from_millis(700);
        let (other, _) = invoker(&fake, SOON);
        let release = Arc::new(Notify::new());
        let mut script = Script::answer(Some("load"), json!({"kind": "loaded"}));
        script.release = Some(release.clone());
        script.cut = cut;
        // The first poll is put off, so no poll sees the run stand.
        let late = fake.clone();
        script.after = Some(Box::new(move || {
            late.refuse(Some(Purpose::Control), word::OPENING_LATE)
        }));
        fake.script(script);
        let running = tokio::spawn(async move { slow.run(AGENT, "load", &person()).await });
        while fake.with(|s| s.refuse.is_none()) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
        release.notify_one();
        while !fake.with(|s| s.runs.contains(&"end load".to_owned())) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        fake.with(|s| s.refuse = None);
        assert!(run(&other, "validate").await.is_ok());
        let fault = tokio::time::timeout(SOON, running)
            .await
            .unwrap()
            .unwrap()
            .unwrap_err();
        assert_eq!(fault.kind, VerbFault::UNKNOWN, "{}", fault.message);
    }
}

/// **A `show` that the service stops answering ends at its line's bound**
/// (#989), so admin-con's one invocation slot is freed. Perturbation: read a
/// `show`'s lines unbounded.
#[tokio::test]
async fn a_show_the_service_stops_answering_is_unknown_at_its_bound() {
    let fake = FakeService::start(&["show"], "idle");
    let mut script = Script::of(Some("show"), Act::State);
    script.release = Some(Arc::new(Notify::new()));
    fake.script(script);
    let (mut invoker, _) = invoker(&fake, SOON);
    invoker.line_wait = Duration::from_millis(300);
    let fault = tokio::time::timeout(SOON, run(&invoker, "show"))
        .await
        .expect("the show ended at its line's bound")
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::UNKNOWN, "{fault:?}");
}

/// **A dropped `show` whose `started` arrived is `unknown`**, never
/// `not_started`: a `show` is never standing nor kept as ended, so no `run`
/// answer can say, and the held id proves it started.
///
/// Perturbation (measured 2026-11-27): send a dropped `show` to the drop
/// table, and it answers `not_started`.
#[tokio::test]
async fn a_dropped_show_is_unknown() {
    let fake = FakeService::start(&["show"], "idle");
    let mut script = Script::of(Some("show"), Act::State);
    script.cut = Cut::WhileRunning;
    fake.script(script);
    let (invoker, _) = invoker(&fake, SOON);
    let fault = run(&invoker, "show").await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::UNKNOWN, "{}", fault.message);
}

/// **A refusal after `started`, or one by a word no verb's refusal holds,
/// goes to the drop table**, since the run may stand: each is answered by
/// the run's end, with its entry.
///
/// Perturbations (measured 2026-11-27): drop the guard on the held id, and
/// the refusal after `started` answers `busy`; read every word but
/// `ask_outstanding` as a refusal before the start, and the later word
/// answers `not_started`.
#[tokio::test]
async fn a_refusal_after_started_or_by_an_unknown_word_reads_the_run() {
    let fake = FakeService::start(&["load"], "idle");
    let (invoker, entries) = invoker(&fake, SOON);
    fake.script(Script::of(
        Some("load"),
        Act::RefuseAfterStart(Refused::new(word::BUSY, "after the start")),
    ));
    let after = run(&invoker, "load").await;
    assert!(after.is_ok(), "{after:?}");
    fake.script(Script::of(
        Some("load"),
        Act::RefuseTaken(Refused::new("a_later_word", "after taking the run")),
    ));
    let later = run(&invoker, "load").await;
    assert!(later.is_ok(), "{later:?}");
    assert_eq!(kinds(&entries), ["service_busy", "service_a_later_word"]);
    assert_eq!(
        fake.with(|s| s.runs.clone()),
        ["start load", "end load", "start load", "end load"]
    );
}

/// **A word that ends a poll is `unknown`, with its entry**, and a word
/// that may pass waits for the next poll. The invocation ends, so the slot
/// is freed while the run may stand, as after no socket.
#[tokio::test]
async fn a_poll_refused_for_good_is_unknown_and_a_passing_word_waits() {
    let fake = FakeService::start(&["load"], "idle");
    let release = Arc::new(Notify::new());
    let mut script = Script::answer(Some("load"), json!({"kind": "loaded"}));
    script.release = Some(release.clone());
    script.cut = Cut::WhileRunning;
    fake.script(script);
    let (invoker, entries) = invoker(&fake, SOON);
    let running = {
        let invoker = invoker.clone();
        tokio::spawn(async move { invoker.run(AGENT, "load", &person()).await })
    };
    while fake.with(|s| s.ran.is_empty()) {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    fake.refuse(Some(Purpose::Control), word::OPENING_LATE);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!running.is_finished(), "a passing word waits");
    fake.refuse(Some(Purpose::Control), word::NAME_REFUSED);
    let fault = tokio::time::timeout(SOON, running)
        .await
        .unwrap()
        .unwrap()
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::UNKNOWN);
    assert_eq!(kinds(&entries), ["service_name_refused"]);
    fake.with(|s| s.refuse = None);
    then_a_later_drop_takes_nothing_of_its_end(&fake, &invoker, &release).await;
}

// **Version 2: the loop in and out** (Spec 7.4; the loop's carry, child 2).

/// The ten lines a version 2 service may grant, in the grants' order.
const TEN: [&str; 10] = [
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
];

/// A wire file, and its digest.
fn wire(text: &str) -> (Vec<u8>, String) {
    let bytes = text.as_bytes().to_vec();
    let sha = super::admin_service::sha256_hex(&bytes);
    (bytes, sha)
}

async fn read_back(
    invoker: &ServiceInvoker,
) -> Result<super::service_invoker::LoopRead, VerbFault> {
    tokio::time::timeout(SOON, invoker.read_loop(AGENT, &person()))
        .await
        .expect("the read was answered in time")
}

/// **A final line at version 7 carries the run's time** (the operator
/// contract's version 7, WeaverAgent's #771): a `ran`'s `started_ms` and
/// `elapsed_ms` come through as the outcome's `took`, beside the answer and
/// never in it, and a `fault`'s are said in its message; a service of
/// version 6, opened at 6, names neither, and nothing is said.
///
/// Perturbation (measured 2026-12-12): drop the time from `ran`'s outcome
/// in `ServiceInvoker::ended`, and the `took` is missing.
#[tokio::test]
async fn a_final_line_at_7_carries_the_runs_time_and_at_6_none() {
    for speaks in [7, 6] {
        let fake = FakeService::start(&["load", "unload"], "idle");
        fake.with(|s| s.speaks = speaks);
        fake.script(Script::of(
            Some("load"),
            Act::Answer {
                exit_code: 0,
                answer: json!({"kind": "loaded"}),
                stderr: String::new(),
                stderr_cut: false,
            },
        ));
        fake.script(Script::of(Some("unload"), Act::Fault("signal 9".into())));
        let (invoker, _entries) = invoker(&fake, SOON);
        let ran = run(&invoker, "load").await.unwrap();
        assert_eq!(invoker.version(), Some(speaks));
        assert_eq!(ran.answer, Some(json!({"kind": "loaded"})));
        let fault = run(&invoker, "unload").await.unwrap_err();
        assert!(fault.message.contains("signal 9"), "{}", fault.message);
        if speaks == 7 {
            let took = ran.took.expect("the run's time at 7");
            let now = u64::try_from(chrono::Utc::now().timestamp_millis()).unwrap();
            assert!(
                took.started_ms <= now && now - took.started_ms < 60_000,
                "{took:?}"
            );
            assert!(took.elapsed_ms < 60_000, "{took:?}");
            assert!(
                fault.message.starts_with("unload ran ") && fault.message.contains(" s and ended"),
                "{}",
                fault.message
            );
        } else {
            assert_eq!(ran.took, None);
            assert!(
                fault.message.starts_with("unload ran and ended"),
                "{}",
                fault.message
            );
        }
    }
}

/// **A version 2 service is opened at 2 and grants the ten lines**, the
/// eight and then `install-loop` and `read-loop`, though its grants name
/// the two of the enrollment too: it refuses 3 naming 1 and 2, and is
/// opened at 2, the highest it names; `loop` is spoken and the enrollment
/// is not, a `gate_request` answered `not_started` with nothing sent.
///
/// Perturbations (measured 2026-12-01): let `admin_service::lines` name the
/// eight at every version, and the two lines of the loop are left out; fall
/// back to version 1 whatever the refusal names, and the service is opened
/// at 1.
#[tokio::test]
async fn a_version_2_service_is_opened_at_2_and_grants_the_ten_lines() {
    let fake = FakeService::start(&TWELVE, "idle");
    fake.with(|s| s.speaks = 2);
    let (invoker, entries) = invoker(&fake, SOON);
    assert_eq!(invoker.version(), None, "no connection yet");
    assert_eq!(invoker.grants().await.unwrap(), TEN.to_vec());
    assert_eq!(invoker.version(), Some(2));
    assert_eq!(
        fake.with(|s| s.asked.clone()),
        vec![
            super::admin_service::VERSION,
            2,
            super::admin_service::VERSION
        ]
    );
    assert!(invoker.speaks_loop() && !invoker.speaks_gate() && !invoker.speaks_prompt());
    let fault = tokio::time::timeout(SOON, invoker.gate_request(AGENT, &person()))
        .await
        .unwrap()
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(
        fault.message.contains("carries no gate-con enrollment"),
        "{fault:?}"
    );
    assert!(
        !fake.with(|s| s.ran.iter().any(|(v, _)| v.starts_with("gate-"))),
        "nothing of the enrollment reached the service"
    );
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// The twelve lines a version 3 service may grant, in the grants' order.
const TWELVE: [&str; 12] = [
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
];

/// **A version 3 service is opened at 3 and grants the twelve lines**, the
/// ten and then `gate-request` and `gate-adopt`, though its grants name the
/// fifteen; asked at 7 and opened at 3; it speaks the loop and the
/// enrollment and not the prompt.
///
/// Perturbation: let `admin_service::lines` stop at the ten, and the two
/// lines of the enrollment are left out.
#[tokio::test]
async fn a_version_3_service_is_opened_at_3_and_grants_the_twelve_lines() {
    let fake = FakeService::start(&FIFTEEN, "idle");
    fake.with(|s| s.speaks = 3);
    let (invoker, entries) = invoker(&fake, SOON);
    assert_eq!(invoker.grants().await.unwrap(), TWELVE.to_vec());
    assert_eq!(invoker.version(), Some(3));
    assert_eq!(
        fake.with(|s| s.asked.clone()),
        vec![
            super::admin_service::VERSION,
            3,
            super::admin_service::VERSION
        ]
    );
    assert!(invoker.speaks_loop() && invoker.speaks_gate() && !invoker.speaks_prompt());
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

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

/// **A version 4 service is opened at 4 and grants the fifteen lines**,
/// the twelve and then `seed`, `read-prompt` and `list-save-points` (the
/// contract's section 8.12), though its grants name `check-model` too;
/// asked at 7 and opened at 4; it speaks the loop, the enrollment and the
/// prompt, and not the model's check.
///
/// Perturbation: let `admin_service::lines` stop at the twelve, and the
/// three lines of the prompt are left out.
#[tokio::test]
async fn a_version_4_service_is_opened_at_4_and_grants_the_fifteen_lines() {
    let mut granted = FIFTEEN.to_vec();
    granted.push("check-model");
    let fake = FakeService::start(&granted, "idle");
    fake.with(|s| s.speaks = 4);
    let (invoker, entries) = invoker(&fake, SOON);
    assert_eq!(invoker.grants().await.unwrap(), FIFTEEN.to_vec());
    assert_eq!(invoker.version(), Some(4));
    assert_eq!(
        fake.with(|s| s.asked.clone()),
        vec![
            super::admin_service::VERSION,
            4,
            super::admin_service::VERSION
        ]
    );
    assert!(invoker.speaks_loop() && invoker.speaks_gate() && invoker.speaks_prompt());
    assert!(!invoker.speaks_check());
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **An adopt's bytes are checked before a byte is sent** (Spec 7.4): an
/// answer past 65,536 bytes, and one whose digest is not the one named, are
/// `not_started` and reach no service.
///
/// Perturbation: drop the digest's check, and the second reaches the
/// service.
#[tokio::test]
async fn an_adopts_bytes_are_checked_before_a_byte_is_sent() {
    let fake = FakeService::start(&TWELVE, "idle");
    let (invoker, _) = invoker(&fake, SOON);
    let long = vec![b'a'; super::admin_service::GATE_ANSWER_BOUND + 1];
    let sha = super::admin_service::sha256_hex(&long);
    let fault = invoker
        .gate_adopt(AGENT, &sha, &long, &person())
        .await
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    let (bytes, _) = wire("{}\n");
    let (_, other) = wire("{\"a\":1}\n");
    let fault = invoker
        .gate_adopt(AGENT, &other, &bytes, &person())
        .await
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fake.with(|s| s.adopts.is_empty()), "nothing was sent");
}

/// **A service that restarts speaking less is stepped down to again**
/// (Spec 7.4): a service of version 8, below admin-con's 9, is opened at 8
/// and kept at 8 while it holds that `instance`; restarted speaking 7, the
/// next opening at 8 is refused `version_unknown`, and admin-con opens again
/// at its own version and steps down to 7, the verb running there.
///
/// Perturbation (measured 2026-12-16): return the kept version's
/// `version_unknown` as it stands, and the verb after the restart is
/// `not_started`, the kept version's refusal returned rather than stepped
/// down from.
#[tokio::test]
async fn a_service_that_restarts_speaking_less_is_stepped_down_to_again() {
    let fake = FakeService::start(&TEN[..8], "idle");
    fake.with(|s| s.speaks = 8);
    let (invoker, entries) = invoker(&fake, SOON);
    invoker.grants().await.unwrap();
    assert_eq!(invoker.version(), Some(8));
    assert_eq!(run(&invoker, "show").await.unwrap().exit_code, Some(0));
    assert_eq!(
        fake.with(|s| s.asked.clone()),
        vec![
            super::admin_service::VERSION,
            8,
            super::admin_service::VERSION,
            8
        ]
    );
    fake.with(|s| s.speaks = 7);
    fake.restart();
    fake.with(|s| s.asked.clear());
    let done = run(&invoker, "show").await.unwrap();
    assert_eq!(done.exit_code, Some(0), "{done:?}");
    assert_eq!(
        fake.with(|s| s.asked.clone()),
        vec![
            8,
            super::admin_service::VERSION,
            7,
            super::admin_service::VERSION
        ]
    );
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **A service replaced between the refusal and the opening below it is not
/// held below its version** (Spec section 5, rule 8): the refusal of
/// `VERSION` names no instance, so it is asked again once the lower version
/// has opened. Replaced before that opening or just after it, the newer
/// service is opened at `VERSION` at once, and stays there.
///
/// Perturbation (measured 2026-12-30): keep the lower version on the first
/// refusal alone, with no second ask, and it stays at 8. Drop the newer
/// opening, and the connection that serves is the lower one.
#[tokio::test]
async fn a_service_replaced_during_the_step_down_is_opened_at_the_higher_version() {
    const VERSION: u64 = super::admin_service::VERSION;
    // The openings that pass before the one the service is replaced at.
    for passed in [1, 2] {
        let fake = FakeService::start(&TEN[..8], "idle");
        fake.with(|s| {
            s.speaks = 8;
            for _ in 0..passed {
                s.before_openings.push_back(Box::new(|_| {}));
            }
            s.before_openings.push_back(Box::new(|s| {
                s.speaks = VERSION;
                s.instance = "fedcba9876543210".to_owned();
            }));
        });
        let (invoker, _) = invoker(&fake, SOON);
        // The connection that is used is the newer service's.
        let used = invoker.control().await.unwrap();
        assert!(
            matches!(&used, super::admin_service::Opened::Open(conn) if conn.version == VERSION),
            "after {passed}"
        );
        drop(used);
        assert_eq!(invoker.version(), Some(VERSION), "after {passed}");
        invoker.grants().await.unwrap();
        assert_eq!(invoker.version(), Some(VERSION), "after {passed}");
        assert_eq!(
            fake.with(|s| s.asked.clone()),
            vec![VERSION, 8, VERSION, VERSION],
            "after {passed}"
        );
    }
}

/// **A steady older service is dialled once more, and only once** (Spec
/// section 5, rule 8): the second ask of `VERSION` goes with the step down,
/// and every later opening is at the lower version alone.
///
/// Perturbation (measured 2026-12-30): keep nothing on the second refusal,
/// and every opening walks down again.
#[tokio::test]
async fn a_steady_older_service_is_asked_the_higher_version_once_more_and_no_more() {
    const VERSION: u64 = super::admin_service::VERSION;
    let fake = FakeService::start(&TEN[..8], "idle");
    fake.with(|s| s.speaks = 8);
    let (invoker, entries) = invoker(&fake, SOON);
    for _ in 0..3 {
        invoker.grants().await.unwrap();
        assert_eq!(invoker.version(), Some(8));
    }
    assert_eq!(
        fake.with(|s| s.asked.clone()),
        vec![VERSION, 8, VERSION, 8, 8]
    );
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **A second ask that says nothing of `VERSION` keeps nothing** (Spec
/// section 5, rule 8): refused `full`, the connection already open serves,
/// and the next opening steps down again.
///
/// Perturbation (measured 2026-12-30): keep the lower version on any second
/// answer, and the next opening is at 8 alone.
#[tokio::test]
async fn a_second_ask_refused_for_another_reason_keeps_no_lower_version() {
    const VERSION: u64 = super::admin_service::VERSION;
    let fake = FakeService::start(&TEN[..8], "idle");
    fake.with(|s| {
        s.speaks = 8;
        s.before_openings.push_back(Box::new(|_| {}));
        // Set as the lower version opens, so the ask after it meets it.
        s.before_openings.push_back(Box::new(|s| {
            s.refuse = Some((None, super::admin_service::Refused::new(word::FULL, "full")));
        }));
    });
    let (invoker, _) = invoker(&fake, SOON);
    invoker.grants().await.unwrap();
    assert_eq!(invoker.version(), Some(8));
    fake.with(|s| s.refuse = None);
    invoker.grants().await.unwrap();
    assert_eq!(
        fake.with(|s| s.asked.clone()),
        vec![VERSION, 8, VERSION, 8, VERSION]
    );
}

/// **A version 1 service is served at version 1** (Spec 7.4): it refuses
/// the opening at 11 `version_unknown` naming the versions it speaks;
/// admin-con opens at 1, grants the eight though the answer names more,
/// runs a verb, and asks no loop, which it refuses with nothing sent. While
/// the service holds that `instance` every opening is at 1 alone; once it
/// restarts speaking 2, the next opening meets the new `instance` at 1,
/// asks 11 again, and is opened at 2.
///
/// Perturbations (each measured 2026-12-01): take the `version_unknown`
/// refusal as it stands, with no fall back, and the grants fail; keep
/// opening at 1 past a restart, and the restarted service stays at 1.
#[tokio::test]
async fn a_version_1_service_is_served_at_version_1() {
    let fake = FakeService::start(&TEN, "idle");
    fake.with(|s| s.speaks = 1);
    let (invoker, entries) = invoker(&fake, SOON);
    assert_eq!(invoker.grants().await.unwrap(), TEN[..8].to_vec());
    assert_eq!(invoker.version(), Some(1));
    assert_eq!(
        fake.with(|s| s.asked.clone()),
        vec![
            super::admin_service::VERSION,
            1,
            super::admin_service::VERSION
        ]
    );
    assert_eq!(run(&invoker, "show").await.unwrap().exit_code, Some(0));
    assert_eq!(
        fake.with(|s| s.asked.clone()),
        vec![
            super::admin_service::VERSION,
            1,
            super::admin_service::VERSION,
            1
        ],
        "the service's start is known to speak 1 alone"
    );
    let (bytes, sha) = wire("loop = 1\n");
    let fault = install(&invoker, &sha, &bytes).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fault.message.contains("carries no loop"), "{fault:?}");
    let fault = read_back(&invoker).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(
        fake.with(|s| s.installs.is_empty()),
        "nothing reached the service"
    );
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));

    fake.with(|s| s.speaks = 2);
    fake.restart();
    fake.with(|s| s.asked.clear());
    assert_eq!(invoker.grants().await.unwrap(), TEN.to_vec());
    assert_eq!(invoker.version(), Some(2));
    assert_eq!(
        fake.with(|s| s.asked.clone()),
        vec![
            1,
            super::admin_service::VERSION,
            2,
            super::admin_service::VERSION
        ]
    );
}

/// **A loop goes in as sent and reads back as laid** (Spec 7.4): before
/// any install the read answers none; the install answers the root
/// program's `loop_installed` with the bytes the service received; the read
/// answers those bytes, their digest and when they were laid; the principal
/// reaches the service with each. No log line carries the wire file's text,
/// and the install's line names its digest.
///
/// Perturbation (measured 2026-12-01): write the install's line without its
/// bytes, and the service refuses it `ask_malformed`.
#[tokio::test]
async fn a_loop_goes_in_as_sent_and_reads_back_as_laid() {
    let fake = FakeService::start(&TEN, "idle");
    fake.with(|s| s.bytes_wait = Duration::from_millis(500));
    let (invoker, entries) = invoker(&fake, SOON);
    assert!(matches!(
        read_back(&invoker).await.unwrap(),
        super::service_invoker::LoopRead::None
    ));
    let mark = crate::test_log::global_capture().mark();
    let (bytes, sha) = wire("# MARKER-of-the-wire-text\nloop = compose()\n");
    let done = install(&invoker, &sha, &bytes).await.unwrap();
    assert_eq!(done.exit_code, Some(0), "{done:?}");
    let answer = done.answer.unwrap();
    assert_eq!(answer["kind"], "loop_installed");
    assert_eq!(answer["sha256"], sha);
    assert_eq!(answer["bytes"], bytes.len());
    assert_eq!(fake.with(|s| s.installs.clone()), vec![bytes.clone()]);
    match read_back(&invoker).await.unwrap() {
        super::service_invoker::LoopRead::Laid {
            sha256,
            laid,
            bytes: read,
            ..
        } => {
            assert_eq!(sha256, sha);
            assert_eq!(read, bytes);
            assert_eq!(laid.len(), 20, "{laid}");
        }
        other => panic!("{other:?}"),
    }
    let ran: Vec<String> = fake.with(|s| s.ran.iter().map(|(v, _)| v.clone()).collect());
    assert_eq!(ran, vec!["read-loop", "install-loop", "read-loop"]);
    assert!(fake.with(|s| s.ran.iter().all(|(_, p)| *p == person())));
    {
        let capture = crate::test_log::global_capture();
        assert!(
            capture
                .logged(mark, &["install-loop", &sha], Duration::from_secs(5))
                .await,
            "the install's line names its digest"
        );
        assert!(
            !capture
                .logged(
                    mark,
                    &["MARKER-of-the-wire-text"],
                    Duration::from_millis(300)
                )
                .await,
            "no log line carries the wire file's text"
        );
    }
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **The digest is checked before a byte is written** (Spec 7.4): bytes
/// whose digest is not the one the server named, an empty wire file, and
/// one past 256 KiB are each `not_started`, and no connection is opened.
///
/// Perturbation (measured 2026-12-01): drop the digest's check, and the
/// service receives the bytes.
#[tokio::test]
async fn the_digest_is_checked_before_a_byte_is_written() {
    let fake = FakeService::start(&TEN, "idle");
    let (invoker, _) = invoker(&fake, SOON);
    let (bytes, _) = wire("loop = 1\n");
    let (_, other) = wire("loop = 2\n");
    let past = vec![b'#'; super::admin_service::LOOP_BOUND + 1];
    let past_sha = super::admin_service::sha256_hex(&past);
    for (sha, bytes, says) in [
        (other.as_str(), bytes.as_slice(), "not the"),
        (other.as_str(), &[][..], "outside 1 to"),
        (past_sha.as_str(), past.as_slice(), "outside 1 to"),
    ] {
        let fault = install(&invoker, sha, bytes).await.unwrap_err();
        assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
        assert!(fault.message.contains(says), "{says}: {fault:?}");
    }
    assert!(fake.with(|s| s.installs.is_empty()));
    assert!(fake.with(|s| s.asked.is_empty()), "no connection opened");
}

/// **Bytes late are refused `ask_malformed`** (the contract's section 8.9):
/// an `install_loop` line whose bytes never follow is refused within the
/// service's wait and the connection closed, and admin-con carries the
/// refusal before a start as `not_started`, raising its entry.
#[tokio::test]
async fn bytes_late_are_refused_ask_malformed() {
    use super::admin_service::{self, Ask, ControlLine, Opened};
    let fake = FakeService::start(&TEN, "idle");
    fake.with(|s| s.bytes_wait = Duration::from_millis(200));
    let Opened::Open(mut conn) = admin_service::open(
        &fake.socket,
        Purpose::Control,
        AGENT,
        fake.with(|s| s.speaks),
        SOON,
    )
    .await
    .unwrap() else {
        panic!("not opened");
    };
    let (_, sha) = wire("loop = 1\n");
    conn.ask(&Ask::InstallLoop {
        length: 9,
        sha256: sha.clone(),
        name: Some("default".into()),
        max_decodes: None,
        principal: person(),
    })
    .await
    .unwrap();
    match tokio::time::timeout(SOON, conn.next_control())
        .await
        .unwrap()
    {
        Ok(Some(ControlLine::Refused(refused))) => assert_eq!(refused.word, word::ASK_MALFORMED),
        other => panic!("{other:?}"),
    }
    assert!(matches!(conn.next_control().await, Ok(None)), "and closed");

    fake.script(Script::of(
        Some("install-loop"),
        Act::Refuse(Refused::new(word::ASK_MALFORMED, "late")),
    ));
    let (invoker, entries) = invoker(&fake, SOON);
    let (bytes, sha) = wire("loop = 1\n");
    let fault = install(&invoker, &sha, &bytes).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert_eq!(kinds(&entries), vec!["service_ask_malformed"]);
}

/// **A `loop` answer whose header disagrees with what follows it is
/// admin-con's fault** (Spec 7.4), and none of its bytes go on: a short
/// count, a byte past the count, a digest that differs, and a header that
/// frames nothing, each with its entry.
///
/// Perturbations (each measured 2026-12-01): drop the digest's check on a
/// read, and the differing digest's bytes go on; drop the check for bytes
/// past the count, and that row's bytes go on; drop the header's judge, and
/// the empty header reads zero bytes as a loop.
#[tokio::test]
async fn a_header_that_disagrees_with_its_bytes_is_a_fault() {
    let (bytes, sha) = wire("loop = 1\n");
    let (_, other) = wire("loop = 2\n");
    let frame = |length: usize, sha: &str, laid: &str, body: &[u8]| {
        let mut raw = format!(
            "{{\"loop\":{{\"length\":{length},\"sha256\":\"{sha}\",\"laid\":\"{laid}\",\"name\":\"default\",\"max_decodes\":8}}}}\n"
        )
        .into_bytes();
        raw.extend_from_slice(body);
        raw
    };
    const LAID: &str = "2026-12-01T03:00:00Z";
    let mut past = bytes.clone();
    past.extend_from_slice(b"extra");
    for (raw, says) in [
        (frame(bytes.len() + 4, &sha, LAID, &bytes), "short of"),
        (frame(bytes.len(), &sha, LAID, &past), "past the"),
        (frame(bytes.len(), &other, LAID, &bytes), "not the"),
        (frame(0, &sha, LAID, b""), "frames nothing"),
        (
            frame(bytes.len(), &sha, "yesterday", &bytes),
            "frames nothing",
        ),
    ] {
        let fake = FakeService::start(&TEN, "idle");
        fake.script(Script::of(Some("read-loop"), Act::LoopRaw(raw)));
        let (invoker, entries) = invoker(&fake, SOON);
        let fault = read_back(&invoker).await.unwrap_err();
        assert_eq!(fault.kind, VerbFault::FAULT, "{says}: {fault:?}");
        assert!(fault.message.contains(says), "{says}: {fault:?}");
        assert_eq!(kinds(&entries), vec!["service_malformed"], "{says}");
    }
}

/// **`busy` and `not_granted` are carried** (Spec 7.4): an install whose
/// line the service does not grant is `not_granted`, and one beside a load
/// that stands is `busy`; a read starts beside that load, as a read does,
/// and one not granted is `not_granted`.
///
/// Perturbation (measured 2026-12-01): read the read's refusals before its
/// start as `unknown`, and its `not_granted` row is red.
#[tokio::test]
async fn busy_and_not_granted_are_carried() {
    let (bytes, sha) = wire("loop = 1\n");
    let ungranted = FakeService::start(&TEN[..8], "idle");
    let (eight, _) = invoker(&ungranted, SOON);
    let fault = install(&eight, &sha, &bytes).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_GRANTED, "{fault:?}");
    let fault = read_back(&eight).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_GRANTED, "{fault:?}");

    let fake = FakeService::start(&TEN, "idle");
    let release = Arc::new(Notify::new());
    let mut held = Script::answer(Some("load"), json!({"kind": "loaded"}));
    held.release = Some(release.clone());
    fake.script(held);
    let (invoker, _) = invoker(&fake, SOON);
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
    let fault = install(&invoker, &sha, &bytes).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::BUSY, "{fault:?}");
    assert!(matches!(
        read_back(&invoker).await.unwrap(),
        super::service_invoker::LoopRead::None
    ));
    release.notify_one();
    assert_eq!(load.await.unwrap().unwrap().exit_code, Some(0));
}

/// **A dropped install reads its run; a dropped read is unknown** (Spec
/// 7.4): an install whose connection drops once it has started is answered
/// its final line by the `run` polls, the loop laid; a read whose
/// connection drops before its answer is `unknown`, since a read is never
/// standing.
///
/// Perturbation (measured 2026-12-01): answer a dropped install as a read
/// is answered, and it is `unknown`.
#[tokio::test]
async fn a_dropped_install_reads_its_run_and_a_dropped_read_is_unknown() {
    let (bytes, sha) = wire("loop = 1\n");
    let fake = FakeService::start(&TEN, "idle");
    let mut script = Script::of(
        Some("install-loop"),
        Act::Install {
            bytes: bytes.clone(),
            sha256: sha.clone(),
            name: "default".into(),
            max_decodes: 8,
        },
    );
    script.cut = Cut::WhileRunning;
    script.delay = Duration::from_millis(200);
    fake.script(script);
    let (invoker, _) = invoker(&fake, SOON);
    let done = install(&invoker, &sha, &bytes).await.unwrap();
    assert_eq!(done.answer.unwrap()["kind"], "loop_installed");
    assert!(fake.with(|s| s.loops.contains_key("default")));

    let mut script = Script::of(
        Some("read-loop"),
        Act::ReadLoop {
            name: "default".into(),
            named: true,
        },
    );
    script.cut = Cut::WhileRunning;
    fake.script(script);
    let fault = read_back(&invoker).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::UNKNOWN, "{fault:?}");
}

/// **A read the service stops answering is left at its line's bound**
/// (Spec 7.4): a service that sends `started` and then nothing, its
/// connection held open, has the read answered `unknown` within the line's
/// wait, so the invocation ends and admin-con's slot is freed; a read
/// changes nothing and has no run to poll.
///
/// Perturbation: read the line unbounded, and the read is not answered in
/// time.
#[tokio::test]
async fn a_read_the_service_stops_answering_is_unknown_at_its_bound() {
    let fake = FakeService::start(&TEN, "idle");
    let mut script = Script::of(
        Some("read-loop"),
        Act::ReadLoop {
            name: "default".into(),
            named: true,
        },
    );
    script.release = Some(std::sync::Arc::new(tokio::sync::Notify::new()));
    fake.script(script);
    let (mut invoker, _) = invoker(&fake, SOON);
    invoker.line_wait = Duration::from_millis(300);
    let fault = read_back(&invoker).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::UNKNOWN, "{fault:?}");
    assert!(
        fault.message.contains("sent no line of read-loop"),
        "{fault:?}"
    );
}

/// **The fake mirrors the laying's refusals it can judge alone** (Spec 7.9;
/// `weaver-admin-operator-contract` section 8.16 at WeaverAgent's
/// `ea274ae2`): a lay of a file declaring no `routes` refuses naming
/// `routes` on a connection of version 9 and lays at version 8; an install
/// whose appended table's row holds an origin other than `operator`
/// refuses check `origin` naming its row and column; a 17th `group` route
/// refuses check `group_routes` naming its row and no column, at version 9
/// and on a `seed_state` at version 6 alike, since the checks run at every
/// version.
///
/// Perturbations: ask `routes` at every version, and the version 8 lay is
/// refused; drop the fake's origin or group check, and its install is
/// answered `state_seeded`.
#[tokio::test]
async fn the_fake_mirrors_the_layings_refusals_at_every_version() {
    let sha = |b: &[u8]| super::admin_service::sha256_hex(b);
    let bare = weaver_link::examples::SCHEMA_EXAMPLE;
    let lay = |invoker: ServiceInvoker, bytes: Vec<u8>| async move {
        tokio::time::timeout(SOON, invoker.lay_schema(AGENT, &judged(&bytes), &person()))
            .await
            .unwrap()
            .unwrap()
    };

    // **`routes` is version 9's alone.**
    let at8 = FakeService::start(&["lay-schema"], "unloaded");
    at8.with(|s| s.speaks = 8);
    let (invoker8, _) = invoker(&at8, SOON);
    invoker8.grants().await.unwrap();
    let done = lay(invoker8, bare.to_vec()).await;
    assert_eq!(done.exit_code, Some(0), "{done:?}");
    let fake = FakeService::start(&["lay-schema", "install-state", "seed"], "unloaded");
    fake.with(|s| s.speaks = 9);
    let (at9, _) = invoker(&fake, SOON);
    at9.grants().await.unwrap();
    assert_eq!(at9.version(), Some(9));
    let done = lay(at9.clone(), bare.to_vec()).await;
    assert_eq!(done.exit_code, Some(1), "{done:?}");
    assert_eq!(
        done.answer,
        Some(json!({"kind": "schema_refused", "cause": "routes"}))
    );
    let schema = weaver_link::examples::appended().into_bytes();
    let done = lay(at9.clone(), schema).await;
    assert_eq!(done.exit_code, Some(0), "{done:?}");

    let route = |at: usize| {
        format!(
            r#"{{"position":{at},"caller_kind":"group","caller":{},"loop":"main","approved_by":"pe-0123456789abcdef","approved_at":"2026-12-17T01:02:03Z"}}"#,
            3000 + at
        )
    };
    let routes = |n: usize| format!("[{}]", (0..n).map(route).collect::<Vec<_>>().join(","));
    let frame = |notes: &str, routes: &str| {
        format!(
            r#"{{"prompt":"p","entries":[{{"key":"note","value":{notes}}},{{"key":"routes","value":{routes}}}]}}"#
        )
        .into_bytes()
    };
    let install = |invoker: ServiceInvoker, bytes: Vec<u8>| async move {
        tokio::time::timeout(
            SOON,
            invoker.install_state(AGENT, &sha(&bytes), &bytes, &person()),
        )
        .await
        .unwrap()
        .unwrap()
    };
    let operator =
        r#"[{"id":1,"origin":"operator","body":"a"},{"id":2,"origin":"turn","body":"b"}]"#;
    let done = install(at9.clone(), frame(operator, &routes(1))).await;
    assert_eq!(done.exit_code, Some(1), "{done:?}");
    assert_eq!(
        done.answer,
        Some(
            json!({"kind": "tables_refused", "cause": "check", "table": "note", "row": 1, "check": "origin", "column": "origin"})
        )
    );
    let notes = r#"[{"id":1,"origin":"operator","body":"a"}]"#;
    let done = install(at9.clone(), frame(notes, &routes(17))).await;
    assert_eq!(
        done.answer,
        Some(
            json!({"kind": "tables_refused", "cause": "check", "table": "routes", "row": 16, "check": "group_routes"})
        )
    );
    let done = install(at9.clone(), frame(notes, &routes(16))).await;
    assert_eq!(done.exit_code, Some(0), "sixteen pass: {done:?}");

    // **At every version**: the schema stands laid, and a version 6
    // connection's `seed_state` meets the same check.
    fake.with(|s| s.speaks = 6);
    fake.restart();
    let (at6, _) = invoker(&fake, SOON);
    at6.grants().await.unwrap();
    assert_eq!(at6.version(), Some(6));
    let bytes = frame(notes, &routes(17));
    let done = tokio::time::timeout(SOON, at6.seed_state(AGENT, &sha(&bytes), &bytes, &person()))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        done.answer,
        Some(
            json!({"kind": "tables_refused", "cause": "check", "table": "routes", "row": 16, "check": "group_routes"})
        )
    );
}
