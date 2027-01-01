//! conforms: web-the-models-check-is-asked-at-version-5
//!
//! **The model's check at pairing through admin-con's invoker** (Spec 7.4;
//! `weaver-admin-operator-contract` section 8.13, as WeaverAgent #750 merged
//! it, main `29021b0f`): `check_model` against the fake service each
//! answer carried as admin wrote it.

use super::admin_con::Invoker;
use super::admin_service::{self, Refused, word};
use super::entries::Entries;
use super::fake_service::{Act, FAKE_ARTIFACT, FakeService, Script};
use super::frames::{Principal, VerbFault, VerbOutcome};
use super::service_invoker::ServiceInvoker;
use super::tests::SOON;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

const AGENT: &str = "karl";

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

async fn check(invoker: &ServiceInvoker) -> Result<VerbOutcome, VerbFault> {
    tokio::time::timeout(SOON, invoker.check_model(AGENT, &person()))
        .await
        .expect("the check was answered in time")
}

/// **The model's check is carried as admin answered it** (Spec 7.4; the
/// contract's section 8.13): the grants name every line and
/// the invoker states `check`; the check is a verb ask by `check-model`,
/// its own ask on the socket, answered by `ran`. `model_checked` at exit 0
/// and each refusal at exit 1, `model_mismatch` on either check,
/// `model_unread`, `chat_form_untested`, `agent_running`, `invocation_in_flight`,
/// `config_invalid` and `no_such_agent`, reach the caller as the root
/// program wrote them, admin-con parsing no refusal class of admin's. The
/// principal reaches the service with each, and nothing raises an entry.
///
/// Perturbation (measured 2026-12-10): send the check as a plain `verb` ask
/// naming `check-model`, and the service refuses it `verb_unknown`, not one
/// of the nine.
#[tokio::test]
async fn the_models_check_is_carried_as_admin_answered() {
    let fake = FakeService::start(&admin_service::lines(), "unloaded");
    let (invoker, entries) = invoker(&fake);
    assert_eq!(invoker.grants().await.unwrap(), admin_service::lines());
    assert!(Invoker::speaks_check(&invoker));

    let done = check(&invoker).await.unwrap();
    assert_eq!(
        (done.verb.as_str(), done.agent.as_str(), done.exit_code),
        ("check-model", AGENT, Some(0))
    );
    assert_eq!(
        done.answer,
        Some(json!({
            "kind": "model_checked",
            "file_type": "bf16",
            "files": 1,
            "artifact": FAKE_ARTIFACT,
        }))
    );

    let path = format!("/models/{FAKE_ARTIFACT}");
    let refusals = [
        json!({"kind": "model_mismatch", "check": "file-type", "declared": "bf16", "found": "1", "path": path}),
        json!({"kind": "model_mismatch", "check": "base-sha256", "declared": "a".repeat(64), "found": "b".repeat(64), "path": path}),
        json!({"kind": "model_unread", "path": path, "reason": "off-mount"}),
        json!({"kind": "chat_form_untested", "architecture": "granite", "form": "c".repeat(64)}),
        json!({"kind": "agent_running"}),
        json!({"kind": "invocation_in_flight"}),
        json!({"kind": "config_invalid", "field": "spu-instruction.decoder.model-binding.sha256"}),
        json!({"kind": "no_such_agent"}),
    ];
    for refusal in &refusals {
        fake.with(|s| s.check = (1, refusal.clone()));
        let done = check(&invoker).await.unwrap();
        assert_eq!(done.exit_code, Some(1), "{refusal}");
        assert_eq!(done.answer.as_ref(), Some(refusal), "{refusal}");
    }
    assert_eq!(fake.with(|s| s.checks), 1 + refusals.len() as u64);
    let ran = fake.with(|s| s.ran.clone());
    assert_eq!(ran.len(), 1 + refusals.len());
    assert!(
        ran.iter()
            .all(|(verb, principal)| verb == "check-model" && *principal == person()),
        "{ran:?}"
    );
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **The check's refusals before a start, and its fault, are a verb's**:
/// a grant read again at the ask is `not_granted`, a run standing is
/// `busy`, a scripted `grant_unread` is `not_started`, and a root program
/// ended by a signal is admin-con's `fault`, none of them raising an entry.
///
/// Perturbation (measured 2026-12-10): answer every refusal of the check as
/// `unknown`, and the `not_granted` is read `unknown`.
#[tokio::test]
async fn the_checks_refusals_and_fault_are_a_verbs() {
    let fake = FakeService::start(&admin_service::lines(), "unloaded");
    let (invoker, entries) = invoker(&fake);

    fake.with(|s| s.granted = Some(vec!["show".into()]));
    let fault = check(&invoker).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_GRANTED, "{fault:?}");
    fake.with(|s| s.granted = None);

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
    let fault = check(&invoker).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::BUSY, "{fault:?}");
    release.notify_one();
    assert_eq!(load.await.unwrap().unwrap().exit_code, Some(0));

    fake.script(Script::of(
        Some("check-model"),
        Act::Refuse(Refused::new(word::GRANT_UNREAD, "the read failed")),
    ));
    let fault = check(&invoker).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");

    fake.script(Script::of(
        Some("check-model"),
        Act::Fault("ended by a signal".into()),
    ));
    let fault = check(&invoker).await.unwrap_err();
    assert_eq!(fault.kind, VerbFault::FAULT, "{fault:?}");
    assert!(fault.message.contains("ended by a signal"), "{fault:?}");
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}
