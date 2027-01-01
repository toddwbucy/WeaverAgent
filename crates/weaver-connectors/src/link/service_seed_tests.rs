//! conforms: web-the-state-is-seeded-at-version-6
//!
//! **The agent's state installed through admin-con's invoker** (Spec 7.7;
//! `weaver-admin-operator-contract` section 8.16): `install_state` against
//! the fake service, its frame carried byte for byte and its answer as
//! admin wrote it, and a frame checked before a byte is sent.

use super::admin_con::Invoker;
use super::admin_service::{self, sha256_hex};
use super::entries::Entries;
use super::fake_service::FakeService;
use super::frames::{Principal, VerbFault, VerbOutcome};
use super::service_invoker::ServiceInvoker;
use super::tests::SOON;
use serde_json::json;
use std::time::Duration;

const AGENT: &str = "karl";

/// The contract's example frame, 162 bytes.
const EXAMPLE: &str = weaver_link::examples::EXAMPLE_FRAME;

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

async fn install(
    invoker: &ServiceInvoker,
    sha256: &str,
    bytes: &[u8],
) -> Result<VerbOutcome, VerbFault> {
    tokio::time::timeout(SOON, invoker.install_state(AGENT, sha256, bytes, &person()))
        .await
        .expect("the install was answered in time")
}

/// **A state is carried as sent and answered as admin wrote it** (Spec
/// 7.7; the contract's section 8.16): the invoker states `move`; the
/// install is a verb ask by `install-state`, its own ask on the socket,
/// the frame's bytes reaching the service exactly, answered by `ran` with
/// `state_seeded` naming the prompt's digest and length, a save point, and
/// each entry's key, digest and length in the order sent. The principal
/// reaches the service, and nothing raises an entry.
///
/// Perturbation: send the state as an `install_prompt`, and the service
/// answers `prompt_seeded` over the whole frame.
#[tokio::test]
async fn a_state_is_carried_as_sent_and_answered_as_admin_wrote_it() {
    let fake = FakeService::start(&admin_service::lines(), "unloaded");
    let (invoker, entries) = invoker(&fake);
    assert_eq!(invoker.grants().await.unwrap(), admin_service::lines());
    assert!(Invoker::speaks_move(&invoker));

    let done = install(
        &invoker,
        &sha256_hex(EXAMPLE.as_bytes()),
        EXAMPLE.as_bytes(),
    )
    .await
    .unwrap();
    assert_eq!(
        (done.verb.as_str(), done.agent.as_str(), done.exit_code),
        ("install-state", AGENT, Some(0))
    );
    assert_eq!(
        done.answer,
        Some(json!({
            "kind": "state_seeded",
            "sha256": "9c5ab41ee45930a8ce4973daee1d72bc0164db48b195d20a0f21a934ba7974c1",
            "bytes": 28,
            "save_point": "0001-seed.save-point",
            "entries": [
                {"key": "approved-verbs", "sha256": "746893adf5324bf6abc137ac11afd8754753ba0dfc8b111e5b4a32fe9b5a9af3", "bytes": 25},
                {"key": "rules", "sha256": "1cceca80d0174a47cc75897521e5eeb23c6290ba52c71e4cd1de6ac89df50f67", "bytes": 25},
            ],
        }))
    );
    assert_eq!(
        fake.with(|s| s.seeds.clone()),
        vec![EXAMPLE.as_bytes().to_vec()]
    );
    assert_eq!(
        fake.with(|s| s.ran.clone()),
        vec![("install-state".to_owned(), person())]
    );
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}

/// **A state is checked before a byte is sent** (Spec 7.7; the contract's
/// section 8.16, "a connector checks all of this before it sends"): bytes
/// whose digest is not the one named, a frame whose entry's value is null,
/// one naming a key twice, and one whose prompt holds a control character
/// are each `not_started`, nothing reaching the service.
///
/// Perturbation: drop the frame's check in `install_state`, and the null
/// value reaches the service, which refuses it naming `entries`.
#[tokio::test]
async fn a_state_is_checked_before_a_byte_is_sent() {
    let fake = FakeService::start(&admin_service::lines(), "unloaded");
    let (invoker, entries) = invoker(&fake);
    assert_eq!(invoker.grants().await.unwrap(), admin_service::lines());
    let fault = install(&invoker, &"a".repeat(64), EXAMPLE.as_bytes())
        .await
        .unwrap_err();
    assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{fault:?}");
    assert!(fault.message.contains("digest"), "{fault:?}");
    for frame in [
        r#"{"prompt":"p","entries":[{"key":"k","value":null}]}"#,
        r#"{"prompt":"p","entries":[{"key":"k","value":1},{"key":"k","value":2}]}"#,
        "{\"prompt\":\"p\u{1}\",\"entries\":[]}",
    ] {
        let fault = install(&invoker, &sha256_hex(frame.as_bytes()), frame.as_bytes())
            .await
            .unwrap_err();
        assert_eq!(fault.kind, VerbFault::NOT_STARTED, "{frame}: {fault:?}");
        assert!(fault.message.contains("frame is refused"), "{fault:?}");
    }
    assert!(
        fake.with(|s| s.seeds.is_empty()),
        "nothing reached the service"
    );
    assert!(fake.with(|s| s.ran.is_empty()), "nothing ran");
    assert!(kinds(&entries).is_empty(), "{:?}", kinds(&entries));
}
